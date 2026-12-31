//! Only the watchdog hides the pointer or applies a temporary popup cursor.
//! Both actions require the controller to keep renewing a short lease.
use crate::{diagnostics::log, popup, session};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    System::{Threading::CREATE_NO_WINDOW, WindowsProgramming::QueryUnbiasedInterruptTime},
    UI::Magnification::{MagInitialize, MagShowSystemCursor, MagUninitialize},
};

const LEASE: Duration = Duration::from_millis(1200);
const RENEW: Duration = Duration::from_millis(200);

fn restore() -> io::Result<()> {
    for _ in 0..5 {
        if unsafe { MagShowSystemCursor(1) } != 0 {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(io::Error::other(
        "Windows could not restore cursor visibility",
    ))
}

pub fn emergency_restore() -> io::Result<()> {
    if unsafe { MagInitialize() } == 0 {
        return Err(io::Error::last_os_error());
    }
    let result = restore();
    unsafe { MagUninitialize() };
    result
}

// Only the watchdog sets this flag. Serialize the suspend callback with hiding
// so the restore has completed before returning to Windows on suspend.
static CURSOR: Mutex<(bool, popup::SavedCursor)> = Mutex::new((false, popup::SavedCursor::empty()));

pub fn restore_on_suspend() {
    let mut state = CURSOR.lock().unwrap_or_else(|e| e.into_inner());
    let (hidden, saved) = &mut *state;
    if let Err(error) = saved.restore() {
        log(format!("event cursor shape restore failed {error}"));
    }
    if *hidden {
        // The watchdog already owns the process-wide Magnification context.
        // Uninitializing here would break the next hide on unlock.
        let result = restore();
        log(format!("event cursor restore {result:?}"));
        if result.is_ok() {
            *hidden = false;
        }
    }
}

struct Cursor;
impl Cursor {
    fn set(&self, mode: u8) -> io::Result<()> {
        let mut state = CURSOR.lock().unwrap_or_else(|e| e.into_inner());
        let (hidden, saved) = &mut *state;
        let awake = session::snapshot() & session::MASK == 0;
        let hide = matches!(mode, b'1' | b'3') && awake;
        if mode == b'2' && awake {
            let result = saved.update();
            if *hidden {
                restore()?;
                *hidden = false;
            }
            return result;
        }
        if mode == b'3' && awake {
            // Keep the on-screen overlay. A capture client that asks for
            // the cursor image separately gets the small marker.
            saved.update()?;
        } else {
            saved.restore()?;
        }
        if hide == *hidden {
            return Ok(());
        }
        if hide {
            *hidden = true;
            if unsafe { MagShowSystemCursor(0) } == 0 {
                let error = io::Error::last_os_error();
                log(format!("MagShowSystemCursor(false) failed {error}"));
                return Err(error);
            }
        } else {
            restore()?;
            *hidden = false;
        }
        log(if hide {
            "cursor hidden"
        } else {
            "cursor restored"
        });
        Ok(())
    }
}

impl Drop for Cursor {
    fn drop(&mut self) {
        let _ = self.set(b'0');
        unsafe { MagUninitialize() };
    }
}

pub fn run() -> io::Result<()> {
    if unsafe { MagInitialize() } == 0 {
        return Err(io::Error::last_os_error());
    }
    let cursor = Cursor;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        let mut byte = [0];
        while input.read_exact(&mut byte).is_ok() {
            if byte[0] == b'I' {
                let mut rgba = vec![0; popup::BYTES];
                if input.read_exact(&mut rgba).is_err() || rgba[popup::CENTER_ALPHA] == 0 {
                    break;
                }
                *popup::ART.lock().unwrap_or_else(|e| e.into_inner()) = Some(rgba.into());
                continue;
            }
            if tx.send(byte[0]).is_err() {
                break;
            }
        }
    });
    io::stdout().write_all(b"R")?;
    io::stdout().flush()?;
    supervise(rx, LEASE, session::snapshot, |hide| cursor.set(hide))
}

