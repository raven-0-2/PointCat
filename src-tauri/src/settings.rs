//! Shared preferences. The original fields and their JSON names are retained.
#[cfg(windows)]
use crate::session;
use crate::{
    audio,
    tray::{self, Settings},
    Shared,
};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::ptr::{null, null_mut};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Controls::Dialogs::*, Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Gait {
    #[default]
    Walk,
    Run,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Corner {
    #[serde(rename = "Top left")]
    TopLeft,
    #[serde(rename = "Top right")]
    TopRight,
    #[serde(rename = "Bottom left")]
    BottomLeft,
    #[default]
    #[serde(rename = "Bottom right")]
    BottomRight,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Studio {
    pub eye: u32,
    pub mark: Option<u32>,
    pub edge: u32,
    // Tenths of a canvas unit. Keep equality deterministic for the tracker.
    pub width: u8,
    pub pointer: bool,
    pub ball_size: u8,
    pub toy: bool,
    pub toy_size: u8,
    pub pace: u8,
    pub rushing: u8,
    pub gap: u8,
    pub smooth: u8,
    pub turning: u8,
    pub anim: u8,
    pub corner: Corner,
    pub margin: u8,
    pub out: Gait,
    pub back: Gait,
    pub away_speed: u8,
    pub return_speed: u8,
    pub sit_time: u8,
    pub lie_time: u8,
    pub sleep_time: u8,
    pub sensitivity: u8,
    pub effects: [bool; 17],
    pub volume: u8,
    pub notify: bool,
    pub volume_change: bool,
    pub bubble: bool,
    pub minimized: bool,
    pub reduced: bool,
    pub performance: bool,
    pub theme: Theme,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            eye: 0xffda38,
            mark: None,
            edge: 0xfffefa,
            width: 24,
            pointer: true,
            ball_size: 100,
            toy: true,
            toy_size: 100,
            pace: 100,
            rushing: 100,
            gap: 40,
            smooth: 58,
            turning: 70,
            anim: 100,
            corner: Corner::BottomRight,
            margin: 0,
            out: Gait::Walk,
            back: Gait::Run,
            away_speed: 100,
            return_speed: 100,
            sit_time: 3,
            lie_time: 10,
            sleep_time: 30,
            sensitivity: 55,
            effects: [true; 17],
            volume: 100,
            notify: false,
            volume_change: true,
            bubble: true,
            minimized: true,
            reduced: false,
            performance: false,
            theme: Theme::System,
        }
    }
}
impl Studio {
    pub fn valid(self) -> bool {
        self.eye <= 0xffffff
            && self.mark.unwrap_or(0) <= 0xffffff
            && self.edge <= 0xffffff
            && (4..=54).contains(&self.width)
            && [self.ball_size, self.toy_size]
                .iter()
                .all(|v| (60..=140).contains(v))
            && [self.pace, self.rushing, self.away_speed, self.return_speed]
                .iter()
                .all(|v| (40..=180).contains(v))
            && [self.smooth, self.turning, self.sensitivity, self.volume]
                .iter()
                .all(|&v| v <= 100)
            && (29..=58).contains(&self.gap)
            && (50..=150).contains(&self.anim)
            && self.margin <= 80
            && (1..=20).contains(&self.sit_time)
            && (3..=60).contains(&self.lie_time)
            && (5..=120).contains(&self.sleep_time)
            && self.sit_time < self.lie_time
            && self.lie_time < self.sleep_time
    }
}

