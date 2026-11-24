//! Shared acoustic MEASUREMENT (written 2026-11-24) — the native, on-engine version of the descriptors the Python study tools (tools/ears-mcp/corpus_baseline.py `sound_window_row`) measure,
//! so the sound/audio modality engines produce the same record fields the baseline / taxonomy uses (docs/SOUND_MODALITY_AUDIT_AND_NATIVE_PLAN_2026-11-24.md). Every descriptor is MEASURED from samples
//! or ABSENT (None) — never defaulted. Spec version `ACOUSTICS_SPEC` is recorded with every row so a baseline built by an older definition is recognisable (reproducibility).
//! Descriptors: level_dbfs, spectral_centroid_hz, spectral_flatness, spectral_tilt_db_oct (100 Hz–min(8 kHz, Nyquist) log-log slope), onset_rate_per_s, harmonic_ratio, f0_median_hz, f0_range_st
//! (F0 only where the normalised autocorrelation peak > 0.5 over lags 60–4000 Hz, searched AFTER the first zero crossing — the low-frequency-signal guard).

pub const ACOUSTICS_SPEC: &str = "acoustics-1 (2026-11-24)";

/// Mono f32 samples + sample rate.
pub struct Mono {
    pub x: Vec<f32>,
    pub sr: u32,
}

