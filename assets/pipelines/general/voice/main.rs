//! VoicePipeline - Pipeline #10
//! 
//! Voice input/output handling with text transcript support.
//! - Speech-to-text for voice input (Whisper local preferred, API optional)
//! - Text-to-speech for voice output
//! - Voice activity detection
//! - Text transcript always available alongside voice
//! - All voice interactions archived for review/playback
//! 
//! VOICE SETTINGS (when consciousness enabled):
//! - Voice can be disabled/enabled independently
//! - Text transcript ALWAYS viewable regardless of voice setting
//! - Local transcription preferred (Whisper)
//! - API-based transcription NOT default (user preference)
//! 
//! Integrates with PromptPipeline for voice-driven interactions

mod audio;
mod avb;
mod frontend;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum VoiceInput {
    /// Start listening for voice input
    StartListening { language: Option<String> },
    /// Stop listening
    StopListening,
    /// Process audio data
    ProcessAudio { audio_base64: String, format: String },
    /// Transcribe audio file (local Whisper preferred)
    TranscribeFile { file_path: String, use_api: Option<bool> },
    /// Speak text (text-to-speech)
    /// `voice`: "avb" / "avb:<profile>" selects the owned Voice Box renderer; anything else tries piper → espeak-ng → festival first, and the
    /// owned renderer is the always-available floor. `profile_params`: inline overrides of the profile's numeric fields. `play_locally`: also play
    /// the result on THIS machine with a user-level player (aplay / paplay / pw-play — no root).
    Speak { text: String, voice: Option<String>, speed: Option<f32>, #[serde(default)] profile_params: Option<serde_json::Value>, #[serde(default)] play_locally: Option<bool>, #[serde(default)] renderer: Option<String>, #[serde(default)] language: Option<String>, #[serde(default)] return_segments: Option<bool> },
    /// Stop speaking
    StopSpeaking,
    /// Get available voices
    GetVoices,
    /// Every voice profile the Voice Box knows (built-in + custom files), as full parameter objects — the host seeds its VoiceProfile graph from this.
    GetProfiles,
    /// How a mood/stress state would move ANY voice (relative deltas: rate ×, pitch in semitones, intonation ×, brightness +, breathiness +, tract ×, intensity ×). `emotion` = the store's
    /// {primary, valence, arousal, dominance, stability}; `variation` 0..1 (default 1). Returned in `profiles`.
    Modulate { emotion: serde_json::Value, #[serde(default)] variation: Option<f32> },
    /// Get voice settings
    GetSettings,
    /// Update voice settings
    UpdateSettings { settings: VoiceSettings },
    /// Get transcript history
    GetTranscripts { limit: Option<u32> },
    /// Archive voice interaction
    ArchiveInteraction { interaction_id: u64 },
    /// Get archived interactions for playback
    GetArchived { limit: Option<u32> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSettings {
    pub input_enabled: bool,
    pub output_enabled: bool,
    pub input_language: String,
    pub output_voice: String,
    pub output_speed: f32,
    pub vad_enabled: bool,  // Voice activity detection
    pub auto_send: bool,    // Auto-send on silence
    pub silence_threshold_ms: u32,
    // New settings for transcript and local-first
    pub transcript_enabled: bool,        // Always show text transcript
    pub use_local_whisper: bool,         // Prefer local Whisper over API
    pub api_transcription_enabled: bool, // API transcription (NOT default)
    pub archive_enabled: bool,           // Archive all interactions
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceInfo {
    pub voice_id: String,
    pub name: String,
    pub language: String,
    pub gender: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptEntry {
    pub id: u64,
    pub timestamp: u64,
    pub speaker: String,       // "user" or "assistant"
    pub text: String,
    pub audio_path: Option<String>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedInteraction {
    pub interaction_id: u64,
    pub timestamp: u64,
    pub user_audio_path: Option<String>,
    pub user_transcript: String,
    pub assistant_audio_path: Option<String>,
    pub assistant_transcript: String,
    pub metadata: HashMap<String, String>,
}

use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceOutput {
    pub success: bool,
    pub transcription: Option<String>,
    pub confidence: Option<f32>,
    pub is_final: bool,
    pub audio_base64: Option<String>,
    pub voices: Option<Vec<VoiceInfo>>,
    pub settings: Option<VoiceSettings>,
    pub transcripts: Option<Vec<TranscriptEntry>>,
    pub archived: Option<Vec<ArchivedInteraction>>,
    pub error: Option<String>,
    /// true = the text was spoken on THIS machine's speakers through speech-dispatcher (no audio payload returned). Never set when audio_base64 is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_locally: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<serde_json::Value>,
    /// which renderer produced the audio: neural | formant | external (piper/espeak/festival chain)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            input_enabled: true,
            output_enabled: true,
            input_language: "en-US".to_string(),
            output_voice: "default".to_string(),
            output_speed: 1.0,
            vad_enabled: true,
            auto_send: false,
            silence_threshold_ms: 1500,
            // Defaults: transcript ON, local Whisper ON, API OFF
            transcript_enabled: true,
            use_local_whisper: true,
            api_transcription_enabled: false, // NOT default per user preference
            archive_enabled: true,
        }
    }
}

pub async fn execute(input: VoiceInput) -> Result<VoiceOutput, String> {
    let storage_path = std::env::var("OZONE_VOICE_PATH")
        .unwrap_or_else(|_| "./zsei_data/voice".to_string());
    let _ = std::fs::create_dir_all(&storage_path);
    
    match input {
        VoiceInput::StartListening { language } => {
            // 2026-11-26 (fake-success audit): returned success without listening. Listening is the Ears tool (ears-mcp, background/push), the
            // microphone is consent-gated and OFF until the operator turns it on; recorded audio is transcribed with ProcessAudio.
            let _ = language;
            Ok(VoiceOutput { error: Some("listening is not done by this pipeline: it is the Ears tool (ears-mcp), consent-gated (microphone OFF until the operator enables it); send recorded audio with ProcessAudio".to_string()), is_final: false, ..voice_none() })
        }
        VoiceInput::StopListening => {
            Ok(VoiceOutput { error: Some("nothing to stop: this pipeline never listens (listening = the Ears tool, consent-gated)".to_string()), is_final: true, ..voice_none() })
        }
        VoiceInput::ProcessAudio { audio_base64, format } => {
            // Load settings to check if local Whisper or API
            let settings = load_voice_settings(&storage_path);

            let result = if settings.use_local_whisper {
                // Local Whisper transcription (preferred) — real backend
                // dispatch per config (whisper_rs | whisper_cpp), capture
                // prepared per the backend's input contract.
                transcribe_with_local_whisper(&audio_base64, &format).await
            } else if settings.api_transcription_enabled {
                // API transcription (NOT default)
                transcribe_with_api(&audio_base64, &format).await
            } else {
                Err("Transcription disabled".to_string())
            };

            match result {
                Ok(transcription) => {
                    if settings.archive_enabled {
                        archive_transcript(&storage_path, "user", &transcription, None);
                    }
                    Ok(VoiceOutput {
                        success: true,
                        transcription: Some(transcription),
                        // No fabricated confidence: the CLI path does not
                        // report it and we do not invent numbers.
                        confidence: None,
                        is_final: true,
                        audio_base64: None,
                        voices: None,
                        settings: None,
                        transcripts: None,
                        archived: None,
                        error: None, played_locally: None, profiles: None, engine: None })
                }
                Err(e) => Ok(VoiceOutput {
                    success: false,
                    transcription: None,
                    confidence: None,
                    is_final: false,
                    audio_base64: None,
                    voices: None,
                    settings: None,
                    transcripts: None,
                    archived: None,
                    error: Some(e), played_locally: None, profiles: None, engine: None }),
            }
        }
        VoiceInput::TranscribeFile { file_path, use_api } => {
            let settings = load_voice_settings(&storage_path);
            let use_api = use_api.unwrap_or(settings.api_transcription_enabled);

            let result = if use_api {
                transcribe_file_with_api(&file_path).await
            } else {
                transcribe_file_with_local_whisper(&file_path).await
            };

            match result {
                Ok(transcription) => Ok(VoiceOutput {
                    success: true,
                    transcription: Some(transcription),
                    confidence: None, // not measured — not claimed
                    is_final: true,
                    audio_base64: None,
                    voices: None,
                    settings: None,
                    transcripts: None,
                    archived: None,
                    error: None, played_locally: None, profiles: None, engine: None }),
                Err(e) => Ok(VoiceOutput {
                    success: false,
                    transcription: None,
                    confidence: None,
                    is_final: false,
                    audio_base64: None,
                    voices: None,
                    settings: None,
                    transcripts: None,
                    archived: None,
                    error: Some(e), played_locally: None, profiles: None, engine: None }),
            }
        }
        VoiceInput::Speak { text, voice, speed, profile_params, play_locally, renderer, language, return_segments } => {
            let settings = load_voice_settings(&storage_path);
            
            // Archive assistant response if enabled
            if settings.archive_enabled {
                archive_transcript(&storage_path, "assistant", &text, None);
            }
            
            // Generate TTS audio (local Piper or API)
            // Honest result: success only when an engine really produced
            // audio. The text transcript is returned either way so the UI
            // can still show it, but a failure is loud (`success:false` +
            // the engines tried) — never a placeholder payload.
            let data_dir = std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()));
            let want_avb = voice.as_deref().map(|v| v.to_lowercase().starts_with("avb")).unwrap_or(false)
                || voice_env("OZONE_VOICE_ENGINE").map(|v| v.eq_ignore_ascii_case("avb")).unwrap_or(false);
            let mut profile = avb::resolve_profile(voice.as_deref(), profile_params.as_ref(), &data_dir);
            if let Some(sp) = speed.filter(|s| *s > 0.0) {
                profile.rate = (profile.rate * sp).clamp(0.4, 2.5);
            }
            // The owned Voice Box renders when asked for (or forced), and is the always-available floor when no other engine produced audio.
            // RENDERER CHAIN for the Voice Box (guide: the control layer drives whichever renderer is best available): "auto" (default) = the NEURAL
            // renderer (Piper, user-space install, configured by [voice] piper_path/piper_model) when it is ready and the profile is not a whisper,
            // else the owned formant engine (always available, no install, no root); "neural" / "formant" force one.
            // The host's NATIVE Lexicon supplies pronunciations + word classes (graphed text-modality data; the front-end embeds no dictionary). An unreachable
            // Lexicon or an uninstalled language is reported in `error`; the formant engine then uses its letter-to-sound fallback and says so.
            let lang = language.clone().or_else(|| voice_env("OZONE_VOICE_LANGUAGE")).unwrap_or_else(|| "en".to_string());
            // V8 (EDITED 2026-11-24, not yet compiled/tested): a script written without spaces (Chinese, Japanese) is segmented into Lexicon words by the host (longest match) BEFORE the front-end;
            // characters no entry covers are reported (never guessed). V4: a reproducible seed may be given as profile_params.seed.
            avb::variation::set_seed(profile_params.as_ref().and_then(|p| p.get("seed")).and_then(|v| v.as_u64()));
            let (text, seg_note) = match segment_if_needed(&lang, &text).await {
                Ok((t, n)) => (t, n),
                Err(e) => (text, Some(format!("segmentation unavailable ({e})"))),
            };
            let (dict, dict_note) = match fetch_lexicon(&lang, &frontend::normalized_words(&text)).await {
                Ok(d) => (d, None),
                Err(e) => (frontend::Dict::new(), Some(format!("Lexicon unavailable ({e}) — letter-to-sound fallback used"))),
            };
            let renderer_pref = renderer.clone().or_else(|| voice_env("OZONE_VOICE_RENDERER")).unwrap_or_else(|| "auto".to_string()).to_lowercase();
            let (audio, err, engine) = if want_avb {
                let try_neural = renderer_pref != "formant" && (renderer_pref == "neural" || profile.whisper < 0.5) && neural_ready();
                if try_neural {
                    match neural_audio_b64(&text, &profile) {
                        Ok(a) => (Some(a), None, "neural"),
                        Err(e) => match avb_audio_b64(&text, &profile, &dict) {
                            Ok(a) => (Some(a), Some(format!("neural renderer failed ({e}) — rendered by the formant engine instead")), "formant"),
                            Err(e2) => (None, Some(format!("neural: {e}; formant: {e2}")), "none"),
                        },
                    }
                } else {
                    let note = if renderer_pref == "neural" { Some("neural renderer is not configured (set [voice] piper_path and piper_model) — formant engine used".to_string()) } else { None };
                    match avb_audio_b64(&text, &profile, &dict) { Ok(a) => (Some(a), note, "formant"), Err(e) => (None, Some(e), "formant") }
                }
            } else {
                match generate_tts(&text, voice.as_deref(), speed).await {
                    Ok(a) => (Some(a), None, "external"),
                    Err(e) => match avb_audio_b64(&text, &profile, &dict) {
                        Ok(a) => (Some(a), Some(format!("{e} — rendered by the owned Voice Box (avb) instead")), "avb"),
                        Err(e2) => (None, Some(format!("{e}; avb: {e2}")), "none"),
                    },
                }
            };
            let mut played = None;
            if play_locally.unwrap_or(false) {
                if let Some(a) = &audio {
                    played = Some(play_wav_b64_locally(a));
                }
            }
            let engine_used = engine.to_string();
            let dict_note = match (dict_note, seg_note) { (Some(a), Some(b)) => Some(format!("{a}; {b}")), (a, b) => a.or(b) };
            let err = match (err, dict_note) { (Some(a), Some(b)) => Some(format!("{a}; {b}")), (a, b) => a.or(b) };
            // IPA symbols the engine could not render at all are an ERROR (never dropped silently); approximations (nasalisation, tones, place refinements) are reported beside the audio
            let notes = avb::take_profile_notes();   // H13: a missing requested profile / class is reported (a class request without its profile is an error)
            let err = if notes.is_empty() { err } else { let n = notes.join("; "); Some(match err { Some(a) => format!("{a}; {n}"), None => n }) };
            let (unrendered, approximations) = avb::ipa::take_notes();
            let err = if unrendered.is_empty() { err } else {
                let list = unrendered.iter().map(|(k, n)| format!("{k}×{n}")).collect::<Vec<_>>().join(" ");
                Some(match err { Some(a) => format!("{a}; phone symbols not rendered: {list}"), None => format!("phone symbols not rendered: {list}") })
            };
            Ok(VoiceOutput {
                success: audio.is_some(),
                transcription: Some(text), // Text transcript always available
                confidence: None,
                is_final: true,
                audio_base64: audio,
                voices: None,
                settings: None,
                transcripts: None,
                archived: None,
                error: err, played_locally: played.as_ref().map(|r: &Result<(), String>| r.is_ok()), profiles: if engine_used == "formant" { Some(serde_json::json!({ "approximations": approximations, "tables": avb::tables_source(), "profile_source": avb::take_provenance(), "cell_coverage": avb::take_cell_coverage(), "trajectories": avb::traj_source(), "duration_rules": avb::duration::source(), "segments": if return_segments.unwrap_or(false) { avb::last_segments().into_iter().map(|(l, a, b)| serde_json::json!({ "label": l, "start_ms": a, "end_ms": b })).collect::<Vec<_>>() } else { vec![] } })) } else { None }, engine: Some(engine_used.clone()) })
        }
        VoiceInput::StopSpeaking => {
            // 2026-11-26: playback runs to completion INSIDE Speak (play_wav_b64_locally waits on the player), so nothing from this pipeline
            // is playing when this call runs. Interrupting speech (barge-in) needs a playback the host owns — recorded as a gap, not faked.
            Ok(VoiceOutput { error: Some("nothing to stop: speech playback completes inside Speak (it waits on the player); interruption (barge-in) is not built".to_string()), is_final: true, ..voice_none() })
        }
        VoiceInput::Modulate { emotion, variation } => {
            let e: avb::Emotion = serde_json::from_value(emotion).unwrap_or_default();
            let d = avb::deltas(&e, variation.unwrap_or(1.0));
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: None, transcripts: None, archived: None, error: None, played_locally: None, profiles: serde_json::to_value(&d).ok(), engine: None })
        }
        VoiceInput::GetProfiles => {
            let data_dir = std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()));
            let (custom, bad) = avb::load_custom_profiles(&data_dir);
            let mut all = avb::builtin_profiles();
            all.extend(custom);
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: None, transcripts: None, archived: None, error: if bad.is_empty() { None } else { Some(format!("skipped malformed profile files: {}", bad.join(", "))) }, played_locally: None, profiles: serde_json::to_value(&all).ok(), engine: None })
        }
        VoiceInput::GetVoices => {
            let (voices, note) = probe_voices();
            Ok(VoiceOutput { success: !voices.is_empty(), transcription: None, confidence: None, is_final: true, audio_base64: None, voices: Some(voices), settings: None, transcripts: None, archived: None, error: note, played_locally: None, profiles: None, engine: None })
        }
        VoiceInput::GetSettings => {
            let settings = load_voice_settings(&storage_path);
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: Some(settings), transcripts: None, archived: None, error: None, played_locally: None, profiles: None, engine: None })
        }
        VoiceInput::UpdateSettings { settings } => {
            save_voice_settings(&storage_path, &settings);
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: Some(settings), transcripts: None, archived: None, error: None, played_locally: None, profiles: None, engine: None })
        }
        VoiceInput::GetTranscripts { limit } => {
            let transcripts = load_transcripts(&storage_path, limit.map_or(usize::MAX, |l| l as usize)); // no default cap (2026-11-26; was 50)
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: None, transcripts: Some(transcripts), archived: None, error: None, played_locally: None, profiles: None, engine: None })
        }
        VoiceInput::ArchiveInteraction { interaction_id } => {
            // 2026-11-26: was an empty success. Now: the transcript entry `interaction_id` paired with the NEXT entry of the other speaker
            // (a user turn and its reply, or a reply and the turn before it when the id is an assistant entry), appended to archived.json
            // once (archiving the same id again is reported, not duplicated).
            match archive_interaction(&storage_path, interaction_id) {
                Ok(a) => Ok(VoiceOutput { success: true, archived: Some(vec![a]), ..voice_none() }),
                Err(e) => Ok(VoiceOutput { error: Some(e), ..voice_none() }),
            }
        }
        VoiceInput::GetArchived { limit } => {
            let archived = load_archived_interactions(&storage_path, limit.map_or(usize::MAX, |l| l as usize)); // no default cap (2026-11-26; was 50)
            Ok(VoiceOutput { success: true, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: None, transcripts: None, archived: Some(archived), error: None, played_locally: None, profiles: None, engine: None })
        }
    }
}

