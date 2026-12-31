//! Native cursor art for higher Windows surfaces and screen recorders.
//! Only the watchdog installs the temporary shape, and only for the active
//! standard role. No cursor scheme is written to disk or the registry.
use std::{
    io,
    ptr::null_mut,
    sync::{Arc, Mutex},
};
use windows_sys::Win32::{
    Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP,
    },
    UI::WindowsAndMessaging::*,
};

pub const SIDE: usize = 64;
const HOT: usize = 54;
pub const BYTES: usize = SIDE * SIDE * 4;
pub const CENTER_ALPHA: usize = (HOT * SIDE + HOT) * 4 + 3;
pub static ART: Mutex<Option<Arc<[u8]>>> = Mutex::new(None);

// The backing bitmap is a premultiplied top-down BGRA DIB.
fn premultiply(src: &[u8], dst: &mut [u8]) {
    for (rgba, bgra) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0)
    {
        let chan = |i: usize| ((u16::from(rgba[i]) * u16::from(rgba[3]) + 127) / 255) as u8;
        bgra.copy_from_slice(&[chan(2), chan(1), chan(0), rgba[3]]);
    }
}

pub fn bitmap(data: &[u8]) -> io::Result<HBITMAP> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIDE as i32,
            biHeight: -(SIDE as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits = null_mut();
        let color = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() {
            return Err(io::Error::last_os_error());
        }
        premultiply(data, std::slice::from_raw_parts_mut(bits.cast(), BYTES));
        Ok(color)
    }
}

fn make_cursor(data: &[u8]) -> io::Result<HCURSOR> {
    let color = bitmap(data)?;
    unsafe {
        let mask_bits = [0u8; SIDE * SIDE / 8];
        let mask = CreateBitmap(SIDE as i32, SIDE as i32, 1, 1, mask_bits.as_ptr().cast());
        let cursor = if mask.is_null() {
            null_mut()
        } else {
            CreateIconIndirect(&ICONINFO {
                fIcon: 0,
                xHotspot: HOT as u32,
                yHotspot: HOT as u32,
                hbmMask: mask,
                hbmColor: color,
            })
        };
        let err = io::Error::last_os_error();
        DeleteObject(color);
        if !mask.is_null() {
            DeleteObject(mask);
        }
        if cursor.is_null() {
            Err(err)
        } else {
            Ok(cursor)
        }
    }
}

pub fn reload_scheme() -> io::Result<()> {
    if unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Default)]
pub struct SavedCursor {
    role: u32,
    original: usize,
    frame: Option<Arc<[u8]>>,
    frames: usize,
}

impl SavedCursor {
    pub const fn empty() -> Self {
        Self {
            role: 0,
            original: 0,
            frame: None,
            frames: 0,
        }
    }

    pub fn restore(&mut self) -> io::Result<()> {
        if self.role == 0 {
            return Ok(());
        }
        // SetSystemCursor consumes the private copy. If the original was
        // unavailable or restoration failed, reload the user's saved scheme.
        let original = std::mem::take(&mut self.original);
        if original == 0 || unsafe { SetSystemCursor(original as HCURSOR, self.role) } == 0 {
            reload_scheme()?;
        }
        self.role = 0;
        self.frame = None;
        crate::log(format!(
            "native cursor restored after {} frame(s)",
            self.frames
        ));
        self.frames = 0;
        Ok(())
    }

    pub fn update(&mut self) -> io::Result<()> {
        let mut info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        let role = unsafe {
            if GetCursorInfo(&mut info) == 0 || info.hCursor.is_null() {
                None
            } else {
                [OCR_NORMAL, OCR_HAND, OCR_CROSS, OCR_IBEAM]
                    .into_iter()
                    .find(|&id| LoadCursorW(null_mut(), id as usize as _) == info.hCursor)
            }
        };
        if role != Some(self.role) {
            self.restore()?;
        }
        let Some(role) = role else {
            return Ok(());
        };
        let art = ART.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(pixels) = art.as_ref() else {
            return Ok(());
        };
        if self
            .frame
            .as_ref()
            .is_some_and(|last| Arc::ptr_eq(last, pixels))
        {
            return Ok(());
        }
        let Ok(cat) = make_cursor(pixels) else {
            return Ok(());
        };
        unsafe {
            // Back up the real Windows shape once per role, never a previous
            // frame of our own animation. SetSystemCursor consumes each frame.
            if self.role == 0 {
                let original = CopyImage(info.hCursor, IMAGE_CURSOR, 0, 0, 0);
                if original.is_null() {
                    DestroyCursor(cat);
                    return Ok(());
                }
                if SetSystemCursor(cat, role) == 0 {
                    DestroyCursor(original);
                    return Ok(());
                }
                self.original = original as usize;
                self.role = role;
                crate::log("native cursor installed");
            } else if SetSystemCursor(cat, role) == 0 {
                return Ok(());
            }
            self.frame = art;
            self.frames += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_hotspot_and_alpha() {
        let mut bgra = [0; 4];
        premultiply(&[255, 80, 14, 128], &mut bgra);
        assert_eq!(bgra, [7, 40, 128, 128]);
        let mut pixels = vec![0; BYTES];
        pixels[CENTER_ALPHA] = 255;
        let cat = make_cursor(&pixels).unwrap();
        unsafe {
            let mut info = ICONINFO::default();
            assert_ne!(GetIconInfo(cat, &mut info), 0);
            assert_eq!(info.fIcon, 0);
            assert_eq!((info.xHotspot, info.yHotspot), (54, 54));
            DeleteObject(info.hbmMask);
            DeleteObject(info.hbmColor);
            DestroyCursor(cat);
        }
    }
}
