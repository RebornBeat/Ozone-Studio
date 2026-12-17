//! BCI file analysis (2026-12-16): `Analyze` over an EEG recording with markers, native, no model and nothing invented.
//!
//! Reads EDF / EDF+ / BDF and GDF with the EEG crate's own readers (`../eeg/edf.rs`, `../eeg/gdf.rs`, included by path), takes the trial markers the file STATES
//! (EDF+ annotations with their durations, GDF events with the event codes of the GDF 2.x event table, or the edges of a named status channel), cuts one epoch
//! per cue, and MEASURES per channel the mean power spectral density integrated over the mu / alpha band (8-12 Hz), the beta band (13-30 Hz) and, when the
//! sampling rate reaches it, the high-gamma band (70-110 Hz). With `decode`, each labelled epoch is decoded by a decoder trained on all OTHER labelled epochs
//! (leave-one-out), so the accuracy is never measured on trials the decoder has seen.
//!
//! CSP (`csp.rs`, 2026-12-17) is computed when exactly two classes are stated: decoding accuracy with the filters refitted inside every leave-one-out fold, and the all-trials filters and features for the graph.
//! What is NOT done, and is said in the notes: ERSP without a stated baseline (the baseline window is a protocol fact the file does not state), and any trial window the file or the caller does not state (a cue that cannot be bounded is skipped, listed, never padded).
use crate::{brainvision, edf, gdf};
use crate::{BCIAnalysisResult, BCIFileFormat, BCIParadigm, MotorImageryEpoch, MotorImageryFeatures};
use std::collections::HashMap;

pub enum Source { Edf(edf::Edf), Gdf(gdf::Gdf), Bv(brainvision::Bv) }

pub struct Rec {
    pub src: Source,
    /// indices into the reader's per-signal vectors that are DATA signals (EDF+ annotation signals are not)
    pub data_idx: Vec<usize>,
    pub labels: Vec<String>,
    pub fs: Vec<f64>,
    pub duration_s: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Marker { pub onset_s: f64, pub duration_s: Option<f64>, pub text: String, pub code: Option<u16>, /** true only for a GDF event: its code is then a code of the GDF 2.x event table */ pub gdf_table: bool }

pub fn open(path: &str, format: &BCIFileFormat) -> Result<Rec, String> {
    // BrainVision names itself by its header file, whatever format the caller wrote
    if path.to_lowercase().ends_with(".vhdr") {
        let b = brainvision::open(path)?;
        let data_idx: Vec<usize> = (0..b.channels.len()).collect();
        let labels = b.channels.iter().map(|c| c.name.clone()).collect();
        let fs = vec![b.fs; b.channels.len()];
        let (duration_s, notes) = (b.duration_s(), b.notes.clone());
        return Ok(Rec { src: Source::Bv(b), data_idx, labels, fs, duration_s, notes });
    }
    match format {
        BCIFileFormat::EDF | BCIFileFormat::BDF => {
            let e = edf::open(path)?;
            let data_idx: Vec<usize> = (0..e.signals.len()).filter(|&i| !e.signals[i].is_annotation).collect();
            let labels = data_idx.iter().map(|&i| e.signals[i].label.clone()).collect();
            let fs = data_idx.iter().map(|&i| e.signals[i].fs).collect();
            let (duration_s, notes) = (e.duration_s(), e.notes.clone());
            Ok(Rec { src: Source::Edf(e), data_idx, labels, fs, duration_s, notes })
        }
        BCIFileFormat::GDF => {
            let g = gdf::open(path)?;
            let data_idx: Vec<usize> = (0..g.signals.len()).collect();
            let labels = g.signals.iter().map(|s| s.label.clone()).collect();
            let fs = g.signals.iter().map(|s| s.fs).collect();
            let (duration_s, notes) = (g.duration_s(), g.notes.clone());
            Ok(Rec { src: Source::Gdf(g), data_idx, labels, fs, duration_s, notes })
        }
        other => Err(format!("{other:?}: BCI Analyze reads EDF, BDF and GDF natively; this format is not read and nothing is guessed about it")),
    }
}

impl Rec {
    /// Physical samples of every DATA channel for [t0, t1) s, trimmed to the exact sample range of each channel.
    pub fn span(&self, t0: f64, t1: f64) -> Result<Vec<Vec<f64>>, String> {
        match &self.src {
            Source::Edf(e) => { let all = e.read_span(t0, t1)?; Ok(self.data_idx.iter().map(|&i| all[i].clone()).collect()) }
            Source::Bv(b) => b.read_span((t0.max(0.0) * b.fs).floor() as u64, (t1.max(0.0) * b.fs).floor() as u64),
            Source::Gdf(g) => {
                let all = g.read_span(t0, t1)?;
                let base = (t0 / g.record_s).floor().max(0.0) * g.record_s;
                Ok(all.into_iter().zip(&g.signals).map(|(v, s)| { let a = (((t0 - base) * s.fs).floor().max(0.0) as usize).min(v.len()); let b = (((t1 - base) * s.fs).floor().max(0.0) as usize).min(v.len()); v[a..b.max(a)].to_vec() }).collect())
            }
        }
    }

