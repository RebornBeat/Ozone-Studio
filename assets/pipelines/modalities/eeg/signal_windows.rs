//! NATIVE MULTICHANNEL WINDOW ANALYSIS (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — a faithful PORT of the graph tool's signal
//! extractor (`tools/graph-mcp/extractors/sigseries.py`, kept as sigseries_legacy.py for comparison) so the measurement is native and the
//! extractor only maps. Works on any multichannel time series (EEG, IMU, haptic …): it needs only channels + a STATED sample rate.
//! Per channel: mean, standard deviation, `flat` (sd < 1e-9), `saturated_share` (share of samples with |x| >= 0.999 × max|x|; 1.0 when flat).
//! Per window of `window_s` seconds (the legacy used 1 s; every whole window, no cap; a trailing partial window is reported, not measured):
//! mean power per channel (mean of squares, no mean removal — as the legacy), and for each band (given by the caller; the extractor passes
//! the legacy definitions) the channel with the LARGEST band power: Hann window (numpy `hanning`: 0.5 − 0.5 cos(2πn/(N−1))), direct DFT of
//! exactly the bins inside the band (any window length; the legacy's rfft bins), power = Σ|X|². A band is analysed only when its upper edge is
//! below Nyquist (legacy rule). Channel pairs: Pearson r of the per-window power series (needs >= 3 windows, both series non-constant); pairs
//! with |r| >= `min_abs_r` are returned (legacy RULE 0.5, a nomination threshold, stated) — every such pair, no cap.
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WindowBand { pub name: String, pub low_hz: f64, pub high_hz: f64 }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChannelStats { pub name: String, pub mean: f64, pub std: f64, pub flat: bool, pub saturated_share: f64 }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BandPeak { pub band: String, pub channel: usize, pub power: f64 }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SignalWindow { pub index: usize, pub start_s: f64, pub end_s: f64, pub channel_power: Vec<f64>, pub mean_power: f64, pub band_peaks: Vec<BandPeak> }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChannelCorrelation {
    pub a: usize, pub b: usize, pub r: f64,
    /// E10 §A 60 (2026-12-01): |r| >= the threshold only NOMINATES "these channels are functionally related"; the judgement site's verdict
    /// record is attached when the caller asked for judgement (absent = an unjudged nomination).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judgement: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SignalWindowsResult {
    pub sample_rate: f64, pub window_s: f64, pub channels: Vec<ChannelStats>, pub bands_analysed: Vec<WindowBand>,
    pub windows: Vec<SignalWindow>, pub correlations: Vec<ChannelCorrelation>, pub trailing_samples_not_windowed: usize, pub rules: String,
    /// 2026-11-30 (L6): samples per channel, so a caller that passed a FILE (native .npz read) knows the recording length without reading it itself
    #[serde(default)]
    pub samples: usize,
}

fn pearson(a: &[f64], b: &[f64]) -> Option<f64> {
    let n = a.len() as f64; if n < 2.0 { return None; }
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..a.len() { num += (a[i] - ma) * (b[i] - mb); da += (a[i] - ma).powi(2); db += (b[i] - mb).powi(2); }
    if da <= 0.0 || db <= 0.0 { None } else { Some(num / (da.sqrt() * db.sqrt())) }
}

pub fn signal_windows(channels: &[(String, Vec<f64>)], fs: f64, window_s: f64, bands: &[WindowBand], min_abs_r: f64) -> Result<SignalWindowsResult, String> {
    if !(fs > 0.0) { return Err("a positive sample_rate is required (none is assumed)".into()); }
    if channels.is_empty() { return Err("no channels".into()); }
    let n = channels.iter().map(|c| c.1.len()).min().unwrap_or(0);
    let wlen = ((window_s * fs) as usize).max(1);
    let nw = (n / wlen).max(if n > 0 { 1 } else { 0 });
    let stats: Vec<ChannelStats> = channels.iter().map(|(name, x)| {
        let m = x.len() as f64; let mean = if m > 0.0 { x.iter().sum::<f64>() / m } else { 0.0 };
        let std = if m > 0.0 { (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / m).sqrt() } else { 0.0 };
        let mx = x.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        let sat = if std > 1e-9 { x.iter().filter(|v| v.abs() >= mx * 0.999).count() as f64 / m } else { 1.0 };
        ChannelStats { name: name.clone(), mean, std, flat: std < 1e-9, saturated_share: sat }
    }).collect();
    let used: Vec<WindowBand> = bands.iter().filter(|b| b.high_hz < fs / 2.0).cloned().collect();
    let mut windows = Vec::with_capacity(nw);
    let mut power = vec![vec![0.0f64; nw]; channels.len()];
    for w in 0..nw {
        let (a, b) = (w * wlen, ((w + 1) * wlen).min(n));
        let seg_len = b - a;
        let cp: Vec<f64> = channels.iter().map(|(_, x)| if seg_len > 0 { x[a..b].iter().map(|v| v * v).sum::<f64>() / seg_len as f64 } else { 0.0 }).collect();
        for (c, p) in cp.iter().enumerate() { power[c][w] = *p; }
        let mut peaks = Vec::new();
        if seg_len >= 8 {
            let hann: Vec<f64> = (0..seg_len).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (seg_len as f64 - 1.0)).cos()).collect();
            for band in &used {
                // rfft bins k = 0..=N/2 with f_k = k fs / N inside [low, high)
                let ks: Vec<usize> = (0..=seg_len / 2).filter(|&k| { let f = k as f64 * fs / seg_len as f64; f >= band.low_hz && f < band.high_hz }).collect();
                if ks.is_empty() { continue; }
                let mut best: Option<(usize, f64)> = None;
                for (c, (_, x)) in channels.iter().enumerate() {
                    let seg = &x[a..b];
                    let mut bp = 0.0;
                    for &k in &ks {
                        let (mut re, mut im) = (0.0f64, 0.0f64); let ang = -2.0 * std::f64::consts::PI * k as f64 / seg_len as f64;
                        for (i, v) in seg.iter().enumerate() { let t = ang * i as f64; let s = v * hann[i]; re += s * t.cos(); im += s * t.sin(); }
                        bp += re * re + im * im;
                    }
                    if best.map(|(_, p)| bp > p).unwrap_or(true) { best = Some((c, bp)); }
                }
                if let Some((c, p)) = best { if p > 0.0 { peaks.push(BandPeak { band: band.name.clone(), channel: c, power: p }); } }
            }
        }
        let mean_power = cp.iter().sum::<f64>() / cp.len() as f64;
        windows.push(SignalWindow { index: w, start_s: a as f64 / fs, end_s: b as f64 / fs, channel_power: cp, mean_power, band_peaks: peaks });
    }
    let mut correlations = Vec::new();
    if nw >= 3 {
        for i in 0..channels.len() { for j in (i + 1)..channels.len() {
            if let Some(r) = pearson(&power[i], &power[j]) { if r.abs() >= min_abs_r { correlations.push(ChannelCorrelation { a: i, b: j, r, judgement: None }); } }
        } }
        correlations.sort_by(|x, y| y.r.abs().partial_cmp(&x.r.abs()).unwrap_or(std::cmp::Ordering::Equal));
    }
    Ok(SignalWindowsResult { samples: channels.first().map(|c| c.1.len()).unwrap_or(0), sample_rate: fs, window_s, channels: stats, bands_analysed: used, windows, correlations,
        trailing_samples_not_windowed: n.saturating_sub(nw * wlen).min(n),
        rules: format!("band peak = channel with the largest Hann-windowed DFT band power per window; correlations = Pearson r of per-window power with |r| >= {min_abs_r} (nomination RULE)") })
}
