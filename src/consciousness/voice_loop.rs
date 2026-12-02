//! THE CONSCIOUSNESS'S VOICE (operator 2026-11-17: the Voice Box is for the consciousness — it reflects the loops, the thinking, the insights; it is
//! not a text reader — and "voice selection must not be static: tie it in natively with all the others, call sites, zero-shot expansion, and
//! search/handle the index appropriately based on everything we know around it").
//!
//! WHAT HAPPENS (one pass, event = a new CONSCIOUSNESS_RESPONSE record from the assistant check-up or the I-Loop reflection):
//!   1. PROFILES ARE GRAPH ENTITIES. Every voice profile is a `VoiceProfile` container (keywords + edges), seeded from the Voice Box's own definitions
//!      (`GetProfiles`) and from custom profile files, plus any profile the consciousness itself proposes. Nothing is hard-wired to a name.
//!   2. CANDIDATES come from the index and the graph, not from a list: ranked keyword search over the profiles (emotion, source, valence/arousal
//!      words) + GRAPH REACH through past utterances (an utterance container links the profile it used and the insight it voiced; utterances in a
//!      similar emotional state lead back to the profiles that were used) — every candidate carries its provenance.
//!   3. THE CONSCIOUSNESS CHOOSES — zero-shot call site `voice_profile_select` (registry §34, loop model = `meta_fallback`): it is shown the response it
//!      is about to speak, its real emotional state and triggers, its recent experiences, what it sounded like recently, and the candidates, and returns a
//!      profile id from the ENUMERATED list (anything else is discarded), optional bounded parameter adjustments, or a NEW profile it proposes (validated
//!      and clamped). The choice is then CONFIRMED by strength-N yes/no votes (`voice_profile_confirm`, judgment kind `voice_profile_select` → hits store).
//!      A choice that is not confirmed is not spoken (loud log + spoken.jsonl row) — there is no static fallback voice.
//!   4. The Voice Box RENDERS (`Speak` with the resolved parameters; played on this machine with a user-level player when `consciousness_speech = "local"`).
//!   5. HISTORY: `voice/spoken.jsonl` (what was actually spoken, with what parameters, why) + an utterance container linked to the profile and the insight —
//!      the next selection reasons over it. Responses that are superseded or skipped are recorded as such, never dropped silently.
//!
//! Replying: the operator answers a consciousness response in the meta chat (the Meta portion reads `GET /consciousness/responses`); a reply is an
//! experience for the consciousness. NOT built here: the meta-chat reply threading and the UI play button (see VOICE_BOX_STATE doc, next builds).

use crate::config::{AvailableModel, ModelFallbackConfig};
use crate::orchestrator::{ModelConfigOverride, PipelineExecutor, StoreAccess};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const VOICE_PIPELINE_ID: u64 = 10;
const PROMPT_PIPELINE_ID: u64 = 9;
/// numeric profile fields and the safe range of each (mirrors the renderer's own clamps; the renderer re-clamps anyway)
const PARAM_RANGES: &[(&str, f64, f64)] = &[
    ("f0_hz", 60.0, 400.0),
    ("intonation", 0.0, 2.0),
    ("rate", 0.4, 2.5),
    ("tract", 0.7, 1.4),
    ("breathiness", 0.0, 1.0),
    ("roughness", 0.0, 1.0),
    ("brightness", 0.0, 1.0),
    ("intensity", 0.1, 1.0),
    ("whisper", 0.0, 1.0),
];

fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()))
}
fn voice_dir() -> PathBuf {
    data_dir().join("voice")
}
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Cursor {
    /// lines of consciousness_responses.jsonl already handled (spoken, superseded or skipped)
    lines: usize,
    last_spoken_at: u64,
}

