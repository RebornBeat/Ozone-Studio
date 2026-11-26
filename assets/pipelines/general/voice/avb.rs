//! THE ARTIFICIAL VOICE BOX — owned renderer, first slice (docs/VOICE_BOX_GUIDE.md §3/§4, CONSCIOUSNESS_RESPONSE_INTEGRATION.md §5 V2/V3).
//!
//! Why this exists (operator 2026-11-17): the Voice Box is OUR capability, not a wrapper around a system speech engine or Whisper. piper /
//! espeak-ng / a neural vocoder are optional RENDERERS that can plug in beside it; this one needs no external binary, no model file and no root —
//! it is pure computation, so the Voice Box works anywhere the pipeline runs. Whisper (ASR) is an optional INPUT plug-in and is never required.
//!
//! Two representations, kept apart on purpose (guide §3):
//!   * CONTROL  — `plan()`: text → `Vec<Frame>` = VOICE_STATE(t) sampled every 5 ms (F0(t), F1..F3(t), amplitude, voicing, noise colour, nasality).
//!   * ACOUSTIC — `render()`: frames + `Profile` → 16-bit mono WAV through a source–filter model (glottal source + three formant resonators +
//!                a shaped-noise path), the classic Klatt-style structure.
//! A `Profile` is the identity-manifold's first dimensions (guide §4): a REGION of parameters, not a single voice. Built-in profiles ship in
//! code; CUSTOM profiles are JSON files in `<data_dir>/voice/profiles/*.json`, every field optional and clamped to a safe range.
//!
//! HONEST LIMITS: the text→sound rules are a small letter-to-sound table (English-ish), so the speech is robotic and approximate. That is the
//! floor engine; quality climbs by replacing `plan()`'s unit rules (a real G2P) and `render()`'s source (a neural vocoder) without touching the
//! callers. Nothing here pretends to be a neural voice.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SAMPLE_RATE: u32 = 22_050;
/// ENGINE STAGES (intelligibility plan S1–S3, applied 2026-11-24 from the ablation in docs/evidence/voice-ablation/): `vot` (aspiration after p/t/k, stronger bursts), `locus` (place-dependent burst/closure
/// formants + a 45 ms transition into the following vowel), `poles` (F4/F5 resonators — the largest spectral gain, 12.6 % closer to Piper), `nasal` (notch for M/N/NG), `fric` (re-tuned fricative
/// centres/levels). ON by default; `OZONE_AVB_OFF=vot,locus,…` (or `all`) switches stages off for comparison. NOTE: none of these alone or together crossed the intelligibility gate (WER ~94–101 %) —
/// they are measured steps, and the voice stays under the acceptance gate (tools/ears-mcp/voice_acceptance.py) until the learned tables land.
fn abl(flag: &str) -> bool { !std::env::var("OZONE_AVB_OFF").map(|v| v.split(',').any(|x| x.trim() == flag || x.trim() == "all")).unwrap_or(false) }
const FRAME_MS: f32 = 5.0;

/// A voice region: how the Voice Box chooses to sound. Every field is a clamped number so a custom profile can never break the renderer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// Base pitch, Hz (60..400).
    pub f0_hz: f32,
    /// Intonation depth multiplier (0..2): 0 = monotone, 1 = natural accents/declination.
    pub intonation: f32,
    /// Speaking rate multiplier (0.4..2.5).
    pub rate: f32,
    /// Vocal-tract scale (0.7..1.4): < 1 = longer tract / deeper timbre, > 1 = shorter / brighter.
    pub tract: f32,
    /// Aspiration noise mixed into the voiced source (0..1).
    pub breathiness: f32,
    /// Pitch/amplitude irregularity (0..1).
    pub roughness: f32,
    /// Spectral tilt: 0 = dark, 1 = bright (0..1).
    pub brightness: f32,
    /// Output level (0.1..1).
    pub intensity: f32,
    /// 0 = fully voiced speech, 1 = whisper (no glottal source at all).
    pub whisper: f32,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { name: "ozone-default".into(), f0_hz: 130.0, intonation: 1.0, rate: 1.0, tract: 1.0, breathiness: 0.08, roughness: 0.04, brightness: 0.5, intensity: 0.8, whisper: 0.0 }
    }
}

impl Profile {
    fn clamped(mut self) -> Profile {
        let c = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.f0_hz = c(self.f0_hz, 60.0, 400.0);
        self.intonation = c(self.intonation, 0.0, 2.0);
        self.rate = c(self.rate, 0.4, 2.5);
        self.tract = c(self.tract, 0.7, 1.4);
        self.breathiness = c(self.breathiness, 0.0, 1.0);
        self.roughness = c(self.roughness, 0.0, 1.0);
        self.brightness = c(self.brightness, 0.0, 1.0);
        self.intensity = c(self.intensity, 0.1, 1.0);
        self.whisper = c(self.whisper, 0.0, 1.0);
        self.name = self.name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(48).collect();
        if self.name.is_empty() {
            self.name = "custom".into();
        }
        self
    }
}

/// The profiles that ship in code.
pub fn builtin_profiles() -> Vec<Profile> {
    let d = Profile::default();
    vec![
        d.clone(),
        Profile { name: "ozone-deep".into(), f0_hz: 95.0, tract: 0.85, brightness: 0.35, rate: 0.92, ..d.clone() },
        Profile { name: "ozone-bright".into(), f0_hz: 190.0, tract: 1.15, brightness: 0.7, rate: 1.05, ..d.clone() },
        Profile { name: "ozone-calm".into(), f0_hz: 120.0, intonation: 0.6, rate: 0.85, breathiness: 0.15, intensity: 0.65, ..d.clone() },
        Profile { name: "ozone-whisper".into(), whisper: 1.0, breathiness: 0.5, intensity: 0.6, ..d.clone() },
        Profile { name: "ozone-flat".into(), intonation: 0.0, roughness: 0.0, breathiness: 0.0, ..d },
    ]
}

/// Custom profiles from `<data_dir>/voice/profiles/*.json` (a malformed file is skipped and named in the second return value, never silently).
pub fn load_custom_profiles(data_dir: &Path) -> (Vec<Profile>, Vec<String>) {
    let dir = data_dir.join("voice").join("profiles");
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(&dir) else { return (ok, bad) };
    let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect();
    files.sort();
    for f in files {
        match std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Profile>(&t).ok()) {
            Some(mut p) => {
                if p.name == Profile::default().name {
                    p.name = f.file_stem().and_then(|s| s.to_str()).unwrap_or("custom").to_string();
                }
                ok.push(p.clamped());
            }
            None => bad.push(f.display().to_string()),
        }
    }
    (ok, bad)
}

