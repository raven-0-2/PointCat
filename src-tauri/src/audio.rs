use crate::{tray::Settings, Shared};
use std::{
    ptr::null_mut,
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    },
    System::Com::*,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT};

use crate::sound::synthesize;
pub fn preview(volume: u8) {
    if volume == 0 {
        return;
    }
    static CHANNEL: OnceLock<std::sync::mpsc::SyncSender<u8>> = OnceLock::new();
    let tx = CHANNEL.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<u8>(1);
        thread::spawn(move || {
            let original = synthesize();
            for gain in rx {
                let mut bytes = original.clone();
                for pcm in bytes[44..].as_chunks_mut::<2>().0 {
                    let sample = i16::from_le_bytes([pcm[0], pcm[1]]) as i32;
                    pcm.copy_from_slice(&((sample * gain as i32 / 100) as i16).to_le_bytes());
                }
                // Synchronous playback on this worker keeps the memory alive.
                unsafe {
                    PlaySoundW(
                        bytes.as_ptr().cast(),
                        null_mut(),
                        SND_MEMORY | SND_NODEFAULT,
                    );
                }
            }
        });
        tx
    });
    let _ = tx.try_send(volume);
}
pub fn react(window: &tauri::WebviewWindow, p: Settings, sound: bool) {
    if !p.studio.effects[16] || crate::session::snapshot() & crate::session::MASK != 0 {
        return;
    }
    let _ = window.eval("window.meow?.()");
    if sound {
        preview(p.studio.volume);
    }
}

fn output(devices: &IMMDeviceEnumerator) -> windows::core::Result<(String, IAudioEndpointVolume)> {
    unsafe {
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id = device.GetId()?;
        let name = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        Ok((name.unwrap_or_default(), device.Activate(CLSCTX_ALL, None)?))
    }
}

fn monitor(window: tauri::WebviewWindow, state: Shared) {
    let mut devices: Option<IMMDeviceEnumerator> = None;
    let mut endpoint: Option<(String, IAudioEndpointVolume)> = None;
    let mut previous = None;
    let mut tick = 0;
    let mut last_sound: Option<Instant> = None;
    loop {
        thread::sleep(Duration::from_millis(130));
        let (paused, prefs) = {
            let s = state.lock().unwrap();
            if s.quitting {
                return;
            }
            (s.paused, s.settings)
        };
        if !prefs.studio.volume_change
            || paused
            || crate::session::snapshot() & crate::session::MASK != 0
        {
            previous = None;
            continue;
        }
        // Rebind after a device switch or an audio service restart.
        if tick % 12 == 0 {
            if devices.is_none() {
                devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
            }
            let new = devices.as_ref().and_then(|d| output(d).ok());
            if new.as_ref().map(|e| &e.0) != endpoint.as_ref().map(|e| &e.0) {
                previous = None;
            }
            if new.is_none() {
                devices = None;
            }
            endpoint = new;
        }
        tick = (tick + 1) % 12;
        let Some((_, volume)) = &endpoint else {
            continue;
        };
        let (Ok(level), Ok(mute)) = (unsafe { volume.GetMasterVolumeLevelScalar() }, unsafe {
            volume.GetMute()
        }) else {
            endpoint = None;
            previous = None;
            continue;
        };
        let sample = ((level * 10000.0).round() as u32, mute.as_bool());
        if previous.replace(sample).is_some_and(|old| old != sample) {
            let audible = prefs.sound
                && !sample.1
                && sample.0 > 0
                && last_sound.is_none_or(|t| t.elapsed() > Duration::from_millis(850));
            react(&window, prefs, audible);
            if audible {
                last_sound = Some(Instant::now());
            }
        }
    }
}

pub fn start(window: tauri::WebviewWindow, state: Shared) {
    thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
            monitor(window, state);
            CoUninitialize();
        }
    });
}
