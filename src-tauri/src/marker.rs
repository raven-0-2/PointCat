//! The ball can stay at the real pointer while the cat's WebView travels.
//! This is a small layered bitmap on the input thread, with no second WebView.
use crate::popup::{bitmap, SIDE};
use std::{
    ptr::{null, null_mut},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, BLENDFUNCTION,
    },
    UI::WindowsAndMessaging::*,
};

const CENTER: usize = SIDE / 2;
pub const CENTER_ALPHA: usize = (CENTER * SIDE + CENTER) * 4 + 3;

pub struct Marker {
    hwnd: HWND,
    pixels: Option<Arc<[u8]>>,
    position: Option<(i32, i32)>,
}

impl Marker {
    pub fn new() -> Self {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                SIDE as i32,
                SIDE as i32,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        Self {
            hwnd,
            pixels: None,
            position: None,
        }
    }

    fn upload(&self, pixels: &[u8]) -> bool {
        let Ok(image) = bitmap(pixels) else {
            return false;
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                DeleteObject(image);
                return false;
            }
            let old = SelectObject(dc, image);
            let size = SIZE {
                cx: SIDE as i32,
                cy: SIDE as i32,
            };
            let blend = BLENDFUNCTION {
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let ok = !old.is_null()
                && UpdateLayeredWindow(
                    self.hwnd,
                    null_mut(),
                    null(),
                    &size,
                    dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0;
            if !old.is_null() {
                SelectObject(dc, old);
            }
            DeleteDC(dc);
            DeleteObject(image);
            ok
        }
    }

    // Only arm cursor hiding after both the bitmap and window are visible.
    pub fn show(&mut self, p: POINT, pixels: Option<&Arc<[u8]>>, raise: bool) -> bool {
        if self.hwnd.is_null() {
            return false;
        }
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        let Some(pixels) = pixels else { return false };
        if !self
            .pixels
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, pixels))
        {
            if !self.upload(pixels) {
                return false;
            }
            self.pixels = Some(pixels.clone());
        }
        let point = (p.x, p.y);
        unsafe {
            if (raise || self.position != Some(point))
                && SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    p.x - CENTER as i32,
                    p.y - CENTER as i32,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOOWNERZORDER,
                ) == 0
            {
                return false;
            }
            self.position = Some(point);
            IsWindowVisible(self.hwnd) != 0
        }
    }

    pub fn hide(&mut self) {
        if self.position.take().is_some() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for Marker {
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a Windows desktop for the click-through layer"]
    fn anchored_without_taking_focus() {
        let mut ball = Marker::new();
        let mut pixels = vec![0; crate::popup::BYTES];
        pixels[CENTER_ALPHA] = 255;
        let pixels: Arc<[u8]> = pixels.into();
        unsafe {
            let before = GetForegroundWindow();
            for p in [POINT { x: 120, y: 120 }, POINT { x: 260, y: 155 }] {
                assert!(ball.show(p, Some(&pixels), false));
                let mut rect = windows_sys::Win32::Foundation::RECT::default();
                assert_ne!(GetWindowRect(ball.hwnd, &mut rect), 0);
                assert_eq!((rect.left + 32, rect.top + 32), (p.x, p.y));
                assert_ne!(WindowFromPoint(p), ball.hwnd);
                assert_eq!(GetForegroundWindow(), before);
            }
            ball.hide();
            assert_eq!(IsWindowVisible(ball.hwnd), 0);
        }
    }
}