    /// The markers the file states. EDF+: its annotations; GDF: its event table; otherwise, when `marker_channel` names a data channel, every change of that channel to a non-zero value.
    pub fn markers(&self, marker_channel: &str) -> Result<(Vec<Marker>, Vec<String>), String> {
        let mut notes = Vec::new();
        let mut out: Vec<Marker> = match &self.src {
            Source::Edf(e) => e.annotations()?.into_iter().filter(|(_, _, t)| !t.trim().is_empty()).map(|(on, d, t)| Marker { onset_s: on, duration_s: d, text: t, code: None, gdf_table: false }).collect(),
            Source::Bv(b) => b.markers.iter().filter(|m| !m.kind.eq_ignore_ascii_case("New Segment")).map(|m| Marker { onset_s: m.position.saturating_sub(1) as f64 / b.fs, duration_s: (m.size > 1).then(|| m.size as f64 / b.fs), text: if m.description.trim().is_empty() { m.kind.clone() } else { m.description.trim().to_string() }, code: None, gdf_table: false }).collect(),
            Source::Gdf(g) => g.events.iter().map(|(on, ty, _ch, d)| Marker { onset_s: *on, duration_s: *d, text: gdf_event_name(*ty), code: Some(*ty), gdf_table: true }).collect(),
        };
        if out.is_empty() {
            if let Some(ci) = self.labels.iter().position(|l| l.eq_ignore_ascii_case(marker_channel)) {
                let x = self.span(0.0, self.duration_s)?;
                let (v, fs) = (&x[ci], self.fs[ci]);
                let mut prev = 0i64;
                for (i, s) in v.iter().enumerate() { let c = s.round() as i64; if c != prev && c != 0 { out.push(Marker { onset_s: i as f64 / fs, duration_s: None, text: format!("channel {marker_channel} = {c}"), code: u16::try_from(c).ok(), gdf_table: false }); } prev = c; }
                notes.push(format!("no annotations or events in the file: markers are the {} change(s) of channel {marker_channel} to a non-zero value", out.len()));
            } else { notes.push(format!("the file states no markers and no data channel is named {marker_channel:?}")); }
        }
        out.sort_by(|a, b| a.onset_s.partial_cmp(&b.onset_s).unwrap_or(std::cmp::Ordering::Equal));
        Ok((out, notes))
    }
}

/// GDF 2.x event table names (BioSig `eventcodes`), only the codes whose meaning the table fixes; any other code is named by its number.
pub fn gdf_event_name(code: u16) -> String {
    match code {
        768 => "start of trial", 769 => "cue onset left (class 1)", 770 => "cue onset right (class 2)", 771 => "cue onset foot (class 3)", 772 => "cue onset tongue (class 4)",
        783 => "cue unknown", 1023 => "rejected trial", 276 => "idle EEG (eyes open)", 277 => "idle EEG (eyes closed)", 32766 => "start of a new run",
        n => return format!("event {n}"),
    }.to_string()
}

/// Is this marker a trial cue, and what class does it state? `Some(Some(label))` = labelled cue, `Some(None)` = a cue whose class is withheld (GDF 783), `None` = not a cue.
/// GDF event table: codes 769-772 and 783. Anything else: a marker whose text (or status-channel code) is in `cue_labels` when the caller stated them, else an EDF+ annotation with a stated DURATION (a task period).
pub fn cue_of(m: &Marker, cue_labels: &[String]) -> Option<Option<String>> {
    if m.gdf_table {
        let Some(c) = m.code else { return None };
        return match c { 769 => Some(Some("left".to_string())), 770 => Some(Some("right".to_string())), 771 => Some(Some("foot".to_string())), 772 => Some(Some("tongue".to_string())), 783 => Some(None), _ => None };
    }
    // a stated cue list matches an annotation's text, or a status-channel marker's code written as a number
    if !cue_labels.is_empty() {
        let code = m.code.map(|c| c.to_string());
        return cue_labels.iter().find(|c| c.eq_ignore_ascii_case(m.text.trim()) || code.as_deref() == Some(c.as_str())).map(|c| Some(c.clone()));
    }
    m.duration_s.filter(|d| *d > 0.0).map(|_| Some(m.text.trim().to_string()))
}

/// The epoch window of cue `i`: the caller's stated offsets from the cue onset, else the marker's own stated duration, else up to the next marker. None = it cannot be bounded.
pub fn window_of(markers: &[Marker], i: usize, offsets: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let m = &markers[i];
    if let Some((a, b)) = offsets { return (b > a).then(|| (m.onset_s + a, m.onset_s + b)); }
    if let Some(d) = m.duration_s.filter(|d| *d > 0.0) { return Some((m.onset_s, m.onset_s + d)); }
    markers.get(i + 1).map(|n| n.onset_s).filter(|e| *e > m.onset_s).map(|e| (m.onset_s, e))
}

/// Mean power spectral density of `x` integrated over [lo, hi] Hz: mean removed, Hann window, one-sided periodogram PSD_k = 2|X_k|^2 / (fs * sum w^2), summed over the bins in the band times the bin width.
/// None when the epoch is too short to hold a bin in the band. Units: input unit squared.
pub fn band_power(x: &[f64], fs: f64, lo: f64, hi: f64) -> Option<f64> {
    let n = x.len();
    if n < 8 || !(fs > 0.0) || hi <= lo || hi > fs / 2.0 { return None; }
    let df = fs / n as f64;
    let (k0, k1) = ((lo / df).ceil() as usize, (hi / df).floor() as usize);
    if k0 > k1 { return None; }
    let mean = x.iter().sum::<f64>() / n as f64;
    let w: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos()).collect();
    let s2: f64 = w.iter().map(|v| v * v).sum();
    let xs: Vec<f64> = x.iter().zip(&w).map(|(v, w)| (v - mean) * w).collect();
    let mut total = 0.0;
    for k in k0..=k1 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in xs.iter().enumerate() { let ph = 2.0 * std::f64::consts::PI * k as f64 * i as f64 / n as f64; re += v * ph.cos(); im -= v * ph.sin(); }
        total += 2.0 * (re * re + im * im) / (fs * s2) * df;
    }
    Some(total)
}

