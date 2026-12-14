//! Breathing and pulse from a raw FMCW capture (int16 I/Q, little-endian; per chirp the receivers follow one another, each as I0 I1 Q0 Q1 …,
//! the 2-lane LVDS order of TI xWR68xx / xWR16xx through a DCA1000). Chirps of a frame are averaged, a range transform gives one complex
//! value per range bin and frame, the bin that moves most is the subject, and its frame-to-frame phase is the chest displacement. Read frame
//! by frame: memory does not grow with the raw file.

use std::io::Read;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameLayout { pub samples_per_chirp: usize, pub chirps_per_frame: usize, pub frame_period_s: f64, pub chirp_slope_hz_per_s: f64 }

const C: f64 = 299_792_458.0;

/// Strongest spectral line of `x` (sampled at `fs`) in `lo..hi` Hz: mean removed, linear trend removed, Hann window.
fn peak_hz(x: &[f64], fs: f64, lo: f64, hi: f64) -> Option<f64> {
    let n = x.len();
    if n < 8 || (n as f64 / fs) < 2.0 / lo { return None; }   // at least two periods of the slowest rate
    let t_mean = (n as f64 - 1.0) / 2.0;
    let mean = x.iter().sum::<f64>() / n as f64;
    let slope = x.iter().enumerate().map(|(i, v)| (i as f64 - t_mean) * (v - mean)).sum::<f64>() / x.iter().enumerate().map(|(i, _)| (i as f64 - t_mean).powi(2)).sum::<f64>();
    let w: Vec<f64> = x.iter().enumerate().map(|(i, v)| (v - mean - slope * (i as f64 - t_mean)) * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos())).collect();
    let step = fs / (n as f64 * 4.0);
    let (mut best, mut best_p) = (None, 0.0);
    let mut f = lo;
    while f <= hi {
        let (s, c) = (2.0 * std::f64::consts::PI * f / fs).sin_cos();
        let (mut re, mut im, mut cr, mut ci) = (0.0, 0.0, 1.0, 0.0);
        for v in &w { re += v * cr; im -= v * ci; (cr, ci) = (cr * c - ci * s, cr * s + ci * c); }
        let p = re * re + im * im;
        if p > best_p { best_p = p; best = Some(f); }
        f += step;
    }
    best
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() { return None; }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

/// Sliding-window estimates (rate per minute) of a band.
fn windows(x: &[f64], fs: f64, window_s: f64, step_s: f64, lo: f64, hi: f64) -> Vec<(f64, f64)> {
    let (w, s) = ((window_s * fs) as usize, ((step_s * fs) as usize).max(1));
    (0..).map(|k| k * s).take_while(|a| a + w <= x.len()).filter_map(|a| peak_hz(&x[a..a + w], fs, lo, hi).map(|f| ((a + w / 2) as f64 / fs, f * 60.0))).collect()
}