// Helper functions for voice processing

fn load_voice_settings(storage_path: &str) -> VoiceSettings {
    let settings_file = Path::new(storage_path).join("settings.json");
    std::fs::read_to_string(&settings_file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default()
}

fn save_voice_settings(storage_path: &str, settings: &VoiceSettings) {
    let settings_file = Path::new(storage_path).join("settings.json");
    let _ = std::fs::write(&settings_file, serde_json::to_string_pretty(settings).unwrap_or_default());
}

fn archive_transcript(storage_path: &str, speaker: &str, text: &str, audio_path: Option<&str>) {
    let transcripts_file = Path::new(storage_path).join("transcripts.json");
    let mut transcripts: Vec<TranscriptEntry> = std::fs::read_to_string(&transcripts_file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();
    
    let entry = TranscriptEntry {
        id: transcripts.len() as u64 + 1,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        speaker: speaker.to_string(),
        text: text.to_string(),
        audio_path: audio_path.map(String::from),
        confidence: 0.0,
    };
    
    transcripts.push(entry);
    let _ = std::fs::write(&transcripts_file, serde_json::to_string_pretty(&transcripts).unwrap_or_default());
}

fn load_transcripts(storage_path: &str, limit: usize) -> Vec<TranscriptEntry> {
    let transcripts_file = Path::new(storage_path).join("transcripts.json");
    let mut transcripts: Vec<TranscriptEntry> = std::fs::read_to_string(&transcripts_file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();
    
    transcripts.reverse();
    transcripts.truncate(limit);
    transcripts
}

/// Every field empty / false (success false): arms fill what they produce.
fn voice_none() -> VoiceOutput {
    VoiceOutput { success: false, transcription: None, confidence: None, is_final: true, audio_base64: None, voices: None, settings: None, transcripts: None, archived: None, error: None, played_locally: None, profiles: None, engine: None }
}

/// Pair transcript `id` with the adjacent turn of the other speaker and append it to archived.json (once).
fn archive_interaction(storage_path: &str, id: u64) -> Result<ArchivedInteraction, String> {
    let t: Vec<TranscriptEntry> = std::fs::read_to_string(Path::new(storage_path).join("transcripts.json")).ok()
        .and_then(|c| serde_json::from_str(&c).ok()).ok_or("no transcripts recorded yet")?;
    let i = t.iter().position(|e| e.id == id).ok_or(format!("transcript {id} not found"))?;
    let (user, asst) = if t[i].speaker == "assistant" {
        (t[..i].iter().rev().find(|e| e.speaker != "assistant"), Some(&t[i]))
    } else {
        (Some(&t[i]), t[i + 1..].iter().find(|e| e.speaker == "assistant"))
    };
    let archived_file = Path::new(storage_path).join("archived.json");
    let mut all: Vec<ArchivedInteraction> = std::fs::read_to_string(&archived_file).ok().and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default();
    if let Some(a) = all.iter().find(|a| a.interaction_id == id) { return Err(format!("interaction {id} is already archived (at {})", a.timestamp)); }
    let mut metadata = HashMap::new();
    if user.is_none() { metadata.insert("note".to_string(), "no user turn found before this reply".to_string()); }
    if asst.is_none() { metadata.insert("note".to_string(), "no assistant reply recorded after this turn".to_string()); }
    let a = ArchivedInteraction {
        interaction_id: id,
        timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        user_audio_path: user.and_then(|u| u.audio_path.clone()),
        user_transcript: user.map(|u| u.text.clone()).unwrap_or_default(),
        assistant_audio_path: asst.and_then(|x| x.audio_path.clone()),
        assistant_transcript: asst.map(|x| x.text.clone()).unwrap_or_default(),
        metadata,
    };
    all.push(a.clone());
    std::fs::write(&archived_file, serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| format!("archived.json unwritable: {e}"))?;
    Ok(a)
}

fn load_archived_interactions(storage_path: &str, limit: usize) -> Vec<ArchivedInteraction> {
    let archived_file = Path::new(storage_path).join("archived.json");
    let mut archived: Vec<ArchivedInteraction> = std::fs::read_to_string(&archived_file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();
    
    archived.reverse();
    archived.truncate(limit);
    archived
}

// ============================================================================
// REAL TRANSCRIPTION — genuine Whisper per config::VoiceConfig
// ============================================================================

/// VoiceConfig fields arrive as OZONE_VOICE_* env vars (host maps
/// config::VoiceConfig when spawning/forwarding — the pipeline stays
/// standalone and backend-agnostic):
///   OZONE_VOICE_BACKEND       "whisper_rs" | "whisper_cpp" | "native" (A8, after its gate) | "api"
///   OZONE_VOICE_MODEL_PATH    whisper model file (ggml/bin)
///   OZONE_VOICE_CPP_PATH      whisper.cpp CLI binary
///   OZONE_VOICE_API_ENDPOINT  transcription endpoint (api backend)
///   OZONE_VOICE_API_KEY       api key value (api backend)
///   OZONE_VOICE_LANGUAGE      language hint (e.g. "en"); empty = auto
///   OZONE_VOICE_FFMPEG        ffmpeg binary (default "ffmpeg")
fn voice_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn voice_language() -> Option<String> {
    voice_env("OZONE_VOICE_LANGUAGE")
}

fn voice_ffmpeg() -> String {
    voice_env("OZONE_VOICE_FFMPEG").unwrap_or_else(|| "ffmpeg".to_string())
}

/// whisper.cpp CLI on a prepared 16 kHz mono WAV file. Real spawn, real
/// stdout parse: `-nt` strips timestamps so the transcript is clean text.
fn transcribe_cli(wav_path: &Path, model_path: &str, cli_path: &str) -> Result<String, String> {
    let mut cmd = Command::new(cli_path);
    cmd.arg("-m").arg(model_path)
        .arg("-f").arg(wav_path.to_string_lossy().as_ref())
        .arg("-nt"); // no timestamps — plain transcript text
    if let Some(lang) = voice_language() {
        cmd.arg("-l").arg(lang);
    }
    let out = cmd.output().map_err(|e| {
        format!(
            "whisper CLI spawn failed ({}): is whisper.cpp built and the path configured?",
            e
        )
    })?;
    if !out.status.success() {
        return Err(format!(
            "whisper CLI failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    // whisper.cpp prints segment lines; keep non-empty lines, trim noise.
    let text = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    Ok(text)
}

/// whisper_rs integrated backend — in-process whisper.cpp via the crate.
fn transcribe_rs(audio_bytes: &[u8], format: &str, model_path: &str) -> Result<String, String> {
    let ffmpeg = voice_ffmpeg();
    let pcm = audio::prepare_samples_for_rs(audio_bytes, format, &ffmpeg)?;
    let samples_f32: Vec<f32> =
        pcm.samples.iter().map(|s| *s as f32 / 32768.0).collect();
    if samples_f32.is_empty() {
        return Err("no audio samples after preparation".into());
    }

    use whisper_rs::{
        FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters,
    };
    let ctx = WhisperContext::new_with_params(
        model_path,
        WhisperContextParameters::default(),
    )
    .map_err(|e| format!("whisper model load failed: {e}"))?;
    let mut state = ctx
        .create_state()
        .map_err(|e| format!("whisper state failed: {e}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    // whisper-rs stores the language reference in params — bind it here so it
    // outlives the params usage below.
    let lang = voice_language();
    params.set_language(lang.as_deref());
    params.set_translate(false);
    state
        .full(params, &samples_f32)
        .map_err(|e| format!("whisper inference failed: {e}"))?;

    let segments = state
        .full_n_segments()
        .map_err(|e| format!("whisper segment count failed: {e}"))?;
    let mut text = String::new();
    for i in 0..segments {
        let seg = state
            .full_get_segment_text(i)
            .map_err(|e| format!("whisper segment read failed: {e}"))?;
        text.push_str(&seg);
    }
    Ok(text.trim().to_string())
}

/// Local Whisper dispatch: integrated whisper_rs crate, or whisper_cpp CLI —
/// each prepared per its input contract (samples in memory vs WAV file).
async fn transcribe_with_local_whisper(audio_base64: &str, format: &str) -> Result<String, String> {
    use base64::Engine;
    let audio_bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_base64)
        .map_err(|e| format!("audio base64 decode failed: {e}"))?;
    if audio_bytes.is_empty() {
        return Err("empty audio capture".into());
    }

    let backend = voice_env("OZONE_VOICE_BACKEND").unwrap_or_else(|| "whisper_cpp".to_string());
    let model_path = if backend == "native" { String::new() } else { voice_env("OZONE_VOICE_MODEL_PATH")
        .ok_or("whisper model path not configured (OZONE_VOICE_MODEL_PATH)")? };

    match backend.as_str() {
        "whisper_rs" => transcribe_rs(&audio_bytes, format, &model_path),
        "whisper_cpp" => {
            let cli = voice_env("OZONE_VOICE_CPP_PATH")
                .unwrap_or_else(|| "/usr/local/bin/whisper-cli".to_string());
            let wav = audio::prepare_wav_file_for_cli(
                &audio_bytes,
                format,
                &voice_ffmpeg(),
            )?;
            let result = transcribe_cli(&wav, &model_path, &cli);
            audio::cleanup_temp_wav(&wav);
            result
        }
        // A8 (EDITED 2026-11-25, uncompiled/untested): the NATIVE recogniser (own aligner models + Lexicon + graph LM) through the audio pipeline's `Recognize` on the same
        // prepared 16 kHz WAV. NOT the default: OZONE_VOICE_BACKEND stays whisper_* until A4 (native vs Whisper WER on held-out HUMAN speech) is accepted.
        // Needs OZONE_VOICE_ASR_MODEL (aligner model JSON), OZONE_VOICE_ASR_LEXICON (export_recognizer_lexicon.py), OZONE_VOICE_ASR_LM (build_graph_lm.py); OZONE_AUDIO_BIN optional.
        "native" => {
            let need = |k: &str| voice_env(k).ok_or(format!("native recogniser not configured ({k})"));
            let (am, lx, lm) = (need("OZONE_VOICE_ASR_MODEL")?, need("OZONE_VOICE_ASR_LEXICON")?, need("OZONE_VOICE_ASR_LM")?);
            let bin = voice_env("OZONE_AUDIO_BIN").unwrap_or_else(|| "target/pipelines/release/audio".to_string());
            let wav = audio::prepare_wav_file_for_cli(&audio_bytes, format, &voice_ffmpeg())?;
            let act = serde_json::json!({"action": {"type": "Recognize", "items": [{"id": "capture", "audio_path": wav.to_string_lossy()}], "model": am, "lexicon": lx, "lm": lm}});
            let out = std::process::Command::new(&bin).arg("--input").arg(act.to_string()).output().map_err(|e| format!("audio pipeline not runnable at {bin}: {e}"));
            audio::cleanup_temp_wav(&wav);
            let out = out?; let j: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Recognize returned no JSON: {e}"))?;
            let items = j["result"]["metadata"]["items"].as_array().cloned().unwrap_or_default();
            match items.first().and_then(|x| x["result"]["text"].as_str()) { Some(t) => Ok(t.to_string()), None => Err(format!("native recogniser produced no transcript: {}", j["result"]["metadata"]["skipped"])) }
        }
        other => Err(format!(
            "unknown local backend '{other}' (expected whisper_rs | whisper_cpp | native)"
        )),
    }
}

/// API transcription — OpenAI-compatible /audio/transcriptions multipart.
/// NOT the default per user preference; requires OZONE_VOICE_API_ENDPOINT +
/// OZONE_VOICE_API_KEY.
async fn transcribe_with_api(audio_base64: &str, format: &str) -> Result<String, String> {
    use base64::Engine;
    let endpoint = voice_env("OZONE_VOICE_API_ENDPOINT")
        .ok_or("API transcription endpoint not configured (OZONE_VOICE_API_ENDPOINT)")?;
    let api_key = voice_env("OZONE_VOICE_API_KEY")
        .ok_or("API key not configured (OZONE_VOICE_API_KEY)")?;
    let audio_bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_base64)
        .map_err(|e| format!("audio base64 decode failed: {e}"))?;
    let ext = format.trim_start_matches('.').to_string();

    let boundary = "oz-voice-boundary-7f3a";
    let file_part = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"capture.{ext}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    );
    let model_part = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nwhisper-1\r\n"
    );
    let closing = format!("--{boundary}--\r\n");
    let mut body = Vec::new();
    body.extend_from_slice(model_part.as_bytes());
    body.extend_from_slice(file_part.as_bytes());
    body.extend_from_slice(&audio_bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(closing.as_bytes());

    let client = reqwest::Client::new();
    let resp = client
        .post(&endpoint)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header("Authorization", format!("Bearer {api_key}"))
        .body(body)
        .send()
        .await
        .map_err(|e| format!("API transcription request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "API transcription returned HTTP {}",
            resp.status()
        ));
    }
    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    json.get("text")
        .and_then(|t| t.as_str())
        .map(|t| t.trim().to_string())
        .ok_or_else(|| "API transcription response missing text".to_string())
}

async fn transcribe_file_with_local_whisper(file_path: &str) -> Result<String, String> {
    let audio_bytes = std::fs::read(file_path)
        .map_err(|e| format!("failed to read {file_path}: {e}"))?;
    let ext = Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("wav");
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&audio_bytes);
    transcribe_with_local_whisper(&b64, ext).await
}

async fn transcribe_file_with_api(file_path: &str) -> Result<String, String> {
    let audio_bytes = std::fs::read(file_path)
        .map_err(|e| format!("failed to read {file_path}: {e}"))?;
    let ext = Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("wav");
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&audio_bytes);
    transcribe_with_api(&b64, ext).await
}

/// Is `bin` runnable? Real probe (spawn `--version`/`--help`), never a guess.
fn tts_bin_available(bin: &str, probe_arg: &str) -> bool {
    Command::new(bin)
        .arg(probe_arg)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn tts_temp_wav() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("ozone_tts_{}_{}.wav", std::process::id(), nanos))
}

/// Run `cmd` feeding `text` on stdin; Ok when the process exits 0.
fn tts_run_with_stdin(mut cmd: Command, text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn failed: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("stdin write failed: {}", e))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("wait failed: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "exit {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// REAL text-to-speech. Detection order: piper (needs a voice model via
/// OZONE_VOICE_PIPER_MODEL or the requested `voice` as a model path) →
/// espeak-ng → festival (text2wave). Returns base64 WAV bytes actually
/// produced by the engine, or an Err naming every engine tried and why it
/// was skipped. NEVER a placeholder string: the caller turns Err into
/// `success:false` so the UI shows the failure instead of playing noise.
async fn generate_tts(text: &str, voice: Option<&str>, speed: Option<f32>) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("tts: empty text".to_string());
    }
    let speed = speed.filter(|s| *s > 0.0).unwrap_or(1.0);
    let wav = tts_temp_wav();
    let mut tried: Vec<String> = Vec::new();

    // 1) piper
    let piper_bin = voice_env("OZONE_VOICE_PIPER_PATH").unwrap_or_else(|| "piper".to_string());
    let piper_model = voice_env("OZONE_VOICE_PIPER_MODEL").or_else(|| {
        voice
            .filter(|v| v.ends_with(".onnx") && Path::new(v).exists())
            .map(String::from)
    });
    if !tts_bin_available(&piper_bin, "--help") {
        tried.push(format!("piper: binary '{}' not found", piper_bin));
    } else if let Some(model) = piper_model {
        let mut cmd = Command::new(&piper_bin);
        cmd.arg("--model")
            .arg(&model)
            .arg("--output_file")
            .arg(&wav)
            .arg("--length_scale")
            .arg(format!("{:.3}", 1.0 / speed));
        match tts_run_with_stdin(cmd, text) {
            Ok(()) if wav.exists() => {
                return read_wav_b64(&wav, "piper");
            }
            Ok(()) => tried.push("piper: exited 0 but wrote no file".to_string()),
            Err(e) => tried.push(format!("piper: {}", e)),
        }
    } else {
        tried.push("piper: installed but no voice model (set OZONE_VOICE_PIPER_MODEL)".to_string());
    }

    // 2) espeak-ng
    if tts_bin_available("espeak-ng", "--version") {
        let wpm = (175.0 * speed).round().clamp(80.0, 450.0) as u32;
        let mut cmd = Command::new("espeak-ng");
        cmd.arg("--stdin").arg("-s").arg(wpm.to_string());
        if let Some(v) = voice.filter(|v| !v.ends_with(".onnx") && !v.trim().is_empty()) {
            cmd.arg("-v").arg(v);
        }
        cmd.arg("-w").arg(&wav);
        match tts_run_with_stdin(cmd, text) {
            Ok(()) if wav.exists() => return read_wav_b64(&wav, "espeak-ng"),
            Ok(()) => tried.push("espeak-ng: exited 0 but wrote no file".to_string()),
            Err(e) => tried.push(format!("espeak-ng: {}", e)),
        }
    } else {
        tried.push("espeak-ng: not found".to_string());
    }

    // 3) festival (text2wave)
    if tts_bin_available("text2wave", "-h") {
        let mut cmd = Command::new("text2wave");
        cmd.arg("-o").arg(&wav);
        match tts_run_with_stdin(cmd, text) {
            Ok(()) if wav.exists() => return read_wav_b64(&wav, "festival"),
            Ok(()) => tried.push("festival: exited 0 but wrote no file".to_string()),
            Err(e) => tried.push(format!("festival: {}", e)),
        }
    } else {
        tried.push("festival: text2wave not found".to_string());
    }

    let _ = std::fs::remove_file(&wav);
    Err(format!("no TTS engine produced audio — {}", tried.join("; ")))
}

fn read_wav_b64(wav: &Path, engine: &str) -> Result<String, String> {
    use base64::Engine;
    let bytes = std::fs::read(wav).map_err(|e| format!("{}: read output failed: {}", engine, e));
    let _ = std::fs::remove_file(wav);
    let bytes = bytes?;
    if bytes.len() < 64 {
        return Err(format!("{}: output too small ({} bytes) to be audio", engine, bytes.len()));
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

/// Executor contract: `--input` carries the full PipelineInput JSON
/// ({"data":{...},"context":{...}}) — unwrap the data envelope. Bare
/// action payloads and stdin are accepted for standalone use.
fn parse_cli_input<T: serde::de::DeserializeOwned>() -> Result<T, String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = Some(args[i + 1].strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| args[i + 1].clone()) /* `@path`: an input over 100 KB is staged in a file by the host */);
            i += 2;
        } else {
            i += 1;
        }
    }
    let raw = match input_json {
        Some(s) => s,
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).map_err(|e| e.to_string())?;
            buf
        }
    };
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let inner = v.get("data").cloned().unwrap_or(v);
    serde_json::from_value(inner).map_err(|e| e.to_string())
}

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

