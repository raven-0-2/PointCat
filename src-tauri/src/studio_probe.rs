//! Opt-in integration test. Only the isolated settings WebView is captured.
use crate::settings;
use std::{ptr::null_mut, thread, time::Duration};
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::{
    CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::{core::Interface, Win32::System::Com::IStream};
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateStreamOnFileW(
        path: *const u16,
        mode: u32,
        stream: *mut *mut core::ffi::c_void,
    ) -> i32;
}
pub fn active() -> bool {
    std::env::args().nth(1).as_deref() == Some("--probe-settings")
}
pub fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/studio-test")
}
pub fn run(app: AppHandle) {
    thread::spawn(move || {
        settings::save(&app, Default::default()).unwrap();
        settings::show(&app).unwrap();
        thread::sleep(Duration::from_millis(1400));
        let win = app.get_webview_window("settings").unwrap();
        win.eval(include_str!("../../tools/test-settings.js"))
            .unwrap();
        thread::sleep(Duration::from_secs(26));
        app.exit(2);
    });
}
pub fn step(win: &WebviewWindow, key: &str) -> Result<(), String> {
    match key {
        "test-done" => {
            crate::log("settings integration passed");
            win.app_handle().exit(0);
            return Ok(());
        }
        "test-dashboard" | "test-appearance" | "test-dark" | "test-balls" | "test-position"
        | "test-about" | "test-gallery" => {}
        _ => {
            crate::log(key);
            win.app_handle().exit(1);
            return Ok(());
        }
    }
    let path = dir().join(format!("{key}.png"));
    let (tx, rx) = std::sync::mpsc::channel();
    win.with_webview(move |wv| unsafe {
        let mut out = null_mut();
        let name: Vec<_> = path.to_string_lossy().encode_utf16().chain([0]).collect();
        if SHCreateStreamOnFileW(name.as_ptr(), 0x1011, &mut out) < 0 {
            let _ = tx.send(false);
            return;
        }
        let file = IStream::from_raw(out);
        let done = CapturePreviewCompletedHandler::create(Box::new(move |status| {
            let _ = tx.send(status.is_ok());
            Ok(())
        }));
        wv.controller()
            .CoreWebView2()
            .unwrap()
            .CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &file, &done)
            .unwrap();
    })
    .map_err(|e| e.to_string())?;
    if rx.recv_timeout(Duration::from_secs(4)) == Ok(true) {
        Ok(())
    } else {
        Err("Settings capture failed".into())
    }
}