pub fn analyze(path: &str, sample_rate_hz: f64, carrier_hz: f64, rx: usize, l: &FrameLayout) -> Result<serde_json::Value, String> {
    let (ns, nc) = (l.samples_per_chirp, l.chirps_per_frame);
    if ns < 4 || ns % 2 != 0 || nc == 0 || rx == 0 { return Err("the frame layout needs an even number of samples per chirp, chirps per frame and receivers".into()); }
    if !(sample_rate_hz > 0.0 && carrier_hz > 0.0 && l.frame_period_s > 0.0 && l.chirp_slope_hz_per_s > 0.0) { return Err("sample rate, carrier frequency, frame period and chirp slope must be positive".into()); }
    let frame_bytes = ns * nc * rx * 4;
    let len = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?.len() as usize;
    if len == 0 || len % frame_bytes != 0 { return Err(format!("{path}: {len} bytes is not a whole number of {frame_bytes}-byte frames: the layout does not fit the file")); }
    let mut file = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?);
    let frames = len / frame_bytes;
    let twiddle: Vec<(f64, f64)> = (0..ns).map(|i| { let a = -2.0 * std::f64::consts::PI * i as f64 / ns as f64; (a.cos(), a.sin()) }).collect();
    let hann: Vec<f64> = (0..ns).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / ns as f64).cos()).collect();
    let mut cube: Vec<(f32, f32)> = Vec::with_capacity(frames * rx * ns);   // [frame][receiver][range bin]
    let mut bytes = vec![0u8; frame_bytes];
    let mut sum = vec![(0.0f64, 0.0f64); rx * ns];
    for _ in 0..frames {
        file.read_exact(&mut bytes).map_err(|e| format!("{path}: {e}"))?;
        sum.iter_mut().for_each(|s| *s = (0.0, 0.0));
        let mut words = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64);
        for _ in 0..nc {
            for r in 0..rx {
                for pair in 0..ns / 2 {
                    let (i0, i1, q0, q1) = (words.next(), words.next(), words.next(), words.next());
                    let s = &mut sum[r * ns + pair * 2..r * ns + pair * 2 + 2];
                    s[0].0 += i0.unwrap_or(0.0); s[1].0 += i1.unwrap_or(0.0); s[0].1 += q0.unwrap_or(0.0); s[1].1 += q1.unwrap_or(0.0);
                }
            }
        }
        for r in 0..rx {
            for k in 0..ns {
                let (mut re, mut im) = (0.0, 0.0);
                for n in 0..ns {
                    let (c, s) = twiddle[(k * n) % ns];
                    let (a, b) = sum[r * ns + n];
                    re += hann[n] * (a * c - b * s); im += hann[n] * (a * s + b * c);
                }
                cube.push(((re / nc as f64) as f32, (im / nc as f64) as f32));
            }
        }
    }
    // the subject: the bin whose value varies most over time (static reflectors do not vary), past the antenna leakage (0.25 m)
    let bin_m = sample_rate_hz / ns as f64 * C / (2.0 * l.chirp_slope_hz_per_s);
    let first = (0.25 / bin_m).ceil() as usize;
    let moving = |k: usize| -> f64 {
        (0..rx).map(|r| {
            let at = |t: usize| cube[(t * rx + r) * ns + k];
            let (mr, mi) = (0..frames).fold((0.0, 0.0), |m, t| (m.0 + at(t).0 as f64 / frames as f64, m.1 + at(t).1 as f64 / frames as f64));
            (0..frames).map(|t| (at(t).0 as f64 - mr).powi(2) + (at(t).1 as f64 - mi).powi(2)).sum::<f64>()
        }).sum()
    };
    let bin = (first..ns).map(|k| (k, moving(k))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0).ok_or("no range bin beyond the leakage region")?;
    // phase steps, the receivers summed as phasors so their fixed phase offsets cancel
    let wavelength = C / carrier_hz;
    let mut phase = 0.0;
    let mut displacement_mm = vec![0.0];
    for t in 1..frames {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for r in 0..rx {
            let (a, b) = (cube[(t * rx + r) * ns + bin], cube[((t - 1) * rx + r) * ns + bin]);
            re += a.0 as f64 * b.0 as f64 + a.1 as f64 * b.1 as f64;
            im += a.1 as f64 * b.0 as f64 - a.0 as f64 * b.1 as f64;
        }
        phase += im.atan2(re);
        displacement_mm.push(phase * wavelength / (4.0 * std::f64::consts::PI) * 1000.0);
    }
    let fs = 1.0 / l.frame_period_s;
    let velocity: Vec<f64> = displacement_mm.windows(2).map(|w| w[1] - w[0]).collect();   // the difference lifts the pulse above breathing
    let breathing = windows(&displacement_mm, fs, 30.0, 5.0, 0.1, 0.6);
    let pulse = windows(&velocity, fs, 30.0, 5.0, 0.8, 2.5);
    Ok(serde_json::json!({
        "method": "range transform of chirp-averaged frames; most-varying bin; phase of frame-to-frame products; strongest line in 0.1–0.6 Hz (breathing) and 0.8–2.5 Hz (pulse, from the displacement difference), 30 s windows every 5 s",
        "frames": frames, "duration_s": frames as f64 * l.frame_period_s, "range_bin_m": bin_m, "subject_bin": bin, "subject_range_m": bin as f64 * bin_m,
        "breathing_per_min": median(breathing.iter().map(|w| w.1).collect()), "pulse_per_min": median(pulse.iter().map(|w| w.1).collect()),
        "breathing_windows": breathing, "pulse_windows": pulse, "displacement_mm": displacement_mm,
        "not_judged": "spectral rates only: no quality gate, so motion or breathing harmonics can take the pulse line" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_a_line() {
        let x: Vec<f64> = (0..3000).map(|i| (2.0 * std::f64::consts::PI * 0.25 * i as f64 / 100.0).sin() + 0.001 * i as f64).collect();
        assert!((peak_hz(&x, 100.0, 0.1, 0.6).unwrap() - 0.25).abs() < 0.01);
        assert!(peak_hz(&x[..500], 100.0, 0.1, 0.6).is_none());
    }
}