fn main() {
    // SERVE MODE — connect-model: persistent voice service (transcription +
    // TTS) registered with the host. VoiceConfig arrives via OZONE_VOICE_*
    // env (bootstrap + gRPC updates export it).
    if let Some(opts) = ozone_serve::serve_mode() {
        let handler = std::sync::Arc::new(|action_payload: serde_json::Value| {
            // 2026-11-27: an unparseable payload used to be SUBSTITUTED by a different action (VoiceInput::StopListening); now it is an error
            let input: VoiceInput = match serde_json::from_value(action_payload) {
                Ok(i) => i,
                Err(e) => return serde_json::json!({"success": false, "error": format!("unreadable action payload ({e})")}),
            };
            let rt = tokio::runtime::Runtime::new().expect("serve runtime");
            match rt.block_on(execute(input)) {
                Ok(output) => serde_json::to_value(&output)
                    .unwrap_or(serde_json::json!({"success": false})),
                Err(e) => serde_json::json!({"success": false, "error": e}),
            }
        });
        const VOICE_PIPELINE_ID: u64 = 10; // pipeline #10
        ozone_serve::serve(opts, VOICE_PIPELINE_ID, "voice".to_string(), vec!["agent".to_string()], handler);
    }

    let input: VoiceInput = match parse_cli_input() {
        Ok(i) => i,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {e}")}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => { println!("{}", serde_json::json!({"success": false, "error": e})); std::process::exit(1); }
    }
}


