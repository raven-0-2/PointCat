use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::{Input::*, WindowsAndMessaging::*},
};

// A message-only sink subscribes to Generic Desktop / Mouse (01:02).
// We never register for a keyboard, suppress legacy input, or install hooks.
pub struct Mouse {
    target: HWND,
    buttons: Buttons,
}

#[derive(Default)]
struct Buttons {
    origin: Option<(i32, i32)>,
    dragging: bool,
    swat: u8,
    wheel: i32,
}

impl Buttons {
    fn accept(&mut self, flags: u32, delta: i16, p: POINT) {
        if flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
            self.swat |= 1;
            self.origin = Some((p.x, p.y));
        }
        if flags & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
            self.swat |= 2;
        }
        if flags & RI_MOUSE_MIDDLE_BUTTON_DOWN != 0 {
            self.swat |= 3;
        }
        if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
            self.origin = None;
        }
        if flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
            self.wheel += i32::from(delta);
        }
    }

    fn finish(&mut self, p: POINT, dpi: u32) -> Option<(u8, bool, i32)> {
        let was_dragging = self.dragging;
        self.dragging = self.origin.is_some_and(|(x, y)| {
            was_dragging || (p.x.abs_diff(x).max(p.y.abs_diff(y)) * 96 >= 5 * dpi)
        });
        let swat = std::mem::take(&mut self.swat);
        let wheel = std::mem::take(&mut self.wheel);
        (swat != 0 || wheel != 0 || was_dragging != self.dragging).then_some((
            swat,
            self.dragging,
            wheel,
        ))
    }
}

impl Mouse {
    pub fn connect() -> io::Result<Self> {
        unsafe {
            let target = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            );
            if target.is_null() {
                return Err(io::Error::last_os_error());
            }
            let device = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: target,
            };
            if RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                target,
                buttons: Buttons::default(),
            })
        }
    }

    pub fn poll(&mut self, point: Option<POINT>, dpi: u32) -> Option<(u8, bool, i32)> {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, self.target, WM_INPUT, WM_INPUT, PM_REMOVE) != 0 {
                if let Some(p) = point {
                    let mut raw = RAWINPUT::default();
                    let mut len = size_of::<RAWINPUT>() as u32;
                    let read = GetRawInputData(
                        msg.lParam as HRAWINPUT,
                        RID_INPUT,
                        (&raw mut raw).cast(),
                        &mut len,
                        size_of::<RAWINPUTHEADER>() as u32,
                    );
                    if read != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE {
                        let data = raw.data.mouse.Anonymous.Anonymous;
                        self.buttons
                            .accept(data.usButtonFlags.into(), data.usButtonData as i16, p);
                    }
                }
                DefWindowProcW(self.target, msg.message, msg.wParam, msg.lParam);
            }
        }
        if let Some(p) = point {
            self.buttons.finish(p, dpi)
        } else {
            self.buttons = Buttons::default();
            None
        }
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactions_and_drag_threshold() {
        let mut buttons = Buttons::default();
        let p = POINT { x: -400, y: 150 };
        for (flag, paw) in [
            (RI_MOUSE_MIDDLE_BUTTON_DOWN, 3),
            (RI_MOUSE_RIGHT_BUTTON_DOWN, 2),
            (RI_MOUSE_LEFT_BUTTON_DOWN, 1),
        ] {
            buttons.accept(flag, 0, p);
            assert_eq!(buttons.finish(p, 192), Some((paw, false, 0)));
        }
        assert_eq!(buttons.finish(POINT { x: -392, ..p }, 192), None);
        assert_eq!(
            buttons.finish(POINT { x: -390, ..p }, 192),
            Some((0, true, 0))
        );
        buttons.accept(RI_MOUSE_WHEEL, -120, p);
        assert_eq!(buttons.finish(p, 192), Some((0, true, -120)));
        buttons.accept(RI_MOUSE_LEFT_BUTTON_UP, 0, p);
        assert_eq!(buttons.finish(p, 192), Some((0, false, 0)));
    }
}
