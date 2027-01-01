//! Desktop adapters for macOS, X11 and Wayland shell integrations.
//! Pointer samples live only in this process. No keyboard hook or screen capture.
pub mod audio;
mod lifecycle;
pub(crate) mod signals;
pub mod tray;
pub use lifecycle::{choose_file, open_link};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as native;

use crate::{
    journey::{Journey, Mode, Point},
    settings::{self, Corner, Gait},
    Shared,
};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub use native::platform;
pub fn log(message: impl std::fmt::Display) {
    eprintln!("PointCat: {message}")
}
pub fn report(message: &str) {
    log(message)
}
static SHORTCUT: AtomicBool = AtomicBool::new(false);
pub fn shortcut() -> bool {
    SHORTCUT.load(Ordering::Relaxed)
}
pub fn toggle(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    s.paused = !s.paused;
}
fn install_shortcut(app: &AppHandle) {
    if native::is_wayland() {
        return;
    }
    let chord = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyC);
    let Ok(manager) = GlobalHotKeyManager::new() else {
        return;
    };
    if manager.register(chord).is_err() {
        log("Pause shortcut unavailable");
        return;
    }
    let handle = app.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.id == chord.id() && event.state == HotKeyState::Pressed {
            toggle(&handle)
        }
    }));
    // The registration lives for the application event loop.
    app.manage(manager);
    SHORTCUT.store(true, Ordering::Relaxed);
}