/// Resolve a profile by name (built-in, then custom), then apply inline overrides (a JSON object of Profile fields).
thread_local! { static PROFILE_NOTES: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new()); }
thread_local! { static PROVENANCE: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None); }
thread_local! { static CELL_COV: std::cell::RefCell<[u32; 3]> = std::cell::RefCell::new([0; 3]); }
/// Where the last resolved profile came from (graph container id vs files/builtin).
pub fn take_provenance() -> Option<String> { PROVENANCE.with(|c| c.borrow_mut().take()) }
/// K3/K4 (EDITED 2026-11-25, uncompiled/untested): COVERAGE of the trajectory-cell lookups of the last render: how many vowel edges were served by a full context cell (own place × other-side place), by the coarser place cell, or by NO fitted cell (hand value) — so a WER change is attributable to graph coverage and thin cells are visible, never hidden.
pub fn take_cell_coverage() -> serde_json::Value { CELL_COV.with(|c| { let v = *c.borrow_mut(); *c.borrow_mut() = [0; 3]; let n = (v[0] + v[1] + v[2]).max(1) as f64; serde_json::json!({ "full_cell": v[0], "place_cell": v[1], "no_fitted_cell": v[2], "fitted_share": ((v[0] + v[1]) as f64 / n * 1000.0).round() / 1000.0 }) }) }
/// K3: BACKOFF lookup. Tables may carry context cells `V|own|other` (own = the neighbour on the transition side, other = the neighbour on the far side, both place classes) beside the place cells `V|own`; the most specific cell wins, else the coarser one, else None (hand value stays). Each lookup is counted.
fn cell_lookup(map: &std::collections::HashMap<String, [f32; 3]>, v: &str, own: &str, other: &str) -> Option<[f32; 3]> {
    if let Some(d) = map.get(&format!("{v}|{own}|{other}")) { CELL_COV.with(|c| c.borrow_mut()[0] += 1); return Some(*d); }
    if let Some(d) = map.get(&format!("{v}|{own}")) { CELL_COV.with(|c| c.borrow_mut()[1] += 1); return Some(*d); }
    CELL_COV.with(|c| c.borrow_mut()[2] += 1); None
}
/// Notes from the last profile resolution on this thread (a requested profile/class that was NOT found). Entries starting with `ERROR:` make the render fail loudly; others are reported beside the audio. Never silent.
pub fn take_profile_notes() -> Vec<String> { PROFILE_NOTES.with(|c| std::mem::take(&mut *c.borrow_mut())) }
pub fn resolve_profile(name: Option<&str>, overrides: Option<&serde_json::Value>, data_dir: &Path) -> Profile {
    let want = name.unwrap_or("ozone-default").trim().trim_start_matches("avb:").to_lowercase();
    let want = if want.is_empty() || want == "avb" || want == "default" { "ozone-default".to_string() } else { want };
    // H13 (EDITED 2026-11-25, uncompiled/untested): a requested SPEAKER CLASS (profile_params.speaker_class, e.g. "female") selects the CLASS profile `ozone-<language>-<class>` (made from measured class medians by make_class_profiles.py) instead of the pooled default; a class that has no profile is an ERROR, not the pooled voice
    let class = overrides.and_then(|v| v.get("speaker_class")).and_then(|v| v.as_str()).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let lang = overrides.and_then(|v| v.get("language")).and_then(|v| v.as_str()).unwrap_or("en").to_lowercase();
    let want = match (&class, want.as_str()) { (Some(c), "ozone-default") => format!("ozone-{lang}-{c}"), _ => want };
    // X7 (EDITED 2026-11-25, uncompiled/untested): a profile the HOST resolved from the graph (`profile_params.profile_resolved` = {name, container_id, params}) wins over the cache files; its provenance (the container id) is noted beside the audio. Without it, the cache files are used as before.
    let resolved = overrides.and_then(|v| v.get("profile_resolved")).and_then(|r| { let mut p = serde_json::from_value::<Profile>(r.get("params")?.clone()).ok()?; p.name = r.get("name").and_then(|n| n.as_str()).unwrap_or(&p.name).to_string(); let cid = r.get("container_id").and_then(|c| c.as_u64()); Some((p, cid)) });
    // informational provenance (NOT an error note: the evaluation harness requires `error` empty) — returned in the render's `profiles.profile_source`
    PROVENANCE.with(|c| *c.borrow_mut() = Some(match &resolved { Some((p, cid)) => format!("graph: profile '{}' (container {})", p.name, cid.map(|c| c.to_string()).unwrap_or_else(|| "?".into())), None => "files/builtin (no graph-resolved profile in the request)".to_string() }));
    let found = if let Some((p, _)) = resolved { Some(p) } else { builtin_profiles().into_iter().chain(load_custom_profiles(data_dir).0).find(|p| p.name.to_lowercase() == want) };
    if found.is_none() {
        PROFILE_NOTES.with(|c| c.borrow_mut().push(if class.is_some() { format!("ERROR: no class profile '{want}' (run make_class_profiles.py) — the pooled default is NOT used for a class request") } else { format!("profile '{want}' not found — the default profile was used") }));
    }
    let mut p = found.unwrap_or_default();
    if let Some(o) = overrides.and_then(|v| v.as_object()) {
        let mut v = serde_json::to_value(&p).unwrap_or_default();
        if let Some(m) = v.as_object_mut() {
            for (k, val) in o {
                if m.contains_key(k) && k != "name" {
                    m.insert(k.clone(), val.clone());
                }
            }
        }
        if let Ok(q) = serde_json::from_value::<Profile>(v) {
            p = q;
        }
    }
    p.clamped()
}

/// The consciousness's emotional state as the ConsciousnessStore reports it (never invented): valence -1..1, arousal/dominance/stability 0..1.
/// `stability` of exactly 0.0 means the store has not computed one — it is then ignored, not treated as "very unstable".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Emotion {
    pub primary: String,
    pub valence: f32,
    pub arousal: f32,
    pub dominance: f32,
    pub stability: f32,
}

/// VOICE POLICY (guide §4: "the Voice Box says I can produce this; the Voice Policy says I choose to sound like this"): the identity's profile is
/// the REGION; the emotion moves the voice INSIDE it by at most `variation` (0 = locked to the profile, 1 = the full modulation below). Deterministic
/// and bounded — the same state always yields the same voice, and the snapshot returned says exactly which parameter moved from what to what.
/// How a mood/stress state would move ANY voice, as relative changes (independent of the profile it is applied to). The same numbers [`modulate`] applies; exposed so the
/// consciousness's voice-selection judgment can see them as EVIDENCE and decide how much to amplify (deeper / softer / whisper-ier from its chosen profile).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Deltas {
    pub rate_mult: f32,
    pub f0_semitones: f32,
    pub intensity_mult: f32,
    pub intonation_mult: f32,
    pub brightness_add: f32,
    pub breathiness_add: f32,
    pub tract_mult: f32,
    pub roughness_add: f32,
}

pub fn deltas(e: &Emotion, variation: f32) -> Deltas {
    let v = if variation.is_finite() { variation.clamp(0.0, 1.0) } else { 0.0 };
    let (val, aro, dom) = (e.valence.clamp(-1.0, 1.0), (e.arousal.clamp(0.0, 1.0) - 0.5) * 2.0, (e.dominance.clamp(0.0, 1.0) - 0.5) * 2.0);
    Deltas {
        rate_mult: 1.0 + 0.30 * aro * v,                         // aroused → faster, calm → slower
        f0_semitones: 3.0 * aro * v + 1.5 * val * v,              // aroused/positive → higher
        intensity_mult: 1.0 + 0.25 * aro * v,
        intonation_mult: 1.0 + 0.4 * val * v,                     // positive → more animated, negative → flatter
        brightness_add: 0.3 * val * v,
        breathiness_add: 0.15 * (-val).max(0.0) * v,              // negative → breathier
        tract_mult: 1.0 - 0.06 * dom * v,                         // dominant → a touch deeper
        roughness_add: if e.stability > 0.0 { 0.3 * (1.0 - e.stability.clamp(0.0, 1.0)) * v } else { 0.0 }, // a stability the store never computed (0.0) is ignored
    }
}

pub fn modulate(base: &Profile, e: &Emotion, variation: f32) -> (Profile, serde_json::Value) {
    let v = if variation.is_finite() { variation.clamp(0.0, 1.0) } else { 0.0 };
    let d = deltas(e, variation);
    let mut p = base.clone();
    p.rate = base.rate * d.rate_mult;
    p.f0_hz = base.f0_hz * 2f32.powf(d.f0_semitones / 12.0);
    p.intensity = base.intensity * d.intensity_mult;
    p.intonation = base.intonation * d.intonation_mult;
    p.brightness = base.brightness + d.brightness_add;
    p.breathiness = base.breathiness + d.breathiness_add;
    p.tract = base.tract * d.tract_mult;
    p.roughness = base.roughness + d.roughness_add;
    let p = p.clamped();
    let mut moved = serde_json::Map::new();
    let pairs: [(&str, f32, f32); 8] = [
        ("rate", base.rate, p.rate), ("f0_hz", base.f0_hz, p.f0_hz), ("intensity", base.intensity, p.intensity), ("intonation", base.intonation, p.intonation),
        ("brightness", base.brightness, p.brightness), ("breathiness", base.breathiness, p.breathiness), ("tract", base.tract, p.tract), ("roughness", base.roughness, p.roughness),
    ];
    for (k, a, b) in pairs {
        if (a - b).abs() > 1e-4 {
            moved.insert(k.to_string(), serde_json::json!({ "from": (a * 1000.0).round() / 1000.0, "to": (b * 1000.0).round() / 1000.0 }));
        }
    }
    let snap = serde_json::json!({ "profile": base.name, "allowed_variation": v, "emotion": e, "moved": moved });
    (p, snap)
}

/// How a [`Profile`] drives a NEURAL renderer (Piper). The profile stays the CONTROL layer (guide §3/§4); a neural renderer is a plug-in that
/// realises as much of it as the model allows: rate → `length_scale`; intonation → `noise_scale` (prosodic variation); roughness/breathiness →
/// `noise_w` (timing variation); pitch (`f0_hz` relative to the default profile's 130 Hz) → a post-render resample+tempo shift; brightness → a
/// treble shelf; intensity → volume. Not realisable by a single-voice neural model (so ignored there, documented): `tract`, true breathiness
/// timbre, and `whisper` (a whispering profile is rendered by the formant engine instead).
#[derive(Debug, Clone, PartialEq)]
pub struct NeuralParams {
    pub length_scale: f32,
    pub noise_scale: f32,
    pub noise_w: f32,
    /// pitch ratio vs the base voice (1.0 = unchanged), clamped to a range that stays natural
    pub pitch_ratio: f32,
    pub treble_db: f32,
    pub volume: f32,
}

pub fn neural_params(p: &Profile) -> NeuralParams {
    let c = |v: f32, lo: f32, hi: f32| v.clamp(lo, hi);
    NeuralParams {
        length_scale: c(1.0 / p.rate.max(0.1), 0.45, 2.2),
        noise_scale: c(0.667 * p.intonation.max(0.05), 0.2, 1.3),
        noise_w: c(0.8 * (1.0 + 0.5 * p.roughness + 0.3 * p.breathiness), 0.4, 1.4),
        pitch_ratio: c(p.f0_hz / 130.0, 0.75, 1.35),
        treble_db: c((p.brightness - 0.5) * 12.0, -6.0, 6.0),
        volume: c(p.intensity / 0.8, 0.3, 1.25),
    }
}