fn config(app: &AppHandle) -> Result<PathBuf, String> {
    #[cfg(all(windows, feature = "studio-test"))]
    if crate::studio_probe::active() {
        return Ok(crate::studio_probe::dir().join("preferences.json"));
    }
    Ok(app
        .path()
        .app_config_dir()
        .map_err(err)?
        .join("settings.json"))
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn decode(data: &[u8]) -> Result<Settings, String> {
    if data.len() > 65536 {
        return Err("Settings files must be under 64 KB.".into());
    }
    let value: serde_json::Value = serde_json::from_slice(data).map_err(err)?;
    if !value.is_object()
        || !["color", "size", "pointer", "studio", "sound", "outline"]
            .iter()
            .any(|k| value.get(*k).is_some())
    {
        return Err("Choose a PointCat settings file.".into());
    }
    let p: Settings = serde_json::from_value(value).map_err(err)?;
    if !p.valid() {
        return Err("Invalid colour, size, speed or idle timing.".into());
    }
    Ok(p)
}
pub fn load(app: &AppHandle) -> (Settings, bool) {
    let Ok(path) = config(app) else {
        return (Settings::default(), false);
    };
    if !path.exists() {
        return (Settings::default(), true);
    }
    let data = fs::read(path).map_err(err).and_then(|b| decode(&b));
    if let Err(e) = &data {
        crate::log(format!("settings load failed: {e}"));
    }
    (data.unwrap_or_default(), false)
}
static WRITER: Mutex<()> = Mutex::new(());
pub fn save(app: &AppHandle, p: Settings) -> Result<(), String> {
    if !p.valid() {
        return Err("Invalid settings. Check the idle times and colours.".into());
    }
    {
        let _writing = WRITER.lock().unwrap();
        let path = config(app)?;
        fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(&p).map_err(err)?).map_err(err)?;
        fs::rename(temp, path).map_err(err)?;
        app.state::<Shared>().lock().unwrap().settings = p;
    }
    #[cfg(windows)]
    tray::refresh(app, p);
    Ok(())
}

// Both WebViews share one WebView2 environment. Software rendering avoids
// retaining a large pool of GPU surfaces after closing the preview.
#[cfg(windows)]
pub const BROWSER: &str = concat!(
    "--disable-background-networking --disable-component-update --disable-sync ",
    "--disable-extensions --disable-breakpad --no-first-run ",
    "--disable-backgrounding-occluded-windows --disable-gpu ",
    "--disable-gpu-compositing --disable-accelerated-2d-canvas ",
    "--host-resolver-rules=\"MAP * ~NOTFOUND\""
);
static OPENING: AtomicBool = AtomicBool::new(false);
pub fn open(app: &AppHandle) {
    if OPENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    // Creating a second WebView synchronously inside a Windows menu event
    // can block the WebView2 message loop. Keep the overlay independent.
    std::thread::spawn(move || {
        let result = show(&app);
        OPENING.store(false, Ordering::SeqCst);
        if let Err(e) = result {
            crate::log(format!("settings window: {e}"));
            crate::report(&e.to_string())
        }
    });
}
pub(crate) fn local_page(url: &tauri::Url) -> bool {
    matches!(
        (url.scheme(), url.host_str()),
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
    )
}
pub(crate) fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(win) = app.get_webview_window("settings") {
        win.unminimize()?;
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let builder =
        WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
            .title("PointCat Settings")
            .inner_size(1040., 740.)
            .min_inner_size(460., 510.)
            .center()
            .visible(false)
            .resizable(true)
            .decorations(false)
            .shadow(true)
            .disable_drag_drop_handler()
            .on_navigation(local_page);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(BROWSER);
    let win = builder.build()?;
    #[cfg(unix)]
    win.on_window_event(|event| {
        use crate::desktop::signals;
        match event {
            tauri::WindowEvent::Focused(front) => {
                signals::SETTINGS.store(*front, Ordering::Relaxed);
                if *front {
                    signals::EDIT.store(false, Ordering::Relaxed);
                }
            }
            tauri::WindowEvent::Destroyed => signals::SETTINGS.store(false, Ordering::Relaxed),
            _ => {}
        }
    });
    #[cfg(windows)]
    {
        let shared = app.state::<Shared>().inner().clone();
        let id = win.hwnd()?.0 as isize;
        shared.lock().unwrap().settings_hwnd = id;
        win.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let mut s = shared.lock().unwrap();
                if s.settings_hwnd == id {
                    s.settings_hwnd = 0;
                }
                crate::log("settings window destroyed");
            }
        });
    }
    #[cfg(all(windows, feature = "studio-test"))]
    if crate::studio_probe::active() {
        win.set_position(tauri::PhysicalPosition::new(-4200, -3800))?;
        win.show()?;
        return Ok(());
    }
    win.show()?;
    win.set_focus()?;
    Ok(())
}

