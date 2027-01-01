//! Local desktop reactions. Do not read values, typed text or key events.
use crate::Shared;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use tauri::WebviewWindow;

pub static EDIT: AtomicBool = AtomicBool::new(false);
pub static SETTINGS: AtomicBool = AtomicBool::new(false);
pub static SUSPENDED: AtomicBool = AtomicBool::new(false);
pub static ASLEEP: AtomicBool = AtomicBool::new(false);

pub fn start(win: WebviewWindow, shared: Shared) {
    #[cfg(target_os = "linux")]
    linux::start(&win);
    #[cfg(target_os = "macos")]
    mac::monitor(shared.clone());

    thread::spawn(move || {
        let mut last = None::<Instant>;
        let mut ring = || {
            let s = shared.lock().unwrap();
            let p = s.settings;
            if s.paused
                || s.quitting
                || ASLEEP.load(Ordering::Relaxed)
                || SUSPENDED.load(Ordering::Relaxed)
                || !p.studio.volume_change
                || !p.studio.effects[16]
                || last.is_some_and(|t| t.elapsed() < Duration::from_millis(620))
            {
                return;
            }
            drop(s);
            last = Some(Instant::now());
            let _ = win.eval("window.meow?.()");
            if p.sound {
                super::audio::preview(p.studio.volume);
            }
        };
        #[cfg(target_os = "linux")]
        linux::volume(&mut ring);
        #[cfg(target_os = "macos")]
        mac::volume(&mut ring);
    });
}
#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        ffi::{c_char, c_void},
        io::{BufRead, BufReader},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
        ptr::null_mut,
    };
    // Only the fixed prefix of AtspiEvent is needed.
    #[repr(C)]
    struct Event {
        _kind: *const c_char,
        source: *mut c_void,
        focused: i32,
    }
    #[link(name = "atspi")]
    extern "C" {
        fn atspi_init() -> i32;
        fn atspi_event_listener_new(
            cb: unsafe extern "C" fn(*mut Event, *mut c_void),
            data: *mut c_void,
            destroy: *mut c_void,
        ) -> *mut c_void;
        fn atspi_event_listener_register(
            obj: *mut c_void,
            event: *const c_char,
            err: *mut c_void,
        ) -> i32;
        fn atspi_accessible_get_state_set(obj: *mut c_void) -> *mut c_void;
        fn atspi_state_set_contains(set: *mut c_void, key: i32) -> i32;
        fn atspi_event_get_type() -> usize;
    }
    #[link(name = "gobject-2.0")]
    extern "C" {
        fn g_boxed_free(kind: usize, p: *mut c_void);
        fn g_object_unref(p: *mut c_void);
    }
    unsafe extern "C" fn focused(e: *mut Event, _: *mut c_void) {
        if e.is_null() {
            return;
        }
        let mut edit = false;
        if (*e).focused != 0 && !(*e).source.is_null() && !SETTINGS.load(Ordering::Relaxed) {
            let set = atspi_accessible_get_state_set((*e).source);
            if !set.is_null() {
                const EDITABLE: i32 = 7;
                edit = atspi_state_set_contains(set, EDITABLE) != 0;
                g_object_unref(set);
            }
        }
        EDIT.store(edit, Ordering::Relaxed);
        g_boxed_free(atspi_event_get_type(), e.cast());
    }
    pub fn start(win: &WebviewWindow) {
        use tauri::Manager;
        let mut subscriptions = Vec::new();
        unsafe {
            if atspi_init() >= 0 {
                let listener = atspi_event_listener_new(focused, null_mut(), null_mut());
                if !listener.is_null() {
                    atspi_event_listener_register(
                        listener,
                        c"object:state-changed:focused".as_ptr(),
                        null_mut(),
                    );
                }
            }
        }
        if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
            for iface in [
                "org.freedesktop.ScreenSaver",
                "org.gnome.ScreenSaver",
                "org.cinnamon.ScreenSaver",
            ] {
                subscriptions.push(bus.subscribe_to_signal(
                    None,
                    Some(iface),
                    Some("ActiveChanged"),
                    None,
                    None,
                    gio::DBusSignalFlags::NONE,
                    |signal| {
                        if let Some((on,)) = signal.parameters.get::<(bool,)>() {
                            ASLEEP.store(on, Ordering::Relaxed);
                        }
                    },
                ));
            }
        }
        if let Ok(bus) = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) {
            subscriptions.push(bus.subscribe_to_signal(
                Some("org.freedesktop.login1"),
                Some("org.freedesktop.login1.Manager"),
                Some("PrepareForSleep"),
                None,
                None,
                gio::DBusSignalFlags::NONE,
                |signal| {
                    if let Some((sleep,)) = signal.parameters.get::<(bool,)>() {
                        SUSPENDED.store(sleep, Ordering::Relaxed);
                    }
                },
            ));
        }
        win.app_handle().manage(subscriptions);
    }
    // No recording stream. Subscribe to PulseAudio/PipeWire output events,
    // querying the default output only when a sink changes.
    fn levels() -> Option<Vec<u8>> {
        let mut result = Vec::new();
        for attr in ["get-sink-volume", "get-sink-mute"] {
            let out = Command::new("pactl")
                .env("LC_ALL", "C")
                .args([attr, "@DEFAULT_SINK@"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            result.extend(out.stdout);
        }
        Some(result)
    }
    extern "C" {
        fn prctl(cmd: i32, arg: usize, third: usize, fourth: usize, fifth: usize) -> i32;
    }
    pub fn volume(ring: &mut dyn FnMut()) {
        let mut cmd = Command::new("pactl");
        cmd.env("LC_ALL", "C")
            .arg("subscribe")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // End this read-only subscription together with PointCat.
        unsafe {
            cmd.pre_exec(|| {
                if prctl(1, 15, 0, 0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let Ok(mut proc) = cmd.spawn() else { return };
        let mut previous = levels();
        for line in BufReader::new(proc.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
        {
            if !line.contains(" on sink #") {
                continue;
            }
            let current = levels();
            if previous.is_some() && current.is_some() && previous != current {
                ring();
            }
            previous = current;
        }
        let _ = proc.wait();
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        ffi::{c_char, c_void, CStr},
        ptr::null,
    };
    type Ref = *const c_void;
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> u8;
        fn AXUIElementCreateSystemWide() -> Ref;
        fn AXUIElementCopyAttributeValue(obj: Ref, key: Ref, result: *mut Ref) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(obj: Ref);
        fn CFStringCreateWithCString(alloc: Ref, data: *const c_char, enc: u32) -> Ref;
        fn CFEqual(a: Ref, b: Ref) -> u8;
    }
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0) }
        }
    }
    fn label(s: &CStr) -> Option<Owned> {
        let p = unsafe { CFStringCreateWithCString(null(), s.as_ptr(), 0x08000100) };
        (!p.is_null()).then(|| Owned(p))
    }
    fn attribute(obj: &Owned, name: &CStr) -> Option<Owned> {
        let key = label(name)?;
        let mut result = null();
        let ok = unsafe { AXUIElementCopyAttributeValue(obj.0, key.0, &mut result) };
        (ok == 0 && !result.is_null()).then(|| Owned(result))
    }
    fn editor() -> Option<bool> {
        let app = unsafe { AXUIElementCreateSystemWide() };
        if app.is_null() {
            return None;
        }
        let element = attribute(&Owned(app), c"AXFocusedUIElement")?;
        let role = attribute(&element, c"AXRole")?;
        Some(
            [c"AXTextField", c"AXTextArea", c"AXComboBox"]
                .iter()
                .filter_map(|name| label(name))
                .any(|key| unsafe { CFEqual(key.0, role.0) != 0 }),
        )
    }
    pub fn monitor(shared: Shared) {
        thread::spawn(move || loop {
            let active = {
                let s = shared.lock().unwrap();
                if s.quitting {
                    return;
                }
                !s.paused && s.settings.park_on_edit
            };
            let allowed =
                active && !SETTINGS.load(Ordering::Relaxed) && unsafe { AXIsProcessTrusted() != 0 };
            EDIT.store(allowed && editor().unwrap_or(false), Ordering::Relaxed);
            thread::sleep(Duration::from_millis(if allowed { 210 } else { 800 }));
        });
    }
    #[repr(C)]
    struct Address {
        sel: u32,
        scope: u32,
        channel: u32,
    }
    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyData(
            id: u32,
            attr: *const Address,
            n: u32,
            q: Ref,
            len: *mut u32,
            value: *mut c_void,
        ) -> i32;
    }
    fn read(id: u32, sel: &[u8; 4], scope: &[u8; 4], channel: u32) -> Option<u32> {
        let attr = Address {
            sel: u32::from_be_bytes(*sel),
            scope: u32::from_be_bytes(*scope),
            channel,
        };
        let mut len = 4;
        let mut value = 0u32;
        let result = unsafe {
            AudioObjectGetPropertyData(
                id,
                &attr,
                0,
                null(),
                &mut len,
                (&mut value as *mut u32).cast(),
            )
        };
        (result == 0 && len == 4).then_some(value)
    }
    pub fn volume(ring: &mut dyn FnMut()) {
        let mut previous = None;
        loop {
            thread::sleep(Duration::from_millis(240));
            let Some(device) = read(1, b"dOut", b"glob", 0) else {
                previous = None;
                continue;
            };
            let level =
                read(device, b"volm", b"outp", 0).or_else(|| read(device, b"volm", b"outp", 1));
            let muted = read(device, b"mute", b"outp", 0);
            let next = (device, level, muted);
            if let Some(old) = previous.replace(next) {
                if old.0 == device && old != next {
                    ring()
                }
            }
        }
    }
}