/// Event-related spectral perturbation of one band: 10 log10(epoch power / baseline power), dB. NaN where either power is missing or not positive.
pub fn ersp_db(epoch: Option<f64>, baseline: Option<f64>) -> f32 {
    match (epoch, baseline) { (Some(p), Some(b)) if p > 0.0 && b > 0.0 => (10.0 * (p / b).log10()) as f32, _ => f32::NAN }
}

/// One cue's samples for an evoked-response analysis: the class the marker states, the window in seconds relative to the cue, and every data channel except the marker channel.
pub struct CueSpan { pub label: Option<String>, pub onset_s: f64, pub offsets_s: (f64, f64), pub data: Vec<Vec<f32>>, pub labels: Vec<String>, pub fs: f64 }

/// The file's cue epochs as raw samples, for the P300 and SSVEP actions. Same markers, cue rule and window rule as the motor-imagery read; a cue that cannot be bounded is counted in the notes.
pub fn cue_spans(path: &str, format: &BCIFileFormat, marker_channel: &str, cue_labels: &[String], epoch_window_s: Option<(f64, f64)>) -> Result<(Vec<CueSpan>, Vec<String>), String> {
    let rec = open(path, format)?;
    let (markers, mut notes) = rec.markers(marker_channel)?;
    let chan: Vec<usize> = (0..rec.labels.len()).filter(|&i| !rec.labels[i].eq_ignore_ascii_case(marker_channel)).collect();
    let Some(&first) = chan.first() else { return Err("the file holds no data channel besides the marker channel".to_string()) };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for (i, m) in markers.iter().enumerate() {
        let Some(label) = cue_of(m, cue_labels) else { continue };
        let Some((t0, t1)) = window_of(&markers, i, epoch_window_s).filter(|(a, b)| *a >= 0.0 && *b <= rec.duration_s + 1e-9) else { skipped += 1; continue };
        let x = rec.span(t0, t1)?;
        out.push(CueSpan { label, onset_s: m.onset_s, offsets_s: (t0 - m.onset_s, t1 - m.onset_s), data: chan.iter().map(|&c| x[c].iter().map(|v| *v as f32).collect()).collect(), labels: chan.iter().map(|&c| rec.labels[c].clone()).collect(), fs: rec.fs[first] });
    }
    if skipped > 0 { notes.push(format!("{skipped} cue(s) skipped: no epoch window inside the recording")); }
    if out.is_empty() { notes.push("no cue epoch was read: state cue_labels, or use a file whose markers state durations or GDF cue codes".to_string()); }
    Ok((out, notes))
}