#[derive(Serialize)]
pub struct Snapshot {
    prefs: Settings,
    defaults: Settings,
    enabled: bool,
    startup: bool,
    version: &'static str,
    platform: &'static str,
    shortcut: bool,
    #[cfg(unix)]
    away: bool,
}
fn snapshot(app: &AppHandle) -> Snapshot {
    let (prefs, enabled) = {
        let shared = app.state::<Shared>();
        let s = shared.lock().unwrap();
        (s.settings, !s.paused)
    };
    Snapshot {
        prefs,
        defaults: Settings::default(),
        enabled,
        #[cfg(unix)]
        away: app.state::<Shared>().lock().unwrap().away,
        startup: tray::startup_enabled(),
        version: env!("CARGO_PKG_VERSION"),
        #[cfg(windows)]
        platform: "Windows",
        #[cfg(unix)]
        platform: crate::desktop::platform(),
        #[cfg(windows)]
        shortcut: true,
        #[cfg(unix)]
        shortcut: crate::desktop::shortcut(),
    }
}
pub fn sync(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        if let Ok(data) = serde_json::to_string(&snapshot(app)) {
            let _ = win.eval(format!("window.pointcatSync?.({data})"));
        }
    }
}

fn verify(win: &WebviewWindow) -> Result<(), String> {
    if win.label() == "settings" {
        Ok(())
    } else {
        Err("Settings window required".into())
    }
}
#[tauri::command]
pub fn preferences(window: WebviewWindow) -> Result<Snapshot, String> {
    verify(&window)?;
    Ok(snapshot(window.app_handle()))
}
#[tauri::command]
pub fn apply_preferences(window: WebviewWindow, prefs: Settings) -> Result<(), String> {
    verify(&window)?;
    save(window.app_handle(), prefs)
}

#[cfg(unix)]
use crate::desktop::choose_file;
#[cfg(windows)]
fn choose_file(win: &WebviewWindow, export: bool) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    let mut filename = [0u16; 32768];
    if export {
        for (t, c) in filename
            .iter_mut()
            .zip("PointCat-settings.json".encode_utf16())
        {
            *t = c;
        }
    }
    let mut options = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: win.hwnd().map_err(err)?.0,
        lpstrFilter: windows_sys::w!("PointCat settings (*.json)\0*.json\0"),
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        lpstrDefExt: windows_sys::w!("json"),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if export {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let ok = unsafe {
        if export {
            GetSaveFileNameW(&mut options)
        } else {
            GetOpenFileNameW(&mut options)
        }
    };
    if ok == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code != 0 {
            return Err(format!("File dialog error {code}"));
        }
        return Ok(None);
    }
    let len = filename
        .iter()
        .position(|&x| x == 0)
        .unwrap_or(filename.len());
    let path = PathBuf::from(std::ffi::OsString::from_wide(&filename[..len]));
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err("Please use a .json file.".into());
    }
    Ok(Some(path))
}