#[derive(Clone, Copy, Default)]
pub(super) struct Sample {
    pub p: Point,
    pub buttons: u8,
    pub pressed: u8,
    pub wheel: i32,
}
fn dock(win: &WebviewWindow, p: Point, size: u8, studio: settings::Studio) -> Option<Point> {
    let monitor = win.monitor_from_point(p.x.into(), p.y.into()).ok()??;
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let padding =
        |n: f64| ((f64::from(studio.margin) + n * f64::from(size) / 100.) * scale).round() as i32;
    let left = matches!(studio.corner, Corner::TopLeft | Corner::BottomLeft);
    let top = matches!(studio.corner, Corner::TopLeft | Corner::TopRight);
    Some(Point {
        x: work.position.x
            + if left {
                padding(48.)
            } else {
                work.size.width as i32 - padding(48.)
            },
        y: work.position.y
            + if top {
                padding(54.)
            } else {
                work.size.height as i32 - padding(16.)
            },
    })
}
fn follow(
    window: WebviewWindow,
    state: Shared,
    menu: tauri::menu::MenuItem<tauri::Wry>,
    instance: lifecycle::Instance,
) -> Result<(), String> {
    let mut source = native::Source::new()?;
    let mut applied = None;
    let mut path = Journey::default();
    let mut prior = Mode::Follow;
    let mut shown = None;
    let mut paused = false;
    let mut previous = None;
    let mut drag = crate::pointer::Buttons::default();
    let mut clock = Instant::now();
    let mut moved = clock;
    let mut check = clock;
    let mut parked = None;
    let mut was_away = false;
    let mut last_settings = None::<Instant>;
    let mut ignore_field = false;
    let mut dpi = window.scale_factor().unwrap_or(1.);
    loop {
        let (prefs, pause, paint, frame, away) = {
            let s = state.lock().unwrap();
            if s.quitting {
                return Ok(());
            }
            (s.settings, s.paused, s.painted, s.visible_frame, s.away)
        };
        let now = Instant::now();
        let dt = now.duration_since(clock).as_secs_f64().clamp(0.004, 0.08);
        clock = now;
        if check.elapsed() > Duration::from_millis(260) {
            check = now;
            if instance.requested() {
                settings::open(window.app_handle());
            }
            dpi = window.scale_factor().unwrap_or(1.).max(0.5);
        }
        if paused != pause {
            paused = pause;
            source.protect(false);
            let _ = menu.set_text(if pause { "Resume" } else { "Pause" });
            settings::sync(window.app_handle());
        }
        let alive = paint.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        let sample = if pause
            || !alive
            || signals::ASLEEP.load(Ordering::Relaxed)
            || signals::SUSPENDED.load(Ordering::Relaxed)
        {
            None
        } else {
            source.poll(dpi)
        };
        let Some(sample) = sample else {
            source.protect(false);
            if shown.take().is_some() {
                let _ = window.eval("window.suspendOverlay?.()");
                let _ = window.hide();
                applied = None;
                previous = None;
                drag = Default::default();
                parked = None;
                was_away = false;
            }
            thread::sleep(Duration::from_millis(60));
            continue;
        };
        let p = sample.p;
        let focused = signals::SETTINGS.load(Ordering::Relaxed);
        if focused {
            last_settings = Some(now);
        }
        let editor = prefs.park_on_edit && !focused && signals::EDIT.load(Ordering::Relaxed);
        if !editor {
            ignore_field = false;
        }
        if !focused && sample.pressed & 1 != 0 {
            ignore_field = false;
            last_settings = None;
        }
        if editor
            && last_settings
                .take()
                .is_some_and(|t| t.elapsed() < Duration::from_millis(750))
        {
            ignore_field = true;
        }
        let away = away || (editor && !ignore_field);
        let first = shown.is_none();
        if first {
            path = Journey::at(p);
            prior = Mode::Follow;
        }
        let changed = applied != Some(prefs);
        if changed {
            window
                .eval(prefs.canvas_config().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            applied = Some(prefs);
        }
        if away != was_away || changed {
            parked = if away {
                dock(&window, p, prefs.size, prefs.studio)
            } else {
                None
            };
            was_away = away;
        }
        let scale = dpi * f64::from(prefs.size) / 100.;
        path.preferences = prefs.studio;
        let pose = path.advance(p, parked, scale, dt);
        let detached = pose.mode != Mode::Follow;
        let handoff = first || prior != pose.mode;
        let prev = previous.unwrap_or(p);
        let motion = prev != p;
        previous = Some(p);
        if motion {
            moved = now;
        }
        if handoff || detached || motion || changed {
            native::place(&window, pose.center, dpi).map_err(|e| e.to_string())?;
        }
        if handoff {
            source.protect(false);
            window
                .eval(format!(
                    "window.popupMode?.(false,{detached},{})",
                    pose.mode.traveling()
                ))
                .map_err(|e| e.to_string())?;
            shown = Some(now);
            prior = pose.mode;
        }
        if first {
            window.show().map_err(|e| e.to_string())?;
        }
        let action = drag.update(
            p.x,
            p.y,
            sample.buttons,
            if first { 0 } else { sample.pressed },
            if first { 0 } else { sample.wheel },
            dpi,
        );
        let mut script = String::new();
        if !detached {
            if motion || handoff {
                let dx = (f64::from(p.x) - f64::from(prev.x)) / dpi;
                let dy = (f64::from(p.y) - f64::from(prev.y)) / dpi;
                script.push_str(&format!(
                    "window.motion?.({dx:.2},{dy:.2},{:.0},false);",
                    (dx.hypot(dy) / dt).min(4000.)
                ));
            }
            if let Some((mask, dragging, wheel)) = action {
                script.push_str(&format!("window.react?.({mask},{dragging},{wheel});"));
            }
        } else if pose.mode.traveling() {
            let returning = pose.mode == Mode::Returning;
            let run = if returning {
                prefs.studio.back
            } else {
                prefs.studio.out
            } == Gait::Run;
            script.push_str(&format!(
                "window.trip?.({:.5},{run},{:.5},{returning});",
                pose.heading, pose.blend
            ));
        }
        if !script.is_empty() {
            window.eval(script).map_err(|e| e.to_string())?;
        }
        // A native pointer stays available throughout any handoff, stale frame,
        // unavailable hotkey, or missing compositor/guard.
        let ready = shown.is_some_and(|s| {
            s.elapsed() > Duration::from_millis(150) && frame.is_some_and(|t| t >= s)
        });
        source.protect(!detached && ready && shortcut() && window.is_visible().unwrap_or(false));
        let active = moved.elapsed() < Duration::from_millis(350) || pose.mode.traveling();
        let ms = match (active, prefs.studio.performance) {
            (true, false) => 13,
            (true, true) => 24,
            (false, false) => 32,
            _ => 48,
        };
        thread::sleep(Duration::from_millis(ms));
    }
}
pub fn run() {
    if native::prepare() {
        return;
    }
    let state = Shared::default();
    let shared = state.clone();
    let result = tauri::Builder::default()
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            crate::painted,
            settings::preferences,
            settings::apply_preferences,
            settings::settings_action
        ])
        .setup(move |app| {
            let Some(instance) = lifecycle::Instance::claim(app.handle())? else {
                app.handle().exit(0);
                return Ok(());
            };
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let win = WebviewWindowBuilder::new(app, "cat", WebviewUrl::App("index.html".into()))
                .title("PointCat")
                .inner_size(256., 256.)
                .visible(false)
                .focused(false)
                .focusable(false)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .transparent(true)
                .visible_on_all_workspaces(true)
                .disable_drag_drop_handler()
                .initialization_script("window.pointcatDesktop=true")
                .on_navigation(settings::local_page)
                .build()?;
            native::attach(&win)?;
            signals::start(win.clone(), shared.clone());
            install_shortcut(app.handle());
            let menu = tray::install(app)?;
            let handle = app.handle().clone();
            let close = handle.clone();
            win.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                    close.exit(0);
                }
            });
            thread::Builder::new()
                .name("pointer".into())
                .spawn(move || {
                    if let Err(err) = follow(win, shared.clone(), menu, instance) {
                        if !shared.lock().unwrap().quitting {
                            report(&err);
                            handle.exit(1);
                        }
                    }
                })?;
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        Err(e) => {
            report(&e.to_string());
            std::process::exit(1)
        }
        Ok(app) => app.run(move |_app, event| {
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::RunEvent::Reopen { .. }) {
                settings::open(_app);
            }
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                state.lock().unwrap().quitting = true;
            }
        }),
    }
}
