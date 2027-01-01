use crate::{
    guard::Watchdog,
    journey::{Journey, Mode},
    session,
    settings::{Corner, Gait, Studio},
    Shared,
};
use std::{
    io,
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use tauri::Manager;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    },
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        HiDpi::{
            GetDpiForMonitor, SetThreadDpiAwarenessContext,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
        },
        Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT},
        WindowsAndMessaging::*,
    },
};

pub fn configure(id: isize) -> io::Result<()> {
    let hwnd = id as HWND;
    let required = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(hwnd, GWL_EXSTYLE, (style | required) as i32);
        if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & required != required {
            return Err(io::Error::other("Cannot make the overlay click-through"));
        }
    }
    Ok(())
}

fn bounds(x: i32, y: i32, dpi: u32) -> [i32; 4] {
    let half = (128 * dpi as i32 + 48) / 96;
    [x - half, y - half, 2 * half, 2 * half]
}

// Hit testing skips our click-through overlay. Only a window above us
// that actually owns the point can cover the click marker.
fn covering_window(hwnd: HWND, target: HWND) -> HWND {
    unsafe {
        if target.is_null() || target == hwnd {
            return null_mut();
        }
        let mut candidate = hwnd;
        // Bound the walk even if another process changes the order mid-scan.
        for _ in 0..96 {
            candidate = GetWindow(candidate, GW_HWNDPREV);
            if candidate.is_null() || candidate == target {
                return candidate;
            }
        }
        null_mut()
    }
}

// The shell compositor can display Start and notification flyouts in a
// higher band even when a normal HWND walk doesn't find a covering window.
// Check only the hit target and foreground window, and cache by HWND/PID.
fn shell_host(name: &str) -> bool {
    [
        "StartMenuExperienceHost.exe",
        "ShellExperienceHost.exe",
        "ShellHost.exe",
        "SearchHost.exe",
        "SearchApp.exe",
        "ScreenClippingHost.exe",
    ]
    .iter()
    .any(|host| name.eq_ignore_ascii_case(host))
}

#[derive(Default)]
struct Host {
    window: isize,
    pid: u32,
    shell: bool,
}

impl Host {
    fn matches(&mut self, window: HWND) -> bool {
        if window.is_null() {
            return false;
        }
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            if (self.window, self.pid) == (window as isize, pid) {
                return self.shell;
            }
            self.window = window as isize;
            self.pid = pid;
            let mut class = [0u16; 96];
            let n = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
            self.shell = matches!(
                String::from_utf16_lossy(&class[..n as usize]).as_str(),
                "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "NotifyIconOverflowWindow"
                    | "TopLevelWindowForOverflowXamlIsland"
                    | "TaskListThumbnailWnd"
            );
            if !self.shell && pid != 0 {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !process.is_null() {
                    let mut path = [0u16; 1024];
                    let mut len = path.len() as u32;
                    if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) != 0 {
                        let file = String::from_utf16_lossy(&path[..len as usize]);
                        self.shell = shell_host(file.rsplit('\\').next().unwrap_or(""));
                    }
                    CloseHandle(process);
                }
            }
            self.shell
        }
    }
}

pub fn shell_window(window: HWND) -> bool {
    Host::default().matches(window)
}
fn contains(rect: RECT, p: POINT) -> bool {
    (rect.left..rect.right).contains(&p.x) && (rect.top..rect.bottom).contains(&p.y)
}

#[derive(Default)]
struct Stacking {
    checked: Option<Instant>,
    cover: isize,
    fallback: bool,
    hit: Host,
    foreground: Host,
    shell: bool,
}

impl Stacking {
    fn observe(&mut self, cover: isize) -> bool {
        self.fallback = cover != 0 && cover == self.cover;
        let raise = cover != 0 && !self.fallback;
        self.cover = cover;
        raise
    }

    fn check(&mut self, hwnd: HWND, point: POINT) -> bool {
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_millis(40))
        {
            return false;
        }
        self.checked = Some(Instant::now());
        let target = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
        let fg = unsafe { GetForegroundWindow() };
        let mut bounds = RECT::default();
        self.shell = self.hit.matches(target)
            || (self.foreground.matches(fg)
                && unsafe { IsWindowVisible(fg) != 0 && GetWindowRect(fg, &mut bounds) != 0 }
                && contains(bounds, point));
        if self.shell {
            self.cover = 0;
            self.fallback = true;
            return false;
        }
        self.observe(covering_window(hwnd, target) as isize)
    }
}