// Windows unbiased interrupt time excludes sleep/hibernation even when a
// resume notification is still queued on another thread.
fn awake_time() -> Duration {
    let mut ticks = 0;
    if unsafe { QueryUnbiasedInterruptTime(&mut ticks) } == 0 {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        return BASE.get_or_init(Instant::now).elapsed();
    }
    Duration::from_nanos(ticks * 100)
}

fn supervise(
    rx: mpsc::Receiver<u8>,
    timeout: Duration,
    session_state: impl Fn() -> u32,
    mut set_mode: impl FnMut(u8) -> io::Result<()>,
) -> io::Result<()> {
    let mut generation = session_state();
    let mut parked = false;
    let mut renewed = awake_time();
    loop {
        let elapsed = awake_time().saturating_sub(renewed);
        let wait = if parked || generation & session::MASK != 0 {
            Duration::from_millis(100)
        } else {
            timeout
                .saturating_sub(elapsed)
                .min(Duration::from_millis(100))
        };
        let message = rx.recv_timeout(wait);
        let state = session_state();
        if state != generation {
            generation = state;
            set_mode(b'0')?;
            renewed = awake_time();
            log(if state & session::MASK != 0 {
                "session paused"
            } else {
                "session awake, lease reset"
            });
        }
        match message {
            Ok(b'P') => {
                if !parked {
                    log("controller parked, lease paused");
                }
                parked = true;
                set_mode(b'0')?;
            }
            Ok(byte @ (b'0' | b'1' | b'2' | b'3')) => {
                if parked {
                    log("controller resumed, lease reset");
                }
                parked = false;
                renewed = awake_time();
                set_mode(if state & session::MASK == 0 {
                    byte
                } else {
                    b'0'
                })?;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !parked
                    && state & session::MASK == 0
                    && awake_time().saturating_sub(renewed) >= timeout
                {
                    set_mode(b'0')?;
                    log(format!("active heartbeat timeout lease={timeout:?}"));
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "controller heartbeat expired",
                    ));
                }
            }
            other => {
                set_mode(b'0')?;
                log(format!("control pipe ended {other:?}"));
                return Ok(());
            }
        }
    }
}

#[derive(Default)]
struct Budget(VecDeque<Instant>);
impl Budget {
    fn allow(&mut self, now: Instant) -> bool {
        self.0
            .retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if self.0.len() >= 3 {
            return false;
        }
        self.0.push_back(now);
        true
    }
}

struct Link {
    child: Child,
    last: Option<(u8, Instant)>,
    art: Option<Arc<[u8]>>,
}

impl Link {
    fn start() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--watchdog")
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut output = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut ready = [0];
            let _ = tx.send(output.read_exact(&mut ready).is_ok() && ready == *b"R");
        });
        if rx.recv_timeout(Duration::from_secs(5)) != Ok(true) {
            // No hide command has been sent. Reap this particular child before retrying.
            let _ = child.kill();
            let status = child.wait()?;
            log(format!(
                "watchdog handshake failed pid={} {status}",
                child.id()
            ));
            return Err(io::Error::other("Watchdog handshake failed"));
        }
        log(format!("watchdog ready pid={}", child.id()));
        Ok(Self {
            child,
            last: None,
            art: None,
        })
    }

    fn send(&mut self, byte: u8, art: Option<&Arc<[u8]>>) -> io::Result<()> {
        if let Some(status) = self.child.try_wait()? {
            log(format!("watchdog pid={} exited {status}", self.child.id()));
            return Err(io::Error::other("Watchdog stopped"));
        }
        let pipe = self.child.stdin.as_mut().unwrap();
        if let Some(image) = art.filter(|_| matches!(byte, b'2' | b'3')) {
            if !self.art.as_ref().is_some_and(|old| Arc::ptr_eq(old, image)) {
                // Swap frames without restoring the arrow in between.
                // Only the following mode byte renews the watchdog lease.
                pipe.write_all(b"I")?;
                pipe.write_all(image)?;
                self.art = Some(image.clone());
                self.last = None;
            }
        }
        if let Some((previous, when)) = self.last {
            let interval = if matches!(byte, b'2' | b'3') {
                Duration::from_millis(50)
            } else {
                RENEW
            };
            if previous == byte && (byte == b'P' || when.elapsed() < interval) {
                return Ok(());
            }
        }
        pipe.write_all(&[byte])?;
        self.last = Some((byte, Instant::now()));
        Ok(())
    }
}