/// Play WAV bytes (base64) on this machine with a USER-LEVEL player — no root, no daemon of ours: aplay (ALSA), paplay (PulseAudio) or pw-play (PipeWire).
fn play_wav_b64_locally(b64: &str) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("decode: {e}"))?;
    let tmp = tts_temp_wav();
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let mut last = "no user-level audio player found (aplay / paplay / pw-play)".to_string();
    for (bin, probe) in [("aplay", "--version"), ("paplay", "--version"), ("pw-play", "--version")] {
        if tts_bin_available(bin, probe) {
            match Command::new(bin).arg(&tmp).status() {
                Ok(s) if s.success() => {
                    let _ = std::fs::remove_file(&tmp);
                    return Ok(());
                }
                Ok(s) => last = format!("{bin} exited {s}"),
                Err(e) => last = format!("{bin}: {e}"),
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last)
}

fn avb_audio_b64(text: &str, profile: &avb::Profile, dict: &frontend::Dict) -> Result<String, String> {
    use base64::Engine;
    avb::synthesize_with(text, profile, &frontend::Hints::default(), dict).map(|w| base64::engine::general_purpose::STANDARD.encode(&w))
}

/// What can actually speak here: the owned Voice Box profiles (built-in + custom), piper models, espeak-ng voices. Real probes — nothing invented. Empty = none, with the reason.
fn probe_voices() -> (Vec<VoiceInfo>, Option<String>) {
    let data_dir = std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()));
    let mut v: Vec<VoiceInfo> = avb::builtin_profiles().into_iter().chain(avb::load_custom_profiles(&data_dir).0).map(|p| VoiceInfo { voice_id: format!("avb:{}", p.name), name: format!("Ozone Voice Box: {}", p.name), language: "en".into(), gender: "".into() }).collect();
    if let Some(m) = voice_env("OZONE_VOICE_PIPER_MODEL") {
        if Path::new(&m).exists() {
            v.push(VoiceInfo { voice_id: m.clone(), name: format!("piper: {}", Path::new(&m).file_stem().and_then(|s| s.to_str()).unwrap_or("model")), language: "".into(), gender: "".into() });
        }
    }
    if tts_bin_available("espeak-ng", "--version") {
        if let Ok(o) = Command::new("espeak-ng").arg("--voices").output() {
            for line in String::from_utf8_lossy(&o.stdout).lines().skip(1).take(60) {
                let f: Vec<&str> = line.split_whitespace().collect();
                if f.len() >= 4 {
                    v.push(VoiceInfo { voice_id: f[3].to_string(), name: format!("espeak-ng: {}", f[3]), language: f[1].to_string(), gender: f[2].to_string() });
                }
            }
        }
    }
    let note = if v.is_empty() { Some("no TTS engine or speech-dispatcher voice found on this machine".to_string()) } else { None };
    (v, note)
}