pub struct AnalyzeParams<'a> { pub baseline_window_s: Option<(f64, f64)>, pub path: &'a str, pub format: &'a BCIFileFormat, pub marker_channel: &'a str, pub paradigm: &'a BCIParadigm, pub decode: bool, pub cue_labels: &'a [String], pub epoch_window_s: Option<(f64, f64)> }

pub fn analyze_motor_imagery(p: &AnalyzeParams, mut next_id: impl FnMut() -> u64) -> Result<BCIAnalysisResult, String> {
    let rec = open(p.path, p.format)?;
    let (markers, mut notes) = rec.markers(p.marker_channel)?;
    notes.extend(rec.notes.iter().cloned());
    let chan: Vec<usize> = (0..rec.labels.len()).filter(|&i| !rec.labels[i].eq_ignore_ascii_case(p.marker_channel)).collect();
    if chan.is_empty() { return Err("the file holds no data channel besides the marker channel".to_string()); }
    let labels: Vec<String> = chan.iter().map(|&i| rec.labels[i].clone()).collect();
    let mut epochs: Vec<MotorImageryEpoch> = Vec::new();
    // band-passed samples of each epoch, in step with `epochs`, for CSP; None where the epoch cannot be filtered
    let mut filtered: Vec<Option<crate::csp::Trial>> = Vec::new();
    let (mut skipped_unbounded, mut skipped_short, mut rejected) = (0usize, 0usize, 0usize);
    let hg_ok = chan.iter().all(|&i| rec.fs[i] / 2.0 > 110.0);
    // a GDF trial the table marks REJECTED (1023) is kept out of the epochs and counted (never silently dropped)
    let rejected_at: Vec<f64> = markers.iter().filter(|m| m.code == Some(1023)).map(|m| m.onset_s).collect();
    for (i, m) in markers.iter().enumerate() {
        let Some(label) = cue_of(m, p.cue_labels) else { continue };
        let Some((t0, t1)) = window_of(&markers, i, p.epoch_window_s) else { skipped_unbounded += 1; continue };
        if t1 > rec.duration_s + 1e-9 { skipped_short += 1; continue; }
        if rejected_at.iter().any(|r| *r >= m.onset_s && *r <= t1) { rejected += 1; continue; }
        let x = rec.span(t0, t1)?;
        let same_rate = chan.iter().all(|&ci| rec.fs[ci] == rec.fs[chan[0]]);
        filtered.push(if same_rate { crate::csp::band_pass(&chan.iter().map(|&ci| x[ci].clone()).collect(), rec.fs[chan[0]]) } else { None });
        let (mut alpha, mut beta, mut hg) = (Vec::new(), Vec::new(), Vec::new());
        for &ci in &chan {
            let (v, fs) = (&x[ci], rec.fs[ci]);
            alpha.push(band_power(v, fs, 8.0, 12.0).map(|v| v as f32).unwrap_or(f32::NAN));
            beta.push(band_power(v, fs, 13.0, 30.0).map(|v| v as f32).unwrap_or(f32::NAN));
            if hg_ok { hg.push(band_power(v, fs, 70.0, 110.0).map(|v| v as f32).unwrap_or(f32::NAN)); }
        }
        // ERSP only against a baseline window the PROTOCOL states (offsets from the cue); a cue whose baseline lies outside the recording gets none
        let mut ersp: Vec<Vec<f32>> = Vec::new();
        if let Some((b0, b1)) = p.baseline_window_s.filter(|(a, b)| b > a) {
            let (s0, s1) = (m.onset_s + b0, m.onset_s + b1);
            if s0 >= 0.0 && s1 <= rec.duration_s {
                let base = rec.span(s0, s1)?;
                for &ci in &chan {
                    let (e, b, fs) = (&x[ci], &base[ci], rec.fs[ci]);
                    let mut bands = vec![ersp_db(band_power(e, fs, 8.0, 12.0), band_power(b, fs, 8.0, 12.0)), ersp_db(band_power(e, fs, 13.0, 30.0), band_power(b, fs, 13.0, 30.0))];
                    if hg_ok { bands.push(ersp_db(band_power(e, fs, 70.0, 110.0), band_power(b, fs, 70.0, 110.0))); }
                    ersp.push(bands);
                }
            }
        }
        let epoch_id = next_id();
        let mut power_bands: HashMap<String, Vec<f32>> = HashMap::new();
        power_bands.insert("alpha_mu_8_12".to_string(), alpha.clone()); power_bands.insert("beta_13_30".to_string(), beta.clone());
        if hg_ok { power_bands.insert("high_gamma_70_110".to_string(), hg.clone()); }
        epochs.push(MotorImageryEpoch {
            epoch_id, trial_index: epochs.len() as u32 + 1, cue_label: label.clone().unwrap_or_default(), cue_onset_sec: m.onset_s as f32, epoch_start_sec: t0 as f32, epoch_end_sec: t1 as f32,
            features: MotorImageryFeatures { epoch_id, channel_labels: labels.clone(), ersp_db: ersp, csp_features: vec![], csp_descriptive: vec![], power_bands, high_gamma_power: hg, alpha_band_power: alpha, beta_band_power: beta, epoch_start_sec: t0 as f32, epoch_duration_sec: (t1 - t0) as f32, trial_label: label },
            decoded_label: None, correct: None, reaction_time_ms: None,
        });
    }
    if skipped_unbounded > 0 { notes.push(format!("{skipped_unbounded} cue(s) skipped: no epoch window (the caller stated none, the marker states no duration and no marker follows)")); }
    if skipped_short > 0 { notes.push(format!("{skipped_short} cue(s) skipped: their window runs past the end of the recording")); }
    if rejected > 0 { notes.push(format!("{rejected} trial(s) the file marks REJECTED (event 1023) are not epoched")); }
    notes.push("band power = mean PSD integrated over the band (Hann periodogram, mean removed), in the recording's unit squared; ERSP is computed only against a stated baseline_window_s".to_string());
    if !hg_ok { notes.push("high-gamma (70-110 Hz) not computed: the sampling rate does not reach it".to_string()); }
    if epochs.is_empty() { notes.push("no trial epochs: the file states no cue this reader recognises (GDF 769-772 / 783, or EDF+ annotations with a duration or in the stated cue list)".to_string()); }
    let mut accuracy = None;
    if p.decode {
        let feats: Vec<(Option<String>, Vec<f32>)> = epochs.iter().map(|e| (e.features.trial_label.clone(), crate::feature_vector(&e.features))).collect();
        let (mut done, mut right) = (0usize, 0usize);
        let mut why: Option<String> = None;
        for i in 0..epochs.len() {
            let Some(truth) = feats[i].0.clone() else { continue };
            if feats[i].1.iter().any(|v| !v.is_finite()) { continue; }
            let train: Vec<(&str, Vec<f32>)> = feats.iter().enumerate().filter(|(j, (l, v))| *j != i && l.is_some() && v.iter().all(|x| x.is_finite())).map(|(_, (l, v))| (l.as_deref().unwrap_or(""), v.clone())).collect();
            match crate::diagonal_lda(&train, &feats[i].1) {
                Ok(pred) => { epochs[i].correct = Some(pred == truth); epochs[i].decoded_label = Some(pred.clone()); done += 1; if pred == truth { right += 1; } }
                Err(e) => { why.get_or_insert(e); }
            }
        }
        if done > 0 { accuracy = Some(right as f32 / done as f32); notes.push(format!("decoded {done} labelled epoch(s) leave-one-out (each by a decoder trained on all the others); {right} correct")); }
        else { notes.push(format!("no epoch was decoded: {}", why.unwrap_or_else(|| "no labelled epoch with finite features".to_string()))); }
    }
    // CSP. The all-trials features go in `csp_descriptive`, which no decoder reads: a decoder using them would have seen the trial it predicts
    let mut csp_components: Vec<crate::CSPComponent> = Vec::new();
    let mut classes: Vec<String> = epochs.iter().filter_map(|e| e.features.trial_label.clone()).collect();
    classes.sort();
    classes.dedup();
    if let [first_class, second_class] = classes.as_slice() {
        let usable: Vec<(usize, &crate::csp::Trial, bool)> = epochs.iter().zip(&filtered).enumerate().filter_map(|(i, (e, t))| Some((i, t.as_ref()?, e.features.trial_label.as_ref()? == first_class))).collect();
        if p.decode {
            let (mut done, mut right) = (0usize, 0usize);
            for &(held, test, truth) in &usable {
                let train: Vec<(&crate::csp::Trial, bool)> = usable.iter().filter(|(i, _, _)| *i != held).map(|(_, t, c)| (*t, *c)).collect();
                let Ok(filters) = crate::csp::fit(&train, 3) else { continue };
                let rows: Vec<(&str, Vec<f32>)> = train.iter().map(|(t, c)| (if *c { first_class.as_str() } else { second_class.as_str() }, crate::csp::features(&filters, t))).filter(|(_, v)| v.iter().all(|x| x.is_finite())).collect();
                let x = crate::csp::features(&filters, test);
                if x.iter().any(|v| !v.is_finite()) { continue; }
                if let Ok(predicted) = crate::diagonal_lda(&rows, &x) {
                    done += 1;
                    if (predicted == *first_class) == truth { right += 1; }
                }
            }
            if done > 0 { notes.push(format!("CSP decode ({first_class} vs {second_class}, 8-30 Hz): {right} of {done} epoch(s) correct leave-one-out, the filters refitted on the other trials each time")); }
            else { notes.push("CSP decode: no fold could be fitted and scored".to_string()); }
        }
        let all: Vec<(&crate::csp::Trial, bool)> = usable.iter().map(|(_, t, c)| (*t, *c)).collect();
        match crate::csp::fit(&all, 3) {
            Ok(filters) => {
                let values: Vec<(usize, Vec<f32>)> = usable.iter().map(|(i, t, _)| (*i, crate::csp::features(&filters, t))).collect();
                for (index, f) in filters.iter().enumerate() {
                    csp_components.push(crate::CSPComponent { component_id: next_id(), component_index: index as u32 + 1, spatial_filter: f.weights.iter().map(|w| *w as f32).collect(), associated_class: if f.lambda >= 0.5 { first_class.clone() } else { second_class.clone() }, explained_variance: f.lambda as f32, discriminability: (f.lambda - 0.5).abs() as f32 * 2.0 });
                }
                for (i, v) in values { epochs[i].features.csp_descriptive = v; }
                notes.push(format!("CSP: {} filter(s) fitted on {} epoch(s), 8-30 Hz; explained_variance is the filter's share of variance in {first_class}; the stored csp_descriptive values come from the all-trials fit, are not an accuracy measurement and are read by no decoder", filters.len(), all.len()));
            }
            Err(why) => notes.push(format!("CSP not computed: {why}")),
        }
    } else {
        notes.push(format!("CSP not computed: it compares two classes and the cues state {}", classes.len()));
    }
    let sr = { let mut f: Vec<i64> = chan.iter().map(|&i| rec.fs[i].round() as i64).collect(); f.sort(); f.dedup(); if f.len() > 1 { notes.push(format!("channels differ in sampling rate ({f:?} Hz): each is analysed at its own rate; sample_rate_hz is the first channel's")); } rec.fs[chan[0]].round() as u32 };
    let session_date = match &rec.src { Source::Edf(e) => Some(e.start.clone()).filter(|s| !s.trim().is_empty()), Source::Gdf(_) | Source::Bv(_) => None };
    Ok(BCIAnalysisResult {
        analysis_id: next_id(), source_description: format!("native read of {} ({} data channels, {:.1} s, {} marker(s))", p.path, chan.len(), rec.duration_s, markers.len()),
        session_duration_sec: rec.duration_s as f32, paradigm: Some(p.paradigm.clone()), electrode_count: chan.len() as u32, sample_rate_hz: sr,
        motor_imagery_epochs: epochs, csp_components, electrode_labels: labels, session_date, command_accuracy: accuracy, processing_notes: notes, ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(on: f64, d: Option<f64>, t: &str, c: Option<u16>) -> Marker { Marker { onset_s: on, duration_s: d, text: t.to_string(), code: c, gdf_table: c.is_some() } }
    #[test] fn a_sine_inside_the_band_has_its_power_a_squared_over_two_and_one_outside_has_almost_none() {
        let fs = 250.0; let x: Vec<f64> = (0..500).map(|i| 3.0 * (2.0 * std::f64::consts::PI * 10.0 * i as f64 / fs).sin()).collect();
        let p = band_power(&x, fs, 8.0, 12.0).unwrap();
        assert!((p - 4.5).abs() / 4.5 < 0.06, "got {p}");
        assert!(band_power(&x, fs, 13.0, 30.0).unwrap() < 0.05 * p);
    }
    #[test] fn a_band_above_nyquist_or_an_epoch_too_short_is_none() { assert!(band_power(&[1.0; 100], 100.0, 70.0, 110.0).is_none()); assert!(band_power(&[1.0; 4], 250.0, 8.0, 12.0).is_none()); }
    #[test] fn ersp_is_the_power_ratio_in_decibels() { assert!((ersp_db(Some(20.0), Some(2.0)) - 10.0).abs() < 1e-5); assert!(ersp_db(Some(1.0), None).is_nan()); assert!(ersp_db(Some(1.0), Some(0.0)).is_nan()); }
    #[test] fn gdf_cue_codes_state_their_class() {
        assert_eq!(cue_of(&m(1.0, None, &gdf_event_name(769), Some(769)), &[]), Some(Some("left".to_string())));
        assert_eq!(cue_of(&m(1.0, None, &gdf_event_name(772), Some(772)), &[]), Some(Some("tongue".to_string())));
        assert_eq!(cue_of(&m(1.0, None, &gdf_event_name(783), Some(783)), &[]), Some(None));
        assert_eq!(cue_of(&m(1.0, None, &gdf_event_name(768), Some(768)), &[]), None);
    }
    #[test] fn an_edf_annotation_is_a_cue_when_listed_or_when_it_states_a_duration() {
        assert_eq!(cue_of(&m(1.0, Some(4.0), "left", None), &[]), Some(Some("left".to_string())));
        assert_eq!(cue_of(&m(1.0, None, "left", None), &[]), None);
        assert_eq!(cue_of(&m(1.0, None, "Left", None), &["left".to_string()]), Some(Some("left".to_string())));
        assert_eq!(cue_of(&m(1.0, Some(4.0), "run start", None), &["left".to_string()]), None);
    }
    #[test] fn the_epoch_window_is_stated_offsets_then_the_markers_duration_then_the_next_marker_and_otherwise_none() {
        let ms = vec![m(10.0, None, "a", None), m(14.0, Some(2.0), "b", None), m(30.0, None, "c", None)];
        assert_eq!(window_of(&ms, 0, Some((0.5, 3.5))), Some((10.5, 13.5)));
        assert_eq!(window_of(&ms, 0, None), Some((10.0, 14.0)));
        assert_eq!(window_of(&ms, 1, None), Some((14.0, 16.0)));
        assert_eq!(window_of(&ms, 2, None), None);
        assert_eq!(window_of(&ms, 0, Some((3.0, 1.0))), None);
    }
}
