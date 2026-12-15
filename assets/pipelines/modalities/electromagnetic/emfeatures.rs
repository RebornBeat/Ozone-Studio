//! MEASURED PROPERTIES OF ONE DETECTED SIGNAL (2026-12-14). The detector finds a signal as a run of spectral bins above the median of one block-long periodogram; that
//! says where it is, not what it does over time. Here the band is isolated (FFT, keep the band's bins, inverse FFT) and measured:
//!   duration_sec     first to last moment the band's smoothed power is within 10 dB of its strongest (smoothing window = one inverse-bandwidth)
//!   spectral_flatness  geometric / arithmetic mean of the band's periodogram bins (1 = noise-like, 0 = a line)
//!   am_index         (p99 - p1) / (p99 + p1) of the smoothed envelope: the modulation depth m of an AM signal
//!   fm_deviation_hz  (p99 - p1) / 2 of the smoothed instantaneous frequency: the peak deviation of an FM signal
//! Percentiles (not max / min) keep one noise sample from setting the value. Each is None when the block is too short to state it.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measures { pub duration_sec: Option<f64>, pub spectral_flatness: Option<f32>, pub am_index: Option<f32>, pub fm_deviation_hz: Option<f64> }

fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j |= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= n {
        let angle = (if inverse { 2.0 } else { -2.0 }) * std::f64::consts::PI / size as f64;
        for start in (0..n).step_by(size) { for k in 0..size / 2 {
            let (c, s) = ((angle * k as f64).cos(), (angle * k as f64).sin());
            let (a, b) = (start + k, start + k + size / 2);
            let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
            re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti;
        } }
        size <<= 1;
    }
    if inverse { for k in 0..n { re[k] /= n as f64; im[k] /= n as f64; } }
}

fn smooth(v: &[f64], w: usize) -> Vec<f64> {
    let w = w.clamp(1, v.len().max(1));
    let mut c = vec![0.0; v.len() + 1];
    for (i, x) in v.iter().enumerate() { c[i + 1] = c[i] + x; }
    (0..v.len() + 1 - w).map(|i| (c[i + w] - c[i]) / w as f64).collect()
}

fn percentile(v: &[f64], p: f64) -> f64 { let mut s = v.to_vec(); s.sort_by(f64::total_cmp); s[((s.len() - 1) as f64 * p).round() as usize] }

/// The block transformed once (zero-padded to a power of two, no window): every signal of the block is then cut out of it.
pub struct Block { re: Vec<f64>, im: Vec<f64>, len: usize }

impl Block {
    pub fn new(iq: &[(f32, f32)]) -> Block {
        let n = iq.len().next_power_of_two().max(2);
        let (mut re, mut im) = (vec![0.0; n], vec![0.0; n]);
        for (k, &(i, q)) in iq.iter().enumerate() { re[k] = i as f64; im[k] = q as f64; }
        fft(&mut re, &mut im, false);
        Block { re, im, len: iq.len() }
    }
}