/// VOICE_STATE(t) at one instant (guide §3: every parameter is a function of time).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub f0: f32,
    pub f1: f32,
    pub f2: f32,
    pub f3: f32,
    /// 0..1 overall amplitude (0 = silence).
    pub amp: f32,
    /// 0..1 glottal-source share (0 = noise only).
    pub voicing: f32,
    /// frication noise: centre Hz and level 0..1.
    pub noise_hz: f32,
    pub noise_amp: f32,
    pub nasal: f32,
}


// ── LEARNED ARTICULATION TABLES (S5 of the intelligibility plan; written 2026-11-24) ─────────────────────────────────────────────────────────────────────────────────────────────────────
// `OZONE_AVB_TABLES=<file>` points at a `phone_tables_<profile>.json` written by tools/voicebox-presentation/fit_phone_acoustics.py (graph + native Measure; fit_phone_tables.py is LEGACY — comparison only until the graph path has run and passed its gate) (per-phone medians measured on aligned REAL speech: duration and, for
// vowels, F1–F3). A phone present in the table gets its measured duration (and, for a plain vowel, its measured formants); a phone ABSENT from the table keeps the hand table above — nothing is
// invented. Diphthongs keep their two glide targets (the alignment measures one mid-vowel point). Stops keep their closure+burst structure (VOT/burst measurements are not in the tables yet).
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneEntry {
    /// measured duration — OPTIONAL: a table may carry formants only (the held-out gate 2026-11-24 rejected measured 10 ms-quantised durations as inherent durations: 55.3 % vs 45.8 % WER with the hand durations), in which case the hand duration stays
    pub ms: Option<f32>,
    pub f: Option<[f32; 3]>,
    /// X10: measured noise-band centre of a fricative (spectral centroid of the aligned span), Hz
    pub noise_hz: Option<f32>,
    /// X10: measured burst centre of a stop (centroid of the last 20 ms of its span), Hz
    pub burst_hz: Option<f32>,
}
pub fn parse_tables(v: &serde_json::Value) -> std::collections::HashMap<String, PhoneEntry> {
    let mut out = std::collections::HashMap::new();
    if let Some(ph) = v.get("phones").and_then(|p| p.as_object()) {
        for (k, e) in ph {
            let ms = e.get("ms").and_then(|x| x.as_f64()).map(|m| m as f32);
            let f = e.get("f").and_then(|x| x.as_array()).and_then(|a| if a.len() == 3 { Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) } else { None });
            let noise_hz = e.get("noise_hz").and_then(|x| x.as_f64()).map(|m| m as f32);
            let burst_hz = e.get("burst_hz").and_then(|x| x.as_f64()).map(|m| m as f32);
            if ms.is_none() && f.is_none() && noise_hz.is_none() && burst_hz.is_none() { continue; } // nothing measured for this phone
            out.insert(k.clone(), PhoneEntry { ms, f, noise_hz, burst_hz });
        }
    }
    out
}
fn tables() -> &'static std::collections::HashMap<String, PhoneEntry> {
    static T: std::sync::OnceLock<std::collections::HashMap<String, PhoneEntry>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        tables_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).map(|v| parse_tables(&v)).unwrap_or_default()
    })
}
/// W3 (EDITED 2026-11-24, uncompiled/untested): where the fitted phone tables come from. `OZONE_AVB_TABLES=<file>` wins (experiments); otherwise `<data_dir>/voice/phone_tables/default.json` when it
/// exists (written by tools/voicebox-presentation/fit_phone_acoustics.py from aligned REAL speech on the graph). `OZONE_AVB_OFF=tables` disables the default-path load (ablation only). No file = the hand
/// table above, and `tables_source()` says so.
fn tables_path() -> Option<String> {
    if let Ok(p) = std::env::var("OZONE_AVB_TABLES") { return Some(p); }
    if std::env::var("OZONE_AVB_OFF").map(|o| o.split(',').any(|x| x.trim() == "tables")).unwrap_or(false) { return None; }
    let d = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let f = std::path::Path::new(&d).join("voice").join("phone_tables").join("default.json");
    if f.exists() { Some(f.to_string_lossy().into_owned()) } else { None }
}
/// "fitted(<n> phones)" or "hand table" — render provenance.
pub fn tables_source() -> String {
    let n = tables().len();
    if n > 0 { format!("fitted({n} phones)") } else { "hand table".to_string() }
}
/// X8/X9 (EDITED 2026-11-25, uncompiled/untested): FITTED TRAJECTORY + SOURCE sections of the same table file. `transitions`: per place class the measured transition time INTO a vowel (`in_ms`) and OUT of it (`out_ms`) — they replace the fixed
/// 18 ms / 45 ms blends — and `onset` / `offset` deflections (Hz added to the vowel's nucleus formants right at its edge, per vowel and neighbouring place class; the locus effect measured, not assumed). `f0_model`: accent bump per stress,
/// phrase declination, final fall, question rise (st). Every value is optional: absent = the hand constant stays; `OZONE_AVB_OFF=fittrans` / `fitf0` switch the groups off for comparison.
#[derive(Clone, Debug, Default)]
pub struct Traj {
    pub in_ms: std::collections::HashMap<String, f32>,
    pub out_ms: std::collections::HashMap<String, f32>,
    pub default_in_ms: Option<f32>,
    pub default_out_ms: Option<f32>,
    pub onset: std::collections::HashMap<String, [f32; 3]>,
    pub offset: std::collections::HashMap<String, [f32; 3]>,
    pub bump_primary_st: Option<f32>,
    pub bump_secondary_st: Option<f32>,
    pub decl_statement_st: Option<f32>,
    pub decl_continuation_st: Option<f32>,
    pub final_fall_st: Option<f32>,
    pub question_rise_st: Option<f32>,
}
pub fn parse_traj(v: &serde_json::Value) -> Traj {
    let mut t = Traj::default();
    let fnum = |x: Option<&serde_json::Value>| x.and_then(|y| y.as_f64()).map(|y| y as f32);
    if let Some(tr) = v.get("transitions") {
        for (src, dst) in [("in_ms", &mut t.in_ms), ("out_ms", &mut t.out_ms)] {
            if let Some(o) = tr.get(src).and_then(|x| x.as_object()) { for (k, x) in o { if let Some(n) = x.as_f64() { dst.insert(k.clone(), n as f32); } } }
        }
        t.default_in_ms = fnum(tr.get("default_in_ms"));
        t.default_out_ms = fnum(tr.get("default_out_ms"));
        for (src, dst) in [("onset", &mut t.onset), ("offset", &mut t.offset)] {
            if let Some(o) = tr.get(src).and_then(|x| x.as_object()) {
                for (k, x) in o { if let Some(a) = x.as_array() { if a.len() == 3 { if let (Some(p), Some(q), Some(r)) = (a[0].as_f64(), a[1].as_f64(), a[2].as_f64()) { dst.insert(k.clone(), [p as f32, q as f32, r as f32]); } } } }
            }
        }
    }
    if let Some(m) = v.get("f0_model") {
        t.bump_primary_st = fnum(m.get("accent_bump_primary_st"));
        t.bump_secondary_st = fnum(m.get("accent_bump_secondary_st"));
        t.decl_statement_st = fnum(m.get("declination_statement_st"));
        t.decl_continuation_st = fnum(m.get("declination_continuation_st"));
        t.final_fall_st = fnum(m.get("final_fall_st"));
        t.question_rise_st = fnum(m.get("question_rise_st"));
    }
    t
}
fn traj() -> &'static Traj {
    static T: std::sync::OnceLock<Traj> = std::sync::OnceLock::new();
    T.get_or_init(|| tables_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).map(|v| parse_traj(&v)).unwrap_or_default())
}
/// K6 (EDITED 2026-11-25, uncompiled/untested): MEASURED function-word vowel CENTRALISATION. `<data_dir>/voice/reductions.json` = the output of fit_reductions.py (`{"reductions": {"function_word_formant_shift": s, ...}}`, s < 1 = pulled toward the schwa centre; measured as the mean distance of function-word vowel formants to the schwa centre relative to content-word tokens of the SAME vowel). Absent file / absent value = no change; `OZONE_AVB_OFF=reduce` switches it off for comparison.
/// L5 SAME-WORD RETRIEVAL (2026-11-26): the measured p50 duration (ms) of `phone` with `stress` at position `pos` of `word`, from
/// `<OZONE_ZSEI_DATA_DIR>/voice/same_word.json` (written by install_same_word.py from graph_tokens results). STRESS IS TRANSLATED, NOT
/// STRIPPED (operator 2026-11-26): the engine's (symbol, stress 0/1/2) is looked up as the ARPAbet label `<SYM><stress>` (e.g. AH1); a bare
/// `<SYM>` entry is used ONLY when the graph carries no stress marking for that phone at that position (an unmarked alignment); a measurement
/// of a DIFFERENT stress is never used. No nearest word, no other phone; None keeps the rule duration.
pub fn same_word_ms(word: &str, pos: usize, phone: &str, stress: u8) -> Option<f32> {
    static T: std::sync::OnceLock<Option<serde_json::Value>> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        std::fs::read_to_string(std::path::Path::new(&dir).join("voice").join("same_word.json")).ok().and_then(|t| serde_json::from_str(&t).ok())
    }).as_ref()?;
    let base = phone.trim_end_matches(|c: char| c.is_ascii_digit()).to_uppercase();
    let at = t.get("words")?.get(word.to_lowercase())?.get(pos.to_string())?.as_object()?;
    let marked = at.keys().any(|k| k.trim_start_matches(base.as_str()).chars().next().map_or(false, |c| c.is_ascii_digit()) && k.starts_with(base.as_str()));
    let entry = if marked { at.get(&format!("{base}{stress}"))? } else { at.get(&base)? };
    entry.get("p50_ms")?.as_f64().map(|x| x as f32).filter(|x| x.is_finite() && *x > 0.0)
}