fn import(path: &Path) -> Result<Settings, String> {
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path)
        .map_err(err)?
        .take(65537)
        .read_to_end(&mut data)
        .map_err(err)?;
    decode(&data)
}
#[tauri::command]
pub async fn settings_action(
    window: WebviewWindow,
    action: String,
) -> Result<Option<Snapshot>, String> {
    verify(&window)?;
    let app = window.app_handle();
    let shared = app.state::<Shared>();
    match action.as_str() {
        #[cfg(all(windows, feature = "studio-test"))]
        key if crate::studio_probe::active() && key.starts_with("test-") => {
            crate::studio_probe::step(&window, key)?;
        }
        #[cfg(unix)]
        "perch" => {
            {
                let mut s = shared.lock().unwrap();
                s.away = !s.away;
            }
            return Ok(Some(snapshot(app)));
        }
        #[cfg(unix)]
        "quit" => {
            shared.lock().unwrap().quitting = true;
            app.exit(0);
        }
        "min" => window.minimize().map_err(err)?,
        "max" => {
            if window.is_maximized().map_err(err)? {
                window.unmaximize().map_err(err)?
            } else {
                window.maximize().map_err(err)?
            }
        }
        "move" => window.start_dragging().map_err(err)?,
        "close" => window.destroy().map_err(err)?,
        "pause" | "resume" => {
            shared.lock().unwrap().paused = action == "pause";
        }
        "startup" | "manual" => {
            tray::set_startup(action == "startup").map_err(err)?;
            #[cfg(windows)]
            {
                let prefs = shared.lock().unwrap().settings;
                tray::refresh(app, prefs);
            }
        }
        "meow" => {
            #[cfg(windows)]
            let active = session::snapshot() & session::MASK == 0;
            #[cfg(unix)]
            let active = true;
            if active {
                let p = shared.lock().unwrap().settings;
                audio::preview(p.studio.volume);
            }
        }
        "import" | "export" => {
            let exporting = action == "export";
            let Some(path) = choose_file(&window, exporting)? else {
                return Ok(None);
            };
            if exporting {
                let prefs = shared.lock().unwrap().settings;
                fs::write(path, serde_json::to_vec_pretty(&prefs).map_err(err)?).map_err(err)?;
            } else {
                save(app, import(&path)?)?;
            }
            return Ok(Some(snapshot(app)));
        }
        "repo" | "github" | "linkedin" | "facebook" => {
            let url = match action.as_str() {
                "repo" => "https://github.com/raven-0-2/PointCat",
                "github" => "https://github.com/raven-0-2",
                "linkedin" => "https://www.linkedin.com/in/redowan-i-sarker/",
                _ => "https://www.facebook.com/redowan.i.sarker/",
            };
            #[cfg(unix)]
            crate::desktop::open_link(url)?;
            #[cfg(windows)]
            {
                let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
                if unsafe {
                    ShellExecuteW(
                        null_mut(),
                        windows_sys::w!("open"),
                        wide.as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    )
                } as isize
                    <= 32
                {
                    return Err("Windows could not open this link.".into());
                }
            }
        }
        _ => return Err("Unknown action".into()),
    }
    Ok(None)
}

// One session-local event atomically elects the controller. A second launch
// just signals the first one to reopen Settings. Helpers never participate.
#[cfg(windows)]
pub struct Instance(usize);
#[cfg(windows)]
impl Instance {
    pub fn claim() -> Result<Option<Self>, String> {
        unsafe {
            let event = CreateEventW(null(), 0, 0, windows_sys::w!("Local\\PointCat.Settings.1"));
            if event.is_null() {
                return Err(err(std::io::Error::last_os_error()));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(event);
                CloseHandle(event);
                return Ok(None);
            }
            Ok(Some(Self(event as usize)))
        }
    }
    pub fn listen(&self, app: AppHandle) {
        let event = self.0;
        std::thread::spawn(move || {
            while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
                open(&app);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preference_validation() {
        let p = decode(br#"{"color":444,"size":75,"pointer":{"color":99,"design":3}}"#).unwrap();
        assert_eq!(p.color, 444);
        assert!(p.studio.toy && p.studio.effects.iter().all(|e| *e));
        assert!(decode(b"{}").is_err());
        for json in [
            r#"{"size":0}"#,
            r#"{"studio":{"eye":16777216}}"#,
            r#"{"studio":{"effects":[true]}}"#,
            r#"{"studio":{"sitTime":12,"lieTime":8}}"#,
            r#"{"studio":{"unknown":1}}"#,
        ] {
            assert!(decode(json.as_bytes()).is_err());
        }
        assert!(decode(&serde_json::to_vec(&p).unwrap()).unwrap() == p);
    }
}