fn corner(work: RECT, dpi: u32, size: u8, studio: Studio) -> POINT {
    let inset = |amount: i32| (amount * dpi as i32 * i32::from(size) + 4800) / 9600;
    let margin = (i32::from(studio.margin) * dpi as i32 + 48) / 96;
    let left = matches!(studio.corner, Corner::TopLeft | Corner::BottomLeft);
    let top = matches!(studio.corner, Corner::TopLeft | Corner::TopRight);
    let x = if left {
        work.left + inset(48) + margin
    } else {
        work.right - inset(48) - margin
    };
    let y = if top {
        work.top + inset(54) + margin
    } else {
        work.bottom - inset(16) - margin
    };
    POINT {
        x: x.clamp(work.left, work.right.max(work.left + 1) - 1),
        y: y.clamp(work.top, work.bottom.max(work.top + 1) - 1),
    }
}

fn parked_point(foreground: HWND, size: u8, studio: Studio) -> Option<POINT> {
    unsafe {
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut dx, mut dy) = (96, 96);
        if GetMonitorInfoW(monitor, &mut info) == 0
            || GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0
        {
            return None;
        }
        Some(corner(info.rcWork, dx, size, studio))
    }
}

fn point_dpi(point: POINT) -> io::Result<u32> {
    let mut dx = 96;
    let mut dy = 96;
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(dx)
}

fn position(hwnd: HWND, point: POINT, raise: bool) -> io::Result<u32> {
    let dx = point_dpi(point)?;
    unsafe {
        let [x, y, w, h] = bounds(point.x, point.y, dx);
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return Err(io::Error::last_os_error());
        }
        let visible = IsWindowVisible(hwnd) != 0;
        if !raise
            && visible
            && (rect.left, rect.top, rect.right, rect.bottom) == (x, y, x + w, y + h)
        {
            return Ok(dx);
        }
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(dx)
}

fn busy() -> bool {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetCursorInfo(&mut info) != 0
            && !info.hCursor.is_null()
            && (info.hCursor == LoadCursorW(null_mut(), IDC_WAIT)
                || info.hCursor == LoadCursorW(null_mut(), IDC_APPSTARTING))
    }
}

// Windows can restore an already focused editor behind Settings. Ignore
// that field until it receives a real click or focus moves to a new field.
// The background accessibility worker may take a few polls to report it.
#[derive(Default)]
struct Typing {
    last_settings: Option<Instant>,
    dismissed: Option<(isize, Option<[i32; 4]>)>,
}

impl Typing {
    fn park(
        &mut self,
        settings_focused: bool,
        editor: Option<crate::focus::Editor>,
        click: bool,
        p: POINT,
        now: Instant,
    ) -> bool {
        if settings_focused {
            self.last_settings = Some(now);
            self.dismissed = None;
            return false;
        }
        let inherited = self
            .last_settings
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(750));
        if click || editor.is_some() || !inherited {
            self.last_settings = None;
        }
        let Some(field) = editor else {
            self.dismissed = None;
            return false;
        };
        let key = (field.owner, field.bounds);
        if click {
            let outside = field.bounds.is_some_and(|[left, top, right, bottom]| {
                !(left..right).contains(&p.x) || !(top..bottom).contains(&p.y)
            });
            self.dismissed = outside.then_some(key);
        } else if inherited {
            self.dismissed = Some(key);
        }
        if self.dismissed != Some(key) {
            self.dismissed = None;
        }
        self.dismissed.is_none()
    }
}

