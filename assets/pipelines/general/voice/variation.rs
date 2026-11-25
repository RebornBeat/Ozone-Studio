//! V4 — SAMPLED VARIATION from a measured human baseline (written 2026-11-24; EDITED, not yet compiled or tested).
//! A human baseline is a spread, not a number (VITS's stochastic duration predictor makes the same point). A profile's baseline file `<data_dir>/voice/baselines/<profile>.json` (written by the ears-mcp tool
//! `baseline_apply` from an engine-measured baseline — docs/VOICE_V1_V11_EDIT_LEDGER_2026-11-24.md V10) carries `overall.syll_per_s`, `overall.f0_range_st`, `overall.pause_share`, each `{median,p10,p90}`.
//! One utterance's rate, pitch range and pause share are DRAWN from those distributions (seeded: same text + same seed ⇒ same draw; seed = FNV-1a of the text unless `set_seed`), clamped to [p10, p90] so a
//! draw can never leave the baseline. NO baseline file ⇒ `None`: the engine stays fixed and says so — a distribution is never invented.
use std::sync::atomic::{AtomicU64, Ordering};

static SEED: AtomicU64 = AtomicU64::new(0); // 0 = derive from the text
pub fn set_seed(s: Option<u64>) {
    SEED.store(s.unwrap_or(0).max(if s.is_some() { 1 } else { 0 }), Ordering::Relaxed);
}

#[derive(Debug, Clone)]
pub struct Draw {
    /// multiply the profile rate by this (drawn syllable rate ÷ baseline median)
    pub rate_scale: f32,
    /// target p10–p90 pitch range of this utterance, semitones
    pub range_st: Option<f32>,
    /// target share of the utterance time that is pauses (0..1)
    pub pause_share: Option<f32>,
    /// W4: fitted pause model (from every aligned word gap of the real corpus); `None` = the baseline file has no `timing` section → the earlier static V2 rule applies
    pub timing: Option<Timing>,
}

/// W4 (EDITED 2026-11-24, uncompiled/untested): the PAUSE MODEL fitted from the graph — hazard[k-1] = P(a pause (>=100 ms) follows a word | k words since the last pause or the utterance start), and the pause-length
/// quantiles (p10, p50, p90 ms). Written by tools/voicebox-presentation/fit_variation.py into the baseline file's `timing` section. Variation stays ON; this replaces the hand rule where data exists.
#[derive(Debug, Clone)]
pub struct Timing {
    pub hazard: Vec<f32>,
    pub len: (f32, f32, f32),
}
impl Timing {
    pub fn p_pause(&self, words_since: usize) -> f32 {
        if self.hazard.is_empty() { return 0.0; }
        self.hazard[words_since.saturating_sub(1).min(self.hazard.len() - 1)]
    }
    pub fn len_ms(&self, u: f32) -> f32 { sample(Q { p10: self.len.0, p50: self.len.1, p90: self.len.2 }, u) }
}
fn timing_of(v: &serde_json::Value) -> Option<Timing> {
    let t = v.get("timing")?;
    let hazard: Vec<f32> = t.get("pause_hazard_by_words_since")?.as_array()?.iter().filter_map(|x| x.as_f64()).map(|x| x.clamp(0.0, 1.0) as f32).collect();
    let l = t.get("pause_len_ms")?;
    if hazard.is_empty() { return None; }
    Some(Timing { hazard, len: (l.get("p10")?.as_f64()? as f32, l.get("p50")?.as_f64()? as f32, l.get("p90")?.as_f64()? as f32) })
}

#[derive(Clone, Copy)]
struct Q { p10: f32, p50: f32, p90: f32 }

fn q_of(v: &serde_json::Value, key: &str) -> Option<Q> {
    let d = v.get("overall")?.get(key)?;
    Some(Q { p10: d.get("p10")?.as_f64()? as f32, p50: d.get("median")?.as_f64()? as f32, p90: d.get("p90")?.as_f64()? as f32 })
}

/// quantile function through (0.1, p10) (0.5, p50) (0.9, p90), clamped outside — a draw stays inside the baseline's p10–p90.
fn sample(q: Q, u: f32) -> f32 {
    if u <= 0.1 { q.p10 } else if u >= 0.9 { q.p90 } else if u < 0.5 { q.p10 + (q.p50 - q.p10) * (u - 0.1) / 0.4 } else { q.p50 + (q.p90 - q.p50) * (u - 0.5) / 0.4 }
}

fn fnv1a(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}
fn next(state: &mut u64) -> f32 {
    // xorshift64*
    *state ^= *state >> 12; *state ^= *state << 25; *state ^= *state >> 27;
    ((state.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32) / (1u64 << 24) as f32
}

fn baseline_path(profile: &str) -> std::path::PathBuf {
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    std::path::PathBuf::from(dir).join("voice").join("baselines").join(format!("{}.json", profile.replace(['/', '\\'], "_")))
}

/// Draw this utterance's variation, or `None` (fixed engine) when the profile has no baseline file / the file lacks the three distributions. `OZONE_AVB_OFF=vary` also gives `None`.
pub fn draw(profile: &str, text: &str) -> Option<Draw> {
    if !super::abl("vary") { return None; }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(baseline_path(profile)).ok()?).ok()?;
    let rate = q_of(&v, "syll_per_s")?;
    let seed = match SEED.load(Ordering::Relaxed) { 0 => fnv1a(text), s => s };
    let mut st = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let (ur, ug, up) = (next(&mut st), next(&mut st), next(&mut st));
    Some(Draw {
        rate_scale: if rate.p50 > 0.0 { (sample(rate, ur) / rate.p50).clamp(0.6, 1.6) } else { 1.0 },
        range_st: q_of(&v, "f0_range_st").map(|q| sample(q, ug)),
        pause_share: q_of(&v, "pause_share").map(|q| sample(q, up).clamp(0.0, 0.5)),
        timing: timing_of(&v),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_parses_hazard_and_lengths_and_indexes_by_words_since() {
        let j: serde_json::Value = serde_json::json!({"timing": {"pause_hazard_by_words_since": [0.02, 0.05, 0.12, 0.3], "pause_len_ms": {"p10": 110.0, "p50": 290.0, "p90": 610.0}}});
        let t = timing_of(&j).expect("timing parsed");
        assert_eq!(t.hazard.len(), 4);
        assert!((t.p_pause(1) - 0.02).abs() < 1e-6);
        assert!((t.p_pause(3) - 0.12).abs() < 1e-6);
        assert!((t.p_pause(99) - 0.3).abs() < 1e-6, "beyond the last bin pools into the last bin");
        assert!((t.len_ms(0.5) - 290.0).abs() < 1e-3);
        assert!(t.len_ms(0.0) >= 110.0 - 1e-3 && t.len_ms(1.0) <= 610.0 + 1e-3, "a draw never leaves p10..p90");
    }
    #[test]
    fn missing_or_empty_timing_is_none_never_invented() {
        assert!(timing_of(&serde_json::json!({})).is_none());
        assert!(timing_of(&serde_json::json!({"timing": {"pause_hazard_by_words_since": [], "pause_len_ms": {"p10": 1.0, "p50": 2.0, "p90": 3.0}}})).is_none());
    }
}