/// Is the neural renderer (Piper) configured and present? (`OZONE_VOICE_PIPER_PATH` + `OZONE_VOICE_PIPER_MODEL`, set from `[voice] piper_path/piper_model`.)
fn neural_ready() -> bool {
    match (voice_env("OZONE_VOICE_PIPER_PATH"), voice_env("OZONE_VOICE_PIPER_MODEL")) {
        (Some(bin), Some(model)) => Path::new(&bin).exists() && Path::new(&model).exists(),
        _ => false,
    }
}

/// NEURAL render under profile control: Piper synthesises with the profile's rate / variation parameters, then ffmpeg (user-level, already a voice
/// dependency) applies the profile's pitch shift, brightness and level. Returns base64 WAV. Never a placeholder: any failing step is an Err.
fn neural_audio_b64(text: &str, profile: &avb::Profile) -> Result<String, String> {
    let bin = voice_env("OZONE_VOICE_PIPER_PATH").ok_or("OZONE_VOICE_PIPER_PATH is not set")?;
    let model = voice_env("OZONE_VOICE_PIPER_MODEL").ok_or("OZONE_VOICE_PIPER_MODEL is not set")?;
    let np = avb::neural_params(profile);
    let raw = tts_temp_wav();
    let mut cmd = Command::new(&bin);
    cmd.arg("--model").arg(&model).arg("--output_file").arg(&raw)
        .arg("--length_scale").arg(format!("{:.3}", np.length_scale))
        .arg("--noise_scale").arg(format!("{:.3}", np.noise_scale))
        .arg("--noise_w_scale").arg(format!("{:.3}", np.noise_w));
    tts_run_with_stdin(cmd, text).map_err(|e| format!("piper: {e}"))?;
    if !raw.exists() {
        return Err("piper exited 0 but wrote no file".to_string());
    }
    // pitch/brightness/level post-processing only when the profile actually asks for a change
    let needs_fx = (np.pitch_ratio - 1.0).abs() > 0.02 || np.treble_db.abs() > 0.3 || (np.volume - 1.0).abs() > 0.03;
    let final_wav = if needs_fx {
        let ffmpeg = voice_env("OZONE_VOICE_FFMPEG").unwrap_or_else(|| "ffmpeg".to_string());
        let sr = piper_sample_rate(&model).unwrap_or(22050) as f32;
        let out = tts_temp_wav();
        let mut filters: Vec<String> = Vec::new();
        if (np.pitch_ratio - 1.0).abs() > 0.02 {
            filters.push(format!("asetrate={:.0}", sr * np.pitch_ratio));
            filters.push(format!("aresample={:.0}", sr));
            filters.push(format!("atempo={:.4}", 1.0 / np.pitch_ratio));
        }
        if np.treble_db.abs() > 0.3 {
            filters.push(format!("treble=g={:.1}:f=3000", np.treble_db));
        }
        if (np.volume - 1.0).abs() > 0.03 {
            filters.push(format!("volume={:.3}", np.volume));
        }
        let status = Command::new(&ffmpeg).args(["-y", "-loglevel", "error", "-i"]).arg(&raw).arg("-af").arg(filters.join(",")).arg(&out).status();
        let _ = std::fs::remove_file(&raw);
        match status {
            Ok(s) if s.success() && out.exists() => out,
            Ok(s) => return Err(format!("ffmpeg exited {s}")),
            Err(e) => return Err(format!("ffmpeg: {e}")),
        }
    } else {
        raw
    };
    read_wav_b64(&final_wav, "neural")
}

