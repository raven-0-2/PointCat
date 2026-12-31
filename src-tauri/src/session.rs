use crate::diagnostics::log;
use std::{
    io,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
    thread,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*,
        SystemServices::GUID_SESSION_DISPLAY_STATUS,
    },
    UI::WindowsAndMessaging::*,
};

pub const LOCKED: u32 = 1;
pub const DISPLAY_OFF: u32 = 2;
pub const ASLEEP: u32 = 4;
pub const AWAY: u32 = 8;
pub const MASK: u32 = LOCKED | DISPLAY_OFF | ASLEEP | AWAY;
// High bits change even if suspend and resume both arrive between two samples.
static SESSION: AtomicU32 = AtomicU32::new(0);

pub fn snapshot() -> u32 {
    SESSION.load(Ordering::SeqCst)
}

pub fn change(bit: u32, set: bool, name: &str) {
    let old = SESSION
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |old| {
            let next = if set { old | bit } else { old & !bit };
            Some(next.wrapping_add(16))
        })
        .unwrap();
    if set {
        crate::guard::restore_on_suspend();
    }
    log(format!(
        "{name} state={} -> {}",
        old & MASK,
        snapshot() & MASK
    ));
}

unsafe extern "system" fn event(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_WTSSESSION_CHANGE => {
            match w as u32 {
                WTS_SESSION_LOCK => change(LOCKED, true, "lock"),
                WTS_SESSION_UNLOCK => change(LOCKED, false, "unlock"),
                WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => change(AWAY, true, "disconnect"),
                WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => change(AWAY, false, "connect"),
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST => {
            match w as u32 {
                PBT_APMSUSPEND => change(ASLEEP, true, "suspend"),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMECRITICAL | PBT_APMRESUMESUSPEND => {
                    change(ASLEEP, false, "resume")
                }
                PBT_POWERSETTINGCHANGE if l != 0 => {
                    let info = &*(l as *const POWERBROADCAST_SETTING);
                    let g = info.PowerSetting;
                    let d = GUID_SESSION_DISPLAY_STATUS;
                    if (g.data1, g.data2, g.data3, g.data4) == (d.data1, d.data2, d.data3, d.data4)
                        && info.DataLength == 4
                    {
                        match info.Data[0] {
                            0 => change(DISPLAY_OFF, true, "display-off"),
                            1 | 2 => change(DISPLAY_OFF, false, "display-on/dim"),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            1
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

// Each process has a separate hidden top-level window. A message-only window
// would miss broadcast suspend and resume notifications.
pub fn listen() -> io::Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::Builder::new()
        .name("session".into())
        .spawn(move || unsafe {
            let name = windows_sys::w!("PointCat.Session");
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(event),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                name,
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                let _ = tx.send(Err(io::Error::last_os_error()));
                return;
            }
            if WTSRegisterSessionNotification(hwnd, 0) == 0 {
                log(format!(
                    "WTS registration failed {}",
                    io::Error::last_os_error()
                ));
            }
            let power = RegisterPowerSettingNotification(
                hwnd,
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );
            if power == 0 {
                log(format!(
                    "display registration failed {}",
                    io::Error::last_os_error()
                ));
            }
            let _ = tx.send(Ok(()));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
            WTSUnRegisterSessionNotification(hwnd);
            UnregisterPowerSettingNotification(power);
            DestroyWindow(hwnd);
        })?;
    rx.recv().map_err(io::Error::other)?
}
