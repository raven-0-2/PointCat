use std::{fs, io, path::PathBuf, process::Command};
use tauri::Manager;

// An OS-owned lock is automatically released on a crash. Secondary launches
// leave a one-bit request, never an arbitrary command or filename.
pub struct Instance {
    _lock: fs::File,
    request: PathBuf,
}
impl Instance {
    pub fn claim(app: &tauri::AppHandle) -> Result<Option<Self>, Box<dyn std::error::Error>> {
        let dir = app.path().app_config_dir()?;
        fs::create_dir_all(&dir)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("instance.lock"))?;
        let request = dir.join("show-settings");
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                _lock: lock,
                request,
            })),
            Err(fs::TryLockError::WouldBlock) => {
                match fs::File::create_new(request) {
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e.into()),
                }
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
    pub fn requested(&self) -> bool {
        self.request.exists() && fs::remove_file(&self.request).is_ok()
    }
}
pub fn open_link(url: &str) -> Result<(), String> {
    let tool = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "xdg-open"
    };
    let status = Command::new(tool)
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Could not open your browser.".into())
    }
}
fn auto_path() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Missing home directory"))?;
    #[cfg(target_os = "macos")]
    return Ok(home.join("Library/LaunchAgents/local.pointcat.desktop.plist"));
    #[cfg(target_os = "linux")]
    return Ok(std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("autostart/pointcat.desktop"));
}
pub fn startup_enabled() -> bool {
    auto_path().is_ok_and(|p| p.is_file())
}
pub fn set_startup(enabled: bool) -> io::Result<()> {
    let path = auto_path()?;
    if !enabled {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    let exe = std::env::current_exe()?;
    // AppImage's mounted executable path disappears at logout.
    #[cfg(target_os = "linux")]
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .unwrap_or(exe);
    let name = exe
        .to_str()
        .ok_or_else(|| io::Error::other("Unsupported path"))?;
    if name.chars().any(char::is_control) {
        return Err(io::Error::other("Invalid application path"));
    }
    #[cfg(target_os = "macos")]
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>local.pointcat.desktop</string>
<key>ProgramArguments</key><array><string>{}</string></array>
<key>RunAtLoad</key><true/></dict></plist>"#,
        name.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    );
    #[cfg(target_os = "linux")]
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=PointCat\nExec=\"{}\"\nTerminal=false\n",
        name.replace('\\', r"\\\\")
            .replace('"', r#"\\""#)
            .replace('$', r"\\$")
            .replace('%', "%%")
            .replace(char::from(96), "\\\\\x60")
    );
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension("new");
    fs::write(&temp, content)?;
    fs::rename(temp, path)
}
pub fn choose_file(win: &tauri::WebviewWindow, save: bool) -> Result<Option<PathBuf>, String> {
    let selected = dialog(win, save)?;
    if selected.as_ref().is_some_and(|p| {
        !p.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    }) {
        return Err("Please choose a .json file.".into());
    }
    Ok(selected)
}
#[cfg(target_os = "macos")]
fn dialog(_: &tauri::WebviewWindow, save: bool) -> Result<Option<PathBuf>, String> {
    let prompt = if save {
        r#"POSIX path of (choose file name with prompt "Export PointCat settings" default name "PointCat-settings.json")"#
    } else {
        r#"POSIX path of (choose file with prompt "Import PointCat settings" of type {"public.json"})"#
    };
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", prompt])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return if String::from_utf8_lossy(&out.stderr).contains("-128") {
            Ok(None)
        } else {
            Err("File dialog unavailable".into())
        };
    }
    Ok(Some(PathBuf::from(
        String::from_utf8(out.stdout)
            .map_err(|e| e.to_string())?
            .trim_end_matches('\n'),
    )))
}
#[cfg(target_os = "linux")]
fn dialog(win: &tauri::WebviewWindow, save: bool) -> Result<Option<PathBuf>, String> {
    use gtk::prelude::*;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let parent = win.clone();
    win.run_on_main_thread(move || {
        let Ok(owner) = parent.gtk_window() else {
            return;
        };
        let (title, action, ok) = if save {
            ("Export settings", gtk::FileChooserAction::Save, "Save")
        } else {
            ("Import settings", gtk::FileChooserAction::Open, "Open")
        };
        let picker = gtk::FileChooserNative::new(
            Some(title),
            Some(&owner),
            action,
            Some(ok),
            Some("Cancel"),
        );
        let filter = gtk::FileFilter::new();
        filter.add_pattern("*.json");
        picker.add_filter(filter);
        if save {
            picker.set_current_name("PointCat-settings.json");
            picker.set_do_overwrite_confirmation(true);
        }
        let result = if picker.run() == gtk::ResponseType::Accept {
            picker.filename()
        } else {
            None
        };
        picker.hide();
        let _ = tx.send(result);
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|_| "File dialog unavailable".into())
}
