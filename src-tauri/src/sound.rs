// A voiced chirp with a nasal attack and two moving vowel resonances.
// No microphone, audio capture, samples, codecs or external files.
pub fn synthesize() -> Vec<u8> {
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