/// `psd_db` is the block's periodogram (length = the padded FFT size n); the band is bins `start..end` of it. Only the band's own bins are inverse-transformed, into an
/// array just large enough for them: that is the band alone, shifted to baseband and decimated by n / m, so the cost follows the band and not the block.
pub fn measure(block: &Block, rate: f64, psd_db: &[f32], start: usize, end: usize) -> Measures {
    let n = psd_db.len();
    let mut m = Measures::default();
    if end <= start || end > n || n != block.re.len() || block.len < 16 || !(rate > 0.0) { return m; }
    let p: Vec<f64> = psd_db[start..end].iter().map(|d| 10f64.powf(*d as f64 / 10.0)).collect();
    let mean = p.iter().sum::<f64>() / p.len() as f64;
    if mean > 0.0 && p.iter().all(|x| *x > 0.0) { m.spectral_flatness = Some(((p.iter().map(|x| x.ln()).sum::<f64>() / p.len() as f64).exp() / mean) as f32); }
    let bins = end - start;
    // at least twice the band in sample rate: a phase step between samples is only readable well inside Nyquist
    let size = (bins * 2).next_power_of_two().min(n).max(2);
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    for k in 0..bins { re[k] = block.re[start + k]; im[k] = block.im[start + k]; }
    fft(&mut re, &mut im, true);
    // samples that carry the block (the rest is the zero padding): len * size / n of them, each 1 / decimated_rate apart
    let valid = ((block.len as f64 * size as f64 / n as f64).floor() as usize).clamp(1, size);
    let dec_rate = rate * size as f64 / n as f64;
    if valid < 16 { return m; }
    let bandwidth = bins as f64 * rate / n as f64;
    let w = ((dec_rate / bandwidth).round() as usize).clamp(1, valid / 4);
    let power: Vec<f64> = (0..valid).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
    let sp = smooth(&power, w);
    let top = sp.iter().cloned().fold(0.0, f64::max);
    if top > 0.0 {
        let active: Vec<usize> = sp.iter().enumerate().filter(|(_, x)| **x >= 0.1 * top).map(|(i, _)| i).collect();
        if let (Some(a), Some(b)) = (active.first(), active.last()) { m.duration_sec = Some((b - a + w) as f64 / dec_rate); }
        let env = smooth(&power.iter().map(|x| x.sqrt()).collect::<Vec<_>>(), w);
        let (hi, lo) = (percentile(&env, 0.99), percentile(&env, 0.01));
        if hi + lo > 0.0 { m.am_index = Some(((hi - lo) / (hi + lo)) as f32); }
        let inst: Vec<f64> = (0..valid - 1).filter(|k| power[*k] >= 0.1 * top && power[*k + 1] >= 0.1 * top)
            .map(|k| (re[k + 1] * im[k] * -1.0 + im[k + 1] * re[k]).atan2(re[k + 1] * re[k] + im[k + 1] * im[k]) * dec_rate / std::f64::consts::TAU).collect();
        if inst.len() > 2 * w { let s = smooth(&inst, w); m.fm_deviation_hz = Some((percentile(&s, 0.99) - percentile(&s, 0.01)) / 2.0); }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn psd(iq: &[(f32, f32)]) -> Vec<f32> { super::super::periodogram_db(iq) }
    fn band_of(p: &[f32], centre: usize, half: usize) -> (usize, usize) { (centre - half, centre + half + 1) }
    #[test]
    fn am_depth_fm_deviation_and_duration_are_recovered() {
        let rate = 48_000.0; let n = 8192usize; let tau = std::f64::consts::TAU;
        // AM: carrier 6 kHz, 100 Hz modulation, depth 0.5
        let am: Vec<(f32, f32)> = (0..n).map(|k| { let t = k as f64 / rate; let a = 1.0 + 0.5 * (tau * 100.0 * t).cos(); ((a * (tau * 6000.0 * t).cos()) as f32, (a * (tau * 6000.0 * t).sin()) as f32) }).collect();
        let p = psd(&am); let c = (6000.0 / rate * n as f64) as usize; let (s, e) = band_of(&p, c, 40);
        let m = measure(&Block::new(&am), rate, &p, s, e);
        assert!((m.am_index.unwrap() - 0.5).abs() < 0.06, "am {:?}", m.am_index);
        assert!(m.duration_sec.unwrap() > 0.9 * n as f64 / rate);
        // FM: carrier 6 kHz, 100 Hz modulation, 500 Hz peak deviation
        let fm: Vec<(f32, f32)> = (0..n).map(|k| { let t = k as f64 / rate; let ph = tau * 6000.0 * t + (500.0 / 100.0) * (tau * 100.0 * t).sin(); (ph.cos() as f32, ph.sin() as f32) }).collect();
        let p = psd(&fm); let (s, e) = band_of(&p, c, 120);
        let m = measure(&Block::new(&fm), rate, &p, s, e);
        assert!((m.fm_deviation_hz.unwrap() - 500.0).abs() < 75.0, "fm {:?}", m.fm_deviation_hz);
        // a tone present for the first half only
        let half: Vec<(f32, f32)> = (0..n).map(|k| if k < n / 2 { let t = k as f64 / rate; ((tau * 6000.0 * t).cos() as f32, (tau * 6000.0 * t).sin() as f32) } else { (0.0, 0.0) }).collect();
        let p = psd(&half); let (s, e) = band_of(&p, c, 40);
        let m = measure(&Block::new(&half), rate, &p, s, e);
        let d = m.duration_sec.unwrap() / (n as f64 / rate);
        assert!(d > 0.4 && d < 0.65, "duration fraction {d}");
    }
    #[test]
    fn a_line_is_not_flat_and_noise_is() {
        let rate = 48_000.0; let n = 4096usize;
        let tone: Vec<(f32, f32)> = (0..n).map(|k| { let t = k as f64 / rate; ((std::f64::consts::TAU * 6000.0 * t).cos() as f32, (std::f64::consts::TAU * 6000.0 * t).sin() as f32) }).collect();
        let mut x = 12345u64; let mut r = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 20001) as f32 / 10000.0 - 1.0 };
        let noise: Vec<(f32, f32)> = (0..n).map(|_| (r(), r())).collect();
        let (pt, pn) = (psd(&tone), psd(&noise));
        let c = (6000.0 / rate * n as f64) as usize;
        let ft = measure(&Block::new(&tone), rate, &pt, c - 30, c + 31).spectral_flatness.unwrap();
        let fnz = measure(&Block::new(&noise), rate, &pn, 100, 600).spectral_flatness.unwrap();
        assert!(ft < 0.2 && fnz > 0.5, "tone {ft} noise {fnz}");
    }
}
