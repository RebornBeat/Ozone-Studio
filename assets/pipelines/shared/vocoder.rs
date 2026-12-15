//! Y1 — OWN VOCODER for the statistical-parametric renderer (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). From scratch: no third-party vocoder, code or weights.
//! ANALYSIS (5 ms frames, 16 kHz): F0 from `acoustics::f0_track` (10 ms hop, interpolated onto the 5 ms grid across voiced neighbours), spectral ENVELOPE = cepstrally smoothed log-magnitude (harmonics removed by liftering), sampled on a MEL grid
//! (`NMEL` points, 0–8 kHz) and compressed by a DCT-II to `NCEP` mel-cepstral coefficients (invertible: IDCT → log-mel points → interpolation back onto the linear FFT grid), plus `NBAND` band APERIODICITY values (1 − normalised autocorrelation at the pitch lag of each band-passed
//! frame; 1 for unvoiced frames).
//! SYNTHESIS: voiced excitation = a pulse at every pitch mark shaped by the MINIMUM-PHASE impulse response of the frame's envelope (cepstral folding) and scaled by √(1 − mean aperiodicity); the aperiodic part is noise whose spectrum follows the envelope (STFT overlap-add with random phase), scaled by
//! √(mean aperiodicity) (all noise when unvoiced). Per-frame gain comes from the c0 term. The vocoder is a tool for the renderer's models; its OWN gate is the round trip: `roundtrip_metrics` = mel-cepstral distortion (dB) between a signal and its analysis→synthesis→analysis, F0 error in cents, voicing agreement — a model is never trained on features of a vocoder that has not passed that gate.
use super::acoustics::{f0_track, fft, resample};

pub const SR: u32 = 16000;
pub const HOP: usize = 80;      // 5 ms
pub const WIN: usize = 512;     // 32 ms analysis window
pub const NFFT: usize = 1024;
pub const NMEL: usize = 64;
pub const NCEP: usize = 30;
pub const NBAND: usize = 5;

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub f0: f64,                 // Hz, 0 = unvoiced
    pub mcep: Vec<f64>,          // NCEP mel-cepstral coefficients (c0 = level)
    pub ap: [f64; NBAND],        // band aperiodicity 0..1
}

fn mel(f: f64) -> f64 { 2595.0 * (1.0 + f / 700.0).log10() }
fn inv_mel(m: f64) -> f64 { 700.0 * (10f64.powf(m / 2595.0) - 1.0) }
fn mel_grid() -> Vec<f64> { (0..NMEL).map(|i| inv_mel(mel(8000.0) * i as f64 / (NMEL - 1) as f64)).collect() }
fn ifft(re: &mut [f64], im: &mut [f64]) {
    for v in im.iter_mut() { *v = -*v; }
    fft(re, im);
    let n = re.len() as f64;
    for i in 0..re.len() { re[i] /= n; im[i] = -im[i] / n; }
}
fn hann(i: usize, n: usize) -> f64 { 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos() }