#[derive(Default)]
pub struct Watchdog {
    link: Option<Link>,
    budget: Budget,
}

impl Watchdog {
    pub fn start() -> io::Result<Self> {
        Ok(Self {
            link: Some(Link::start()?),
            budget: Budget::default(),
        })
    }

    pub fn update(&mut self, hide: bool) -> io::Result<()> {
        self.display(hide, None)
    }

    pub fn display(&mut self, hide: bool, art: Option<&Arc<[u8]>>) -> io::Result<()> {
        let asleep = session::snapshot() & session::MASK != 0;
        let byte = if asleep {
            b'P'
        } else if hide && art.is_some() {
            b'3'
        } else if art.is_some() {
            b'2'
        } else if hide {
            b'1'
        } else {
            b'0'
        };
        if let Some(link) = &mut self.link {
            match link.send(byte, art) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    let result = emergency_restore();
                    log(format!("watchdog lost: {error}, cursor restore {result:?}"));
                    // Broken pipes can be reported just before actual process exit.
                    // Never overlap two watchdogs.
                    drop(link.child.stdin.take());
                    let status = link.child.wait()?;
                    if link.art.is_some() {
                        popup::reload_scheme()?;
                    }
                    log(format!("reaped pid={} {status}", link.child.id()));
                    self.link = None;
                    result?;
                }
            }
        }
        if asleep {
            return Ok(());
        }
        while self.budget.allow(Instant::now()) {
            log(format!("restarting watchdog {}/3", self.budget.0.len()));
            match Link::start() {
                Ok(link) => {
                    self.link = Some(link);
                    // Only the next live controller sample may hide again.
                    return Ok(());
                }
                Err(error) => log(format!("restart failed: {error}")),
            }
        }
        Err(io::Error::other(
            "Watchdog restart limit reached (3 per minute). The Windows cursor has been restored.",
        ))
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        if let Some(link) = &mut self.link {
            drop(link.child.stdin.take());
            let result = emergency_restore();
            log(format!("controller shutdown cursor restore {result:?}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(bytes: &[u8], disconnect: bool) -> Vec<u8> {
        let (tx, rx) = mpsc::channel();
        for &byte in bytes {
            tx.send(byte).unwrap();
        }
        if disconnect {
            drop(tx);
        }
        let mut hidden = vec![];
        let result = supervise(
            rx,
            Duration::from_millis(5),
            || 0,
            |hide| {
                hidden.push(hide);
                Ok(())
            },
        );
        assert_eq!(result.is_ok(), disconnect);
        hidden
    }

    #[test]
    fn pause_resume_then_parent_crash() {
        assert_eq!(changes(b"101", true), b"1010");
        assert_eq!(changes(b"1P", true), b"100");
        assert_eq!(changes(b"12021", true), b"120210");
        assert_eq!(changes(b"2P", true), b"200");
        assert_eq!(changes(b"3230", true), b"32300");
        assert_eq!(changes(b"3P", true), b"300");
    }

    #[test]
    fn a_stalled_controller_loses_its_lease() {
        assert_eq!(changes(b"1", false), b"10");
        assert_eq!(changes(b"2", false), b"20");
        assert_eq!(changes(b"3", false), b"30");
    }

    #[test]
    fn an_invalid_command_disarms_the_guard() {
        assert_eq!(changes(b"1?1", true), b"10");
    }

    #[test]
    fn sliding_limit() {
        let mut budget = Budget::default();
        let t = Instant::now();
        for sec in [0, 22, 55] {
            assert!(budget.allow(t + Duration::from_secs(sec)));
        }
        assert!(!budget.allow(t + Duration::from_secs(59)));
        assert!(budget.allow(t + Duration::from_secs(60)));
        assert!(!budget.allow(t + Duration::from_secs(61)));
    }
}
