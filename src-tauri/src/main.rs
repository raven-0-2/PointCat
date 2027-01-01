#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(unix)]
mod desktop;
#[cfg(any(unix, test))]
mod pointer;
mod preferences;
mod sound;
#[cfg(unix)]
use desktop::{audio, log, report, tray};

#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod diagnostics;
#[cfg(windows)]
mod focus;
#[cfg(windows)]
mod session;
mod settings;
#[cfg(all(windows, feature = "studio-test"))]
mod studio_probe;
#[cfg(windows)]
use diagnostics::log;
#[cfg(windows)]
mod guard;
mod journey;
#[cfg(windows)]
mod marker;
#[cfg(windows)]
mod mouse;
#[cfg(windows)]
mod notifications;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod popup;
#[cfg(windows)]
mod tray;

use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
#[cfg(windows)]
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

#[derive(Default)]
struct State {
    settings: tray::Settings,
    #[cfg(windows)]
    settings_hwnd: isize,
    painted: Option<Instant>,
    visible_frame: Option<Instant>,
    #[cfg(windows)]
    popup_art: Option<Arc<[u8]>>,
    #[cfg(windows)]
    marker_art: Option<Arc<[u8]>>,
    #[cfg(windows)]
    ball_art: Option<Arc<[u8]>>,
    #[cfg(windows)]
    editing: Option<focus::Editor>,
    paused: bool,
    #[cfg(unix)]
    away: bool,
    quitting: bool,
}
type Shared = Arc<Mutex<State>>;

#[tauri::command]
fn painted(state: tauri::State<'_, Shared>, visible: bool) {
    let mut s = state.lock().unwrap();
    let now = Instant::now();
    s.painted = Some(now);
    s.visible_frame = visible.then_some(now);
}

#[cfg(windows)]
#[tauri::command]
fn popup_art(request: tauri::ipc::Request<'_>, state: tauri::State<'_, Shared>) {
    if let tauri::ipc::InvokeBody::Raw(data) = request.body() {
        if data.len() == popup::BYTES && data[popup::CENTER_ALPHA] != 0 {
            let mut s = state.lock().unwrap();
            if s.popup_art.as_deref() != Some(data.as_slice()) {
                s.popup_art = Some(Arc::from(data.as_slice()));
            }
        }
    }
}

#[cfg(windows)]
#[tauri::command]
fn marker_art(request: tauri::ipc::Request<'_>, state: tauri::State<'_, Shared>) {
    if let tauri::ipc::InvokeBody::Raw(data) = request.body() {
        if data.len() == popup::BYTES && data[popup::CENTER_ALPHA] != 0 {
            state.lock().unwrap().marker_art = Some(Arc::from(data.as_slice()));
        }
    }
}

#[cfg(windows)]
#[tauri::command]
fn ball_art(request: tauri::ipc::Request<'_>, state: tauri::State<'_, Shared>) {
    if let tauri::ipc::InvokeBody::Raw(data) = request.body() {
        if data.len() == popup::BYTES && data[marker::CENTER_ALPHA] != 0 {
            state.lock().unwrap().ball_art = Some(Arc::from(data.as_slice()));
        }
    }
}

#[cfg(windows)]
fn report(message: &str) {
    let text: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            windows_sys::w!("PointCat"),
            MB_ICONERROR | MB_OK,
        );
    }
}