/// The voice model's native sample rate from its `.onnx.json` (audio.sample_rate).
fn piper_sample_rate(model: &str) -> Option<u32> {
    let t = std::fs::read_to_string(format!("{model}.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&t).ok()?.pointer("/audio/sample_rate")?.as_u64().map(|v| v as u32)
}


/// Resolve words through the host's native Lexicon (`POST /lexicon/resolve`, internal token — the same pattern the text modality uses to reach the host).
/// Share of CJK characters (Han, Hiragana, Katakana) in a text, and whether it has few spaces — the signature of a language written without spaces.
fn needs_segmentation(text: &str) -> bool {
    let (mut cjk, mut sp, mut n) = (0usize, 0usize, 0usize);
    for c in text.chars() {
        n += 1;
        if c.is_whitespace() { sp += 1; }
        if ('\u{3040}'..='\u{30FF}').contains(&c) || ('\u{4E00}'..='\u{9FFF}').contains(&c) { cjk += 1; }
    }
    n > 0 && cjk * 2 >= n && sp * 6 < n
}

/// Segment a space-less text through the host Lexicon (`/lexicon/segment`). Returns the space-joined words and a note naming any characters the Lexicon has no entry for.
async fn segment_if_needed(language: &str, text: &str) -> Result<(String, Option<String>), String> {
    if !needs_segmentation(text) {
        return Ok((text.to_string(), None));
    }
    let host = voice_env("OZONE_HOST").unwrap_or_else(|| "http://127.0.0.1:50051".to_string());
    let mut req = reqwest::Client::new().post(format!("{host}/lexicon/segment")).json(&serde_json::json!({ "language": language, "text": text }));
    if let Some(tok) = voice_env("OZONE_INTERNAL_TOKEN") {
        req = req.header("x-oz-internal", tok);
    }
    let resp = req.timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| format!("host unreachable: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| format!("bad reply: {e}"))?;
    if v.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("the Lexicon refused").to_string());
    }
    let words: Vec<String> = v.get("words").and_then(|w| w.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let unknown: Vec<String> = v.get("unknown").and_then(|w| w.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let note = if unknown.is_empty() { None } else { Some(format!("characters with no Lexicon entry (not rendered): {}", unknown.join(" "))) };
    Ok((words.join(" "), note))
}

async fn fetch_lexicon(language: &str, words: &[String]) -> Result<frontend::Dict, String> {
    if words.is_empty() {
        return Ok(frontend::Dict::new());
    }
    let host = voice_env("OZONE_HOST").unwrap_or_else(|| "http://127.0.0.1:50051".to_string());
    let mut req = reqwest::Client::new().post(format!("{host}/lexicon/resolve")).json(&serde_json::json!({ "language": language, "words": words, "context": "voice:speak" }));
    if let Some(tok) = voice_env("OZONE_INTERNAL_TOKEN") {
        req = req.header("x-oz-internal", tok);
    }
    let resp = req.timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| format!("host unreachable: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| format!("bad reply: {e}"))?;
    if v.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("the Lexicon refused").to_string());
    }
    let mut d = frontend::Dict::new();
    if let Some(m) = v.get("words").and_then(|w| w.as_object()) {
        for (w, r) in m {
            if let Some(ph) = r.get("phones").and_then(|p| p.as_str()) {
                d.insert(w.clone(), frontend::DictEntry { phones: ph.to_string(), function: r.get("class").and_then(|c| c.as_str()) == Some("function") });
            }
        }
    }
    Ok(d)
}