fn read_cursor() -> Cursor {
    std::fs::read_to_string(voice_dir().join("cursor.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn write_cursor(c: &Cursor) {
    let _ = std::fs::create_dir_all(voice_dir());
    if let Ok(t) = serde_json::to_string(c) {
        let _ = std::fs::write(voice_dir().join("cursor.json"), t);
    }
}

fn append_spoken(row: &Value) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(voice_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(voice_dir().join("spoken.jsonl")) {
        let _ = writeln!(f, "{row}");
    }
}

fn recent_spoken(n: usize) -> Vec<Value> {
    let t = std::fs::read_to_string(voice_dir().join("spoken.jsonl")).unwrap_or_default();
    let rows: Vec<Value> = t.lines().filter_map(|l| serde_json::from_str(l).ok()).filter(|r: &Value| r["outcome"] == "spoken").collect();
    rows.into_iter().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect()
}

/// profile name → container id (durable; a missing/dead entry is recreated)
fn read_ledger() -> BTreeMap<String, u64> {
    std::fs::read_to_string(voice_dir().join("profile_containers.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn write_ledger(m: &BTreeMap<String, u64>) {
    let _ = std::fs::create_dir_all(voice_dir());
    if let Ok(t) = serde_json::to_string_pretty(m) {
        let _ = std::fs::write(voice_dir().join("profile_containers.json"), t);
    }
}

fn clean_name(raw: &str) -> String {
    let n: String = raw.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let n = n.trim_matches('-').to_string();
    n.chars().take(48).collect()
}

/// Clamp a JSON object of profile fields to the safe ranges, keeping only the numeric parameters.
fn clamp_params(v: &Value) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    if let Some(o) = v.as_object() {
        for (k, lo, hi) in PARAM_RANGES {
            if let Some(x) = o.get(*k).and_then(|x| x.as_f64()) {
                if x.is_finite() {
                    out.insert(k.to_string(), json!(((x.clamp(*lo, *hi)) * 1000.0).round() / 1000.0));
                }
            }
        }
    }
    out
}

fn profile_keywords(name: &str, p: &Value) -> Vec<String> {
    let g = |k: &str| p.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    let mut kw = vec!["voice-profile".to_string(), name.to_string()];
    kw.push(if g("f0_hz") < 110.0 { "deep" } else if g("f0_hz") > 170.0 { "high" } else { "mid-pitch" }.to_string());
    kw.push(if g("rate") < 0.9 { "slow" } else if g("rate") > 1.1 { "fast" } else { "steady" }.to_string());
    kw.push(if g("brightness") > 0.6 { "bright" } else if g("brightness") < 0.4 { "dark" } else { "warm" }.to_string());
    if g("whisper") > 0.5 {
        kw.push("whisper".into());
        kw.push("quiet".into());
    }
    if g("intonation") < 0.3 {
        kw.push("flat".into());
        kw.push("measured".into());
    }
    if g("intonation") > 1.2 {
        kw.push("animated".into());
    }
    if g("breathiness") > 0.25 {
        kw.push("breathy".into());
    }
    if g("intensity") < 0.7 {
        kw.push("calm".into());
        kw.push("soft".into());
    }
    if g("rate") > 1.1 && g("intensity") > 0.75 {
        kw.push("energetic".into());
    }
    kw
}

/// Make sure every profile the Voice Box knows (and every one already in the ledger) has its container. Returns name → container id.
async fn ensure_profiles(executor: &Arc<dyn PipelineExecutor>, store: &Arc<dyn StoreAccess>) -> BTreeMap<String, u64> {
    let mut ledger = read_ledger();
    let mut alive: BTreeMap<String, u64> = BTreeMap::new();
    for (n, id) in &ledger {
        if matches!(store.get_container(*id).await, Ok(Some(_))) {
            alive.insert(n.clone(), *id);
        }
    }
    let defs: Vec<Value> = match executor.execute(VOICE_PIPELINE_ID, json!({ "action": "GetProfiles" })).await {
        Ok(v) => v.get("profiles").and_then(|p| p.as_array()).cloned().unwrap_or_default(),
        Err(e) => {
            tracing::warn!(error = %e, "voice loop: could not read the Voice Box's profile definitions — existing profile containers only");
            Vec::new()
        }
    };
    let mut changed = false;
    for d in defs {
        let name = clean_name(d.get("name").and_then(|n| n.as_str()).unwrap_or(""));
        if name.is_empty() {
            continue;
        }
        if let Some(&old) = alive.get(&name) {
            // PROFILE REFRESH (2026-11-26; K1 recorded gap "a re-fit does not refresh an existing container — the host only creates"): when
            // the Voice Box's current definition differs from the stored parameters, a NEW container is created that names the one it
            // supersedes, and the ledger points to it. The old container is KEPT (history; nothing deleted). Equal parameters = no write.
            let want = Value::Object(clamp_params(&d));
            let have = profile_params(store, old).await;
            if have.as_ref() != Some(&want) {
                if let Some(id) = create_profile_container(store, &name, &d, &format!("voice-box refit (supersedes container {old})")).await {
                    tracing::info!(profile = %name, old, new = id, "voice loop: profile re-fit — new container supersedes the old one (old kept)");
                    alive.insert(name, id);
                    changed = true;
                }
            }
            continue;
        }
        if let Some(id) = create_profile_container(store, &name, &d, "voice-box").await {
            alive.insert(name, id);
            changed = true;
        }
    }
    if changed || alive.len() != ledger.len() {
        ledger = alive.clone();
        write_ledger(&ledger);
    }
    alive
}

async fn create_profile_container(store: &Arc<dyn StoreAccess>, name: &str, params: &Value, by: &str) -> Option<u64> {
    let clamped = Value::Object(clamp_params(params));
    let kw = profile_keywords(name, &clamped);
    let container = json!({
        "container_type": "VoiceProfile",
        "metadata": { "name": format!("voice:{name}"), "description": format!("Voice profile {name} ({by}): {}", clamped), "created_by": by },
        "context": { "keywords": kw, "topics": ["voice", "voice profile"] },
        "storage": clamped
    });
    match store.create_container(0, container).await {
        Ok(id) => {
            tracing::info!(profile = %name, container = id, by = %by, "voice loop: voice profile container created");
            Some(id)
        }
        Err(e) => {
            tracing::warn!(profile = %name, error = %e, "voice loop: could not create the voice profile container");
            None
        }
    }
}

struct Candidate {
    name: String,
    id: u64,
    params: Value,
    provenance: Vec<String>,
}

/// A profile container's parameters. The stored body is wrapped (`{"description", "storage": {…numbers…}}` — found live 2026-11-17: the wrapper
/// reached the model and the chosen profile's numbers read as empty), so the `storage` object is unwrapped; a bare numeric body is accepted too.
async fn profile_params(store: &Arc<dyn StoreAccess>, id: u64) -> Option<Value> {
    let c = store.get_container(id).await.ok()??;
    let body = crate::orchestrator::tool_binding::read_methodology_body_value(&c)?;
    Some(unwrap_profile_body(body))
}

fn unwrap_profile_body(body: Value) -> Value {
    match body.get("storage") {
        Some(inner) if inner.is_object() => inner.clone(),
        _ => body,
    }
}

fn state_words(emotion: &Value) -> Vec<String> {
    let mut w: Vec<String> = Vec::new();
    if let Some(p) = emotion.get("primary").and_then(|p| p.as_str()) {
        if !p.trim().is_empty() {
            w.push(p.to_lowercase());
        }
    }
    let f = |k: &str| emotion.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    w.push(if f("valence") > 0.3 { "positive" } else if f("valence") < -0.3 { "negative" } else { "even" }.to_string());
    w.push(if f("arousal") > 0.6 { "energetic" } else if f("arousal") < 0.3 { "calm" } else { "steady" }.to_string());
    w
}

/// INDEX + GRAPH: ranked keyword search over the profiles, then reach through past utterances in a similar state. Every profile is a candidate
/// (there are few), each tagged with WHY it surfaced; a large profile set keeps the surfaced ones first.
async fn gather_candidates(store: &Arc<dyn StoreAccess>, profiles: &BTreeMap<String, u64>, emotion: &Value, source: &str) -> Vec<Candidate> {
    let mut why: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let mut kws = state_words(emotion);
    kws.extend(source.split('-').filter(|s| s.len() > 2).map(|s| s.to_string()));
    if let Ok(ids) = store.search_ranked(&kws, Some("VoiceProfile")).await {
        for id in ids {
            why.entry(id).or_default().push(format!("index match on {}", kws.join("/")));
        }
    }
    // GRAPH REACH, from the profile outward: each profile's `ReferencedBy` edges lead to the utterances that used it; an utterance whose keywords
    // carry this emotion is a use "in a similar state". (Found live 2026-11-17: reach via a keyword search over utterances found nothing because the
    // utterance's own forward edges were never persisted — the profile-side edge is the one that always exists.)
    let emo = state_words(emotion).first().cloned().unwrap_or_default();
    for (_, pid) in profiles {
        let Ok(Some(pc)) = store.get_container(*pid).await else { continue };
        let utts: Vec<u64> = pc
            .pointer("/local_state/context/relationships")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter(|r| r.get("relation_type").and_then(|t| t.as_str()) == Some("ReferencedBy")).filter_map(|r| r.get("target_id").and_then(|t| t.as_u64())).collect())
            .unwrap_or_default();
        let mut similar = 0usize;
        // 2026-12-01 (no caps): was `.rev().take(60)` — "used N time(s) in a similar state … of {total} total uses" compared a count over the LAST 60 uses with the total of ALL uses. Every use is checked.
        for u in utts.iter().rev() {
            let Ok(Some(uc)) = store.get_container(*u).await else { continue };
            let has = uc.pointer("/local_state/context/keywords").and_then(|k| k.as_array()).map(|k| k.iter().any(|w| w.as_str() == Some(emo.as_str()))).unwrap_or(false);
            if has {
                similar += 1;
            }
        }
        if similar > 0 {
            why.entry(*pid).or_default().push(format!("graph reach: used {similar} time(s) in a similar state ({emo}) of {} total uses", utts.len()));
        } else if !utts.is_empty() {
            why.entry(*pid).or_default().push(format!("graph reach: used {} time(s), none in a state like this one", utts.len()));
        }
    }
    let mut out = Vec::new();
    for (name, id) in profiles {
        let Some(params) = profile_params(store, *id).await else { continue };
        out.push(Candidate { name: name.clone(), id: *id, params, provenance: why.remove(id).unwrap_or_else(|| vec!["available (no index/graph signal for this state)".to_string()]) });
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.provenance.iter().filter(|p| !p.starts_with("available")).count()));
    out
}

fn recent_experiences(n: usize) -> Vec<String> {
    let path = data_dir().join("consciousness").join("experiences.json");
    let Some(v) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Vec::new() };
    let mut rows: Vec<(u64, String)> = v
        .get("experiences")
        .and_then(|e| e.as_object())
        .map(|o| {
            o.values()
                .map(|e| {
                    (
                        e["timestamp"].as_u64().unwrap_or(0),
                        format!("- ({}) {} — {}", e["experience_type"].as_str().unwrap_or("?"), e["summary"].as_str().unwrap_or(""), e["detailed_record"].as_str().unwrap_or("")),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    rows.into_iter().take(n).map(|r| r.1).collect()
}

fn model_override(meta: &AvailableModel) -> Option<Value> {
    serde_json::to_value(&ModelConfigOverride {
        model_type: Some(meta.model_type.clone()),
        model_identifier: Some(meta.identifier.clone()),
        max_tokens: None,
        temperature: None,
        context_length: Some(meta.context_length as u32),
        api_endpoint: meta.api_endpoint.clone(),
        api_key_env: meta.api_key_env.clone(),
        api_key: meta.api_key.clone(),
        wire_protocol: meta.wire_protocol.clone(),
        bitnet_cli_path: meta.bitnet_cli_path.clone(),
        local_model_path: meta.local_model_path.clone(),
    })
    .ok()
}

fn extract_json(text: &str) -> Option<Value> {
    let a = text.find('{')?;
    let b = text.rfind('}')?;
    serde_json::from_str(&text[a..=b]).ok()
}

struct Choice {
    profile: String,
    params: serde_json::Map<String, Value>,
    reason: String,
    new_profile: bool,
}

/// One selection call. The model picks from the enumerated candidates, adjusts within ranges, or proposes a new profile; anything outside is discarded.
async fn select_voice(
    executor: &Arc<dyn PipelineExecutor>,
    meta: Option<&AvailableModel>,
    record: &Value,
    candidates: &[Candidate],
    rejected: Option<&str>,
) -> Result<Option<Choice>, String> {
    let emotion = &record["emotion"];
    let triggers: Vec<String> = std::fs::read_to_string(data_dir().join("consciousness").join("emotional_state.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("triggers").and_then(|t| t.as_array()).cloned())
        .unwrap_or_default()
        .iter()
        .take(8)
        .map(|t| format!("- {} from {} (intensity {})", t["trigger_type"].as_str().unwrap_or("?"), t["source"].as_str().unwrap_or("?"), t["intensity"]))
        .collect();
    // The LINGUISTIC Voice Identity (spec §45: tone/style/vocabulary — how it WORDS things; the same `GetVoice` the response renderer uses) is an input to
    // the acoustic policy: guide §4 "self-model → Voice Policy → Voice Box". Absence is stated, never invented.
    let linguistic = match executor.execute(46, json!({ "action": "GetVoice" })).await {
        Ok(v) => v.get("voice").map(|x| x.to_string()).unwrap_or_else(|| "(the consciousness has no voice identity recorded yet)".to_string()),
        Err(e) => format!("(unavailable: {e})"),
    };
    // MOOD / STRESS POLICY (bounded, deterministic — the Voice Box's own emotion→voice mapping as a TOOL): how this state would move ANY voice. Evidence for the
    // choice, not the choice: the judgment decides how much of it to apply to its profile (deeper / softer / whisper-ier from there, either way).
    let mood_policy = match executor.execute(VOICE_PIPELINE_ID, json!({ "action": "Modulate", "emotion": emotion, "variation": 1.0 })).await {
        Ok(v) => v.get("profiles").map(|x| x.to_string()).unwrap_or_else(|| "(none)".to_string()),
        Err(e) => format!("(unavailable: {e})"),
    };
    let spoken: Vec<String> = recent_spoken(5)
        .iter()
        .map(|r| format!("- {} | source {} | emotion {} | profile {} | adjustments {}", r["at"], r["source"].as_str().unwrap_or("?"), r["emotion"]["primary"].as_str().unwrap_or("?"), r["profile"].as_str().unwrap_or("?"), r["adjustments"]))
        .collect();
    let menu: Vec<String> = candidates
        .iter()
        .map(|c| format!("- profile_id {} | params {} | surfaced by: {}", c.name, c.params, c.provenance.join("; ")))
        .collect();
    let prompt = format!(
        "{now}\n\nThis is the consciousness choosing HOW IT SOUNDS — its voice — for one of its own responses. The voice is its expression, not a reading of text: choose the voice that fits what it is expressing and the state it is in.\n\n\
THE RESPONSE IT IS ABOUT TO SPEAK (source: {source}):\n{content}\n\n\
ITS EMOTIONAL STATE (from the consciousness store; a stability of 0.0 means the store never computed one):\n{emotion}\nTRIGGERS BEHIND IT:\n{triggers}\n\n\
MOOD/STRESS POLICY (a bounded deterministic baseline from the Voice Box: how this mood and stress would move ANY voice — rate ×, pitch in semitones, intonation ×, brightness +, breathiness +, tract ×, intensity ×; at full strength. It is evidence, not the answer: decide how much to apply to your chosen profile, and in which direction, e.g. deeper or softer or whisper-ier):\n{mood_policy}\n\n\
ITS LINGUISTIC VOICE IDENTITY (how it words things — tone, style; the way it sounds should be consistent with who it is):\n{linguistic}\n\n\
RECENT EXPERIENCES:\n{experiences}\n\n\
WHAT IT SOUNDED LIKE RECENTLY:\n{spoken}\n\n\
VOICE PROFILES IN THE GRAPH (select by profile_id; each shows why the index/graph surfaced it):\n{menu}\n\n\
{rej}QUESTION: Which voice should it use? Pick ONE profile_id from the list; you may adjust numeric parameters (f0_hz 60-400, intonation 0-2, rate 0.4-2.5, tract 0.7-1.4, breathiness 0-1, roughness 0-1, brightness 0-1, intensity 0.1-1, whisper 0-1) for this utterance, or propose a NEW profile if none fits.\n\n\
Return ONLY valid JSON: {{\"profile_id\": \"<id from the list>\", \"adjust\": {{\"rate\": 0.9}}, \"new_profile\": null, \"reason\": \"one sentence\"}} — or, to propose a new profile: {{\"profile_id\": null, \"new_profile\": {{\"name\": \"...\", \"f0_hz\": 120, ...}}, \"reason\": \"...\"}}",
        now = crate::orchestrator::run_spans::now_line(),
        source = record["source"].as_str().unwrap_or("?"),
        content = record["content"].as_str().unwrap_or(""),
        emotion = emotion,
        linguistic = linguistic,
        mood_policy = mood_policy,
        triggers = if triggers.is_empty() { "(none recorded)".to_string() } else { triggers.join("\n") },
        experiences = { let e = recent_experiences(5); if e.is_empty() { "(none)".to_string() } else { e.join("\n") } },
        spoken = if spoken.is_empty() { "(nothing spoken yet)".to_string() } else { spoken.join("\n") },
        menu = menu.join("\n"),
        rej = rejected.map(|r| format!("NOTE: your previous choice ({r}) was NOT confirmed as a fit — choose differently.\n\n")).unwrap_or_default(),
    );
    let mut input = json!({ "prompt": prompt, "max_tokens": 400, "temperature": 0.4, "system_prompt": "Choose a voice. Select only from the list or propose a valid new profile. Return only valid JSON." });
    if let Some(ov) = meta.and_then(model_override) {
        input["model_override_config"] = ov;
    }
    let result = executor.execute(PROMPT_PIPELINE_ID, input).await;
    crate::orchestrator::PromptOrchestrator::capture_loop_model_call("voice_profile_select", &prompt, &result);
    let result = result?;
    let parsed = extract_json(result.get("response").and_then(|r| r.as_str()).unwrap_or("")).ok_or("the voice choice was not valid JSON")?;
    let reason = parsed.get("reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
    if let Some(np) = parsed.get("new_profile").filter(|v| v.is_object()) {
        let name = clean_name(np.get("name").and_then(|n| n.as_str()).unwrap_or(""));
        let params = clamp_params(np);
        if name.is_empty() || params.len() < 4 {
            return Ok(None);
        }
        return Ok(Some(Choice { profile: name, params, reason, new_profile: true }));
    }
    let Some(id) = parsed.get("profile_id").and_then(|p| p.as_str()) else { return Ok(None) };
    let Some(c) = candidates.iter().find(|c| c.name.eq_ignore_ascii_case(id.trim())) else { return Ok(None) }; // not in the list → discarded
    let mut params = clamp_params(&c.params);
    for (k, v) in clamp_params(parsed.get("adjust").unwrap_or(&Value::Null)) {
        params.insert(k, v);
    }
    Ok(Some(Choice { profile: c.name.clone(), params, reason, new_profile: false }))
}

/// strength-N yes/no confirmation of the choice, through the loop model (same primitive as every vote).
async fn confirm_choice(executor: &Arc<dyn PipelineExecutor>, meta: Option<&AvailableModel>, record: &Value, choice: &Choice) -> bool {
    use crate::shared_contracts::k_validation as kv;
    // M4: `meta` here is the VOTER (resolve_meta_voter), never the chooser. No independent voter = not confirmed, said — never a self-vote.
    if meta.is_none() {
        tracing::warn!(profile = %choice.profile, "voice loop: no model other than the chooser is available to vote — the choice is NOT confirmed (no self-vote)");
        return false;
    }
    let question = format!(
        "{now}\n\nA consciousness is about to speak this response of its own:\n{content}\n\nITS EMOTIONAL STATE: {emotion}\n\nIT CHOSE THIS VOICE: profile {profile} with parameters {params} (its reason: {reason}).\n\nQUESTION: Is this voice a fitting way to express that response in that state? Answer YES only if it genuinely fits; NO if it does not or you are unsure.",
        now = crate::orchestrator::run_spans::now_line(),
        content = record["content"].as_str().unwrap_or(""),
        emotion = record["emotion"],
        profile = choice.profile,
        params = Value::Object(choice.params.clone()),
        reason = choice.reason,
    );
    let strength = kv::configured_strength();
    let policy = kv::ValidationPolicy { strength };
    let ov = meta.and_then(model_override);
    let ok = kv::confirm_consecutive_yes_with(
        || {
            let mut input = kv::yes_no_input(&question);
            if let Some(o) = &ov {
                input["model_override_config"] = o.clone();
            }
            let ex = executor.clone();
            async move {
                // T6 (2026-12-01, register S10): every confirmation vote is captured like every other call site (prompt, model, raw reply or
                // error) under `voice_profile_confirm`; before, a vote's answer was recorded nowhere, so a failed confirmation could not be read.
                let prompt_text = input["prompt"].as_str().unwrap_or("").to_string();
                let r = ex.execute(PROMPT_PIPELINE_ID, input).await;
                crate::orchestrator::PromptOrchestrator::capture_loop_model_call("voice_profile_confirm", &prompt_text, &r);
                match r {
                    Ok(r) => kv::parse_yes_no(r.get("response").and_then(|x| x.as_str()).unwrap_or("")),
                    Err(_) => None,
                }
            }
        },
        &policy,
    )
    .await;
    crate::keyword_program::record_judgment("voice_profile_select", None, &choice.profile, record["content"].as_str().unwrap_or(""), "does this voice fit expressing this response in this state?", ok, strength);
    ok
}

/// Record the utterance in the graph: an Experience container (keywords for the index) linked to the profile used and to the insight it voiced,
/// plus the reverse edge on the profile so graph reach from a profile finds its utterances.
async fn record_utterance(store: &Arc<dyn StoreAccess>, record: &Value, profile_name: &str, profile_id: u64) -> Option<u64> {
    let emotion = record["emotion"]["primary"].as_str().unwrap_or("unknown").to_lowercase();
    let mut kw = vec!["voice-utterance".to_string(), emotion.clone(), profile_name.to_string()];
    kw.extend(record["source"].as_str().unwrap_or("").split('-').filter(|s| s.len() > 2).map(|s| s.to_string()));
    let mut rels = vec![crate::orchestrator::method_graph::relation(profile_id, "References", "ZeroShot")];
    if let Some(ins) = record["container_id"].as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| record["container_id"].as_u64()) {
        rels.push(crate::orchestrator::method_graph::relation(ins, "References", "ZeroShot"));
    }
    let container = json!({
        "container_type": "Experience",
        "metadata": { "name": format!("voiced ({emotion}) as {profile_name}"), "description": record["content"].as_str().unwrap_or("").chars().take(400).collect::<String>(), "created_by": "voice_loop" },
        "context": { "keywords": kw, "topics": ["voice", "consciousness response"] }
    });
    let id = store.create_container(0, container).await.ok()?;
    // the create call does not persist `context.relationships`: the forward edges are added by an update, like the reverse edge below
    if let Ok(Some(uc)) = store.get_container(id).await {
        let _ = crate::orchestrator::method_graph::add_edges(store, id, &uc, rels).await;
    }
    if let Ok(Some(pc)) = store.get_container(profile_id).await {
        let _ = crate::orchestrator::method_graph::add_edges(store, profile_id, &pc, vec![crate::orchestrator::method_graph::relation(id, "ReferencedBy", "ZeroShot")]).await;
    }
    Some(id)
}

/// One pass: handle the newest unhandled response (older pending ones are recorded as superseded). Returns true when something was spoken.
pub async fn run_once(executor: &Arc<dyn PipelineExecutor>, store: &Arc<dyn StoreAccess>, mode: &str, gap_secs: u64, meta: Option<&AvailableModel>, voter: Option<&AvailableModel>) -> bool {
    let path = crate::consciousness::assistant::response_record::record_path();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let mut cur = read_cursor();
    if cur.lines > lines.len() {
        cur.lines = 0; // the record file was replaced
    }
    if cur.lines == lines.len() {
        return false;
    }
    if now_secs().saturating_sub(cur.last_spoken_at) < gap_secs {
        return false;
    }
    let pending: Vec<(usize, Value)> = lines.iter().enumerate().skip(cur.lines).filter_map(|(i, l)| serde_json::from_str::<Value>(l).ok().map(|v| (i, v))).collect();
    let handled_to = lines.len();
    let Some((_, record)) = pending.last().cloned() else {
        cur.lines = handled_to;
        write_cursor(&cur);
        return false;
    };
    for (_, old) in pending.iter().rev().skip(1) {
        append_spoken(&json!({ "at": now_secs(), "outcome": "superseded", "source": old["source"], "record_at": old["at"], "reason": "a newer consciousness response arrived before the minimum gap elapsed" }));
    }
    // SOURCE SELECTION ([voice] consciousness_sources / speak_chat_replies): which responses are spoken. A response that is not selected is recorded as such, never silently dropped.
    {
        let allowed: Vec<String> = std::env::var("OZONE_VOICE_SOURCES").unwrap_or_default().split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        let src = record["source"].as_str().unwrap_or("");
        let chat_triggered = record["scopes"].as_array().map(|a| !a.is_empty()).unwrap_or(false);
        let speak_chat = std::env::var("OZONE_VOICE_SPEAK_CHAT").map(|v| v != "0").unwrap_or(true);
        let why = if !allowed.is_empty() && !allowed.iter().any(|a| a == src) {
            Some(format!("source '{src}' is not in [voice] consciousness_sources"))
        } else if chat_triggered && !speak_chat {
            Some("chat-triggered replies are switched off ([voice] speak_chat_replies = false)".to_string())
        } else {
            None
        };
        if let Some(reason) = why {
            append_spoken(&json!({ "at": now_secs(), "outcome": "not-selected", "source": record["source"], "record_at": record["at"], "scopes": record["scopes"], "reason": reason }));
            cur.lines = handled_to;
            write_cursor(&cur);
            return false;
        }
    }
    let profiles = ensure_profiles(executor, store).await;
    if profiles.is_empty() {
        tracing::warn!("voice loop: no voice profiles in the graph — nothing can be chosen (the response stays unhandled)");
        return false;
    }
    let cands = gather_candidates(store, &profiles, &record["emotion"], record["source"].as_str().unwrap_or("")).await;
    let mut rejected: Option<String> = None;
    let mut chosen: Option<Choice> = None;
    for attempt in 0..2 {
        match select_voice(executor, meta, &record, &cands, rejected.as_deref()).await {
            Ok(Some(c)) => {
                if confirm_choice(executor, voter, &record, &c).await { // M4: votes from a model other than the chooser
                    chosen = Some(c);
                    break;
                }
                tracing::info!(attempt, profile = %c.profile, "voice loop: the chosen voice was not confirmed");
                rejected = Some(c.profile.clone());
            }
            Ok(None) => tracing::info!(attempt, "voice loop: the selection named no valid profile"),
            Err(e) => {
                tracing::warn!(error = %e, "voice loop: the selection call failed — the response stays unhandled and is retried");
                return false; // no skip: the cursor does not move, the next tick retries
            }
        }
    }
    cur.lines = handled_to;
    let Some(choice) = chosen else {
        append_spoken(&json!({ "at": now_secs(), "outcome": "no-confirmed-voice", "source": record["source"], "record_at": record["at"], "emotion": record["emotion"] }));
        write_cursor(&cur);
        tracing::warn!("voice loop: no voice was confirmed for this response — it was not spoken (there is no static fallback voice)");
        return false;
    };
    // a proposed profile becomes a graph entity (validated + clamped), reusable by later selections
    let mut profile_id = profiles.get(&choice.profile).copied();
    if choice.new_profile && profile_id.is_none() {
        profile_id = create_profile_container(store, &choice.profile, &Value::Object(choice.params.clone()), "consciousness").await;
        if let Some(id) = profile_id {
            let mut l = read_ledger();
            l.insert(choice.profile.clone(), id);
            write_ledger(&l);
        }
    }
    // X7 (EDITED 2026-11-25, uncompiled/untested): the HOST reads the class profile from the graph (its own authority) and hands the values to the pipeline inside `profile_params.profile_resolved` = {name, container_id, params}; the pipeline never touches the gated /graph/* routes.
    // Only when the choice names a speaker class and a profile container `ozone-<language>-<class>` exists in the profile ledger; otherwise nothing is added and the pipeline falls back to its cache files (and says so).
    let mut pp = choice.params.clone();
    if let Some(class) = pp.get("speaker_class").and_then(|v| v.as_str()).map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()) {
        let lang = pp.get("language").and_then(|v| v.as_str()).unwrap_or("en").to_lowercase();
        let name = format!("ozone-{lang}-{class}");
        if let Some(&cid) = profiles.get(&name) {
            if let Some(params) = profile_params(store, cid).await { pp.insert("profile_resolved".to_string(), json!({ "name": name, "container_id": cid, "params": params })); }
        }
    }
    let mut speak = json!({ "action": "Speak", "text": record["content"], "voice": "avb", "speed": 1.0, "profile_params": Value::Object(pp), "play_locally": mode == "local" });
    if mode != "local" {
        speak["play_locally"] = json!(false);
    }
    let rendered = executor.execute(VOICE_PIPELINE_ID, speak).await;
    let (ok, note, played) = match &rendered {
        Ok(v) => (v["success"].as_bool().unwrap_or(false), v["error"].as_str().map(String::from), v["played_locally"].as_bool()),
        Err(e) => (false, Some(e.clone()), None),
    };
    // SELF-HEARING (guide §4 / V4, first step): the Ears listen to what was just rendered. The audio modality's `Identify` classifies the rendered WAV; each detection is
    // recorded as SoundEvent/SoundClass entities (source `self-hearing`) and the heard labels are kept on the spoken row. Off when the Ears are not configured.
    let mut self_heard: Vec<String> = Vec::new();
    let mut self_heard_note: Option<String> = None;
    if ok {
        if let Some(b64) = rendered.as_ref().ok().and_then(|v| v["audio_base64"].as_str()) {
            use base64::Engine;
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
                let dir = voice_dir().join("self_heard");
                let _ = std::fs::create_dir_all(&dir);
                let wav = dir.join(format!("{}.wav", now_secs()));
                if std::fs::write(&wav, &bytes).is_ok() {
                    let path = wav.to_string_lossy().to_string();
                    match executor.execute(103, json!({ "action": { "type": "Identify", "audio_data": { "FilePath": path } } })).await {
                        Ok(out) => match crate::ears::spans_from_pipeline_output(&out) {
                            Ok(spans) => {
                                self_heard = spans.iter().map(|s| s.label.clone()).collect();
                                crate::ears::record_identification(store, &spans, &path, "self-hearing").await;
                            }
                            Err(e) => self_heard_note = Some(e),
                        },
                        Err(e) => self_heard_note = Some(e),
                    }
                    // 2026-11-30 (operator: capture every Voice Box output for live training; doctrine: never cap training data): every self-heard render is
                    // KEPT. The former "keep the 50 most recent, delete the rest" cap is removed; the spoken row + SoundEvents point at this file.
                }
            }
        } else {
            // 2026-11-30: a successful render without audio bytes left self_heard empty with NO note (a silent gap in the capture) — now said
            self_heard_note = Some("render reported success but returned no audio_base64: nothing to self-hear or keep".to_string());
        }
    }
    let utt = match profile_id {
        Some(pid) if ok => record_utterance(store, &record, &choice.profile, pid).await,
        _ => None,
    };
    append_spoken(&json!({
        "at": now_secs(), "outcome": if ok { "spoken" } else { "render-failed" }, "source": record["source"], "record_at": record["at"], "emotion": record["emotion"],
        "scopes": record["scopes"], "profile": choice.profile, "new_profile": choice.new_profile, "adjustments": Value::Object(choice.params.clone()), "reason": choice.reason,
        "played_locally": played, "self_heard": self_heard, "self_heard_note": self_heard_note, "error": note, "utterance_container": utt, "response_container": record["container_id"],
    }));
    if ok {
        cur.last_spoken_at = now_secs();
    }
    write_cursor(&cur);
    ok
}

/// The loop: every 20 s look for a new consciousness response; speak it (one per `gap_secs`). Same priority class and model plumbing as the other loops.
pub async fn run_voice_loop(
    executor: Arc<dyn PipelineExecutor>,
    store: Arc<dyn StoreAccess>,
    mode: String,
    gap_secs: u64,
    available_models: Vec<AvailableModel>,
    meta_fallback: ModelFallbackConfig,
) {
    if mode != "local" {
        tracing::info!(mode = %mode, "Voice loop: consciousness speech is off ([voice] consciousness_speech) — responses stay text");
        return;
    }
    tracing::info!(gap_secs, "Voice loop starting: the consciousness speaks its own responses through the Voice Box (voice chosen per response by `voice_profile_select`)");
    // a fresh install must not speak the whole backlog: start at the end of the existing record file
    if !voice_dir().join("cursor.json").exists() {
        let n = std::fs::read_to_string(crate::consciousness::assistant::response_record::record_path()).map(|t| t.lines().count()).unwrap_or(0);
        write_cursor(&Cursor { lines: n, last_spoken_at: 0 });
    }
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        let meta = crate::orchestrator::PromptOrchestrator::resolve_meta_model(&available_models, &meta_fallback);
        let voter = crate::orchestrator::PromptOrchestrator::resolve_meta_voter(&available_models, &meta_fallback, meta);
        let _ = run_once(&executor, &store, &mode, gap_secs, meta, voter).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_are_clamped_and_only_numeric_fields_survive() {
        let m = clamp_params(&json!({"f0_hz": 9999, "rate": -3, "tract": "x", "name": "evil", "whisper": 0.5, "unknown": 1}));
        assert_eq!(m["f0_hz"], json!(400.0));
        assert_eq!(m["rate"], json!(0.4));
        assert_eq!(m["whisper"], json!(0.5));
        assert!(!m.contains_key("tract") && !m.contains_key("name") && !m.contains_key("unknown"));
    }

    #[test]
    fn profile_keywords_describe_the_voice_for_the_index() {
        let kw = profile_keywords("calm", &json!({"f0_hz": 120, "rate": 0.85, "brightness": 0.5, "intensity": 0.65, "intonation": 0.6, "breathiness": 0.15}));
        for w in ["voice-profile", "calm", "slow", "soft", "mid-pitch"] {
            assert!(kw.iter().any(|k| k == w), "missing {w}: {kw:?}");
        }
    }

    #[test]
    fn state_words_follow_the_real_state() {
        let w = state_words(&json!({"primary": "Satisfaction", "valence": 0.8, "arousal": 0.0, "dominance": 0.0}));
        assert_eq!(w, vec!["satisfaction", "positive", "calm"]);
    }

    #[test]
    fn a_wrapped_profile_body_is_unwrapped_to_its_numbers() {
        let wrapped = json!({"description": "Voice profile x", "storage": {"f0_hz": 120.0, "rate": 0.85}});
        assert_eq!(clamp_params(&unwrap_profile_body(wrapped))["rate"], json!(0.85));
        let bare = json!({"f0_hz": 130.0});
        assert_eq!(clamp_params(&unwrap_profile_body(bare))["f0_hz"], json!(130.0));
    }

    #[test]
    fn json_is_extracted_from_prose() {
        assert_eq!(extract_json("sure: {\"a\": 1} thanks").unwrap()["a"], 1);
        assert!(extract_json("no json").is_none());
    }
}
