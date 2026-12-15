//! V5 — OWN flat-start monotone-Viterbi ALIGNER (written 2026-11-24; EDITED; compiles and unit tests pass, 2026-12-14). Research insight (docs/ALL_MODALITIES_GAP_ANALYSIS_AND_TRAINING_PLAN_2026-11-24.md §1.1): VITS/Piper
//! learns the text↔speech alignment during training with Monotonic Alignment Search — a dynamic program over per-token likelihoods restricted to monotonic, non-skipping paths, needing no external
//! aligner. This is the same idea built from scratch for our own use, in the classic HMM form (flat start + EM):
//!   features  — 13 mel-cepstra per 10 ms frame at 16 kHz (25 ms Hann, 40 mel filters 0–8 kHz, log, DCT-II), per-utterance cepstral mean normalisation;
//!   model     — one diagonal Gaussian per phone symbol (+ a self-loop probability from the phone's mean duration), `SIL` included;
//!   start     — FLAT: every phone shares the global mean/variance and an utterance is split uniformly;
//!   E step    — Viterbi over the utterance's phone sequence: `Q[p][t] = ll[p][t] + max(Q[p][t-1] + ln a_p, Q[p-1][t-1] + ln(1-a_{p-1}))`, ≥ 1 frame per phone, monotone, no skipping;
//!   M step    — re-estimate each phone's Gaussian and duration from the frames aligned to it (variance floor), repeat N iterations over the WHOLE corpus.
//! The total log-likelihood per frame must rise across iterations (reported — a non-rising curve is a bug, not a result). Accuracy against ground truth is measured on the engine's OWN renders, whose phone
//! boundaries are exact (`Speak return_segments`): `boundary_error` — only an aligner that passes that test may be pointed at human audio.
use super::acoustics::{fft, resample};

pub const DIM: usize = 13;
/// X1 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): the feature hop is configurable (10 ms default; 5 ms gives phone durations/transition timing finer than the 10 ms quantisation that made medians land on multiples of 10).
/// Process-wide because one `Align` call uses one hop for every utterance; `set_hop_ms` is called once at the start of the action.
static HOP_X10: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);
pub fn set_hop_ms(ms: f64) { HOP_X10.store((ms * 10.0).round().clamp(10.0, 200.0) as u32, std::sync::atomic::Ordering::Relaxed); }
pub fn hop_ms() -> f64 { HOP_X10.load(std::sync::atomic::Ordering::Relaxed) as f64 / 10.0 }
/// minimum phone duration, ms (the number of tied sub-states follows from the hop: 30 ms = 3 states at 10 ms, 6 at 5 ms)
pub const MIN_PHONE_MS: f64 = 30.0;
const VAR_FLOOR: f64 = 1e-2;

