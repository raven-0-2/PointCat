//! X11 uses its root coordinate space. Under Wayland we accept only samples
//! volunteered by an enabled shell integration. XWayland hosts the overlay.
use super::{wayland, Point, Sample};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    process::{Child, Command, Stdio},
    ptr::null_mut,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tauri::{PhysicalPosition, WebviewWindow};
use x11_dl::{xfixes, xinput2 as xi, xlib};

pub fn is_wayland() -> bool {
    match std::env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("wayland") => true,
        Ok("x11") => false,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_some(),
    }
}
pub fn platform() -> &'static str {
    if is_wayland() {
        "Linux · Wayland"
    } else {
        "Linux · X11"
    }
}
pub fn prepare() -> bool {
    if std::env::args().nth(1).as_deref() == Some("--x11-watchdog") {
        if is_wayland() || guard().is_err() {
            std::process::exit(1);
        }
        return true;
    }
    if std::env::var_os("DISPLAY").is_some() {
        // Before GTK or worker threads start. Native Wayland surfaces do not
        // support absolute positioning and cannot act as global overlays.
        std::env::set_var("GDK_BACKEND", "x11");
    }
    false
}
pub fn attach(win: &WebviewWindow) -> tauri::Result<()> {
    use gtk::prelude::*;
    let native = win.gtk_window()?;
    native.set_accept_focus(false);
    native.set_focus_on_map(false);
    native.set_skip_pager_hint(true);
    native.set_keep_above(true);
    native.set_type_hint(gtk::gdk::WindowTypeHint::Notification);
    // Apply to the widget before mapping. The GDK window does not exist yet.
    native.input_shape_combine_region(Some(&gtk::cairo::Region::create()));
    // Managed windows can be clamped to a monitor. This is an input-empty
    // popup, so let the X server clip the drawing at negative coordinates.
    native.realize();
    if let Some(surface) = native.window() {
        surface.set_override_redirect(true);
        surface.set_pass_through(true);
    }
    native.connect_map(|widget| {
        if let Some(surface) = widget.window() {
            surface.raise();
        }
    });
    if is_wayland() && std::env::var_os("DISPLAY").is_some() {
        use tauri::Manager;
        wayland::register(win.app_handle().clone());
    }
    Ok(())
}
pub fn place(win: &WebviewWindow, p: Point, scale: f64) -> tauri::Result<()> {
    let half = (128. * scale).round() as i32;
    win.set_position(PhysicalPosition::new(
        p.x.saturating_sub(half),
        p.y.saturating_sub(half),
    ))
}

struct Display {
    x: xlib::Xlib,
    d: *mut xlib::Display,
    root: xlib::Window,
}
impl Display {
    fn open() -> Result<Self, String> {
        let x = xlib::Xlib::open().map_err(|e| e.to_string())?;
        let d = unsafe { (x.XOpenDisplay)(null_mut()) };
        if d.is_null() {
            return Err("X11 display unavailable".into());
        }
        let root = unsafe { (x.XDefaultRootWindow)(d) };
        Ok(Self { x, d, root })
    }
    fn composited(&self) -> bool {
        unsafe {
            let name =
                std::ffi::CString::new(format!("_NET_WM_CM_S{}", (self.x.XDefaultScreen)(self.d)))
                    .unwrap();
            let atom = (self.x.XInternAtom)(self.d, name.as_ptr(), 0);
            (self.x.XGetSelectionOwner)(self.d, atom) != 0
        }
    }
    fn buttons(&self) -> Option<(xi::XInput2, i32)> {
        let input = xi::XInput2::open().ok()?;
        let (mut opcode, mut event, mut err) = (0, 0, 0);
        let (mut major, mut minor) = (2, 0);
        unsafe {
            if (self.x.XQueryExtension)(
                self.d,
                c"XInputExtension".as_ptr(),
                &mut opcode,
                &mut event,
                &mut err,
            ) == 0
                || (input.XIQueryVersion)(self.d, &mut major, &mut minor) != 0
            {
                return None;
            }
            let mut bits = [0u8; 4];
            xi::XISetMask(&mut bits, xi::XI_RawButtonPress);
            let mut mask = xi::XIEventMask {
                deviceid: xi::XIAllMasterDevices,
                mask_len: 4,
                mask: bits.as_mut_ptr(),
            };
            if (input.XISelectEvents)(self.d, self.root, &mut mask, 1) != 0 {
                return None;
            }
            (self.x.XFlush)(self.d);
        }
        Some((input, opcode))
    }
    fn sample(&self, opcode: Option<i32>) -> Option<Sample> {
        let mut s = Sample::default();
        let (mut root, mut child, mut x, mut y, mut mask) = (0, 0, 0, 0, 0);
        unsafe {
            let lib = &self.x;
            if (lib.XQueryPointer)(
                self.d, self.root, &mut root, &mut child, &mut s.p.x, &mut s.p.y, &mut x, &mut y,
                &mut mask,
            ) == 0
            {
                return None;
            }
            s.buttons = ((mask >> 8) & 1 | ((mask >> 10) & 1) << 1 | ((mask >> 9) & 1) << 2) as u8;
            while (lib.XPending)(self.d) > 0 {
                let mut e = std::mem::zeroed::<xlib::XEvent>();
                (lib.XNextEvent)(self.d, &mut e);
                if e.get_type() != xlib::GenericEvent {
                    continue;
                }
                let cookie = &mut e.generic_event_cookie;
                if Some(cookie.extension) != opcode
                    || cookie.evtype != xi::XI_RawButtonPress
                    || (lib.XGetEventData)(self.d, cookie) == 0
                {
                    continue;
                }
                if let Some(raw) = cookie.data.cast::<xi::XIRawEvent>().as_ref() {
                    match raw.detail {
                        1 => s.pressed |= 1,
                        2 => s.pressed |= 4,
                        3 => s.pressed |= 2,
                        4 | 6 => s.wheel += 120,
                        5 | 7 => s.wheel -= 120,
                        _ => {}
                    }
                }
                (lib.XFreeEventData)(self.d, cookie);
            }
        }
        Some(s)
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            (self.x.XCloseDisplay)(self.d);
        }
    }
}

