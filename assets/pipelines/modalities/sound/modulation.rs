//! AMPLITUDE-MODULATION measurement of one event (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14). The envelope is the mean absolute amplitude of consecutive 1 ms
//! blocks; the rate is the strongest non-zero frequency of the mean-removed envelope (direct DFT); depth = (max − min) / (max + min) of the envelope. These are MEASUREMENTS of
//! any signal — they do not by themselves say the sound IS amplitude modulated.

/// (rate in Hz of the file's own time base, depth). None when the event is shorter than 8 envelope points or silent.
pub fn envelope_modulation(samples: &[f32], sample_rate: u32) -> Option<(f64, f64)> {
    let block = (sample_rate as usize / 1000).max(1);
    let env: Vec<f64> = samples.chunks_exact(block).map(|c| c.iter().map(|v| v.abs() as f64).sum::<f64>() / block as f64).collect();
    let n = env.len();
    if n < 8 { return None; }
    let (lo, hi) = env.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, &v| (a.0.min(v), a.1.max(v)));
    if !(hi + lo > 0.0) { return None; }
    let mean = env.iter().sum::<f64>() / n as f64;
    let env_rate = sample_rate as f64 / block as f64;
    let mut best = (0.0f64, 0usize);
    for k in 1..=n / 2 {
        let w = std::f64::consts::TAU * k as f64 / n as f64;
        let (re, im) = env.iter().enumerate().fold((0.0, 0.0), |a: (f64, f64), (i, &v)| (a.0 + (v - mean) * (w * i as f64).cos(), a.1 + (v - mean) * (w * i as f64).sin()));
        let power = re * re + im * im;
        if power > best.0 { best = (power, k); }
    }
    if best.1 == 0 { return None; }
    Some((best.1 as f64 * env_rate / n as f64, (hi - lo) / (hi + lo)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_20_hz_modulated_tone_reports_20_hz_and_its_depth() {
        let sr = 8000u32;
        let x: Vec<f32> = (0..sr).map(|i| { let t = i as f32 / sr as f32; (1.0 + 0.5 * (std::f32::consts::TAU * 20.0 * t).sin()) * (std::f32::consts::TAU * 1000.0 * t).sin() }).collect();
        let (rate, depth) = super::envelope_modulation(&x, sr).unwrap();
        assert!((rate - 20.0).abs() < 1.0, "{rate}");
        assert!((depth - 0.5).abs() < 0.05, "{depth}");
        assert!(super::envelope_modulation(&x[..40], sr).is_none());
    }
}
