//! AppKit pointer-only monitors. Other applications retain ownership of their cursor.
use super::{Point, Sample};
use block2::RcBlock;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use std::{
    ffi::c_void,
    ptr::{null, NonNull},
    sync::atomic::{AtomicI32, AtomicU8, Ordering},
};
use tauri::{LogicalPosition, WebviewWindow};

#[repr(C)]
struct Position {
    x: f64,
    y: f64,
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreate(source: *const c_void) -> *const c_void;
    fn CGEventGetLocation(event: *const c_void) -> Position;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: *const c_void);
}
static WHEEL: AtomicI32 = AtomicI32::new(0);
static PAWS: AtomicU8 = AtomicU8::new(0);
pub fn platform() -> &'static str {
    "macOS"
}
pub fn is_wayland() -> bool {
    false
}
pub fn prepare() -> bool {
    false
}
fn observe(p: NonNull<NSEvent>) {
    // Both callbacks receive a borrowed NSEvent valid for this invocation.
    let event = unsafe { p.as_ref() };
    if event.r#type() == NSEventType::ScrollWheel {
        let delta = event.scrollingDeltaY();
        let scale = if event.hasPreciseScrollingDeltas() {
            4.
        } else {
            120.
        };
        WHEEL.fetch_add((delta * scale).round() as i32, Ordering::Relaxed);
    } else if (0..=2).contains(&event.buttonNumber()) {
        PAWS.fetch_or(1 << event.buttonNumber(), Ordering::Relaxed);
    }
}
pub fn attach(win: &WebviewWindow) -> tauri::Result<()> {
    win.set_ignore_cursor_events(true)?;
    let mask = NSEventMask::ScrollWheel
        | NSEventMask::LeftMouseDown
        | NSEventMask::RightMouseDown
        | NSEventMask::OtherMouseDown;
    // AppKit retains the blocks for the process lifetime. Forward every event
    // in our own Settings window unchanged.
    let global = RcBlock::new(observe);
    let local = RcBlock::new(|e: NonNull<NSEvent>| {
        observe(e);
        e.as_ptr()
    });
    let _ = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    unsafe {
        let _ = NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local);
    }
    Ok(())
}
pub struct Source;
impl Source {
    pub fn new() -> Result<Self, String> {
        Ok(Self)
    }
    pub fn poll(&mut self, dpi: f64) -> Option<Sample> {
        let pos = unsafe {
            let event = CGEventCreate(null());
            if event.is_null() {
                return None;
            }
            let v = CGEventGetLocation(event);
            CFRelease(event);
            v
        };
        Some(Sample {
            p: Point {
                x: (pos.x * dpi).round() as i32,
                y: (pos.y * dpi).round() as i32,
            },
            buttons: (NSEvent::pressedMouseButtons() & 7) as u8,
            pressed: PAWS.swap(0, Ordering::Relaxed),
            wheel: WHEEL.swap(0, Ordering::Relaxed),
        })
    }
    pub fn protect(&mut self, active: bool) {
        // The system pointer stays visible. Discard clicks from any pause.
        if !active {
            PAWS.store(0, Ordering::Relaxed);
            WHEEL.store(0, Ordering::Relaxed);
        }
    }
}
pub fn place(win: &WebviewWindow, p: Point, scale: f64) -> tauri::Result<()> {
    win.set_position(LogicalPosition::new(
        f64::from(p.x) / scale - 128.,
        f64::from(p.y) / scale - 128.,
    ))
}