#[cfg(windows)]
fn desktop(instance: settings::Instance) -> tauri::Result<()> {
    let state = Shared::default();
    tauri::Builder::default()
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            painted,
            popup_art,
            marker_art,
            ball_art,
            settings::preferences,
            settings::apply_preferences,
            settings::settings_action
        ])
        .setup(move |app| {
            #[cfg(all(windows, feature = "studio-test"))]
            if studio_probe::active() {
                studio_probe::run(app.handle().clone());
                return Ok(());
            }
            let window =
                WebviewWindowBuilder::new(app, "cat", WebviewUrl::App("index.html".into()))
                    .title("PointCat")
                    .inner_size(256.0, 256.0)
                    .visible(false)
                    .focused(false)
                    .focusable(false)
                    .decorations(false)
                    .shadow(false)
                    .resizable(false)
                    .skip_taskbar(true)
                    .always_on_top(true)
                    .transparent(true)
                    .disable_drag_drop_handler()
                    .additional_browser_args(settings::BROWSER)
                    .on_navigation(|url| matches!(url.host_str(), Some("tauri.localhost")))
                    .build()?;
            window.set_ignore_cursor_events(true)?;
            let hwnd = window.hwnd()?.0 as isize;
            overlay::configure(hwnd)?;

            let toggle = tray::install(app)?;
            instance.listen(app.handle().clone());
            let handle = app.handle().clone();
            let shared = handle.state::<Shared>().inner().clone();
            let closing = shared.clone();
            let controller = handle.clone();
            window.on_window_event(move |event| {
                if matches!(
                    event,
                    tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                ) {
                    // Closing the controller must also close any Settings
                    // WebView. Otherwise it can hold the single-instance event
                    // after the pointer thread and its watchdog have exited.
                    let mut state = closing.lock().unwrap();
                    if !state.quitting {
                        state.quitting = true;
                        drop(state);
                        controller.exit(0);
                    }
                }
            });
            audio::start(window.clone(), shared.clone());
            notifications::start(window.clone(), shared.clone());
            focus::start(shared.clone());
            std::thread::Builder::new()
                .name("pointer".into())
                .spawn(move || {
                    if let Err(error) = overlay::track(hwnd, shared.clone(), toggle, &window) {
                        if shared.lock().unwrap().quitting {
                            return;
                        }
                        log(format!("tracking stopped: {error}"));
                        let _ = window.hide();
                        report(&format!("PointCat stopped for safety.\n{error}"));
                        handle.exit(1);
                    }
                })?;
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(move |_, event| {
            if let tauri::RunEvent::ExitRequested { code, .. } = &event {
                log(format!("exit requested code={}", code.unwrap_or(0)));
            }
            if matches!(
                event,
                tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
            ) {
                state.lock().unwrap().quitting = true;
            }
        });
    Ok(())
}

#[cfg(unix)]
fn main() {
    desktop::run();
}

#[cfg(windows)]
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--restore-cursor")) {
        if let Err(e) = guard::emergency_restore().and_then(|_| popup::reload_scheme()) {
            report(&e.to_string());
            std::process::exit(1);
        }
        return;
    }
    let watchdog =
        std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--watchdog"));
    diagnostics::start(if watchdog { "watchdog" } else { "app" });
    if let Err(e) = session::listen() {
        log(format!("listener failed {e} exit code=1"));
        std::process::exit(1);
    }
    if watchdog {
        let result = guard::run();
        let code = i32::from(result.is_err());
        log(format!("watchdog exit code={code} result={result:?}"));
        std::process::exit(code);
    }
    #[cfg(debug_assertions)]
    if std::env::args().nth(1).as_deref() == Some("--probe-gap") {
        let mut guard = guard::Watchdog::start().unwrap();
        guard.update(false).unwrap();
        let gap = || std::thread::sleep(std::time::Duration::from_millis(1700));
        session::change(session::DISPLAY_OFF, true, "diagnostic display-off");
        guard.update(false).unwrap();
        gap();
        session::change(session::DISPLAY_OFF, false, "diagnostic display-on");
        guard.update(false).unwrap();
        for attempt in 1..=4 {
            log(format!(
                "diagnostic active gap {attempt}: stop renewing for 1700ms, cursor visible"
            ));
            gap();
            let result = guard.update(false);
            log(format!(
                "diagnostic simulation: controller alive, update={result:?}"
            ));
            assert_eq!(result.is_err(), attempt == 4);
            if attempt < 4 {
                guard.update(false).unwrap();
            }
        }
        log("probe passed exit code=0");
        return;
    }
    let instance = match settings::Instance::claim() {
        Ok(Some(i)) => i,
        Ok(None) => return,
        Err(e) => {
            report(&e);
            return;
        }
    };
    if let Err(error) = desktop(instance) {
        log(format!("desktop failed {error} exit code=1"));
        report(&error.to_string());
        std::process::exit(1);
    }
    log("app exited");
}