/// Parse a RIFF/WAVE file (PCM 8/16/24/32, IEEE float 32/64, EXTENSIBLE) and mix to mono. Non-WAV input is an ERROR naming the converter (ffmpeg tool call) — nothing is guessed.
pub fn parse_wav_mono(b: &[u8]) -> Result<Mono, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file: decode other formats with the ffmpeg tool call and pass the WAV".to_string());
    }
    let (mut pos, mut fmt, mut data): (usize, Option<(u16, u16, u32, u16)>, Option<&[u8]>) = (12, None, None);
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let sz = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = &b[pos + 8..(pos + 8 + sz).min(b.len())];
        if id == b"fmt " && body.len() >= 16 {
            let mut tag = u16::from_le_bytes([body[0], body[1]]);
            let ch = u16::from_le_bytes([body[2], body[3]]);
            let sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            let bits = u16::from_le_bytes([body[14], body[15]]);
            if tag == 0xFFFE && body.len() >= 26 {
                tag = u16::from_le_bytes([body[24], body[25]]);
            }
            fmt = Some((tag, ch, sr, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        pos += 8 + sz + (sz & 1);
    }
    let (tag, ch, sr, bits) = fmt.ok_or("WAV has no fmt chunk")?;
    let d = data.ok_or("WAV has no data chunk")?;
    if ch == 0 || sr == 0 {
        return Err("WAV fmt chunk is invalid (0 channels or 0 Hz)".to_string());
    }
    let bps = (bits / 8) as usize;
    if bps == 0 || !matches!((tag, bits), (1, 8) | (1, 16) | (1, 24) | (1, 32) | (3, 32) | (3, 64)) {
        return Err(format!("unsupported WAV encoding (format tag {tag}, {bits} bits)"));
    }
    let frames = d.len() / (bps * ch as usize);
    let mut x = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut acc = 0f64;
        for c in 0..ch as usize {
            let o = (f * ch as usize + c) * bps;
            let s = &d[o..o + bps];
            acc += match (tag, bits) {
                (1, 8) => (s[0] as f64 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0,
                (1, 24) => (((s[0] as i32) << 8 | (s[1] as i32) << 16 | (s[2] as i32) << 24) >> 8) as f64 / 8388608.0,
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2147483648.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
                _ => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
            };
        }
        x.push((acc / ch as f64) as f32);
    }
    Ok(Mono { x, sr })
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// One measured window. `None` = not measurable on this window (recorded as absent by the caller).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Descriptors {
    pub duration_s: f64,
    pub level_dbfs: f64,
    pub spectral_centroid_hz: Option<f64>,
    pub spectral_flatness: Option<f64>,
    pub spectral_tilt_db_oct: Option<f64>,
    pub onset_rate_per_s: Option<f64>,
    pub harmonic_ratio: Option<f64>,
    pub f0_median_hz: Option<f64>,
    pub f0_range_st: Option<f64>,
}

fn percentile(v: &mut Vec<f64>, p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = (p / 100.0) * (v.len() as f64 - 1.0);
    let (lo, hi) = (k.floor() as usize, k.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (k - lo as f64)
}

/// Measure one window of samples. Windows shorter than 0.1 s return only duration + level.
pub fn describe(x: &[f32], sr: u32) -> Descriptors {
    let n = x.len();
    let mut d = Descriptors { duration_s: n as f64 / sr as f64, ..Default::default() };
    let ms = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / n.max(1) as f64;
    d.level_dbfs = 20.0 * ms.sqrt().max(1e-9).log10();
    if n < (sr as usize) / 10 {
        return d;
    }
    // power spectrum of the whole window (Hann), zero-padded to a power of two
    let m = n.next_power_of_two();
    let (mut re, mut im) = (vec![0f64; m], vec![0f64; m]);
    for (i, v) in x.iter().enumerate() {
        re[i] = *v as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos());
    }
    fft(&mut re, &mut im);
    let half = m / 2;
    let p: Vec<f64> = (0..=half).map(|k| re[k] * re[k] + im[k] * im[k] + 1e-12).collect();
    let fq: Vec<f64> = (0..=half).map(|k| k as f64 * sr as f64 / m as f64).collect();
    let tot: f64 = p.iter().sum();
    d.spectral_centroid_hz = Some(fq.iter().zip(&p).map(|(f, q)| f * q).sum::<f64>() / tot);
    d.spectral_flatness = Some((p.iter().map(|q| q.ln()).sum::<f64>() / p.len() as f64).exp() / (tot / p.len() as f64));
    let hi = 8000f64.min(sr as f64 / 2.0 - 1.0);
    let sel: Vec<usize> = (0..fq.len()).filter(|&k| fq[k] >= 100.0 && fq[k] <= hi).collect();
    if sel.len() > 4 {
        let (xs, ys): (Vec<f64>, Vec<f64>) = (sel.iter().map(|&k| fq[k].log2()).collect(), sel.iter().map(|&k| 10.0 * p[k].log10()).collect());
        let (mx, my) = (xs.iter().sum::<f64>() / xs.len() as f64, ys.iter().sum::<f64>() / ys.len() as f64);
        let (sxy, sxx): (f64, f64) = xs.iter().zip(&ys).fold((0.0, 0.0), |a, (x, y)| (a.0 + (x - mx) * (y - my), a.1 + (x - mx) * (x - mx)));
        if sxx > 0.0 {
            d.spectral_tilt_db_oct = Some(sxy / sxx);
        }
    }
    // frames 40 ms / hop 10 ms
    let (size, hop) = ((0.040 * sr as f64) as usize, (0.010 * sr as f64) as usize);
    if n < size + hop {
        return d;
    }
    let frames: Vec<&[f32]> = (0..=(n - size) / hop).map(|i| &x[i * hop..i * hop + size]).collect();
    let env: Vec<f64> = frames.iter().map(|f| (f.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / size as f64).sqrt()).collect();
    if env.len() > 4 {
        let diff: Vec<f64> = env.windows(2).map(|w| w[1] - w[0]).collect();
        let mut ad: Vec<f64> = diff.iter().map(|v| v.abs()).collect();
        let thr = percentile(&mut ad, 90.0);
        d.onset_rate_per_s = Some(diff.iter().filter(|v| **v > thr && **v > 0.0).count() as f64 / d.duration_s);
    }
    let (lo, hi_lag) = (((sr / 4000) as usize).max(2), (sr / 60) as usize);
    let stride = (frames.len() / 120).max(1);
    let (mut f0s, mut hs): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for f in frames.iter().step_by(stride) {
        let mean = f.iter().map(|v| *v as f64).sum::<f64>() / size as f64;
        let g: Vec<f64> = f.iter().map(|v| *v as f64 - mean).collect();
        let e0: f64 = g.iter().map(|v| v * v).sum();
        if e0 < 1e-8 * size as f64 || hi_lag >= size {
            continue;
        }
        let ac: Vec<f64> = (0..=hi_lag).map(|l| g[..size - l].iter().zip(&g[l..]).map(|(a, b)| a * b).sum::<f64>() / (e0 + 1e-12)).collect();
        let Some(neg) = (lo..=hi_lag).find(|&l| ac[l] < 0.0) else { continue };
        if hi_lag + 1 - neg < 3 {
            continue;
        }
        let (mut k, mut best) = (neg, f64::MIN);
        for l in neg..=hi_lag {
            if ac[l] > best {
                best = ac[l];
                k = l;
            }
        }
        hs.push(best);
        if best > 0.5 {
            f0s.push(sr as f64 / k as f64);
        }
    }
    if !hs.is_empty() {
        d.harmonic_ratio = Some(percentile(&mut hs, 50.0));
    }
    if f0s.len() >= 8 {
        let med = percentile(&mut f0s.clone(), 50.0);
        d.f0_median_hz = Some(med);
        d.f0_range_st = Some(12.0 * (percentile(&mut f0s.clone(), 90.0) / percentile(&mut f0s, 10.0)).log2());
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(f: f64, sr: u32, s: f64) -> Vec<f32> {
        (0..(sr as f64 * s) as usize).map(|i| (0.5 * (2.0 * std::f64::consts::PI * f * i as f64 / sr as f64).sin()) as f32).collect()
    }
    #[test]
    fn sine_is_tonal_with_right_f0_and_centroid() {
        let d = describe(&sine(220.0, 16000, 2.0), 16000);
        assert!((d.level_dbfs - -9.03).abs() < 0.2, "{}", d.level_dbfs);
        assert!((d.spectral_centroid_hz.unwrap() - 220.0).abs() < 15.0);
        assert!((d.f0_median_hz.unwrap() - 220.0).abs() < 6.0, "{:?}", d.f0_median_hz);
        assert!(d.harmonic_ratio.unwrap() > 0.8); // biased autocorrelation (same definition as the Python tool): a pure tone peaks at (size-lag)/size, not 1
        assert!(d.spectral_flatness.unwrap() < 0.05);
    }
    #[test]
    fn noise_is_flat_and_has_no_f0() {
        let mut s = 12345u64;
        let x: Vec<f32> = (0..32000).map(|_| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) as f32 / 1073741824.0) - 1.0 }).collect();
        let d = describe(&x, 16000);
        assert!(d.spectral_flatness.unwrap() > 0.5, "{:?}", d.spectral_flatness);
        assert!(d.f0_median_hz.is_none());
        assert!(d.harmonic_ratio.unwrap() < 0.5);
    }
    #[test]
    fn short_window_gives_only_level() {
        let d = describe(&sine(220.0, 16000, 0.05), 16000);
        assert!(d.spectral_centroid_hz.is_none() && d.f0_median_hz.is_none());
    }
    #[test]
    fn non_wav_is_an_error() {
        assert!(parse_wav_mono(b"ID3\x04\0\0\0\0\0\0notwav").is_err());
    }
}
