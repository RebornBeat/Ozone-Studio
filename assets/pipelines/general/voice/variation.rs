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

#[derive(Debug, Clone, Copy)]
pub struct Draw {
    /// multiply the profile rate by this (drawn syllable rate ÷ baseline median)
    pub rate_scale: f32,
    /// target p10–p90 pitch range of this utterance, semitones
    pub range_st: Option<f32>,
    /// target share of the utterance time that is pauses (0..1)
    pub pause_share: Option<f32>,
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
    })
}
