//! Only ask whether the foreground control is editable. Never fetch
//! the value, name, selected text, input events or caret contents.
use crate::{session, Shared};
use std::{
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{System::Com::*, UI::Accessibility::*};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const INTERVAL: Duration = Duration::from_millis(160);

#[derive(Clone, Copy)]
pub struct Editor {
    pub owner: isize,
    pub when: Instant,
    pub bounds: Option<[i32; 4]>,
}

fn has_caret() -> bool {
    let mut gui = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    (unsafe { GetGUIThreadInfo(0, &mut gui) != 0 })
        && !gui.hwndCaret.is_null()
        && gui.hwndCaret == gui.hwndFocus
        && gui.rcCaret.bottom > gui.rcCaret.top
}

fn editor(automation: Option<&IUIAutomation>, owner: isize) -> Option<Editor> {
    let caret = has_caret();
    let control = automation.and_then(|uia| unsafe { uia.GetFocusedElement().ok() });
    if !control
        .as_ref()
        .map_or(caret, |c| editable_control(c, caret))
    {
        return None;
    }
    // A click on a non-focusable area can leave the same editor focused.
    // Retain only its current screen rectangle to recognise that click.
    let bounds = control
        .and_then(|c| unsafe { c.CurrentBoundingRectangle().ok() })
        .filter(|r| r.right > r.left && r.bottom > r.top)
        .map(|r| [r.left, r.top, r.right, r.bottom]);
    Some(Editor {
        owner,
        when: Instant::now(),
        bounds,
    })
}

fn editable_control(control: &IUIAutomationElement, caret: bool) -> bool {
    unsafe {
        let Ok(kind) = control.CurrentControlType() else {
            return caret;
        };
        if kind != UIA_EditControlTypeId
            && kind != UIA_DocumentControlTypeId
            && kind != UIA_ComboBoxControlTypeId
        {
            return caret;
        }
        if let Ok(value) =
            control.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        {
            if let Ok(read_only) = value.CurrentIsReadOnly() {
                return !read_only.as_bool();
            }
        }
        if caret || kind == UIA_EditControlTypeId {
            return true;
        }
        // Rich editors may expose only TextPattern2. A document role
        // alone also describes an ordinary web page and is insufficient.
        if let Ok(text) =
            control.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
        {
            let mut active = windows::core::BOOL(0);
            return text.GetCaretRange(&mut active).is_ok() && active.as_bool();
        }
        false
    }
}

pub fn start(shared: Shared) {
    // Accessibility providers can be slow. No provider call runs on
    // the tracking thread or holds the lock used to renew the watchdog.
    thread::spawn(move || {
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let automation: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok() };
        loop {
            let enabled = {
                let s = shared.lock().unwrap();
                if s.quitting {
                    break;
                }
                s.settings.park_on_edit && !s.paused && session::snapshot() & session::MASK == 0
            };
            let foreground = unsafe { GetForegroundWindow() };
            let editing = if enabled && !foreground.is_null() {
                editor(automation.as_ref(), foreground as isize)
                    .filter(|_| foreground == unsafe { GetForegroundWindow() })
            } else {
                None
            };
            shared.lock().unwrap().editing = editing;
            thread::sleep(INTERVAL);
        }
        drop(automation);
        if initialized {
            unsafe { CoUninitialize() };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    #[test]
    #[ignore = "requires Windows UI Automation"]
    fn native_edit_readonly_and_button() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
            let host = CreateWindowExW(
                WS_EX_NOACTIVATE,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                120,
                50,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!host.is_null());
            for (class, style, expected) in [
                (windows_sys::w!("EDIT"), 0, true),
                (windows_sys::w!("EDIT"), ES_READONLY as u32, false),
                (windows_sys::w!("BUTTON"), 0, false),
            ] {
                let field = CreateWindowExW(
                    0,
                    class,
                    null(),
                    WS_CHILD | WS_VISIBLE | style,
                    0,
                    0,
                    100,
                    30,
                    host,
                    null_mut(),
                    null_mut(),
                    null(),
                );
                assert!(!field.is_null());
                let control = uia
                    .ElementFromHandle(windows::Win32::Foundation::HWND(field))
                    .unwrap();
                let result = editable_control(&control, false);
                DestroyWindow(field);
                assert_eq!(result, expected);
            }
            DestroyWindow(host);
            drop(uia);
            CoUninitialize();
        }
    }
}
