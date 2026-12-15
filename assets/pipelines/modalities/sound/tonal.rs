//! Tonal contours (whistles, calls with a pitch): spectral peaks standing above each frequency bin's own background, linked frame to
//! frame. Energy detectors see clicks and miss these. The three thresholds are stated in the result; no species or call type is claimed.

use super::acoustics;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contour { pub start_s: f64, pub end_s: f64, pub low_hz: f64, pub high_hz: f64, pub points: Vec<(f64, f64)> }

pub const SNR_DB: f64 = 12.0;
pub const MIN_DURATION_S: f64 = 0.08;
/// Highest frequency change a contour may make between two frames, per second (Hz/s).
pub const MAX_SLOPE_HZ_PER_S: f64 = 100_000.0;

pub fn contours(x: &[f32], sample_rate_hz: u32) -> Vec<Contour> { contours_with(x, sample_rate_hz, SNR_DB, MIN_DURATION_S, None) }

/// The same with the two thresholds stated by the caller (calibration against annotated recordings sets them; the defaults above are only where it started).
/// `band_hz` limits where peaks are looked for (the frequencies the sound being sought can lie in); None = every bin up to Nyquist.
pub fn contours_with(x: &[f32], sample_rate_hz: u32, snr_db: f64, min_duration_s: f64, band_hz: Option<(f64, f64)>) -> Vec<Contour> {
    let sr = sample_rate_hz as f64;
    // a window of 5–11 ms: the power of two at or above 5 ms
    let n = ((0.005 * sr) as usize).next_power_of_two().max(256);
    let hop = n / 2;
    if x.len() < n * 4 { return Vec::new(); }
    let frames = (x.len() - n) / hop + 1;
    let bins = n / 2;
    let window: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).collect();
    let mut power = vec![0f32; frames * bins];
    let (mut re, mut im) = (vec![0f64; n], vec![0f64; n]);
    for f in 0..frames {
        for i in 0..n { re[i] = x[f * hop + i] as f64 * window[i]; im[i] = 0.0; }
        acoustics::fft(&mut re, &mut im);
        for k in 0..bins { power[f * bins + k] = (10.0 * (re[k] * re[k] + im[k] * im[k] + 1e-20).log10()) as f32; }
    }
    // each bin's background = its median over the whole recording (steady tones and hum are background)
    let background: Vec<f32> = (0..bins).map(|k| { let mut c: Vec<f32> = (0..frames).map(|f| power[f * bins + k]).collect(); let m = c.len() / 2; *c.select_nth_unstable_by(m, f32::total_cmp).1 }).collect();
    let bin_hz = sr / n as f64;
    let (lo_bin, hi_bin) = match band_hz { Some((lo, hi)) => (((lo / bin_hz).floor() as usize).max(2), ((hi / bin_hz).ceil() as usize).min(bins - 1)), None => (2, bins - 1) };
    let step_bins = ((MAX_SLOPE_HZ_PER_S * hop as f64 / sr) / bin_hz).ceil().max(1.0);
    struct Track { points: Vec<(usize, f64)>, last: usize }
    let (mut open, mut done): (Vec<Track>, Vec<Track>) = (Vec::new(), Vec::new());
    for f in 0..frames {
        let p = &power[f * bins..(f + 1) * bins];
        let above = |k: usize| (p[k] - background[k]) as f64;
        // local maxima that stand out, strongest first; a parabola through the three bins gives the frequency
        let mut peaks: Vec<(f64, f64)> = (lo_bin..hi_bin).filter(|&k| above(k) >= snr_db && p[k] > p[k - 1] && p[k] >= p[k + 1]).map(|k| {
            let (a, b, c) = (p[k - 1] as f64, p[k] as f64, p[k + 1] as f64);
            let d = if (a - 2.0 * b + c).abs() > 1e-9 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
            (k as f64 + d, above(k))
        }).collect();
        peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut taken = vec![false; open.len()];
        let mut fresh = Vec::new();
        for (k, _) in peaks {
            let nearest = open.iter().enumerate().filter(|(i, t)| !taken[*i] && (t.points.last().unwrap().1 - k).abs() <= step_bins).min_by(|a, b| (a.1.points.last().unwrap().1 - k).abs().total_cmp(&(b.1.points.last().unwrap().1 - k).abs())).map(|(i, _)| i);
            match nearest {
                Some(i) => { taken[i] = true; open[i].points.push((f, k)); open[i].last = f; }
                None => fresh.push(Track { points: vec![(f, k)], last: f }),
            }
        }
        // a contour may skip two frames (a click or a fade) before it is closed
        let mut i = 0;
        while i < open.len() { if f - open[i].last > 2 { done.push(open.swap_remove(i)); } else { i += 1; } }
        open.extend(fresh);
    }
    done.extend(open);
    let time = |f: usize| (f * hop + n / 2) as f64 / sr;
    let mut out: Vec<Contour> = done.into_iter().filter_map(|t| {
        let (a, b) = (time(t.points[0].0), time(t.last));
        // long enough, and present in most of its frames (chance peaks chained through gaps are not a tone)
        if b - a < min_duration_s || t.points.len() * 4 < (t.last - t.points[0].0 + 1) * 3 { return None; }
        let points: Vec<(f64, f64)> = t.points.iter().map(|&(f, k)| (time(f), k * bin_hz)).collect();
        let low_hz = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let high_hz = points.iter().map(|p| p.1).fold(0.0, f64::max);
        Some(Contour { start_s: a, end_s: b, low_hz, high_hz, points })
    }).collect();
    out.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sweep_in_noise_is_one_contour() {
        let sr = 48_000u32;
        let mut seed = 1u64;
        let x: Vec<f32> = (0..sr * 3).map(|i| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let noise = ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.05;
            let t = i as f64 / sr as f64;
            let tone = if (1.0..1.6).contains(&t) { (2.0 * std::f64::consts::PI * (8000.0 * t + 1500.0 * (t - 1.0) * (t - 1.0))).sin() * 0.2 } else { 0.0 };
            (tone + noise) as f32
        }).collect();
        let c = contours(&x, sr);
        assert_eq!(c.len(), 1, "{:?}", c.iter().map(|c| (c.start_s, c.end_s, c.low_hz)).collect::<Vec<_>>());
        assert!((c[0].start_s - 1.0).abs() < 0.03 && (c[0].end_s - 1.6).abs() < 0.03);
    }
}

