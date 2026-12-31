use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetSystemTime};

static LOG: OnceLock<Mutex<File>> = OnceLock::new();

pub fn start(name: &str) {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = std::path::PathBuf::from(root).join("PointCat").join("logs");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(format!("{name}.log"));
    if fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        let _ = fs::rename(&path, path.with_extension("previous.log"));
    }
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = LOG.set(Mutex::new(file));
    }
    log(format!(
        "start {name} version={}",
        env!("CARGO_PKG_VERSION")
    ));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log(format!("panic location={:?}", info.location()));
        previous(info);
    }));
}

pub fn log(text: impl std::fmt::Display) {
    let Some(file) = LOG.get() else { return };
    let mut t = SYSTEMTIME::default();
    unsafe { GetSystemTime(&mut t) };
    if let Ok(mut out) = file.lock() {
        let _ = writeln!(
            out,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z pid={} {}",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds,
            std::process::id(),
            text
        );
    }
}
