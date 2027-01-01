pub use super::lifecycle::{set_startup, startup_enabled};
pub use crate::preferences::Settings;
use crate::{
    preferences::{BLACK, ORANGE},
    settings, Shared,
};
use tauri::{
    menu::{Menu, MenuItem, Submenu},
    tray::TrayIconBuilder,
    Manager, Wry,
};

pub fn install(app: &tauri::App) -> tauri::Result<MenuItem<Wry>> {
    let (prefs, first) = settings::load(app.handle());
    app.state::<Shared>().lock().unwrap().settings = prefs;
    if first {
        if let Err(e) = settings::save(app.handle(), prefs) {
            super::log(e)
        }
    }
    let item = |key: &str, name: &str| MenuItem::with_id(app, key, name, true, None::<&str>);
    let open = item("settings", "Open Settings…")?;
    let pause = item("pause", "Pause")?;
    let perch = item("perch", "Move aside / come back")?;
    let size = Submenu::with_items(
        app,
        "Size",
        true,
        &[
            &item("small", "Small")?,
            &item("normal", "Normal")?,
            &item("large", "Large")?,
        ],
    )?;
    let coat = Submenu::with_items(
        app,
        "Colour",
        true,
        &[
            &item("black", "Black")?,
            &item("orange", "Orange")?,
            &item("stripes", "Toggle stripes")?,
            &item("outline", "Toggle outline")?,
            &item("custom", "Customize…")?,
        ],
    )?;
    let sound = item("sound", "Toggle sound")?;
    let meow = item("meow", "Test meow")?;
    let auto = item("login", "Toggle launch at login")?;
    let quit = item("quit", "Quit PointCat")?;
    let menu = Menu::with_items(
        app,
        &[
            &open, &pause, &perch, &size, &coat, &sound, &meow, &auto, &quit,
        ],
    )?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../../icons/icon.png"))?;
    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("PointCat")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            let state = app.state::<Shared>();
            let mut next = state.lock().unwrap().settings;
            match event.id.as_ref() {
                "settings" | "custom" => return settings::open(app),
                "pause" => return super::toggle(app),
                "perch" => {
                    let mut s = state.lock().unwrap();
                    s.away = !s.away;
                    drop(s);
                    settings::sync(app);
                    return;
                }
                "quit" => {
                    state.lock().unwrap().quitting = true;
                    app.exit(0);
                    return;
                }
                "small" => next.size = 75,
                "normal" => next.size = 100,
                "large" => next.size = 140,
                "black" => next.color = BLACK,
                "orange" => next.color = ORANGE,
                "sound" => next.sound = !next.sound,
                "outline" => next.outline = !next.outline,
                "stripes" => next.stripes = !next.stripes,
                "login" => {
                    if let Err(e) = set_startup(!startup_enabled()) {
                        super::log(e)
                    }
                    settings::sync(app);
                    return;
                }
                "meow" => {
                    super::audio::preview(next.studio.volume);
                    return;
                }
                _ => return,
            }
            if let Err(e) = settings::save(app, next) {
                super::log(e)
            }
            settings::sync(app);
        })
        .build(app)?;
    if first || !prefs.studio.minimized || std::env::args().any(|s| s == "--settings") {
        settings::open(app.handle());
    }
    Ok(pause)
}