/// smoothed log-magnitude envelope of one windowed frame on the linear grid (NFFT/2+1 bins), natural log of the magnitude
fn log_envelope(frame: &[f32]) -> Vec<f64> {
    let (mut re, mut im) = (vec![0f64; NFFT], vec![0f64; NFFT]);
    for i in 0..frame.len().min(WIN) { re[i] = frame[i] as f64 * hann(i, WIN); }
    fft(&mut re, &mut im);
    let mut lm: Vec<f64> = (0..NFFT).map(|k| 0.5 * (re[k] * re[k] + im[k] * im[k] + 1e-12).ln()).collect();
    // cepstral smoothing: keep the first 60 quefrencies (removes harmonic structure for F0 >= ~100 Hz at 16 kHz)
    let (mut cr, mut ci) = (lm.clone(), vec![0f64; NFFT]);
    ifft(&mut cr, &mut ci);
    for q in 0..NFFT { if q > 60 && q < NFFT - 60 { cr[q] = 0.0; ci[q] = 0.0; } }
    fft(&mut cr, &mut ci);
    for k in 0..NFFT { lm[k] = cr[k]; }
    lm.truncate(NFFT / 2 + 1); lm
}
fn lin_to_mel_points(env: &[f64]) -> Vec<f64> {
    let bin = |f: f64| f / (SR as f64 / NFFT as f64);
    mel_grid().into_iter().map(|f| { let b = bin(f); let i = (b.floor() as usize).min(env.len() - 2); let fr = b - i as f64; env[i] * (1.0 - fr) + env[i + 1] * fr }).collect()
}
fn dct(points: &[f64]) -> Vec<f64> {
    (0..NCEP).map(|k| points.iter().enumerate().map(|(i, p)| p * (std::f64::consts::PI * k as f64 * (i as f64 + 0.5) / NMEL as f64).cos()).sum::<f64>() * if k == 0 { (1.0 / NMEL as f64).sqrt() } else { (2.0 / NMEL as f64).sqrt() }).collect()
}
fn idct(c: &[f64]) -> Vec<f64> {
    (0..NMEL).map(|i| c.iter().enumerate().map(|(k, ck)| ck * (std::f64::consts::PI * k as f64 * (i as f64 + 0.5) / NMEL as f64).cos() * if k == 0 { (1.0 / NMEL as f64).sqrt() } else { (2.0 / NMEL as f64).sqrt() }).sum::<f64>()).collect()
}
/// log envelope on the linear FFT grid reconstructed from mel-cepstra
fn envelope_from_mcep(c: &[f64]) -> Vec<f64> {
    let pts = idct(c); let grid = mel_grid(); let hz_per_bin = SR as f64 / NFFT as f64;
    (0..=NFFT / 2).map(|k| {
        let f = k as f64 * hz_per_bin; let j = grid.iter().position(|g| *g >= f).unwrap_or(NMEL - 1);
        if j == 0 { pts[0] } else { let (f0, f1) = (grid[j - 1], grid[j]); let t = ((f - f0) / (f1 - f0 + 1e-9)).clamp(0.0, 1.0); pts[j - 1] * (1.0 - t) + pts[j] * t }
    }).collect()
}
/// band aperiodicity of a frame at pitch lag `lag` samples: 1 − normalised autocorrelation of the band-passed frame (bands split 0–8 kHz equally)
fn aperiodicity(frame: &[f32], lag: usize) -> [f64; NBAND] {
    let mut ap = [1.0f64; NBAND];
    if lag < 20 || lag * 2 >= frame.len() { return ap; }
    let (mut re, mut im) = (vec![0f64; NFFT], vec![0f64; NFFT]);
    for i in 0..frame.len().min(WIN) { re[i] = frame[i] as f64 * hann(i, WIN); }
    fft(&mut re, &mut im);
    for b in 0..NBAND {
        let (lo, hi) = (b * (NFFT / 2) / NBAND, (b + 1) * (NFFT / 2) / NBAND);
        let (mut br, mut bi) = (vec![0f64; NFFT], vec![0f64; NFFT]);
        for k in lo..hi { let m = (NFFT - k) % NFFT; br[k] = re[k]; bi[k] = im[k]; br[m] = re[m]; bi[m] = im[m]; }
        ifft(&mut br, &mut bi);
        let x = &br[..WIN]; let e0: f64 = x.iter().map(|v| v * v).sum::<f64>() + 1e-12;
        let ac: f64 = x[..WIN - lag].iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f64>() / e0;
        ap[b] = (1.0 - ac.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    }
    ap
}

/// ANALYSIS of 16 kHz audio into 5 ms frames
pub fn analyze(x: &[f32], sr: u32) -> Vec<Frame> {
    let x16 = if sr == SR { x.to_vec() } else { resample(x, sr, SR) };
    if x16.len() < WIN { return vec![]; }
    let f0t = f0_track(&x16, SR); // 40 ms frames, hop 10 ms; frame j centred at 20 ms + 10 ms * j
    let f0_at = |t_ms: f64| -> f64 {
        let p = (t_ms - 20.0) / 10.0; if p < 0.0 || f0t.is_empty() { return 0.0; }
        let (i, fr) = (p.floor() as usize, p - p.floor()); let a = *f0t.get(i).unwrap_or(&0.0); let b = *f0t.get(i + 1).unwrap_or(&0.0);
        if a > 0.0 && b > 0.0 { a * (1.0 - fr) + b * fr } else if fr < 0.5 { a } else { b }
    };
    let mut out = Vec::new(); let mut st = 0usize;
    while st + WIN <= x16.len() {
        let t_ms = (st + WIN / 2) as f64 * 1000.0 / SR as f64; let f0 = f0_at(t_ms);
        let frame = &x16[st..st + WIN];
        let env = log_envelope(frame); let mcep = dct(&lin_to_mel_points(&env));
        let ap = if f0 > 0.0 { aperiodicity(frame, (SR as f64 / f0).round() as usize) } else { [1.0; NBAND] };
        out.push(Frame { f0, mcep, ap }); st += HOP;
    }
    out
}

/// minimum-phase impulse response (length `len`) of a log-magnitude envelope on the linear grid
fn min_phase_ir(log_env: &[f64], len: usize) -> Vec<f64> {
    let mut re = vec![0f64; NFFT]; let mut im = vec![0f64; NFFT];
    for k in 0..=NFFT / 2 { re[k] = log_env[k]; if k > 0 && k < NFFT / 2 { re[NFFT - k] = log_env[k]; } }
    ifft(&mut re, &mut im);                        // real cepstrum
    let mut c = vec![0f64; NFFT]; c[0] = re[0]; for n in 1..NFFT / 2 { c[n] = 2.0 * re[n]; } c[NFFT / 2] = re[NFFT / 2];
    let (mut cr, mut ci) = (c, vec![0f64; NFFT]);
    fft(&mut cr, &mut ci);                         // log spectrum with minimum phase
    let (mut er, mut ei): (Vec<f64>, Vec<f64>) = (0..NFFT).map(|k| { let m = cr[k].exp(); (m * ci[k].cos(), m * ci[k].sin()) }).unzip();
    ifft(&mut er, &mut ei);
    er.truncate(len); er
}
struct Rng(u64);
impl Rng { fn next(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0 } }

/// SYNTHESIS of frames (5 ms grid) to 16 kHz audio
pub fn synthesize(frames: &[Frame]) -> Vec<f32> {
    let n = frames.len() * HOP + WIN; let mut out = vec![0f64; n]; let mut rng = Rng(0x9E3779B97F4A7C15);
    // aperiodic part: STFT overlap-add noise shaped by each frame's envelope
    for (i, fr) in frames.iter().enumerate() {
        let apm = (fr.ap.iter().sum::<f64>() / NBAND as f64).clamp(0.0, 1.0); let g = if fr.f0 > 0.0 { apm.sqrt() } else { 1.0 };
        let env = envelope_from_mcep(&fr.mcep);
        let (mut re, mut im) = (vec![0f64; NFFT], vec![0f64; NFFT]);
        for k in 0..=NFFT / 2 { let m = env[k].exp(); let ph = std::f64::consts::PI * rng.next(); re[k] = m * ph.cos(); im[k] = m * ph.sin(); if k > 0 && k < NFFT / 2 { re[NFFT - k] = re[k]; im[NFFT - k] = -im[k]; } }
        im[0] = 0.0; im[NFFT / 2] = 0.0;
        ifft(&mut re, &mut im);
        let norm = (HOP as f64 / NFFT as f64).sqrt() * 2.0;
        for j in 0..WIN { let w = hann(j, WIN) * norm * g; if i * HOP + j < n { out[i * HOP + j] += re[j] * w / (WIN as f64 / HOP as f64 / 2.0).sqrt(); } }
    }
    // voiced part: minimum-phase pulses at pitch marks
    let mut t = 0.0f64;
    while (t as usize) + 1 < frames.len() * HOP {
        let i = ((t as usize) / HOP).min(frames.len() - 1); let fr = &frames[i];
        if fr.f0 > 0.0 {
            let apm = (fr.ap.iter().sum::<f64>() / NBAND as f64).clamp(0.0, 1.0); let g = (1.0 - apm).max(0.0).sqrt();
            let h = min_phase_ir(&envelope_from_mcep(&fr.mcep), 384); let scale = g * (SR as f64 / fr.f0).sqrt();
            let p = t as usize; for (k, v) in h.iter().enumerate() { if p + k < n { out[p + k] += v * scale; } }
            t += SR as f64 / fr.f0;
        } else { t += HOP as f64; }
    }
    let peak = out.iter().fold(0f64, |m, v| m.max(v.abs())).max(1e-9);
    out.iter().map(|v| (v / peak * 0.5) as f32).collect()
}

/// ROUND-TRIP gate: (mel-cepstral distortion dB between analysis of the input and of the resynthesis over frames voiced in both, F0 error in cents (voiced in both), share of frames with the same voicing)
pub fn roundtrip_metrics(x: &[f32], sr: u32) -> Option<(f64, f64, f64)> {
    let a = analyze(x, sr); if a.len() < 10 { return None; }
    let y = synthesize(&a); let b = analyze(&y, SR);
    let n = a.len().min(b.len()); if n < 10 { return None; }
    let (mut mcd, mut cnt, mut cents, mut cc, mut same) = (0.0, 0usize, 0.0, 0usize, 0usize);
    let k = 10.0 / std::f64::consts::LN_10 * (2.0f64).sqrt();
    for i in 0..n {
        if (a[i].f0 > 0.0) == (b[i].f0 > 0.0) { same += 1; }
        // c0 excluded (overall level is normalised away: the output is peak-normalised)
        let d: f64 = a[i].mcep.iter().zip(&b[i].mcep).skip(1).map(|(p, q)| (p - q).powi(2)).sum::<f64>();
        if a[i].f0 > 0.0 && b[i].f0 > 0.0 { mcd += k * d.sqrt(); cnt += 1; cents += (1200.0 * (b[i].f0 / a[i].f0).log2()).powi(2); cc += 1; }
    }
    if cnt == 0 { return None; }
    Some((mcd / cnt as f64, (cents / cc as f64).sqrt(), same as f64 / n as f64))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// a vowel-like signal: 120 Hz pulse train through two resonators (700 / 1200 Hz) — voiced, stationary
    fn vowel(sec: f64) -> Vec<f32> {
        let n = (SR as f64 * sec) as usize; let mut src = vec![0f64; n]; let p = (SR as f64 / 120.0) as usize; for i in (0..n).step_by(p) { src[i] = 1.0; }
        let res = |x: &[f64], f: f64, bw: f64| { let r = (-std::f64::consts::PI * bw / SR as f64).exp(); let th = 2.0 * std::f64::consts::PI * f / SR as f64; let (a1, a2) = (2.0 * r * th.cos(), -r * r); let mut y = vec![0f64; x.len()]; for i in 0..x.len() { y[i] = x[i] + a1 * if i >= 1 { y[i - 1] } else { 0.0 } + a2 * if i >= 2 { y[i - 2] } else { 0.0 }; } y };
        let y = res(&res(&src, 700.0, 90.0), 1200.0, 110.0); let pk = y.iter().fold(0f64, |m, v| m.max(v.abs())).max(1e-9); y.iter().map(|v| (v / pk * 0.5) as f32).collect()
    }
    #[test]
    fn analysis_finds_the_pitch_and_a_smooth_envelope() {
        let fr = analyze(&vowel(0.6), SR); assert!(fr.len() > 50);
        let mid = &fr[fr.len() / 2]; assert!((mid.f0 - 120.0).abs() < 4.0, "f0 {}", mid.f0); assert_eq!(mid.mcep.len(), NCEP);
        assert!(mid.ap.iter().all(|a| (0.0..=1.0).contains(a)));
    }
    #[test]
    fn mel_cepstrum_round_trips_through_the_envelope() {
        let env = log_envelope(&vowel(0.1)[..WIN]); let c = dct(&lin_to_mel_points(&env)); let back = envelope_from_mcep(&c);
        // compare in the 100 Hz–4 kHz region where the vowel has structure
        let (lo, hi) = (NFFT / 2 * 100 / 8000, NFFT / 2 * 4000 / 8000); let rms = ((lo..hi).map(|k| (env[k] - back[k]).powi(2)).sum::<f64>() / (hi - lo) as f64).sqrt();
        assert!(rms < 0.8, "log-envelope rms error {rms} (natural-log units)");
    }
    #[test]
    fn round_trip_gate_on_a_voiced_stationary_signal() {
        let (mcd, cents, same) = roundtrip_metrics(&vowel(0.8), SR).expect("metrics");
        assert!(mcd < 9.0, "mel-cepstral distortion {mcd} dB"); assert!(cents < 60.0, "F0 error {cents} cents"); assert!(same > 0.8, "voicing agreement {same}");
    }
}