pub fn function_word_shift() -> Option<f32> {
    static R: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *R.get_or_init(|| {
        let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        std::fs::read_to_string(std::path::Path::new(&dir).join("voice").join("reductions.json")).ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("reductions").and_then(|r| r.get("function_word_formant_shift")).and_then(|x| x.as_f64()))
            .map(|x| x as f32).filter(|x| x.is_finite() && *x > 0.0 && *x <= 1.5)
    })
}
/// place class of a phone symbol for the transition tables
pub fn place_of(sym: &str) -> &'static str {
    match sym {
        "P" | "B" | "M" | "F" | "V" | "W" => "labial",
        "T" | "D" | "N" | "S" | "Z" | "L" | "R" | "TH" | "DH" => "alveolar",
        "SH" | "ZH" | "CH" | "JH" | "Y" => "palatal",
        "K" | "G" | "NG" => "velar",
        "HH" => "glottal",
        _ => if is_vowel(sym) { "vowel" } else { "other" },
    }
}
/// "fitted(trajectories …)" for the render provenance
pub fn traj_source() -> String {
    let t = traj();
    let n = t.in_ms.len() + t.out_ms.len() + t.onset.len() + t.offset.len();
    let f0 = [t.bump_primary_st, t.bump_secondary_st, t.decl_statement_st, t.decl_continuation_st, t.final_fall_st, t.question_rise_st].iter().filter(|x| x.is_some()).count();
    if n + f0 > 0 { format!("fitted({} transition values, {} f0 values)", n, f0) } else { "hand constants".to_string() }
}
/// Apply a measured entry to the units a phone expanded to (pure; the table is a parameter so it is testable).
pub(crate) fn apply_table(sym: &str, units: &mut [Unit], t: &std::collections::HashMap<String, PhoneEntry>) {
    let Some(e) = t.get(sym) else { return };
    // X10: a stop (closure + burst) takes its measured burst centre; structure and durations stay
    if units.len() == 2 && abl("fitcons") { if let Some(hz) = e.burst_hz { if units[1].noise.1 > 0.0 { units[1].noise.0 = hz.clamp(300.0, 7500.0); } } return; }
    if units.len() != 1 { return } // diphthongs keep their two glide targets
    if abl("fitcons") && !is_vowel(sym) { if let Some(hz) = e.noise_hz { if units[0].noise.1 > 0.0 { units[0].noise.0 = hz.clamp(300.0, 7500.0); } } }
    let u = &mut units[0];
    if let Some(ms) = e.ms { u.ms = ms.clamp(30.0, 300.0); }
    if is_vowel(sym) {
        if let Some(f) = e.f { u.f = f; }
    }
}

thread_local! {
    /// (label, start_ms, end_ms) of every segment of the LAST plan on this thread — exported by `Speak {return_segments}` so a real recording can be aligned to the engine's own exact phone boundaries (DTW).
    static LAST_SEGMENTS: std::cell::RefCell<Vec<(String, f32, f32)>> = std::cell::RefCell::new(Vec::new());
}
pub fn last_segments() -> Vec<(String, f32, f32)> {
    LAST_SEGMENTS.with(|c| c.borrow().clone())
}

#[derive(Clone, Copy)]
struct Unit {
    /// target formants (Hz); amp; voicing; noise (centre, level); duration (ms) at rate 1.0
    f: [f32; 3],
    amp: f32,
    voicing: f32,
    noise: (f32, f32),
    ms: f32,
    accent: bool,
}

const SIL: Unit = Unit { f: [500.0, 1500.0, 2500.0], amp: 0.0, voicing: 0.0, noise: (0.0, 0.0), ms: 70.0, accent: false };

fn vowel(f1: f32, f2: f32, f3: f32, ms: f32) -> Unit {
    Unit { f: [f1, f2, f3], amp: 1.0, voicing: 1.0, noise: (0.0, 0.0), ms, accent: true }
}
fn cons_voiced(f: [f32; 3], amp: f32, ms: f32) -> Unit {
    Unit { f, amp, voicing: 1.0, noise: (0.0, 0.0), ms, accent: false }
}
fn fric(center: f32, level: f32, voiced: bool, ms: f32) -> Unit {
    Unit { f: [400.0, 1600.0, 2600.0], amp: if voiced { 0.35 } else { 0.0 }, voicing: if voiced { 0.7 } else { 0.0 }, noise: (center, level), ms, accent: false }
}
fn burst(center: f32, voiced: bool) -> [Unit; 2] {
    // closure (silence, or a voiced murmur) then a short burst of noise
    let (cf, bf) = if abl("locus") {
        // place locus: labial low F2, alveolar mid-high F2/F3, velar F2 pinch (centre of the burst decides the place)
        let loc = if center < 1000.0 { [350.0, 800.0, 2200.0] } else if center >= 3000.0 { [350.0, 1700.0, 2650.0] } else { [350.0, 1900.0, 2450.0] };
        (loc, loc)
    } else { ([300.0, 1400.0, 2500.0], [500.0, 1500.0, 2500.0]) };
    let blevel = if abl("vot") { 0.9 } else { 0.8 };
    [Unit { f: cf, amp: if voiced { 0.15 } else { 0.0 }, voicing: if voiced { 1.0 } else { 0.0 }, noise: (0.0, 0.0), ms: 45.0, accent: false }, Unit { f: bf, amp: 0.1, voicing: 0.0, noise: (center, blevel), ms: 22.0, accent: false }]
}
fn aspiration(center: f32) -> Unit {
    let f = if center < 1000.0 { [350.0, 800.0, 2200.0] } else if center >= 3000.0 { [350.0, 1700.0, 2650.0] } else { [350.0, 1900.0, 2450.0] };
    Unit { f, amp: 0.25, voicing: 0.0, noise: (1800.0 + 0.3 * center, 0.45), ms: 40.0, accent: false }
}

fn is_vowel(sym: &str) -> bool {
    matches!(sym, "IY" | "IH" | "EH" | "AE" | "AA" | "AO" | "UH" | "UW" | "AH" | "ER" | "EY" | "AY" | "AW" | "OW" | "OY") || ipa::is_vowel(sym)
}

#[path = "ipa.rs"]
pub mod ipa;
#[path = "duration.rs"]
pub mod duration;
#[path = "variation.rs"]
pub mod variation;

