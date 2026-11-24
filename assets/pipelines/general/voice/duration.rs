//! V1 — Klatt-style SEGMENTAL DURATION RULES for the formant engine (written 2026-11-24; EDITED, not yet compiled or tested).
//! Structure (Klatt 1976/1987, as cited in docs/ALL_MODALITIES_GAP_ANALYSIS_AND_TRAINING_PLAN_2026-11-24.md §1.2): every segment has an INHERENT duration and a MINIMUM duration; ordered rules each scale a
//! percentage PRCNT (starting at 100); `dur = (INHDUR − MINDUR) × PRCNT/100 + MINDUR`, so a segment can never be compressed below MINDUR and two shortening rules together shorten less than the sum
//! of their separate effects. The rule SET follows that structure; the numeric percentages and minimum fractions below are INITIAL values (the Klatt 1987 table could not be fetched), to be FITTED to the
//! human baseline (syllable rate / pause share p10–p90) — they are named constants so the fit changes numbers, not logic. `OZONE_AVB_OFF=dur` restores the earlier fixed multipliers.
use super::Unit;

/// Fraction of the inherent duration that is incompressible (MINDUR / INHDUR). Initial values.
pub const MIN_FRAC_VOWEL: f32 = 0.45;
pub const MIN_FRAC_SONORANT: f32 = 0.65;
pub const MIN_FRAC_FRICATIVE: f32 = 0.65;

/// Rule percentages (multipliers of PRCNT). COLD-START values only: when `<data_dir>/voice/duration_rules.json` exists (written by tools/voicebox-presentation/fit_duration_rules.py from the aligned human
/// speech on the graph) the fitted ratio replaces the constant, rule by rule; a rule the fit could not estimate (n < 30) keeps its constant. Which one was used is reported by `source()`.
pub const R_STRESS_PRIMARY: f32 = 1.15;
pub const R_STRESS_SECONDARY: f32 = 0.95;
pub const R_UNSTRESSED: f32 = 0.75;
pub const R_FUNCTION_WORD: f32 = 0.80;
pub const R_BEFORE_VOICED_OBSTRUENT: f32 = 1.20; // vowel lengthening before a voiced obstruent
pub const R_BEFORE_VOICELESS_OBSTRUENT: f32 = 0.92;
pub const R_CLUSTER_CONSONANT: f32 = 0.85; // consonant adjacent to another consonant (cluster shortening)
pub const R_WORD_INITIAL_CONSONANT: f32 = 1.05;
pub const R_PHRASE_FINAL_VOWEL: f32 = 1.40; // phrase-final lengthening of the last vowel
pub const R_PHRASE_FINAL_CODA: f32 = 1.15; // consonants after that vowel

struct Fitted { v: std::collections::HashMap<String, f32> }
fn fitted() -> &'static Fitted {
    static F: std::sync::OnceLock<Fitted> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let mut v = std::collections::HashMap::new();
        if std::env::var("OZONE_AVB_OFF").map(|o| o.split(',').any(|x| x.trim() == "fit")).unwrap_or(false) { return Fitted { v }; }
        if let Ok(t) = std::fs::read_to_string(std::path::Path::new(&dir).join("voice").join("duration_rules.json")) {
            if let Ok(j) = serde_json::from_str::<serde_json::Value>(&t) {
                if let Some(r) = j.get("rules").and_then(|r| r.as_object()) {
                    for (k, x) in r { if let Some(m) = x.get("median_ratio").and_then(|m| m.as_f64()) { v.insert(k.clone(), m as f32); } }
                }
            }
        }
        Fitted { v }
    })
}
/// The rule value: fitted when available, else the cold-start constant.
fn rv(name: &str, default: f32) -> f32 { fitted().v.get(name).copied().unwrap_or(default) }
/// "fitted(<n rules>)" or "cold-start constants" — for the render's provenance.
pub fn source() -> String { let n = fitted().v.len(); if n > 0 { format!("fitted({n} rules)") } else { "cold-start constants".to_string() } }

pub fn phrase_final_vowel() -> f32 { rv("phrase_final_vowel", R_PHRASE_FINAL_VOWEL) }
pub fn phrase_final_coda() -> f32 { rv("phrase_final_coda", R_PHRASE_FINAL_CODA) }

/// Context of one phone for the rules.
#[derive(Clone, Copy, Default)]
pub struct Ctx {
    pub vowel: bool,
    pub stress: u8,
    pub content: bool,
    pub next_voiced_obstruent: bool,
    pub next_voiceless_obstruent: bool,
    pub prev_consonant: bool,
    pub next_consonant: bool,
    pub word_initial: bool,
}

pub fn is_voiced_obstruent(sym: &str) -> bool {
    matches!(sym, "B" | "D" | "G" | "V" | "Z" | "ZH" | "JH" | "DH")
        || matches!(sym.chars().next(), Some('b' | 'd' | 'ɡ' | 'g' | 'v' | 'z' | 'ʒ' | 'ð' | 'ɣ' | 'β' | 'ʑ' | 'ʐ' | 'ɟ' | 'ɖ'))
}
pub fn is_voiceless_obstruent(sym: &str) -> bool {
    matches!(sym, "P" | "T" | "K" | "F" | "S" | "SH" | "CH" | "TH" | "HH")
        || matches!(sym.chars().next(), Some('p' | 't' | 'k' | 'f' | 's' | 'ʃ' | 'θ' | 'x' | 'χ' | 'ç' | 'ɕ' | 'ʂ' | 'c' | 'q' | 'ɸ' | 'ʈ'))
}

/// PRCNT (percent, 100 = inherent) for one phone, from its context. Vowels and consonants use different rule groups.
pub fn prcnt(c: &Ctx) -> f32 {
    let mut p = 100.0f32;
    if c.vowel {
        p *= if !c.content { R_FUNCTION_WORD } else if c.stress == 1 { rv("stress_primary", R_STRESS_PRIMARY) } else if c.stress == 2 { rv("stress_secondary", R_STRESS_SECONDARY) } else { rv("unstressed", R_UNSTRESSED) };
        if c.next_voiced_obstruent { p *= rv("before_voiced_obstruent", R_BEFORE_VOICED_OBSTRUENT); } else if c.next_voiceless_obstruent { p *= rv("before_voiceless_obstruent", R_BEFORE_VOICELESS_OBSTRUENT); }
    } else {
        if c.prev_consonant || c.next_consonant { p *= rv("cluster_consonant", R_CLUSTER_CONSONANT); }
        if c.word_initial { p *= rv("word_initial_consonant", R_WORD_INITIAL_CONSONANT); }
    }
    p
}

/// Only units that carry the phone's duration are rule-scaled: vowels / sonorants / frication. Stop closures and bursts keep their fixed short durations.
pub fn carries_duration(u: &Unit) -> bool {
    (u.voicing >= 0.5 && u.amp >= 0.3) || (u.noise.1 > 0.15 && u.ms >= 55.0)
}

pub fn min_fraction(u: &Unit, vowel: bool) -> f32 {
    if vowel { MIN_FRAC_VOWEL } else if u.voicing >= 0.5 { MIN_FRAC_SONORANT } else { MIN_FRAC_FRICATIVE }
}

/// `(INHDUR − MINDUR) × PRCNT/100 + MINDUR`
pub fn apply(inherent_ms: f32, min_frac: f32, prcnt: f32) -> f32 {
    let min = inherent_ms * min_frac;
    (inherent_ms - min) * prcnt / 100.0 + min
}
