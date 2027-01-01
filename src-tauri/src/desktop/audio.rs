use std::{
    process::Command,
    sync::{mpsc, OnceLock},
    thread,
};
pub fn preview(volume: u8) {
    if volume == 0 {
        return;
    }
    static OUT: OnceLock<mpsc::SyncSender<u8>> = OnceLock::new();
    let channel = OUT.get_or_init(|| {
        let (send, recv) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let wave = crate::sound::synthesize();
            for volume in recv {
                if let Err(err) = play(&wave, volume) {
                    super::log(err)
                }
            }
        });
        send
    });
    let _ = channel.try_send(volume);
}
#[cfg(target_os = "linux")]
fn play(wave: &[u8], volume: u8) -> std::io::Result<()> {
    use std::{io::Write, process::Stdio};
    let gain = (u32::from(volume) * 65536 / 100).to_string();
    let mut child = Command::new("paplay")
        .args([
            "--raw",
            "--format=s16le",
            "--channels=1",
            "--rate=24000",
            "--volume",
            &gain,
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let result = child.stdin.take().unwrap().write_all(&wave[44..]);
    child.wait()?;
    result
}
#[cfg(target_os = "macos")]
fn play(wave: &[u8], volume: u8) -> std::io::Result<()> {
    use std::{fs, io};
    let cache = std::path::PathBuf::from(
        std::env::var_os("HOME").ok_or_else(|| io::Error::other("Missing HOME"))?,
    )
    .join("Library/Caches/local.pointcat.desktop");
    fs::create_dir_all(&cache)?;
    let path = cache.join("meow.wav");
    fs::write(&path, wave)?;
    Command::new("/usr/bin/afplay")
        .arg("-v")
        .arg((f64::from(volume) / 100.).to_string())
        .arg(path)
        .status()?;
    Ok(())
}