/// ARPAbet phoneme (from the front-end) → acoustic target units (formants, voicing, noise, duration). Klatt-style targets; diphthongs are two glide targets;
/// stops are closure + burst; affricates are stop + fricative.
fn phone_units(sym: &str, stress: u8, out: &mut Vec<Unit>) {
    match sym {
        "IY" => out.push(vowel(270.0, 2290.0, 3010.0, 130.0)),
        "IH" => out.push(vowel(390.0, 1990.0, 2550.0, 95.0)),
        "EH" => out.push(vowel(530.0, 1840.0, 2480.0, 110.0)),
        "AE" => out.push(vowel(660.0, 1720.0, 2410.0, 140.0)),
        "AA" => out.push(vowel(730.0, 1090.0, 2440.0, 140.0)),
        "AO" => out.push(vowel(570.0, 840.0, 2410.0, 140.0)),
        "UH" => out.push(vowel(440.0, 1020.0, 2240.0, 95.0)),
        "UW" => out.push(vowel(300.0, 870.0, 2240.0, 130.0)),
        "AH" => {
            if stress == 0 {
                out.push(vowel(500.0, 1500.0, 2500.0, 65.0))
            } else {
                out.push(vowel(640.0, 1190.0, 2390.0, 95.0))
            }
        }
        "ER" => out.push(vowel(490.0, 1350.0, 1690.0, 130.0)),
        "EY" => {
            out.push(vowel(530.0, 1840.0, 2480.0, 85.0));
            out.push(vowel(390.0, 1990.0, 2550.0, 70.0));
        }
        "AY" => {
            out.push(vowel(730.0, 1090.0, 2440.0, 95.0));
            out.push(vowel(390.0, 1990.0, 2550.0, 70.0));
        }
        "AW" => {
            out.push(vowel(730.0, 1090.0, 2440.0, 95.0));
            out.push(vowel(440.0, 1020.0, 2240.0, 70.0));
        }
        "OW" => {
            out.push(vowel(570.0, 840.0, 2410.0, 95.0));
            out.push(vowel(440.0, 1020.0, 2240.0, 70.0));
        }
        "OY" => {
            out.push(vowel(570.0, 840.0, 2410.0, 95.0));
            out.push(vowel(390.0, 1990.0, 2550.0, 70.0));
        }
        "M" => out.push(cons_voiced([250.0, 1100.0, 2200.0], 0.5, 80.0)),
        "N" => out.push(cons_voiced([250.0, 1500.0, 2500.0], 0.5, 75.0)),
        "NG" => out.push(cons_voiced([250.0, 2000.0, 2700.0], 0.5, 85.0)),
        "L" => out.push(cons_voiced([360.0, 1300.0, 2500.0], 0.7, 70.0)),
        "R" => out.push(cons_voiced([310.0, 1060.0, 1380.0], 0.7, 70.0)),
        "W" => out.push(cons_voiced([300.0, 610.0, 2200.0], 0.55, 65.0)),
        "Y" => out.push(cons_voiced([280.0, 2200.0, 3000.0], 0.55, 60.0)),
        "HH" => out.push(Unit { f: [500.0, 1500.0, 2500.0], amp: 0.0, voicing: 0.0, noise: (1500.0, 0.3), ms: 60.0, accent: false }),
        "F" => out.push(if abl("fric") { fric(4500.0, 0.22, false, 85.0) } else { fric(1300.0, 0.4, false, 85.0) }),
        "V" => out.push(fric(1200.0, 0.3, true, 75.0)),
        "TH" => out.push(if abl("fric") { fric(5000.0, 0.18, false, 85.0) } else { fric(1800.0, 0.45, false, 85.0) }),
        "DH" => out.push(fric(1800.0, 0.3, true, 60.0)),
        "S" => out.push(if abl("fric") { fric(7000.0, 0.9, false, 100.0) } else { fric(5500.0, 0.55, false, 90.0) }),
        "Z" => out.push(fric(5200.0, 0.4, true, 85.0)),
        "SH" => out.push(if abl("fric") { fric(3400.0, 0.95, false, 110.0) } else { fric(3200.0, 0.7, false, 100.0) }),
        "ZH" => out.push(fric(3200.0, 0.5, true, 90.0)),
        "CH" => {
            out.extend(burst(3500.0, false));
            out.push(fric(3200.0, 0.7, false, 70.0));
        }
        "JH" => {
            out.extend(burst(3000.0, true));
            out.push(fric(3200.0, 0.5, true, 60.0));
        }
        "P" => { out.extend(burst(800.0, false)); if abl("vot") { out.push(aspiration(800.0)); } }
        "B" => out.extend(burst(800.0, true)),
        "T" => { out.extend(burst(4000.0, false)); if abl("vot") { out.push(aspiration(4000.0)); } }
        "D" => out.extend(burst(3500.0, true)),
        "K" => { out.extend(burst(2000.0, false)); if abl("vot") { out.push(aspiration(2000.0)); } }
        "G" => out.extend(burst(1800.0, true)),
        // anything else is an IPA phone (the native Lexicons of the other languages): rendered by ipa.rs, and a symbol it cannot render is COUNTED and reported — never dropped silently
        other => {
            if !ipa::units(other, out) {
                ipa::note_unrendered(other);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Seg {
    u: Unit,
    /// 0 none, 1 pitch accent, 2 nuclear accent (on the primary-stressed vowel of the word)
    accent: u8,
    phrase: usize,
    pause: bool,
}

/// text → control frames with NO dictionary (letter-to-sound fallback for every word, flagged inside the front-end). Used by tests and when the host's Lexicon is
/// unreachable; the real path is [`plan_with_dict`].
pub fn plan(text: &str, profile: &Profile) -> Vec<Frame> {
    plan_with_dict(text, profile, &crate::frontend::Hints::default(), &crate::frontend::Dict::new())
}

/// text → control frames through the FRONT-END (`frontend.rs`: normalisation, the host Lexicon's phonemes/stress/classes, phrasing). Prosody: per-phrase
/// declination, pitch accents on primary-stressed vowels of content words, a stronger nuclear accent on the last content word of each phrase, phrase-final
/// lengthening, and a typed phrase end (statement falls, question rises, continuation lifts). `profile.intonation` scales every pitch movement.
pub fn plan_with_dict(text: &str, profile: &Profile, hints: &crate::frontend::Hints, dict: &crate::frontend::Dict) -> Vec<Frame> {
    use crate::frontend::PhraseEnd;
    let phrases = crate::frontend::analyze(text, hints, dict);
    let var = variation::draw(&profile.name, text); // V4: None = fixed engine (no baseline file for this profile)
    let mut segs: Vec<Seg> = Vec::new();
    let mut labels: Vec<String> = Vec::new(); // parallel to `segs`: the phoneme symbol (or SIL) of each segment, exported via last_segments()
    // parallel to `segs` (EDITED 2026-11-24, uncompiled): tone levels (Chao 1–5) attached to a vowel, nasalised-vowel flag, and the V1 duration context (inherent ms, min fraction, PRCNT)
    let mut tones: Vec<Vec<u8>> = Vec::new();
    let mut nasal_v: Vec<bool> = Vec::new();
    let mut durs: Vec<Option<(f32, f32, f32)>> = Vec::new();
    let mut ends: Vec<PhraseEnd> = Vec::new();
    let (mut speech_ms, mut pause_total_ms) = (0.0f32, 0.0f32);
    let mut pause_rng = 0x9E3779B97F4A7C15u64 ^ (text.len() as u64);
    for (pi, ph) in phrases.iter().enumerate() {
        ends.push(ph.end);
        let first = segs.len();
        let mut since_pause = 0usize; // content words since the last pause (V2)
        let mut words_since = 0usize; // ALL words since the last pause (W4 fitted hazard)
        for (wi, w) in ph.words.iter().enumerate() {
            let primary = w.phones.iter().position(|p| p.stress == 1).or_else(|| w.phones.iter().position(|p| is_vowel(&p.sym)));
            let mut last_vowel_seg: Option<usize> = None;
            for (i, p) in w.phones.iter().enumerate() {
                // V8: a tone letter/digit is not a segment — it sets the pitch contour of the preceding vowel
                if let Some(level) = ipa::tone_level(&p.sym) {
                    match last_vowel_seg { Some(k) => tones[k].push(level), None => ipa::note_approx("tone mark with no vowel before it — not rendered") }
                    continue;
                }
                let mut us = Vec::new();
                phone_units(&p.sym, p.stress, &mut us);
                apply_table(&p.sym, &mut us, tables());
                let v = is_vowel(&p.sym);
                let nasalised = v && ipa::is_nasalised(&p.sym);
                // V1 context
                let next_sym = w.phones.get(i + 1).map(|n| n.sym.as_str()).or_else(|| ph.words.get(wi + 1).and_then(|nw| nw.phones.first()).map(|n| n.sym.as_str()));
                let ctx = duration::Ctx {
                    vowel: v, stress: p.stress, content: w.content,
                    next_voiced_obstruent: next_sym.map_or(false, duration::is_voiced_obstruent),
                    next_voiceless_obstruent: next_sym.map_or(false, duration::is_voiceless_obstruent),
                    prev_consonant: i > 0 && !is_vowel(&w.phones[i - 1].sym) && ipa::tone_level(&w.phones[i - 1].sym).is_none(),
                    next_consonant: w.phones.get(i + 1).map_or(false, |n| !is_vowel(&n.sym) && ipa::tone_level(&n.sym).is_none()),
                    word_initial: i == 0,
                };
                // L5: a measured same-word duration for this exact (word, position, phone) — when present, the phone's units are scaled so
                // their total equals the measured p50 (proportions between the units kept). Applied after the rule durations below.
                let sw_ms = if abl("sameword") { same_word_ms(&w.text, i, &p.sym, p.stress) } else { None };
                let sw_first = segs.len();
                for mut u in us {
                    let dctx = if abl("dur") && duration::carries_duration(&u) { Some((u.ms, duration::min_fraction(&u, v), duration::prcnt(&ctx))) } else { None };
                    if dctx.is_none() && v && !abl("dur") {
                        u.ms *= if !w.content { 0.8 } else if p.stress == 1 { 1.15 } else if p.stress == 0 { 0.75 } else { 0.95 };
                    }
                    if let Some((inh, mf, pc)) = dctx { u.ms = duration::apply(inh, mf, pc); }
                    // K6: a vowel of a FUNCTION word is pulled toward the schwa centre by the measured ratio (the centre = this engine's own schwa target, not an invented value)
                    if v && !w.content && abl("reduce") && u.voicing >= 0.5 {
                        if let Some(sh) = function_word_shift() {
                            let mut cu = Vec::new(); phone_units("AH", 0, &mut cu);
                            if let Some(c) = cu.first() { for j in 0..2 { u.f[j] = c.f[j] + (u.f[j] - c.f[j]) * sh; } }
                        }
                    }
                    if v { last_vowel_seg = Some(segs.len()); }
                    speech_ms += u.ms;
                    labels.push(p.sym.clone());
                    tones.push(Vec::new());
                    nasal_v.push(nasalised);
                    durs.push(dctx);
                    segs.push(Seg { u, accent: if v && Some(i) == primary && w.accent > 0 { w.accent } else { 0 }, phrase: pi, pause: false });
                }
                if let Some(target) = sw_ms {
                    let total: f32 = segs[sw_first..].iter().map(|sg| sg.u.ms).sum();
                    if total > 0.0 {
                        let k = target / total;
                        for sg in &mut segs[sw_first..] { speech_ms += sg.u.ms * (k - 1.0); sg.u.ms *= k; }
                    }
                }
            }
            // V2: a pause inside a long phrase — after >= 3 content words, before a function word, only while the pause share stays at/below this utterance's drawn target
            if w.content { since_pause += 1; }
            words_since += 1;
            // W4: the FITTED pause model (hazard by words since the last pause + fitted pause lengths) when the baseline file has one — replaces the static rule below
            let mut timing_pause = false;
            if let (Some(t), true) = (var.as_ref().and_then(|d| d.timing.as_ref()), abl("pause")) {
                timing_pause = true;
                if wi + 1 < ph.words.len() {
                    pause_rng ^= pause_rng << 13; pause_rng ^= pause_rng >> 7; pause_rng ^= pause_rng << 17;
                    let u1 = (pause_rng % 10000) as f32 / 10000.0;
                    let u2 = ((pause_rng >> 20) % 10000) as f32 / 10000.0;
                    if u1 < t.p_pause(words_since) {
                        let p_ms = t.len_ms(u2);
                        pause_total_ms += p_ms;
                        since_pause = 0;
                        words_since = 0;
                        labels.push("SIL".to_string());
                        tones.push(Vec::new());
                        nasal_v.push(false);
                        durs.push(None);
                        segs.push(Seg { u: Unit { ms: p_ms, ..SIL }, accent: 0, phrase: pi, pause: true });
                    }
                }
            }
            if let (Some(d), true, false) = (var.as_ref().and_then(|d| d.pause_share), abl("pause"), timing_pause) {
                let next_is_function = ph.words.get(wi + 1).map_or(false, |nw| !nw.content);
                if since_pause >= 3 && next_is_function && wi + 1 < ph.words.len() {
                    pause_rng ^= pause_rng << 13; pause_rng ^= pause_rng >> 7; pause_rng ^= pause_rng << 17;
                    let p_ms = 120.0 + (pause_rng % 180) as f32; // 120–300 ms
                    if (pause_total_ms + p_ms) / (speech_ms + pause_total_ms + p_ms) <= d * 1.15 {
                        pause_total_ms += p_ms;
                        since_pause = 0;
                        labels.push("SIL".to_string());
                        tones.push(Vec::new());
                        nasal_v.push(false);
                        durs.push(None);
                        segs.push(Seg { u: Unit { ms: p_ms, ..SIL }, accent: 0, phrase: pi, pause: true });
                    }
                }
            }
        }
        // phrase-final lengthening: the last vowel and its coda (V1 rule R_PHRASE_FINAL_*; the earlier flat ×1.45 when `dur` is off)
        if let Some(k) = (first..segs.len()).rev().find(|&k| segs[k].u.amp >= 1.0 && !segs[k].pause) {
            if abl("dur") {
                if let Some((inh, mf, pc)) = durs[k] { segs[k].u.ms = duration::apply(inh, mf, pc * duration::phrase_final_vowel()); }
                else { segs[k].u.ms *= duration::phrase_final_vowel(); }
                for j in (k + 1)..segs.len() {
                    if segs[j].pause { continue; }
                    if let Some((inh, mf, pc)) = durs[j] { segs[j].u.ms = duration::apply(inh, mf, pc * duration::phrase_final_coda()); }
                }
            } else {
                segs[k].u.ms *= 1.45;
            }
        }
        if ph.pause_ms > 0.0 {
            pause_total_ms += ph.pause_ms;
            labels.push("SIL".to_string());
            tones.push(Vec::new());
            nasal_v.push(false);
            durs.push(None);
            segs.push(Seg { u: Unit { ms: ph.pause_ms, ..SIL }, accent: 0, phrase: pi, pause: true });
        }
    }
    if segs.is_empty() {
        return Vec::new();
    }
    let rate = profile.rate * var.as_ref().map_or(1.0, |d| d.rate_scale); // V4
    let mut t = 0.0f32;
    let mut spans: Vec<(f32, f32)> = Vec::with_capacity(segs.len());
    for sg in &segs {
        let dur = (sg.u.ms / rate).max(FRAME_MS * 2.0);
        spans.push((t, t + dur));
        t += dur;
    }
    let total = t.max(1.0);
    LAST_SEGMENTS.with(|c| *c.borrow_mut() = labels.iter().zip(spans.iter()).map(|(l, (a, b))| (l.clone(), *a, *b)).collect());
    let mut pt0 = vec![f32::MAX; phrases.len()];
    let mut pt1 = vec![0.0f32; phrases.len()];
    for (k, sg) in segs.iter().enumerate() {
        if !sg.pause {
            pt0[sg.phrase] = pt0[sg.phrase].min(spans[k].0);
            pt1[sg.phrase] = pt1[sg.phrase].max(spans[k].1);
        }
    }
    let n_frames = (total / FRAME_MS).ceil() as usize;
    let semis = |s: f32| 2f32.powf(s / 12.0);
    let coart = 18.0 / rate.max(0.5);
    let coart_stop = if abl("locus") { 45.0 / rate.max(0.5) } else { coart };
    // X8: fitted transition times (per neighbouring place class) replace the fixed values when the table has them
    let tj = traj();
    let fit_tr = abl("fittrans");
    let t_in = |prev_label: &str, prev_is_burst: bool| -> f32 {
        let fallback = if prev_is_burst { coart_stop } else { coart };
        if !fit_tr { return fallback; }
        tj.in_ms.get(place_of(prev_label)).copied().or(tj.default_in_ms).map(|m| m / rate.max(0.5)).unwrap_or(fallback)
    };
    let t_out = |next_label: &str| -> f32 {
        if !fit_tr { return coart; }
        tj.out_ms.get(place_of(next_label)).copied().or(tj.default_out_ms).map(|m| m / rate.max(0.5)).unwrap_or(coart)
    };
    let is_burst = |u: &Unit| (u.ms - 22.0).abs() < 0.01 && u.amp == 0.1 || (u.ms - 40.0).abs() < 0.01 && u.amp == 0.25;
    let blend = |a: f32, b: f32, k: f32| a + (b - a) * k.clamp(0.0, 1.0);
    let mut frames = Vec::with_capacity(n_frames);
    let mut sts: Vec<f32> = Vec::with_capacity(n_frames); // per-frame pitch offset (semitones, after `intonation`) — V3 rescales it
    for fi in 0..n_frames {
        let ms = fi as f32 * FRAME_MS + FRAME_MS * 0.5;
        let idx = spans.iter().position(|(a, b)| ms >= *a && ms < *b).unwrap_or(segs.len() - 1);
        let cur = segs[idx];
        let (t0, t1) = spans[idx];
        let (mut f, mut amp, mut voi, mut nz) = (cur.u.f, cur.u.amp, cur.u.voicing, cur.u.noise);
        let into = ms - t0;
        let cin = if idx > 0 { t_in(&labels[idx - 1], is_burst(&segs[idx - 1].u)) } else { coart };
        if idx > 0 && into < cin && !cur.pause && !segs[idx - 1].pause {
            let k = 0.5 + 0.5 * (into / cin);
            let p = segs[idx - 1].u;
            // X8: the measured onset deflection of this vowel after this place replaces the previous phone's steady targets as the start of the transition
            let mut pf = p.f;
            if fit_tr && is_vowel(&labels[idx]) {
                let far = if idx + 1 < labels.len() { place_of(&labels[idx + 1]) } else { "sil" };
                if let Some(d) = cell_lookup(&tj.onset, &labels[idx], place_of(&labels[idx - 1]), far) { for j in 0..3 { pf[j] = cur.u.f[j] + d[j]; } }
            }
            for j in 0..3 {
                f[j] = blend(pf[j], f[j], k);
            }
            amp = blend(p.amp, amp, k);
            voi = blend(p.voicing, voi, k);
            nz = (blend(p.noise.0, nz.0, k), blend(p.noise.1, nz.1, k));
        }
        let outof = t1 - ms;
        let cout = if idx + 1 < segs.len() { t_out(&labels[idx + 1]) } else { coart };
        if idx + 1 < segs.len() && outof < cout && !cur.pause && !segs[idx + 1].pause {
            let k = 0.5 * (1.0 - outof / cout);
            let nx = segs[idx + 1].u;
            let mut nf = nx.f;
            if fit_tr && is_vowel(&labels[idx]) {
                let far = if idx > 0 { place_of(&labels[idx - 1]) } else { "sil" };
                if let Some(d) = cell_lookup(&tj.offset, &labels[idx], place_of(&labels[idx + 1]), far) { for j in 0..3 { nf[j] = cur.u.f[j] + d[j]; } }
            }
            for j in 0..3 {
                f[j] = blend(f[j], nf[j], k);
            }
            amp = blend(amp, nx.amp, k);
            voi = blend(voi, nx.voicing, k);
            nz = (blend(nz.0, nx.noise.0, k), blend(nz.1, nx.noise.1, k));
        }
        let pi = cur.phrase;
        let (ps, pe) = (pt0[pi].min(pt1[pi]), pt1[pi].max(pt0[pi] + 1.0));
        let pos = ((ms - ps) / (pe - ps).max(1.0)).clamp(0.0, 1.0);
        let end = ends[pi];
        let fit_f0 = abl("fitf0");
        let mut st = match end {
            PhraseEnd::Continuation => -fit_f0.then_some(tj.decl_continuation_st).flatten().unwrap_or(1.5) * pos,
            _ => -fit_f0.then_some(tj.decl_statement_st).flatten().unwrap_or(3.0) * pos,
        };
        if pi > 0 {
            st -= 0.4 * pi.min(4) as f32;
        }
        if !tones[idx].is_empty() && abl("tone") {
            // V8: lexical tone — Chao levels 1..5 attached to this vowel give its pitch contour (level 3 = neutral, ±3 semitones per level), linear between the levels across the vowel; the accent bump is not
            // applied to a toned syllable (tone, not stress, carries its pitch)
            let lv = &tones[idx];
            let pos_in = ((ms - t0) / (t1 - t0).max(1.0)).clamp(0.0, 1.0);
            let x = pos_in * (lv.len() as f32 - 1.0).max(0.0);
            let i0 = (x.floor() as usize).min(lv.len() - 1);
            let i1 = (i0 + 1).min(lv.len() - 1);
            let fr = x - i0 as f32;
            let l = lv[i0] as f32 * (1.0 - fr) + lv[i1] as f32 * fr;
            st += (l - 3.0) * 3.0;
        } else if cur.accent > 0 {
            let w = (t1 - t0).max(1.0);
            let bump = if cur.accent == 2 { fit_f0.then_some(tj.bump_primary_st).flatten().unwrap_or(3.6) } else { fit_f0.then_some(tj.bump_secondary_st).flatten().unwrap_or(2.0) };
            st += bump * (std::f32::consts::PI * ((ms - t0) / w).clamp(0.0, 1.0)).sin();
        }
        match end {
            PhraseEnd::Question if pos > 0.75 => st += fit_f0.then_some(tj.question_rise_st).flatten().unwrap_or(5.0) * (pos - 0.75) / 0.25,
            PhraseEnd::Continuation if pos > 0.8 => st += 2.0 * (pos - 0.8) / 0.2,
            PhraseEnd::Statement | PhraseEnd::Open if pos > 0.85 => st -= fit_f0.then_some(tj.final_fall_st).flatten().unwrap_or(2.0) * (pos - 0.85) / 0.15,
            PhraseEnd::Exclamation if pos > 0.7 => st += 2.5 * ((pos - 0.7) / 0.3).min(1.0) - 4.0 * ((pos - 0.9) / 0.1).clamp(0.0, 1.0),
            _ => {}
        }
        sts.push(st * profile.intonation);
        let f0 = profile.f0_hz * semis(st * profile.intonation);
        frames.push(Frame { f0, f1: f[0] * profile.tract, f2: f[1] * profile.tract, f3: f[2] * profile.tract, amp, voicing: voi, noise_hz: nz.0, noise_amp: nz.1, nasal: if abl("nasal") && ((cur.u.f[0] == 250.0 && cur.u.amp > 0.0) || nasal_v[idx]) { 1.0 } else { 0.0 } });
    }
    // V3: PITCH-RANGE steering — rescale the contour's excursions about the median so this utterance's p10–p90 range equals the range drawn from the profile baseline (V4). Skipped (and left to the
    // earlier fixed behaviour) when there is no draw, the contour is flat, or `OZONE_AVB_OFF=range`.
    if let (Some(target), true) = (var.as_ref().and_then(|d| d.range_st), abl("range")) {
        let mut v: Vec<f32> = frames.iter().zip(&sts).filter(|(f, _)| f.voicing > 0.5).map(|(_, s)| *s).collect();
        if v.len() >= 20 {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let q = |p: f32| v[((v.len() - 1) as f32 * p) as usize];
            let (cur, med) = (q(0.9) - q(0.1), q(0.5));
            if cur > 0.5 {
                let k = (target / cur).clamp(0.5, 3.0);
                for (f, s) in frames.iter_mut().zip(&sts) {
                    f.f0 = profile.f0_hz * semis(med + (*s - med) * k);
                }
            }
        }
    }
    frames
}

struct Resonator {
    a1: f32,
    a2: f32,
    gain: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn new() -> Self {
        Resonator { a1: 0.0, a2: 0.0, gain: 1.0, y1: 0.0, y2: 0.0 }
    }
    fn set(&mut self, freq: f32, bw: f32) {
        let fs = SAMPLE_RATE as f32;
        let f = freq.clamp(80.0, fs * 0.45);
        let r = (-std::f32::consts::PI * bw / fs).exp();
        let theta = 2.0 * std::f32::consts::PI * f / fs;
        self.a1 = 2.0 * r * theta.cos();
        self.a2 = -r * r;
        self.gain = 1.0 - self.a1 - self.a2;
    }
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.gain * x + self.a1 * self.y1 + self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Small deterministic xorshift (no dependency; the same text + profile always renders the same audio).
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// frames + profile → samples (i16, mono, SAMPLE_RATE).
pub fn render(frames: &[Frame], profile: &Profile) -> Vec<i16> {
    let fs = SAMPLE_RATE as f32;
    let hop = (fs * FRAME_MS / 1000.0) as usize;
    let mut out: Vec<f32> = Vec::with_capacity(frames.len() * hop + 2000);
    let (mut r1, mut r2, mut r3, mut rn) = (Resonator::new(), Resonator::new(), Resonator::new(), Resonator::new());
    let (mut r4, mut r5) = (Resonator::new(), Resonator::new());
    let poles = abl("poles"); let (mut nz1, mut nz2, mut ny1, mut ny2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut rng = Rng(0x9E37_79B9);
    let mut phase = 0.0f32;
    let mut tilt = 0.0f32;
    let tilt_a = 0.15 + 0.8 * (1.0 - profile.brightness); // larger = darker (one-pole low-pass on the source)
    let mut prev_pulse = 0.0f32;
    for fr in frames {
        r1.set(fr.f1, 70.0 + 0.04 * fr.f1);
        r2.set(fr.f2, 90.0 + 0.04 * fr.f2);
        r3.set(fr.f3, 130.0);
        if poles { r4.set(3300.0 * profile.tract, 200.0); r5.set(4500.0 * profile.tract, 300.0); }
        let (nb0, nb1, nb2, na1, na2) = { let w = 2.0 * std::f32::consts::PI * (fr.f2 * 0.75).clamp(500.0, 3000.0) / fs; let q = 2.5f32; let al = w.sin() / (2.0 * q); let a0 = 1.0 + al; ((1.0) / a0, (-2.0 * w.cos()) / a0, (1.0) / a0, (-2.0 * w.cos()) / a0, (1.0 - al) / a0) };
        rn.set(fr.noise_hz.max(300.0), (fr.noise_hz * 0.45).max(300.0));
        for _ in 0..hop {
            let jitter = 1.0 + profile.roughness * 0.03 * rng.next();
            phase += fr.f0 * jitter / fs;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            // glottal pulse (raised-cosine open phase, differentiated → the usual -6 dB/oct source slope)
            let pulse = if phase < 0.55 { 0.5 * (1.0 - (std::f32::consts::PI * phase / 0.55).cos()) } else { 0.0 };
            let dpulse = (pulse - prev_pulse) * 18.0;
            prev_pulse = pulse;
            let breath = profile.breathiness * rng.next() * 0.5;
            let voiced_src = (1.0 - profile.whisper) * (dpulse + breath);
            let whisper_src = profile.whisper * 0.5 * rng.next();
            let mut src = (voiced_src + whisper_src) * fr.voicing.max(profile.whisper * fr.amp.min(1.0));
            tilt += tilt_a * (src - tilt);
            src = tilt * (1.0 + 2.0 * profile.brightness);
            let mut shaped = r3.tick(r2.tick(r1.tick(src)));
            if poles { shaped = r5.tick(r4.tick(shaped)) * 1.0 + shaped * 0.0; }
            if fr.nasal > 0.5 { let y = nb0 * shaped + nb1 * nz1 + nb2 * nz2 - na1 * ny1 - na2 * ny2; nz2 = nz1; nz1 = shaped; ny2 = ny1; ny1 = y; shaped = y; }
            let noise = rn.tick(rng.next()) * fr.noise_amp * 2.2;
            let amp_wob = 1.0 + profile.roughness * 0.08 * rng.next();
            out.push((shaped * fr.amp * amp_wob * 3.0 + noise) * profile.intensity);
        }
    }
    // normalise the loudest sample to the profile's intensity (a quiet profile stays quiet; nothing clips)
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    let g = profile.intensity * 0.9 / peak;
    out.iter().map(|v| (v * g * 32000.0).clamp(-32000.0, 32000.0) as i16).collect()
}

/// 16-bit PCM mono WAV bytes.
pub fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// text + profile → WAV. `Err` only when there is nothing speakable.
pub fn synthesize(text: &str, profile: &Profile) -> Result<Vec<u8>, String> {
    synthesize_with(text, profile, &crate::frontend::Hints::default(), &crate::frontend::Dict::new())
}

/// text + profile + the host Lexicon's words → WAV.
pub fn synthesize_with(text: &str, profile: &Profile, hints: &crate::frontend::Hints, dict: &crate::frontend::Dict) -> Result<Vec<u8>, String> {
    ipa::reset_notes();
    let frames = plan_with_dict(text, profile, hints, dict);
    if frames.is_empty() {
        return Err("avb: nothing speakable in the text".to_string());
    }
    Ok(wav_bytes(&render(&frames, profile)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitch_hz(samples: &[i16]) -> f32 {
        // autocorrelation over 60..400 Hz on the loudest 0.3 s
        let n = (SAMPLE_RATE as f32 * 0.3) as usize;
        let start = samples.len().saturating_sub(n) / 2;
        let seg: Vec<f32> = samples[start..(start + n).min(samples.len())].iter().map(|v| *v as f32).collect();
        let (mut best, mut best_lag) = (f32::MIN, 0usize);
        for lag in (SAMPLE_RATE as usize / 400)..(SAMPLE_RATE as usize / 60) {
            let s: f32 = (0..seg.len() - lag).map(|i| seg[i] * seg[i + lag]).sum();
            if s > best {
                best = s;
                best_lag = lag;
            }
        }
        SAMPLE_RATE as f32 / best_lag.max(1) as f32
    }

    #[test]
    fn a_learned_table_overrides_a_plain_vowel_and_leaves_diphthongs_and_absent_phones_alone() {
        let v = serde_json::json!({"phones": {"IY": {"ms": 88.0, "f": [300.0, 2400.0, 3200.0]}, "AY": {"ms": 50.0, "f": [1.0, 2.0, 3.0]}, "S": {"ms": 120.0}}});
        let t = parse_tables(&v);
        let mut iy = Vec::new(); phone_units("IY", 1, &mut iy); apply_table("IY", &mut iy, &t);
        assert_eq!(iy[0].f, [300.0, 2400.0, 3200.0]); assert_eq!(iy[0].ms, 88.0);
        let mut ay = Vec::new(); phone_units("AY", 1, &mut ay); let before = (ay[0].f, ay[0].ms); apply_table("AY", &mut ay, &t);
        assert_eq!((ay[0].f, ay[0].ms), before, "a diphthong keeps its two glide targets");
        let mut s_ = Vec::new(); phone_units("S", 1, &mut s_); apply_table("S", &mut s_, &t); assert_eq!(s_[0].ms, 120.0, "a consonant takes the measured duration");
        let vf = serde_json::json!({"phones": {"AA": {"f": [700.0, 1100.0, 2600.0]}}});
        let tf = parse_tables(&vf);
        let mut aa = Vec::new(); phone_units("AA", 1, &mut aa); let ms0 = aa[0].ms; apply_table("AA", &mut aa, &tf);
        assert_eq!(aa[0].f, [700.0, 1100.0, 2600.0]); assert_eq!(aa[0].ms, ms0, "a formants-only table keeps the hand duration");
        let mut eh = Vec::new(); phone_units("EH", 1, &mut eh); let b = (eh[0].f, eh[0].ms); apply_table("EH", &mut eh, &t); assert_eq!((eh[0].f, eh[0].ms), b, "an absent phone is untouched — nothing invented");
    }

    #[test]
    fn wav_is_valid_and_audible() {
        let wav = synthesize("Hello world. This is the voice box.", &Profile::default()).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let samples: Vec<i16> = wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert!(samples.len() > SAMPLE_RATE as usize / 2, "at least half a second");
        assert!(samples.iter().map(|s| s.unsigned_abs()).max().unwrap() > 3000, "audible peak");
        assert!(samples.iter().all(|s| *s != i16::MIN));
    }

    #[test]
    fn rate_changes_duration_and_profile_changes_pitch() {
        let slow = Profile { rate: 0.7, ..Profile::default() };
        let fast = Profile { rate: 1.4, ..Profile::default() };
        let a = plan("hello there friend", &slow).len();
        let b = plan("hello there friend", &fast).len();
        assert!(a as f32 > b as f32 * 1.6, "rate 0.7 vs 1.4: {a} vs {b}");
        let low = Profile { f0_hz: 100.0, intonation: 0.0, ..Profile::default() };
        let high = Profile { f0_hz: 220.0, intonation: 0.0, ..Profile::default() };
        let pl = pitch_hz(&render(&plan("aaaaaaaa", &low), &low));
        let ph = pitch_hz(&render(&plan("aaaaaaaa", &high), &high));
        assert!(ph > pl * 1.7, "pitch follows the profile: {pl} Hz vs {ph} Hz");
    }

    #[test]
    fn whisper_has_no_periodic_source_and_custom_profile_is_clamped() {
        let w = Profile { whisper: 1.0, intonation: 0.0, ..Profile::default() };
        let v = Profile { intonation: 0.0, ..Profile::default() };
        let corr = |p: &Profile| {
            let s = render(&plan("aaaaaaaa", p), p);
            let f = pitch_hz(&s);
            let n = SAMPLE_RATE as usize / 8;
            let seg: Vec<f32> = s[s.len() / 3..s.len() / 3 + n.min(s.len() / 3)].iter().map(|x| *x as f32).collect();
            let lag = (SAMPLE_RATE as f32 / f) as usize;
            let (mut ab, mut aa) = (0.0f32, 0.0f32);
            for i in 0..seg.len().saturating_sub(lag) {
                ab += seg[i] * seg[i + lag];
                aa += seg[i] * seg[i];
            }
            ab / aa.max(1.0)
        };
        assert!(corr(&v) > corr(&w) + 0.2, "voiced is more periodic than whisper");
        let dir = std::env::temp_dir().join(format!("avb-prof-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("voice/profiles")).unwrap();
        std::fs::write(dir.join("voice/profiles/wild.json"), r#"{"f0_hz": 9999, "rate": -3, "tract": "x"}"#).unwrap();
        std::fs::write(dir.join("voice/profiles/ok.json"), r#"{"name":"mine","f0_hz": 150}"#).unwrap();
        let (ok, bad) = load_custom_profiles(&dir);
        assert_eq!(ok.len(), 1, "the malformed file is skipped");
        assert_eq!(bad.len(), 1, "and named");
        let p = resolve_profile(Some("avb:mine"), Some(&serde_json::json!({"f0_hz": 9999, "rate": 0.0})), &dir);
        assert_eq!(p.f0_hz, 400.0);
        assert_eq!(p.rate, 0.4);
    }

    #[test]
    fn emotion_moves_the_voice_inside_the_allowed_variation_only() {
        let base = Profile::default();
        let excited = Emotion { primary: "excitement".into(), valence: 0.9, arousal: 1.0, dominance: 0.9, stability: 0.0 };
        let (full, snap) = modulate(&base, &excited, 1.0);
        assert!(full.rate > base.rate && full.f0_hz > base.f0_hz && full.brightness > base.brightness);
        let (locked, snap0) = modulate(&base, &excited, 0.0);
        assert_eq!(locked, base, "variation 0 = the profile exactly");
        assert!(snap0["moved"].as_object().unwrap().is_empty());
        assert!(snap["moved"]["rate"]["to"].as_f64().unwrap() > snap["moved"]["rate"]["from"].as_f64().unwrap());
        let sad = Emotion { primary: "sadness".into(), valence: -0.8, arousal: 0.0, dominance: 0.2, stability: 0.0 };
        let (low, _) = modulate(&base, &sad, 1.0);
        assert!(low.rate < base.rate && low.f0_hz < base.f0_hz && low.breathiness > base.breathiness);
        assert_eq!(low.roughness, base.roughness, "a stability the store never computed (0.0) is ignored");
        let (a, _) = modulate(&base, &sad, 0.7);
        let (b, _) = modulate(&base, &sad, 0.7);
        assert_eq!(a, b, "deterministic");
    }

    #[test]
    fn a_profile_maps_onto_a_neural_renderers_controls() {
        let d = neural_params(&Profile::default());
        assert!((d.length_scale - 1.0).abs() < 1e-3 && (d.pitch_ratio - 1.0).abs() < 1e-3 && d.treble_db.abs() < 1e-3);
        let deep = neural_params(&builtin_profiles().into_iter().find(|p| p.name == "ozone-deep").unwrap());
        let bright = neural_params(&builtin_profiles().into_iter().find(|p| p.name == "ozone-bright").unwrap());
        assert!(deep.pitch_ratio < 0.8 && bright.pitch_ratio > 1.2, "pitch follows f0: {} {}", deep.pitch_ratio, bright.pitch_ratio);
        assert!(deep.length_scale > d.length_scale, "slower profile = longer phonemes");
        assert!(bright.treble_db > deep.treble_db);
        let flat = neural_params(&Profile { intonation: 0.0, ..Profile::default() });
        assert!(flat.noise_scale <= 0.2 + 1e-4, "a flat profile still stays in the model's stable range");
    }
}
