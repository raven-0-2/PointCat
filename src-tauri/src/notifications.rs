//! Observe banner visibility only. No notification history, text, accessibility
//! values, keyboard events or screenshots are requested.
use crate::{audio, session, Shared};
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
        WindowsAndMessaging::*,
    },
};
static ARRIVED: AtomicBool = AtomicBool::new(false);

fn banner(r: RECT, work: RECT, dpi: u32) -> bool {
    let dips = |v: i32| v * 96 / dpi.max(1) as i32;
    let w = dips(r.right - r.left);
    let h = dips(r.bottom - r.top);
    (208..=600).contains(&w)
        && (52..=440).contains(&h)
        && (dips((r.right - work.right).abs()) <= 64 || dips((r.left - work.left).abs()) <= 64)
        && r.bottom >= work.top
        && r.top < work.bottom
}
unsafe extern "system" fn observe(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || session::snapshot() & session::MASK != 0 {
        return;
    }
    if event == EVENT_OBJECT_SHOW && object != OBJID_WINDOW {
        return;
    }
    let mut buf = [0u16; 96];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    let class = String::from_utf16_lossy(&buf[..len as usize]);
    let balloon = class == "tooltips_class32" && GetWindowLongW(hwnd, GWL_STYLE) & 0x40 != 0;
    if !balloon
        && !matches!(
            class.as_str(),
            "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "Windows.UI.Composition.DesktopWindowContentBridge"
                | "ToastWindow"
                | "Windows.UI.Popups.ToastWindow"
        )
    {
        return;
    }
    let root = GetAncestor(hwnd, GA_ROOT);
    if !balloon && (!crate::overlay::shell_window(root) || root == GetForegroundWindow()) {
        return;
    }
    let mut r = RECT::default();
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let display = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
    if GetWindowRect(root, &mut r) == 0 || GetMonitorInfoW(display, &mut monitor) == 0 {
        return;
    }
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(root);
    if balloon || banner(r, monitor.rcWork, dpi) || event == EVENT_SYSTEM_ALERT {
        ARRIVED.store(true, Ordering::Release);
    }
}

pub fn start(window: tauri::WebviewWindow, shared: Shared) {
    thread::spawn(move || unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut hooks = Vec::new();
        let mut last = None::<Instant>;
        loop {
            let (prefs, enabled) = {
                let s = shared.lock().unwrap();
                if s.quitting {
                    break;
                }
                (
                    s.settings,
                    s.settings.studio.notify
                        && !s.paused
                        && session::snapshot() & session::MASK == 0,
                )
            };
            if !enabled {
                for hook in hooks.drain(..) {
                    UnhookWinEvent(hook);
                }
                ARRIVED.store(false, Ordering::Release);
                thread::sleep(Duration::from_millis(480));
                continue;
            }
            if hooks.is_empty() {
                for event in [
                    EVENT_OBJECT_SHOW,
                    EVENT_SYSTEM_ALERT,
                    EVENT_OBJECT_LIVEREGIONCHANGED,
                ] {
                    let hook = SetWinEventHook(
                        event,
                        event,
                        null_mut(),
                        Some(observe),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    );
                    if !hook.is_null() {
                        hooks.push(hook)
                    }
                }
                if hooks.is_empty() {
                    crate::log("notification events unavailable");
                    return;
                }
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            if ARRIVED.swap(false, Ordering::AcqRel)
                && last.is_none_or(|t| t.elapsed() > Duration::from_millis(1650))
            {
                last = Some(Instant::now());
                audio::react(&window, prefs, prefs.sound);
            }
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 300, QS_ALLINPUT);
        }
        for hook in hooks {
            UnhookWinEvent(hook);
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banner_is_distinct_from_large_panels_and_ordinary_windows() {
        let w = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let r = RECT {
            left: -410,
            top: 888,
            right: -20,
            bottom: 1010,
        };
        assert!(banner(r, w, 96));
        assert!(banner(r, w, 144));
        assert!(!banner(w, w, 96));
        assert!(!banner(RECT { top: 100, ..r }, w, 96));
        assert!(!banner(
            RECT {
                left: -950,
                right: -560,
                ..r
            },
            w,
            96
        ));
    }
}
