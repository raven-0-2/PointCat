pub use crate::preferences::Settings;
use crate::preferences::{Ball, BLACK, CORAL, DESIGNS, ORANGE};
use crate::{audio, report, settings, Shared};
use std::{io, ptr::null_mut};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    Manager, Wry,
};
use windows_sys::{
    core::PCWSTR,
    Win32::{
        System::Registry::*,
        UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW},
    },
};

const RUN: PCWSTR = windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = windows_sys::w!("PointCat");
const SIZES: [u8; 3] = [75, 100, 140];
const PALETTE: [(&str, u32); 6] = [
    ("Black", BLACK),
    ("Gold", 0xffca32),
    ("Coral", CORAL),
    ("Sky blue", 0x37abed),
    ("Mint", 0x38cea4),
    ("Pink", 0xf06baf),
];

struct BallMenu {
    menu: Submenu<Wry>,
    colors: Vec<CheckMenuItem<Wry>>,
    designs: Vec<CheckMenuItem<Wry>>,
}

impl BallMenu {
    fn new(app: &tauri::App, id: &str, title: &str, ball: Ball) -> tauri::Result<Self> {
        let colors_menu = Submenu::new(app, "Colour", true)?;
        let designs_menu = Submenu::new(app, "Design", true)?;
        let mut colors = Vec::new();
        let mut designs = Vec::new();
        for (index, name) in PALETTE.iter().map(|p| p.0).chain(["Custom…"]).enumerate() {
            let item = CheckMenuItem::with_id(
                app,
                format!("{id}-color-{index}"),
                name,
                true,
                false,
                None::<&str>,
            )?;
            colors_menu.append(&item)?;
            colors.push(item);
        }
        for (index, name) in DESIGNS.iter().enumerate() {
            let item = CheckMenuItem::with_id(
                app,
                format!("{id}-design-{index}"),
                name,
                true,
                false,
                None::<&str>,
            )?;
            designs_menu.append(&item)?;
            designs.push(item);
        }
        let menu = Submenu::with_items(app, title, true, &[&colors_menu, &designs_menu])?;
        let group = Self {
            menu,
            colors,
            designs,
        };
        group.refresh(ball);
        Ok(group)
    }

    fn refresh(&self, ball: Ball) {
        let choice = PALETTE
            .iter()
            .position(|p| p.1 == ball.color)
            .unwrap_or(PALETTE.len());
        for (i, item) in self.colors.iter().enumerate() {
            let _ = item.set_checked(i == choice);
        }
        for (i, item) in self.designs.iter().enumerate() {
            let _ = item.set_checked(i == ball.design as usize);
        }
    }

    fn select(&self, id: &str, ball: &mut Ball) {
        if let Some(i) = self.colors.iter().position(|item| item.id().as_ref() == id) {
            ball.color = match PALETTE.get(i) {
                Some((_, color)) => *color,
                None => choose(ball.color).unwrap_or(ball.color),
            };
        } else if let Some(i) = self
            .designs
            .iter()
            .position(|item| item.id().as_ref() == id)
        {
            ball.design = i as u8;
        }
        self.refresh(*ball);
    }
}

fn choose(color: u32) -> Option<u32> {
    // Win32 COLORREF is 0x00BBGGRR, canvas uses 0x00RRGGBB.
    let swap = |c: u32| c.swap_bytes() >> 8;
    let mut palette = [0xffffff; 16];
    palette[0] = swap(BLACK);
    palette[1] = swap(ORANGE);
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        Flags: CC_FULLOPEN | CC_RGBINIT,
        rgbResult: swap(color),
        lpCustColors: palette.as_mut_ptr(),
        ..Default::default()
    };
    (unsafe { ChooseColorW(&mut dialog) } != 0).then(|| swap(dialog.rgbResult))
}

fn startup_command() -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let exe = std::env::current_exe()?;
    Ok(std::iter::once(34)
        .chain(exe.as_os_str().encode_wide())
        .chain([34, 0])
        .collect())
}