pub fn track(
    id: isize,
    state: Shared,
    toggle: tauri::menu::MenuItem<tauri::Wry>,
    window: &tauri::WebviewWindow,
) -> io::Result<()> {
    let hwnd = id as HWND;
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // A single registered chord. No keyboard hook or key sampling.
        if RegisterHotKey(
            null_mut(),
            1,
            MOD_ALT | MOD_CONTROL | MOD_NOREPEAT,
            b'C' as u32,
        ) == 0
        {
            return Err(io::Error::other(
                "Ctrl+Alt+C is unavailable. Check for another instance or shortcut conflict.",
            ));
        }
    }
    let mut mouse = crate::mouse::Mouse::connect()?;
    let mut guard = Watchdog::start()?;
    let mut paused = false;
    let mut last: Option<(i32, i32)> = None;
    let mut start = Instant::now();
    let mut session_id = session::snapshot();
    let mut moved = start;
    let mut shown = None;
    let mut sampled = start;
    let mut loading = false;
    let mut applied = None;
    let mut stacking = Stacking::default();
    let mut popup = false;
    let mut journey = Journey::default();
    let mut mode = Mode::Follow;
    let mut tick = start;
    let mut scale = 1.;
    let mut typing = Typing::default();
    let mut keep_marker = false;
    let mut popup_frame = start;
    let mut last_dpi = 96;
    let mut ball = crate::marker::Marker::new();
    let mut ball_dpi = 96;
    let mut ball_point = None;
    // Exercise the real canvas -> watchdog -> Windows cursor path without
    // opening Start or capturing the user's screen. Debug builds only.
    #[cfg(debug_assertions)]
    let probe = std::env::args().nth(1).as_deref() == Some("--probe-popup");
    #[cfg(debug_assertions)]
    let probe_start = Instant::now();
    loop {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) } != 0 {
            let mut s = state.lock().unwrap();
            s.paused = !s.paused;
        }
        let (
            pause,
            painted,
            visible_frame,
            settings,
            art,
            marker,
            ball_art,
            editing,
            settings_hwnd,
        ) = {
            let s = state.lock().unwrap();
            if s.quitting {
                return Ok(());
            }
            (
                s.paused,
                s.painted,
                s.visible_frame,
                s.settings,
                s.popup_art.clone(),
                s.marker_art.clone(),
                s.ball_art.clone(),
                s.editing,
                s.settings_hwnd,
            )
        };
        let status = session::snapshot();
        if paused != pause {
            paused = pause;
            crate::settings::sync(window.app_handle());
            let _ = toggle.set_text(if paused {
                "Resume   (Ctrl+Alt+C)"
            } else {
                "Pause   (Ctrl+Alt+C)"
            });
        }
        let inactive = status & session::MASK != 0;
        #[cfg(debug_assertions)]
        if probe && probe_start.elapsed() > Duration::from_secs(14) {
            guard.update(false)?;
            window.close().map_err(io::Error::other)?;
            return Ok(());
        }
        if status != session_id {
            session_id = status;
            start = Instant::now();
            guard.update(false)?;
            ball.hide();
            shown = None;
            last = None;
            unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
        }
        if !inactive && painted.is_none() && start.elapsed() > Duration::from_secs(15) {
            return Err(io::Error::other("The canvas did not start."));
        }
        let healthy = painted.is_some_and(|t| t >= start && t.elapsed() < Duration::from_secs(2));
        let mut p = POINT::default();
        let tracking = !inactive && !pause && healthy && unsafe { GetCursorPos(&mut p) } != 0;
        // The Settings playground renders separately. Moving over that WebView
        // must never park the watchdog, hide the overlay or reset the journey.
        if tracking {
            let now = Instant::now();
            if shown.is_none() {
                stacking = Stacking::default();
                journey = Journey::at(p);
                typing = Typing::default();
                mode = Mode::Follow;
                keep_marker = false;
                tick = now;
            }
            let raise = stacking.check(hwnd, p);
            let input = mouse.poll(Some(p), last_dpi);
            let fg = unsafe { GetForegroundWindow() };
            let editor = editing.filter(|field| {
                settings.park_on_edit
                    && field.owner != settings_hwnd
                    && field.owner == fg as isize
                    && field.when.elapsed() < Duration::from_millis(750)
                    && !(stacking.shell && stacking.foreground.matches(fg))
            });
            let click = input.is_some_and(|(mask, _, _)| mask & 1 != 0);
            let settings_focused = settings_hwnd != 0 && fg as isize == settings_hwnd;
            let dock = if typing.park(settings_focused, editor, click, p, now) {
                parked_point(fg, settings.size, settings.studio)
            } else {
                None
            };
            let recording = settings.recording;
            #[cfg(debug_assertions)]
            let (recording, dock) = if probe {
                let second = probe_start.elapsed().as_secs();
                stacking.fallback = (4..6).contains(&second);
                let dock = if (6..11).contains(&second) {
                    parked_point(fg, settings.size, settings.studio)
                } else {
                    None
                };
                ((2..4).contains(&second), dock)
            } else {
                (recording, dock)
            };
            journey.preferences = settings.studio;
            let pose = journey.advance(p, dock, scale, (now - tick).as_secs_f64());
            tick = now;
            let detached = pose.mode != Mode::Follow;
            let covered = stacking.fallback && !detached;
            let change = popup != covered || mode != pose.mode || shown.is_none();
            if change {
                if popup != covered {
                    crate::log(format!(
                        "popup cursor mode={} shell={} art={}",
                        covered,
                        stacking.shell,
                        art.is_some()
                    ));
                }
                // Use the native ball while changing layers. Never remove it
                // before a freshly drawn canvas or marker is ready.
                keep_marker = detached || covered || mode != Mode::Follow || popup;
                if keep_marker && (mode == Mode::Follow || !detached) {
                    guard.display(
                        false,
                        if covered {
                            art.as_ref().or(marker.as_ref())
                        } else {
                            marker.as_ref()
                        },
                    )?;
                }
                if !detached {
                    ball.hide();
                    ball_point = None;
                }
                popup = covered;
                mode = pose.mode;
                #[cfg(debug_assertions)]
                if probe {
                    crate::log(format!(
                        "probe mode={mode:?} popup={popup} marker={}",
                        marker.is_some()
                    ));
                }
                last = None;
                shown = Some(now);
                window
                    .eval(format!(
                        "window.popupMode?.({popup},{detached},{})",
                        mode.traveling()
                    ))
                    .map_err(io::Error::other)?;
            }
            let dpi = position(hwnd, pose.center, raise || change)?;
            last_dpi = dpi;
            scale = dpi as f64 / 96. * f64::from(settings.size) / 100.;
            if applied != Some(settings) {
                window
                    .eval(settings.canvas_config().map_err(io::Error::other)?)
                    .map_err(io::Error::other)?;
                applied = Some(settings);
            }
            if detached {
                let pointer_dpi = point_dpi(p)?;
                if pointer_dpi != ball_dpi {
                    ball_dpi = pointer_dpi;
                    let _ = window.eval(format!("window.markerDpi?.({ball_dpi})"));
                }
                if ball_point != Some((p.x, p.y)) {
                    ball_point = Some((p.x, p.y));
                    moved = now;
                }
                // A shell surface may also cover the small ball window.
                // Keep the native ball available there and on upload errors.
                let visible = !stacking.fallback
                    && ball.show(p, ball_art.as_ref(), mode.traveling() || change);
                if visible {
                    guard.display(true, if recording { marker.as_ref() } else { None })?;
                } else {
                    guard.display(false, marker.as_ref())?;
                    ball.hide();
                }
                #[cfg(debug_assertions)]
                if probe && change {
                    crate::log(format!("probe independent ball visible={visible}"));
                }
                if mode.traveling() {
                    let returning = mode == Mode::Returning;
                    let run = if returning {
                        settings.studio.back
                    } else {
                        settings.studio.out
                    } == Gait::Run;
                    let _ = window.eval(format!(
                        "window.trip?.({:.5},{run},{:.5},{returning})",
                        pose.heading, pose.blend
                    ));
                }
                let delay = if moved.elapsed() < Duration::from_millis(260) {
                    7
                } else if mode.traveling() {
                    12
                } else {
                    24
                };
                thread::sleep(Duration::from_millis(delay));
                continue;
            }
            if let Some((paws, dragging, wheel)) = input.filter(|_| !popup) {
                let _ = window.eval(format!("window.react?.({paws},{dragging},{wheel})"));
            }
            let moving = last != Some((p.x, p.y));
            if moving {
                moved = Instant::now();
            }
            let is_busy = !popup && busy();
            if change
                || loading != is_busy
                || (moving
                    && sampled.elapsed()
                        >= Duration::from_millis(if settings.studio.performance { 28 } else { 16 }))
            {
                let (x, y) = last.unwrap_or((p.x, p.y));
                let dx = (p.x - x) as f64 * 96.0 / dpi as f64;
                let dy = (p.y - y) as f64 * 96.0 / dpi as f64;
                let dt = sampled.elapsed().as_secs_f64().clamp(0.008, 0.05);
                let speed = (dx.hypot(dy) / dt).min(4000.0);
                // Only relative motion is sent to the local canvas.
                let _ = window.eval(format!(
                    "window.motion?.({dx:.2},{dy:.2},{speed:.0},{is_busy})"
                ));
                sampled = Instant::now();
                loading = is_busy;
                last = Some((p.x, p.y));
            }
            if popup {
                // The WebView may be occluded. Tick the detached drawing from
                // this clock instead of waiting for a visible animation frame.
                let active = moved.elapsed() < Duration::from_millis(400);
                #[cfg(debug_assertions)]
                let active = active || probe;
                if change
                    || popup_frame.elapsed()
                        >= Duration::from_millis(if active {
                            if settings.studio.performance {
                                74
                            } else {
                                46
                            }
                        } else {
                            220
                        })
                {
                    #[cfg(debug_assertions)]
                    if probe {
                        let _ = window.eval("window.motion?.(10,2,190,false)");
                    }
                    let _ = window.eval("window.popupFrame?.()");
                    popup_frame = now;
                }
                guard.display(false, art.as_ref().or(marker.as_ref()))?;
                thread::sleep(Duration::from_millis(12));
                continue;
            }
            // Allow the first composited frame before hiding the real cursor.
            let ready = shown.is_some_and(|t| {
                t.elapsed() >= Duration::from_millis(100)
                    && visible_frame.is_some_and(|paint| paint >= t)
            }) && unsafe { IsWindowVisible(hwnd) } != 0;
            if ready {
                keep_marker = false;
            }
            guard.display(
                ready,
                if keep_marker || (ready && recording) {
                    marker.as_ref()
                } else {
                    None
                },
            )?;
        } else {
            guard.update(false)?;
            ball.hide();
            ball_point = None;
            mouse.poll(None, 96);
            last = None;
            if shown.take().is_some() {
                if !pause && !inactive && !healthy {
                    crate::log("overlay paint timed out, waiting for a fresh frame");
                }
                let _ = window.eval("window.suspendOverlay?.()");
                unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
            }
        }
        let delay = if shown.is_none() {
            40
        } else if moved.elapsed() > Duration::from_millis(300) {
            if settings.studio.performance {
                36
            } else {
                24
            }
        } else if settings.studio.performance {
            12
        } else {
            7
        };
        thread::sleep(Duration::from_millis(delay));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restoring_a_text_field_after_settings_is_not_a_click() {
        let mut t = Typing::default();
        let now = Instant::now();
        let p = POINT { x: 42, y: 50 };
        let mut field = crate::focus::Editor {
            owner: 1,
            bounds: Some([32, 24, 68, 58]),
            when: now,
        };
        let later = now + Duration::from_millis(350);
        assert!(!t.park(true, Some(field), true, p, now));
        assert!(!t.park(false, None, false, p, now));
        assert!(!t.park(false, Some(field), false, p, later));
        assert!(!t.park(false, Some(field), false, p, later + Duration::from_secs(3)));
        assert!(t.park(false, Some(field), true, p, later));
        assert!(!t.park(false, Some(field), true, POINT::default(), later));
        assert!(!t.park(false, Some(field), false, p, later));
        field.bounds = Some([0, 0, 40, 80]);
        assert!(t.park(false, Some(field), false, p, later));
        field.bounds = None;
        assert!(!t.park(true, None, false, p, now));
        assert!(!t.park(false, Some(field), false, p, later));
        assert!(t.park(false, Some(field), true, p, later));
        assert!(!t.park(true, None, false, p, now));
        assert!(t.park(false, Some(field), false, p, now + Duration::from_secs(1)));
    }

    #[test]
    fn windows_shell_is_recognized_without_a_z_order_match() {
        for host in [
            "StartMenuExperienceHost.exe",
            "ShellHost.exe",
            "shellexperiencehost.EXE",
            "ScreenClippingHost.exe",
        ] {
            assert!(shell_host(host));
        }
        assert!(!shell_host("explorer.exe"));
        assert!(!shell_host("obs64.exe"));
        assert!(!shell_host("NotShellHost.exe"));
    }

    #[test]
    fn corners_follow_work_area_with_margin() {
        let r = RECT {
            left: -1280,
            top: 50,
            right: 0,
            bottom: 900,
        };
        for c in [
            Corner::TopLeft,
            Corner::TopRight,
            Corner::BottomLeft,
            Corner::BottomRight,
        ] {
            let p = corner(
                r,
                144,
                100,
                Studio {
                    corner: c,
                    margin: 20,
                    ..Default::default()
                },
            );
            assert!(contains(r, p));
            assert_eq!(
                p.x,
                if matches!(c, Corner::TopLeft | Corner::BottomLeft) {
                    -1178
                } else {
                    -102
                }
            );
            assert_eq!(
                p.y,
                if matches!(c, Corner::TopLeft | Corner::TopRight) {
                    161
                } else {
                    846
                }
            );
        }
    }
    #[test]
    fn park_within_work_area_at_any_size() {
        for work in [
            RECT {
                left: -1920,
                top: -120,
                right: 0,
                bottom: 911,
            },
            RECT {
                left: 0,
                top: 0,
                right: 3840,
                bottom: 2060,
            },
        ] {
            for dpi in [96, 120, 144, 192, 288] {
                for size in [75, 100, 140] {
                    let position = corner(work, dpi, size, Studio::default());
                    assert!(contains(work, position));
                    assert_eq!(
                        position.x,
                        work.right - (48 * dpi as i32 * size as i32 + 4800) / 9600
                    );
                    assert!(position.y < work.bottom - 8);
                }
            }
        }
    }
    #[test]
    #[ignore = "requires a running Windows shell"]
    fn live_taskbar_class_is_recognized() {
        unsafe {
            let hwnd = FindWindowW(windows_sys::w!("Shell_TrayWnd"), std::ptr::null());
            assert!(!hwnd.is_null());
            assert!(Host::default().matches(hwnd));
        }
    }
    #[test]
    fn popup_reorders_before_fallback_and_returns_immediately() {
        let mut z = Stacking::default();
        assert!(!z.observe(0));
        assert!(z.observe(12));
        assert!(!z.fallback);
        assert!(!z.observe(12));
        assert!(z.fallback);
        assert!(z.observe(17));
        assert!(!z.fallback);
        assert!(!z.observe(0));
        assert!(!z.fallback);
    }

    #[test]
    #[ignore = "needs an interactive desktop for two small, nonactivating test windows"]
    fn actual_stationary_popup_is_detected_and_raised_over() {
        unsafe {
            let point = POINT { x: 323, y: 275 };
            let make = |overlay: bool| {
                let style = WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | if overlay {
                        WS_EX_LAYERED | WS_EX_TRANSPARENT
                    } else {
                        0
                    };
                let w = CreateWindowExW(
                    style,
                    windows_sys::w!("BUTTON"),
                    std::ptr::null(),
                    WS_POPUP,
                    point.x - 2,
                    point.y - 2,
                    5,
                    5,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    std::ptr::null(),
                );
                assert!(!w.is_null());
                if overlay {
                    SetLayeredWindowAttributes(w, 0, 1, LWA_ALPHA);
                }
                ShowWindow(w, SW_SHOWNOACTIVATE);
                w
            };
            let top = make(true);
            let popup = make(false);
            let target = GetAncestor(WindowFromPoint(point), GA_ROOT);
            let before = covering_window(top, target);
            let result = position(top, point, true);
            let after = covering_window(top, target);
            let click = WindowFromPoint(point);
            DestroyWindow(popup);
            DestroyWindow(top);
            assert_eq!(before, popup);
            result.unwrap();
            assert!(after.is_null());
            assert_eq!(click, popup);
        }
    }
    #[test]
    fn hotspot_is_centered_at_any_scale() {
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288, 384] {
            for (px, py) in [(0, 0), (-1920, -1080), (3839, 2159), (-1, 20)] {
                let [x, y, w, h] = bounds(px, py, dpi);
                assert_eq!((x + w / 2, y + h / 2), (px, py));
                assert_eq!(w, h);
                assert_eq!(w * 96, 256 * dpi as i32);
            }
        }
    }
}