/// 13-dim mel-cepstra at 10 ms hop, 16 kHz, CMN applied.
pub fn mfcc_frames(x: &[f32], sr: u32) -> Vec<[f64; DIM]> {
    let x16 = if sr == 16000 { x.to_vec() } else { resample(x, sr, 16000) };
    let (win, hop, nfft, nmel) = (400usize, ((hop_ms() * 16.0).round() as usize).max(16), 512usize, 40usize);
    if x16.len() < win { return vec![]; }
    let mel = |f: f64| 2595.0 * (1.0 + f / 700.0).log10();
    let inv = |m: f64| 700.0 * (10f64.powf(m / 2595.0) - 1.0);
    let pts: Vec<f64> = (0..nmel + 2).map(|i| inv(mel(8000.0) * i as f64 / (nmel + 1) as f64)).collect();
    let fq: Vec<f64> = (0..=nfft / 2).map(|k| k as f64 * 16000.0 / nfft as f64).collect();
    let mut out: Vec<[f64; DIM]> = Vec::new();
    let mut st = 0usize;
    while st + win <= x16.len() {
        let (mut re, mut im) = (vec![0f64; nfft], vec![0f64; nfft]);
        for i in 0..win {
            let pre = if i == 0 { x16[st] as f64 } else { x16[st + i] as f64 - 0.97 * x16[st + i - 1] as f64 };
            re[i] = pre * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (win as f64 - 1.0)).cos());
        }
        fft(&mut re, &mut im);
        let p: Vec<f64> = (0..=nfft / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
        let logs: Vec<f64> = (0..nmel).map(|m| {
            let e: f64 = fq.iter().zip(&p).map(|(f, q)| {
                let w = if *f >= pts[m] && *f <= pts[m + 1] { (f - pts[m]) / (pts[m + 1] - pts[m] + 1e-12) } else if *f > pts[m + 1] && *f <= pts[m + 2] { (pts[m + 2] - f) / (pts[m + 2] - pts[m + 1] + 1e-12) } else { 0.0 };
                w * q
            }).sum();
            (e + 1e-10).ln()
        }).collect();
        let mut c = [0f64; DIM];
        for (k, ck) in c.iter_mut().enumerate() {
            *ck = logs.iter().enumerate().map(|(i, l)| l * (std::f64::consts::PI * k as f64 * (i as f64 + 0.5) / nmel as f64).cos()).sum();
        }
        out.push(c);
        st += hop;
    }
    // cepstral mean normalisation (removes channel / long-term speaker spectrum)
    let n = out.len() as f64;
    for k in 0..DIM {
        let m = out.iter().map(|f| f[k]).sum::<f64>() / n;
        for f in out.iter_mut() { f[k] -= m; }
    }
    out
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PhoneModel {
    pub mean: Vec<f64>,
    pub var: Vec<f64>,
    /// mean duration in frames (10 ms) — gives the self-loop probability 1 − 1/d
    pub dur_frames: f64,
    pub n_frames: usize,
    pub n_tokens: usize,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Model {
    pub phones: std::collections::BTreeMap<String, PhoneModel>,
}

fn ll(f: &[f64; DIM], m: &PhoneModel) -> f64 {
    let mut s = 0.0;
    for k in 0..DIM {
        let v = m.var[k].max(VAR_FLOOR);
        let d = f[k] - m.mean[k];
        s += -0.5 * ((2.0 * std::f64::consts::PI * v).ln() + d * d / v);
    }
    s
}

/// One utterance's alignment: per phone (start_frame, end_frame exclusive) and the summed log-likelihood.
pub struct Alignment {
    pub spans: Vec<(usize, usize)>,
    pub total_ll: f64,
}

/// Sub-states per non-silence phone (tied Gaussian): a phone lasts at least MIN_STATES frames (30 ms) — without it the flat-start EM let short phones collapse to one frame (measured 2026-11-24: p10 = 10 ms for AH/T/N/DH on human speech).
/// `SIL` keeps one state so a word gap can be 10 ms (a real pause takes many frames).
fn n_states(p: &str) -> usize { if p == "SIL" { 1 } else { ((MIN_PHONE_MS / hop_ms()).ceil() as usize).max(1) } }

/// Monotone, non-skipping Viterbi over left-to-right tied sub-states. `phones` are the utterance's phone symbols in order (callers add `SIL` ends). Needs `frames.len() >= total sub-states`.
pub fn viterbi(frames: &[[f64; DIM]], phones: &[String], model: &Model) -> Option<Alignment> {
    let t_n = frames.len();
    if phones.is_empty() { return None; }
    let ms_p: Vec<&PhoneModel> = phones.iter().map(|p| model.phones.get(p)).collect::<Option<Vec<_>>>()?;
    // expand each phone into its sub-states
    let mut st_phone: Vec<usize> = Vec::new();
    for (i, p) in phones.iter().enumerate() { for _ in 0..n_states(p) { st_phone.push(i); } }
    let s_n = st_phone.len();
    if t_n < s_n { return None; }
    let ms: Vec<&PhoneModel> = st_phone.iter().map(|&i| ms_p[i]).collect();
    let dstate: Vec<f64> = st_phone.iter().map(|&i| (ms_p[i].dur_frames / n_states(&phones[i]) as f64).max(1.05)).collect();
    let lstay: Vec<f64> = dstate.iter().map(|d| (1.0 - 1.0 / d).ln()).collect();
    let lmove: Vec<f64> = dstate.iter().map(|d| (1.0 / d).ln()).collect();
    let neg = f64::NEG_INFINITY;
    let mut q = vec![vec![neg; t_n]; s_n];
    let mut from_prev = vec![vec![false; t_n]; s_n]; // true = entered from state s-1 at t-1
    q[0][0] = ll(&frames[0], ms[0]);
    for t in 1..t_n {
        let s_lo = s_n.saturating_sub(t_n - t);
        for p in s_lo..s_n.min(t + 1) {
            let stay = q[p][t - 1] + lstay[p];
            let adv = if p > 0 { q[p - 1][t - 1] + lmove[p - 1] } else { neg };
            let (best, was_adv) = if adv > stay { (adv, true) } else { (stay, false) };
            if best > neg { q[p][t] = best + ll(&frames[t], ms[p]); from_prev[p][t] = was_adv; }
        }
    }
    if q[s_n - 1][t_n - 1] == neg { return None; }
    let mut sspans = vec![(0usize, 0usize); s_n];
    let (mut p, mut t) = (s_n - 1, t_n - 1);
    sspans[p].1 = t_n;
    loop {
        if t == 0 { sspans[p].0 = 0; break; }
        if from_prev[p][t] {
            sspans[p].0 = t;
            p -= 1;
            sspans[p].1 = t;
        }
        t -= 1;
    }
    // collapse sub-states back to phone spans
    let mut spans = Vec::with_capacity(phones.len());
    let mut k = 0usize;
    for ph in phones { let n = n_states(ph); spans.push((sspans[k].0, sspans[k + n - 1].1)); k += n; }
    Some(Alignment { spans, total_ll: q[s_n - 1][t_n - 1] })
}

/// Utterance for training: features + its phone sequence.
pub struct Utt {
    pub id: String,
    pub frames: Vec<[f64; DIM]>,
    pub phones: Vec<String>,
}

/// FLAT START + EM. Returns the model, the alignments of the last iteration and the per-iteration mean log-likelihood per frame (must be non-decreasing).
pub fn train(utts: &[Utt], iterations: usize) -> (Model, Vec<Option<Alignment>>, Vec<f64>) {
    // flat start: global statistics shared by every phone, uniform split
    let (mut gm, mut gv, mut n) = ([0f64; DIM], [0f64; DIM], 0f64);
    for u in utts { for f in &u.frames { for k in 0..DIM { gm[k] += f[k]; } n += 1.0; } }
    if n == 0.0 { return (Model::default(), vec![], vec![]); }
    for k in 0..DIM { gm[k] /= n; }
    for u in utts { for f in &u.frames { for k in 0..DIM { gv[k] += (f[k] - gm[k]).powi(2); } } }
    for k in 0..DIM { gv[k] = (gv[k] / n).max(VAR_FLOOR); }
    let mut model = Model::default();
    for u in utts {
        for p in &u.phones {
            model.phones.entry(p.clone()).or_insert_with(|| PhoneModel { mean: gm.to_vec(), var: gv.to_vec(), dur_frames: 6.0, n_frames: 0, n_tokens: 0 });
        }
    }
    let mut curve = Vec::new();
    let mut last: Vec<Option<Alignment>> = Vec::new();
    for it in 0..=iterations {
        // E step (iteration 0 = uniform split, no Viterbi)
        let aligns: Vec<Option<Alignment>> = utts.iter().map(|u| {
            if u.phones.is_empty() || u.frames.len() < u.phones.iter().map(|p| n_states(p)).sum::<usize>() { return None; }
            if it == 0 {
                let (t_n, p_n) = (u.frames.len(), u.phones.len());
                Some(Alignment { spans: (0..p_n).map(|i| (i * t_n / p_n, (i + 1) * t_n / p_n)).collect(), total_ll: 0.0 })
            } else { viterbi(&u.frames, &u.phones, &model) }
        }).collect();
        if it > 0 {
            let (tot, frames_n): (f64, usize) = aligns.iter().zip(utts).filter_map(|(a, u)| a.as_ref().map(|a| (a.total_ll, u.frames.len()))).fold((0.0, 0), |s, x| (s.0 + x.0, s.1 + x.1));
            curve.push(if frames_n > 0 { tot / frames_n as f64 } else { f64::NAN });
        }
        // M step
        let mut acc: std::collections::BTreeMap<String, ([f64; DIM], [f64; DIM], usize, usize)> = std::collections::BTreeMap::new();
        for (a, u) in aligns.iter().zip(utts) {
            let Some(a) = a else { continue };
            for (p, (s, e)) in u.phones.iter().zip(&a.spans) {
                let en = acc.entry(p.clone()).or_insert(([0.0; DIM], [0.0; DIM], 0, 0));
                for t in *s..*e { for k in 0..DIM { en.0[k] += u.frames[t][k]; en.1[k] += u.frames[t][k] * u.frames[t][k]; } }
                en.2 += e - s;
                en.3 += 1;
            }
        }
        for (p, (sum, sq, nf, nt)) in acc {
            if nf == 0 { continue; }
            if let Some(m) = model.phones.get_mut(&p) {
                for k in 0..DIM {
                    m.mean[k] = sum[k] / nf as f64;
                    m.var[k] = (sq[k] / nf as f64 - m.mean[k] * m.mean[k]).max(VAR_FLOOR);
                }
                m.dur_frames = nf as f64 / nt as f64;
                m.n_frames = nf;
                m.n_tokens = nt;
            }
        }
        last = aligns;
    }
    (model, last, curve)
}

/// Y9 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): STREAMING training — the corpus never sits in memory. Features of each utterance live in a file (f32, `DIM` per frame, CMN already applied by `mfcc_frames`); every EM iteration reads utterances one at a time through `load`
/// and accumulates sufficient statistics, so 100+ hours fit in a few hundred MB (this machine has ~4 GB available; train-clean-100 at 10 ms is 36 M frames). Same algorithm as `train` (flat start from streamed global statistics, uniform-split iteration 0, Viterbi E step with tied
/// sub-states, ML M step with the variance floor), same likelihood curve. No utterance is dropped for memory.
pub struct UttMeta { pub id: String, pub phones: Vec<String>, pub n_frames: usize }
pub fn train_streaming(metas: &[UttMeta], load: &dyn Fn(usize) -> Option<Vec<[f64; DIM]>>, iterations: usize) -> (Model, Vec<Option<Alignment>>, Vec<f64>) {
    // global statistics (flat start)
    let (mut gm, mut gv, mut n) = ([0f64; DIM], [0f64; DIM], 0f64);
    for i in 0..metas.len() { if let Some(fr) = load(i) { for f in &fr { for k in 0..DIM { gm[k] += f[k]; gv[k] += f[k] * f[k]; } n += 1.0; } } }
    if n == 0.0 { return (Model::default(), vec![], vec![]); }
    for k in 0..DIM { gm[k] /= n; gv[k] = (gv[k] / n - gm[k] * gm[k]).max(VAR_FLOOR); }
    let mut model = Model::default();
    for m in metas { for p in &m.phones { model.phones.entry(p.clone()).or_insert_with(|| PhoneModel { mean: gm.to_vec(), var: gv.to_vec(), dur_frames: 6.0, n_frames: 0, n_tokens: 0 }); } }
    let mut curve = Vec::new();
    let mut last: Vec<Option<Alignment>> = Vec::new();
    for it in 0..=iterations {
        let mut acc: std::collections::BTreeMap<String, ([f64; DIM], [f64; DIM], usize, usize)> = std::collections::BTreeMap::new();
        let (mut tot_ll, mut tot_frames) = (0f64, 0usize);
        let mut aligns: Vec<Option<Alignment>> = Vec::with_capacity(metas.len());
        for (i, m) in metas.iter().enumerate() {
            let need: usize = m.phones.iter().map(|p| n_states(p)).sum();
            let fr = match load(i) { Some(f) if !m.phones.is_empty() && f.len() >= need => f, _ => { aligns.push(None); continue; } };
            let a = if it == 0 {
                let (t_n, p_n) = (fr.len(), m.phones.len());
                Some(Alignment { spans: (0..p_n).map(|k| (k * t_n / p_n, (k + 1) * t_n / p_n)).collect(), total_ll: 0.0 })
            } else { viterbi(&fr, &m.phones, &model) };
            if let Some(al) = &a {
                if it > 0 { tot_ll += al.total_ll; tot_frames += fr.len(); }
                for (p, (s, e)) in m.phones.iter().zip(&al.spans) {
                    let en = acc.entry(p.clone()).or_insert(([0.0; DIM], [0.0; DIM], 0, 0));
                    for t in *s..*e { for k in 0..DIM { en.0[k] += fr[t][k]; en.1[k] += fr[t][k] * fr[t][k]; } }
                    en.2 += e - s; en.3 += 1;
                }
            }
            aligns.push(a);
        }
        if it > 0 { curve.push(if tot_frames > 0 { tot_ll / tot_frames as f64 } else { f64::NAN }); }
        for (p, (sum, sq, nf, nt)) in acc {
            if nf == 0 { continue; }
            if let Some(m) = model.phones.get_mut(&p) {
                for k in 0..DIM { m.mean[k] = sum[k] / nf as f64; m.var[k] = (sq[k] / nf as f64 - m.mean[k] * m.mean[k]).max(VAR_FLOOR); }
                m.dur_frames = nf as f64 / nt as f64; m.n_frames = nf; m.n_tokens = nt;
            }
        }
        last = aligns;
    }
    (model, last, curve)
}

/// Y4 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): short-time energy in dB per feature frame (25 ms window, hop = the aligner hop) at 16 kHz — the signal boundary refinement looks at.
pub fn energy_db(x: &[f32], sr: u32) -> Vec<f64> {
    let x16 = if sr == 16000 { x.to_vec() } else { resample(x, sr, 16000) };
    let (win, hop) = (400usize, ((hop_ms() * 16.0).round() as usize).max(16));
    let mut out = Vec::new(); let mut st = 0usize;
    while st + win <= x16.len() { let e = x16[st..st + win].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / win as f64; out.push(10.0 * (e + 1e-12).log10()); st += hop; }
    out
}
fn is_obstruent_or_sil(p: &str) -> bool { matches!(p, "SIL" | "P" | "B" | "T" | "D" | "K" | "G" | "CH" | "JH" | "S" | "Z" | "SH" | "ZH" | "F" | "V" | "TH" | "DH" | "HH") }
/// Y4: BOUNDARY REFINEMENT. The EM boundaries land on a feature grid and are smoothed by the 25 ms analysis window; a boundary where one side is silence or an obstruent (stop / fricative / affricate) has a real acoustic edge — an energy step. Each such boundary
/// moves to the frame of steepest energy change (|E[t+1] − E[t−1]|) within ±`max_shift` frames, never crossing its neighbours (every phone keeps >= 1 frame). Vowel–sonorant boundaries (no energy edge) are left where the model put them. Returns how many boundaries moved.
pub fn refine_boundaries(spans: &mut [(usize, usize)], phones: &[String], energy: &[f64], max_shift: usize) -> usize {
    let mut moved = 0;
    for i in 0..spans.len().saturating_sub(1) {
        if !(is_obstruent_or_sil(&phones[i]) || is_obstruent_or_sil(&phones[i + 1])) { continue; }
        let b = spans[i].1; // == spans[i + 1].0
        if b == 0 || b + 1 >= energy.len() { continue; }
        let lo = (spans[i].0 + 1).max(b.saturating_sub(max_shift)); let hi = (spans[i + 1].1.saturating_sub(1)).min(b + max_shift);
        if lo >= hi { continue; }
        let mut best = (b, -1.0f64);
        for t in lo..=hi { if t + 1 < energy.len() && t >= 1 { let s = (energy[t + 1] - energy[t - 1]).abs(); if s > best.1 { best = (t, s); } } }
        if best.0 != b { spans[i].1 = best.0; spans[i + 1].0 = best.0; moved += 1; }
    }
    moved
}

/// Boundary error of an alignment against exact reference boundaries (ms): mean and median absolute difference of the START of every phone, plus the share within 20 ms and 50 ms.
pub fn boundary_error(spans: &[(usize, usize)], reference_start_ms: &[f64]) -> Option<(f64, f64, f64, f64)> {
    if spans.len() != reference_start_ms.len() || spans.is_empty() { return None; }
    let mut d: Vec<f64> = spans.iter().zip(reference_start_ms).map(|((s, _), r)| (*s as f64 * hop_ms() - r).abs()).collect();
    let mean = d.iter().sum::<f64>() / d.len() as f64;
    let w20 = d.iter().filter(|x| **x <= 20.0).count() as f64 / d.len() as f64;
    let w50 = d.iter().filter(|x| **x <= 50.0).count() as f64 / d.len() as f64;
    d.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some((mean, d[d.len() / 2], w20, w50))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f64, sr: u32, s: f64) -> Vec<f32> {
        (0..(sr as f64 * s) as usize).map(|i| (0.4 * (2.0 * std::f64::consts::PI * f * i as f64 / sr as f64).sin()) as f32).collect()
    }
    #[test]
    fn em_aligns_three_distinct_sounds_and_likelihood_rises() {
        // utterances of three phones A (300 Hz) B (1500 Hz) C (3200 Hz) with different durations; the aligner must find the boundaries from scratch (flat start)
        let mut utts = Vec::new();
        let truth = [[0.3, 0.5, 0.4], [0.5, 0.3, 0.6], [0.4, 0.6, 0.3], [0.6, 0.4, 0.5], [0.35, 0.45, 0.55]];
        for (i, d) in truth.iter().enumerate() {
            let mut x = tone(300.0, 16000, d[0]); x.extend(tone(1500.0, 16000, d[1])); x.extend(tone(3200.0, 16000, d[2]));
            utts.push(Utt { id: format!("u{i}"), frames: mfcc_frames(&x, 16000), phones: vec!["A".into(), "B".into(), "C".into()] });
        }
        let (_m, aligns, curve) = train(&utts, 6);
        assert!(curve.windows(2).all(|w| w[1] >= w[0] - 1e-6), "likelihood must not fall: {curve:?}");
        for (a, d) in aligns.iter().zip(truth.iter()) {
            let a = a.as_ref().unwrap();
            let refs = [0.0, d[0] * 1000.0, (d[0] + d[1]) * 1000.0];
            let (mean, _, _, _) = boundary_error(&a.spans, &refs).unwrap();
            assert!(mean < 40.0, "mean boundary error {mean} ms");
        }
    }
    /// Y9: streaming training must give the SAME model, alignments and likelihood curve as the in-memory training on the same data
    #[test]
    fn streaming_training_matches_in_memory_training() {
        let truth = [[0.3, 0.5, 0.4], [0.5, 0.3, 0.6], [0.4, 0.6, 0.3], [0.6, 0.4, 0.5]];
        let mut utts = Vec::new(); let mut metas = Vec::new();
        for (i, d) in truth.iter().enumerate() {
            let mut x = tone(300.0, 16000, d[0]); x.extend(tone(1500.0, 16000, d[1])); x.extend(tone(3200.0, 16000, d[2]));
            let fr = mfcc_frames(&x, 16000); let ph: Vec<String> = vec!["A".into(), "B".into(), "C".into()];
            metas.push(UttMeta { id: format!("u{i}"), phones: ph.clone(), n_frames: fr.len() }); utts.push(Utt { id: format!("u{i}"), frames: fr, phones: ph });
        }
        let (m1, a1, c1) = train(&utts, 5);
        let frames: Vec<Vec<[f64; DIM]>> = utts.iter().map(|u| u.frames.clone()).collect();
        let load = |i: usize| -> Option<Vec<[f64; DIM]>> { frames.get(i).cloned() };
        let (m2, a2, c2) = train_streaming(&metas, &load, 5);
        assert_eq!(c1.len(), c2.len());
        for (x, y) in c1.iter().zip(&c2) { assert!((x - y).abs() < 1e-6, "likelihood curves differ: {x} vs {y}"); }
        for (x, y) in a1.iter().zip(&a2) { assert_eq!(x.as_ref().map(|a| a.spans.clone()), y.as_ref().map(|a| a.spans.clone()), "alignments differ"); }
        for (k, p) in &m1.phones { let q = &m2.phones[k]; assert!((p.dur_frames - q.dur_frames).abs() < 1e-9 && p.n_tokens == q.n_tokens); for d in 0..DIM { assert!((p.mean[d] - q.mean[d]).abs() < 1e-6); } }
    }

    #[test]
    fn too_few_frames_gives_no_alignment() {
        let m = Model::default();
        assert!(viterbi(&[[0.0; DIM]; 2], &["A".into(), "B".into(), "C".into()], &m).is_none());
    }
}

/// A2 support (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): the recogniser reuses THIS aligner's acoustic scoring and state topology (one model, aligner and recogniser).
pub fn phone_ll(f: &[f64; DIM], m: &PhoneModel) -> f64 { ll(f, m) }
pub fn states_of(p: &str) -> usize { n_states(p) }