pub struct Source {
    display: Option<Display>,
    input: Option<(xi::XInput2, i32)>,
    lease: Lease,
    composited: bool,
    checked: Instant,
}
impl Source {
    pub fn new() -> Result<Self, String> {
        let display = if is_wayland() {
            None
        } else {
            Some(Display::open()?)
        };
        let input = display.as_ref().and_then(Display::buttons);
        let composited = display.as_ref().is_some_and(Display::composited);
        Ok(Self {
            display,
            input,
            composited,
            checked: Instant::now(),
            lease: Lease::default(),
        })
    }
    pub fn poll(&mut self, dpi: f64) -> Option<Sample> {
        if let Some(display) = &self.display {
            if self.checked.elapsed() > Duration::from_millis(500) {
                self.composited = display.composited();
                self.checked = Instant::now();
            }
            if !self.composited {
                return None;
            }
            display.sample(self.input.as_ref().map(|(_, opcode)| *opcode))
        } else {
            wayland::sample(dpi)
        }
    }
    pub fn protect(&mut self, hide: bool) {
        if self.display.is_some() {
            self.lease.renew(
                hide && self.composited && std::env::var_os("POINTCAT_KEEP_CURSOR").is_none(),
            );
        }
    }
}

// The helper alone owns the XFixes hide request. Exiting closes its separate
// display connection. A missing heartbeat, EOF or invalid data releases it.
fn guard() -> Result<(), String> {
    let server = Display::open()?;
    let fixes = xfixes::Xlib::open().map_err(|e| e.to_string())?;
    let (mut major, mut minor, mut event, mut error) = (4, 0, 0, 0);
    unsafe {
        if (fixes.XFixesQueryExtension)(server.d, &mut event, &mut error) == 0
            || (fixes.XFixesQueryVersion)(server.d, &mut major, &mut minor) == 0
            || major < 4
        {
            return Err("Missing XFixes v4".into());
        }
    }
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut data = [0u8];
        let mut input = std::io::stdin().lock();
        while input.read_exact(&mut data).is_ok() {
            if tx.send(data[0]).is_err() {
                break;
            }
        }
    });
    let mut hidden = false;
    loop {
        let request = rx.recv_timeout(Duration::from_millis(1200));
        let hide = matches!(request, Ok(b'1')) && server.composited();
        if hide != hidden {
            unsafe {
                if hide {
                    (fixes.XFixesHideCursor)(server.d, server.root)
                } else {
                    (fixes.XFixesShowCursor)(server.d, server.root)
                }
                (server.x.XSync)(server.d, 0);
                hidden = hide;
            }
        }
        if !matches!(request, Ok(b'0' | b'1')) {
            return Ok(());
        }
    }
}
#[derive(Default)]
struct Lease {
    child: Option<Child>,
    last: Option<(bool, Instant)>,
    starts: VecDeque<Instant>,
    failed: bool,
}
impl Lease {
    fn renew(&mut self, hide: bool) {
        if self.failed {
            return;
        }
        if self
            .last
            .is_some_and(|(prev, t)| prev == hide && t.elapsed() < Duration::from_millis(170))
        {
            return;
        }
        if self
            .child
            .as_mut()
            .is_some_and(|p| p.try_wait().ok().flatten().is_some())
        {
            self.child = None;
            super::log("X11 watchdog exited. Native cursor restored.");
        }
        if self.child.is_none() {
            if !hide {
                return;
            }
            self.starts
                .retain(|t| t.elapsed() < Duration::from_secs(60));
            if self.starts.len() >= 4 {
                self.failed = true;
                super::log("X11 watchdog restart limit reached. Keeping native cursor.");
                return;
            }
            self.starts.push_back(Instant::now());
            self.child = std::env::current_exe().ok().and_then(|exe| {
                Command::new(exe)
                    .arg("--x11-watchdog")
                    .stdin(Stdio::piped())
                    .spawn()
                    .ok()
            });
        }
        if let Some(child) = &mut self.child {
            if child
                .stdin
                .as_mut()
                .is_none_or(|pipe| pipe.write_all(if hide { b"1" } else { b"0" }).is_err())
            {
                drop(child.stdin.take());
                let _ = child.wait();
                self.child = None;
            }
        }
        self.last = Some((hide, Instant::now()));
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}