pub fn startup_enabled() -> bool {
    let Ok(command) = startup_command() else {
        return false;
    };
    let mut buf = vec![0u16; command.len()];
    let mut len = (buf.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    result == 0 && command == buf
}

pub fn set_startup(enabled: bool) -> io::Result<()> {
    let status = if enabled {
        let cmd = startup_command()?;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    if status == 0 || (!enabled && status == 2) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

struct Quick {
    sizes: [CheckMenuItem<Wry>; 3],
    colors: [CheckMenuItem<Wry>; 3],
    stripes: CheckMenuItem<Wry>,
    outline: CheckMenuItem<Wry>,
    park: CheckMenuItem<Wry>,
    sound: CheckMenuItem<Wry>,
    recording: CheckMenuItem<Wry>,
    startup: CheckMenuItem<Wry>,
    pointer: BallMenu,
    toy: BallMenu,
}
pub fn refresh(app: &tauri::AppHandle, prefs: Settings) {
    let Some(q) = app.try_state::<Quick>() else {
        return;
    };
    for (item, size) in q.sizes.iter().zip(SIZES) {
        let _ = item.set_checked(prefs.size == size);
    }
    for (item, selected) in q.colors.iter().zip([
        prefs.color == BLACK,
        prefs.color == ORANGE,
        ![BLACK, ORANGE].contains(&prefs.color),
    ]) {
        let _ = item.set_checked(selected);
    }
    for (item, selected) in [
        (&q.sound, prefs.sound),
        (&q.outline, prefs.outline),
        (&q.stripes, prefs.stripes),
        (&q.park, prefs.park_on_edit),
        (&q.recording, prefs.recording),
        (&q.startup, startup_enabled()),
    ] {
        let _ = item.set_checked(selected);
    }
    q.pointer.refresh(prefs.pointer);
    q.toy.refresh(prefs.toy);
}
pub fn install(app: &tauri::App) -> tauri::Result<MenuItem<Wry>> {
    let (prefs, first) = settings::load(app.handle());
    if first {
        if let Err(e) = settings::save(app.handle(), prefs) {
            crate::log(e)
        }
    }
    let open = MenuItem::with_id(app, "settings", "Open Settings…", true, None::<&str>)?;
    app.state::<Shared>().lock().unwrap().settings = prefs;
    let toggle = MenuItem::with_id(app, "toggle", "Pause   (Ctrl+Alt+C)", true, None::<&str>)?;
    let check = |id: &str, label: &str, checked| {
        CheckMenuItem::with_id(app, id, label, true, checked, None::<&str>)
    };
    let sizes = [
        check("small", "Small   75%", prefs.size == 75)?,
        check("normal", "Normal   100%", prefs.size == 100)?,
        check("large", "Large   140%", prefs.size == 140)?,
    ];
    let colors = [
        check("black", "Black", prefs.color == BLACK)?,
        check("orange", "Orange", prefs.color == ORANGE)?,
        check("custom", "Custom…", ![BLACK, ORANGE].contains(&prefs.color))?,
    ];
    let size = Submenu::with_items(app, "Size", true, &[&sizes[0], &sizes[1], &sizes[2]])?;
    let stripes = check("stripes", "Stripes", prefs.stripes)?;
    let divider = PredefinedMenuItem::separator(app)?;
    let color = Submenu::with_items(
        app,
        "Colour",
        true,
        &[&colors[0], &colors[1], &colors[2], &divider, &stripes],
    )?;
    let sound = check("sound", "Sound", prefs.sound)?;
    let park = check("park", "Move aside in text boxes", prefs.park_on_edit)?;
    let recording = check("recording", "Recording mode (OBS)", prefs.recording)?;
    let outline = check("outline", "White outline", prefs.outline)?;
    let pointer = BallMenu::new(app, "pointer", "Pointer ball", prefs.pointer)?;
    let toy = BallMenu::new(app, "toy", "Drag ball", prefs.toy)?;
    let test = MenuItem::with_id(app, "test", "Test meow", true, None::<&str>)?;
    let startup = check("startup", "Start with Windows", startup_enabled())?;
    let quit = MenuItem::with_id(app, "quit", "Quit PointCat", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &toggle,
            &sep,
            &park,
            &recording,
            &size,
            &color,
            &outline,
            &pointer.menu,
            &toy.menu,
            &sound,
            &test,
            &startup,
            &sep2,
            &quit,
        ],
    )?;
    app.manage(Quick {
        sizes,
        colors,
        stripes,
        outline,
        park,
        sound,
        recording,
        startup,
        pointer,
        toy,
    });
    TrayIconBuilder::new()
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                settings::open(tray.app_handle())
            }
        })
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("PointCat • Ctrl+Alt+C to pause or resume")
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let shared = app.state::<Shared>();
            let q = app.state::<Quick>();
            let mut new = shared.lock().unwrap().settings;
            match event.id.as_ref() {
                "settings" => {
                    settings::open(app);
                    return;
                }
                "toggle" => {
                    let mut s = shared.lock().unwrap();
                    s.paused = !s.paused;
                    return;
                }
                "quit" => {
                    shared.lock().unwrap().quitting = true;
                    app.exit(0);
                    return;
                }
                "test" => {
                    if !shared.lock().unwrap().paused {
                        if let Some(win) = app.get_webview_window("cat") {
                            audio::react(&win, new, new.sound);
                        }
                    }
                    return;
                }
                "startup" => {
                    if let Err(e) = set_startup(!startup_enabled()) {
                        report(&format!("Could not update Windows startup.\n{e}"));
                    }
                    refresh(app, new);
                    settings::sync(app);
                    return;
                }
                "small" => new.size = 75,
                "normal" => new.size = 100,
                "large" => new.size = 140,
                "black" => new.color = BLACK,
                "orange" => new.color = ORANGE,
                "custom" => new.color = choose(new.color).unwrap_or(new.color),
                "sound" => new.sound = !new.sound,
                "outline" => new.outline = !new.outline,
                "stripes" => new.stripes = !new.stripes,
                "park" => new.park_on_edit = !new.park_on_edit,
                "recording" => new.recording = !new.recording,
                id if id.starts_with("pointer-") => q.pointer.select(id, &mut new.pointer),
                id if id.starts_with("toy-") => q.toy.select(id, &mut new.toy),
                _ => return,
            }
            if let Err(e) = settings::save(app, new) {
                let old = shared.lock().unwrap().settings;
                refresh(app, old);
                report(&format!("Could not save preferences. {e}"));
            }
            settings::sync(app);
        })
        .build(app)?;
    if first || !prefs.studio.minimized || std::env::args().any(|x| x == "--settings") {
        settings::open(app.handle())
    }
    Ok(toggle)
}
