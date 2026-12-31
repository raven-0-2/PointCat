use crate::Shared;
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
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

// A voiced chirp with a nasal attack and two moving vowel resonances.
// No microphone, audio capture, samples, codecs or external files.
fn synthesize() -> Vec<u8> {
    const RATE: u32 = 24000;
    const N: u32 = RATE * 57 / 100;
    let mut wave = Vec::with_capacity(44 + 2 * N as usize);
    wave.extend(b"RIFF");
    wave.extend((36 + 2 * N).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes());
    wave.extend([1, 0, 1, 0]);
    wave.extend(RATE.to_le_bytes());
    wave.extend((2 * RATE).to_le_bytes());
    wave.extend([2, 0, 16, 0]);
    wave.extend(b"data");
    wave.extend((2 * N).to_le_bytes());
    let mut phase = 0.0;
    for n in 0..N {
        let t = n as f64 / N as f64;
        let env = (t * 12.0).min(1.0) * (1.0 - t.powf(2.4)).powf(1.6);
        let open = (std::f64::consts::PI * t.powf(0.75)).sin();
        let pitch = 490.0 + 270.0 * open - 130.0 * t + 13.0 * (t * 24.0).sin();
        phase += std::f64::consts::TAU * pitch / RATE as f64;
        let mut value = phase.sin() * 0.57;
        for k in 2..=10 {
            let h = k as f64;
            let resonance = |freq: f64| (-((pitch * h - freq) / 490.0).powi(2)).exp();
            let strength = (0.58 * resonance(950.0 + 550.0 * open)
                + 0.4 * resonance(3400.0 - 1750.0 * t)
                + 0.12 / h)
                * open;
            value += (phase * h + h * 0.75).sin() * strength;
        }
        wave.extend(((env * value.tanh() * 11500.0) as i16).to_le_bytes());
    }
    wave
}

pub fn react(window: &tauri::WebviewWindow, sound: bool) {
    let _ = window.eval("window.meow?.()");
    if sound {
        // PlaySound reads the buffer after return. Keep it for the process lifetime.
        static WAVE: OnceLock<Vec<u8>> = OnceLock::new();
        let bytes = WAVE.get_or_init(synthesize);
        unsafe {
            PlaySoundW(
                bytes.as_ptr().cast(),
                null_mut(),
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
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
        let (paused, sound) = {
            let s = state.lock().unwrap();
            if s.quitting {
                return;
            }
            (s.paused, s.settings.sound)
        };
        if paused || crate::session::snapshot() & crate::session::MASK != 0 {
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
            let audible = sound
                && !sample.1
                && sample.0 > 0
                && last_sound.is_none_or(|t| t.elapsed() > Duration::from_millis(850));
            react(&window, audible);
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

#[cfg(test)]
mod tests {
    #[test]
    fn meow_is_non_silent_pcm() {
        let bytes = super::synthesize();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(bytes.len(), 44 + 24000 * 57 / 100 * 2);
        assert!(bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .any(|c| i16::from_le_bytes([c[0], c[1]]) > 5000));
    }
}
