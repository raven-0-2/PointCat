use crate::{audio, report, Shared};
use serde::{Deserialize, Serialize};
use std::{fs, io, ptr::null_mut};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    Manager, Wry,
};
use windows_sys::{
    core::PCWSTR,
    Win32::{
        System::Registry::*,
        UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW},
    },
};

const BLACK: u32 = 0x101016;
const ORANGE: u32 = 0xe87828;
const RUN: PCWSTR = windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = windows_sys::w!("PointCat");
const SIZES: [u8; 3] = [75, 100, 140];
const CORAL: u32 = 0xed7651;
const PALETTE: [(&str, u32); 6] = [
    ("Black", BLACK),
    ("Gold", 0xffca32),
    ("Coral", CORAL),
    ("Sky blue", 0x37abed),
    ("Mint", 0x38cea4),
    ("Pink", 0xf06baf),
];
// Indices are saved in settings.json and passed to the canvas.
const DESIGNS: [&str; 5] = ["Solid", "Bullseye", "Star", "Stripes", "Yarn"];

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Ball {
    pub color: u32,
    pub design: u8,
}

impl Ball {
    fn valid(self) -> bool {
        self.color <= 0xffffff && (self.design as usize) < DESIGNS.len()
    }
}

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

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub size: u8,
    pub color: u32,
    pub sound: bool,
    pub outline: bool,
    pub stripes: bool,
    pub park_on_edit: bool,
    pub recording: bool,
    pub pointer: Ball,
    pub toy: Ball,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 100,
            color: BLACK,
            sound: true,
            outline: true,
            stripes: false,
            park_on_edit: true,
            recording: false,
            pointer: Ball {
                color: BLACK,
                design: 0,
            },
            toy: Ball {
                color: CORAL,
                design: 4,
            },
        }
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

fn startup_enabled() -> bool {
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

fn set_startup(enabled: bool) -> io::Result<()> {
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
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

pub fn install(app: &tauri::App) -> tauri::Result<MenuItem<Wry>> {
    let path = app.path().app_config_dir()?.join("settings.json");
    let prefs = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
        .filter(|s| {
            SIZES.contains(&s.size) && s.color <= 0xffffff && s.pointer.valid() && s.toy.valid()
        })
        .unwrap_or_default();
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
    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip(concat!(
            "PointCat v", env!("CARGO_PKG_VERSION"),
            " • Developed by R4V3N\nCtrl+Alt+C to pause or resume"
        ))
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let shared = app.state::<Shared>();
            let mut new = shared.lock().unwrap().settings;
            match event.id.as_ref() {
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
                            audio::react(&win, new.sound);
                        }
                    }
                    return;
                }
                "startup" => {
                    if let Err(e) = set_startup(!startup_enabled()) {
                        report(&format!("Could not update Windows startup.\n{e}"));
                    }
                    let _ = startup.set_checked(startup_enabled());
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
                id if id.starts_with("pointer-") => pointer.select(id, &mut new.pointer),
                id if id.starts_with("toy-") => toy.select(id, &mut new.toy),
                _ => return,
            }
            shared.lock().unwrap().settings = new;
            for (item, size) in sizes.iter().zip(SIZES) {
                let _ = item.set_checked(size == new.size);
            }
            for (item, selected) in colors.iter().zip([
                new.color == BLACK,
                new.color == ORANGE,
                ![BLACK, ORANGE].contains(&new.color),
            ]) {
                let _ = item.set_checked(selected);
            }
            let _ = sound.set_checked(new.sound);
            let _ = outline.set_checked(new.outline);
            let _ = stripes.set_checked(new.stripes);
            let _ = park.set_checked(new.park_on_edit);
            let _ = recording.set_checked(new.recording);
            if let Err(e) = fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::write(&path, serde_json::to_vec_pretty(&new)?))
            {
                report(&format!("Could not save preferences.\n{e}"));
            }
        })
        .build(app)?;
    Ok(toggle)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_and_remember_outline() {
        let mut prefs: Settings =
            serde_json::from_str(r#"{"color":35,"size":75,"sound":false}"#).unwrap();
        assert!(prefs.outline && prefs.color == 35 && prefs.size == 75 && !prefs.sound);
        prefs.outline = false;
        assert!(!prefs.stripes);
        assert!(prefs.park_on_edit && !prefs.recording);
        prefs.park_on_edit = false;
        prefs.recording = true;
        prefs.stripes = true;
        assert_eq!(prefs.pointer.color, BLACK);
        assert_eq!(prefs.toy.design, 4);
        prefs.pointer = Ball {
            color: 0x001abc,
            design: 2,
        };
        prefs.toy = Ball {
            color: 0x1c9957,
            design: 3,
        };
        let loaded: Settings =
            serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert!(!loaded.outline && loaded.stripes);
        assert!(!loaded.park_on_edit && loaded.recording);
        assert!(loaded.pointer == prefs.pointer && loaded.toy == prefs.toy);
    }
}