/// HARMONIC PAIRS (2026-12-15): contour `i` is NOMINATED as a harmonic (an integer multiple k >= 2) of contour `j` when, over the time they share, the ratio of their frequencies sits at k.
/// DEFINITION: partials of one source lie at f_k = k f_0. The frames are aligned by TIME using the contours' own frame spacing (the median gap between a contour's consecutive points: no
/// resolution is assumed); the pair needs at least 3 aligned frames and at least half of the shorter contour; the MEDIAN ratio r must satisfy |r - k| <= TOL * k for k = round(r) >= 2, and every
/// aligned frame ratio must round to the same k. TOL = 3 % is the rule's stated nominating threshold: the relation is a NOMINATION (a judge confirms it: CALL_SITE_EXPANSION_REVIEW row 180).
pub const HARMONIC_TOL: f64 = 0.03;
pub fn harmonic_pairs(c: &[Contour]) -> Vec<(usize, usize, u32, f64, usize)> {
    let gap = |k: &Contour| -> f64 { let mut d: Vec<f64> = k.points.windows(2).map(|w| w[1].0 - w[0].0).filter(|x| *x > 0.0).collect(); d.sort_by(|a, b| a.total_cmp(b)); if d.is_empty() { f64::INFINITY } else { d[d.len() / 2] } };
    let at = |k: &Contour, t: f64, tol: f64| -> Option<f64> {
        let mut best: Option<(f64, f64)> = None;
        for &(pt, pf) in &k.points { let dt = (pt - t).abs(); if dt <= tol && best.map_or(true, |(b, _)| dt < b) { best = Some((dt, pf)); } }
        best.map(|b| b.1)
    };
    let mut out = Vec::new();
    for i in 0..c.len() { for j in 0..c.len() {
        if i == j { continue; }
        let (a, b) = (&c[i], &c[j]);                                    // a = the candidate harmonic, b = the candidate fundamental
        if a.low_hz <= b.high_hz * 1.5 && a.high_hz < b.low_hz * 1.5 { continue; }   // a lies wholly near or below b: cannot be its multiple
        let lo = a.start_s.max(b.start_s); let hi = a.end_s.min(b.end_s);
        if hi <= lo { continue; }
        let tol_t = gap(b).min(gap(a));
        if !tol_t.is_finite() { continue; }
        let mut ratios: Vec<f64> = Vec::new();
        for &(t, fa) in &a.points { if t < lo || t > hi { continue; } if let Some(fb) = at(b, t, tol_t) { if fb > 0.0 { ratios.push(fa / fb); } } }
        let shorter = a.points.len().min(b.points.len());
        if ratios.len() < 3 || ratios.len() * 2 < shorter { continue; }
        let mut sorted = ratios.clone(); sorted.sort_by(|x, y| x.total_cmp(y)); let r = sorted[sorted.len() / 2];
        let k = r.round(); if k < 2.0 || (r - k).abs() > HARMONIC_TOL * k { continue; }
        if ratios.iter().any(|x| x.round() != k) { continue; }
        out.push((i, j, k as u32, r, ratios.len()));
    } }
    out
}

#[cfg(test)]
mod harmonic_tests {
    use super::*;
    fn ctr(start: f64, end: f64, f: impl Fn(f64) -> f64) -> Contour { let pts: Vec<(f64, f64)> = (0..=((end - start) / 0.01).round() as usize).map(|n| { let t = start + n as f64 * 0.01; (t, f(t)) }).collect(); let lo = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min); let hi = pts.iter().map(|p| p.1).fold(0.0, f64::max); Contour { start_s: start, end_s: end, low_hz: lo, high_hz: hi, points: pts } }
    #[test] fn a_partial_at_twice_the_frequency_over_the_same_time_is_a_harmonic() {
        let f0 = ctr(1.0, 1.5, |t| 5000.0 + 2000.0 * (t - 1.0)); let f2 = ctr(1.0, 1.5, |t| 2.0 * (5000.0 + 2000.0 * (t - 1.0)));
        let p = harmonic_pairs(&[f0, f2]); assert_eq!(p.len(), 1); assert_eq!((p[0].0, p[0].1, p[0].2), (1, 0, 2));
    }
    #[test] fn a_ratio_of_one_and_a_half_is_not_a_harmonic() {
        let a = ctr(1.0, 1.5, |_| 6000.0); let b = ctr(1.0, 1.5, |_| 9000.0); assert!(harmonic_pairs(&[a, b]).is_empty());
    }
    #[test] fn contours_that_do_not_overlap_in_time_are_not_related() {
        let a = ctr(1.0, 1.4, |_| 5000.0); let b = ctr(2.0, 2.4, |_| 10000.0); assert!(harmonic_pairs(&[a, b]).is_empty());
    }
    #[test] fn a_third_partial_is_found_with_its_own_multiple() {
        let a = ctr(0.0, 0.5, |_| 4000.0); let b = ctr(0.0, 0.5, |_| 12000.0); let p = harmonic_pairs(&[a, b]); assert_eq!(p.len(), 1); assert_eq!(p[0].2, 3);
    }
}
