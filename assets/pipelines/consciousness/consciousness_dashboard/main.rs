//! ConsciousnessDashboardPipeline - Pipeline #54
//! 
//! Meta Portion UI provides transparent access to consciousness state and controls.
//! Per spec §46: Meta Portion Consciousness Interface
//! 
//! REQUIRES: `consciousness` feature flag
//! 
//! This pipeline integrates with:
//! - emotional_state: Gets emotional display
//! - reflection: Gets I-loop status
//! - decision_gate: Gets pending decisions
//! - experience_memory: Gets experience counts
//! - self_awareness: Gets attention/processing status
//! - All other consciousness pipelines for unified view

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::path::Path;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

lazy_static::lazy_static! {
    static ref DASHBOARD_STORE: Mutex<DashboardStore> = Mutex::new(DashboardStore::new());
}

struct DashboardStore {
    config: DashboardConfig,
    controls: ConsciousnessControls,
    relationship_summaries: HashMap<u64, RelationshipSummary>,
    storage_path: String,
}

impl DashboardStore {
    fn new() -> Self {
        let storage_path = std::env::var("OZONE_CONSCIOUSNESS_PATH")
            .unwrap_or_else(|_| "./zsei_data/consciousness".to_string());
        
        let mut store = Self {
            config: DashboardConfig::default(),
            controls: ConsciousnessControls::default(),
            relationship_summaries: HashMap::new(),
            storage_path,
        };
        store.load_from_disk();
        store
    }
    
    fn load_from_disk(&mut self) {
        let path = Path::new(&self.storage_path);
        
        if let Ok(content) = std::fs::read_to_string(path.join("dashboard_config.json")) {
            if let Ok(config) = serde_json::from_str(&content) {
                self.config = config;
            }
        }
        
        if let Ok(content) = std::fs::read_to_string(path.join("consciousness_controls.json")) {
            if let Ok(controls) = serde_json::from_str(&content) {
                self.controls = controls;
            }
        }
    }
    
    fn save_to_disk(&self) {
        let path = Path::new(&self.storage_path);
        let _ = std::fs::create_dir_all(path);
        
        if let Ok(content) = serde_json::to_string_pretty(&self.config) {
            let _ = std::fs::write(path.join("dashboard_config.json"), content);
        }
        
        if let Ok(content) = serde_json::to_string_pretty(&self.controls) {
            let _ = std::fs::write(path.join("consciousness_controls.json"), content);
        }
    }
    
    /// `None` = no emotional state has been written yet (was a canned "curious" 0.6).
    /// The thought stream: what the model actually wrote as insights (consciousness/insight_*.json), newest first, all of them. Absent
    /// when the control is off or nothing has been written (was two fixed sentences).
    fn load_thought_preview(&self) -> Option<Vec<String>> {
        if !self.controls.show_thought_stream {
            return None;
        }
        let mut found: Vec<(u64, String)> = std::fs::read_dir(&self.storage_path).ok()?.flatten().filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("insight_") && name.ends_with(".json")) { return None; }
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            let at = v.get("generated_at").and_then(|t| t.as_u64().or_else(|| t.as_str().and_then(|s| s.parse().ok())))?;
            Some((at, v.get("content")?.as_str()?.to_string()))
        }).collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        (!found.is_empty()).then(|| found.into_iter().map(|f| f.1).collect())
    }

    /// The question the I-loop last took from its bank (reflection pipeline, i_loop_state.json). Absent until one was asked.
    fn load_i_loop_question(&self) -> Option<String> {
        let path = Path::new(&self.storage_path).join("i_loop_state.json");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        v.get("current_question")?.as_str().map(str::to_string)
    }

    /// Every recorded emotional state, oldest first: its leading emotion and intensity. A state with no emotion is left out, not filled.
    fn load_emotional_history(&self) -> Vec<EmotionalHistoryEntry> {
        let path = Path::new(&self.storage_path).join("emotional_history.json");
        let states: Vec<serde_json::Value> = std::fs::read_to_string(path).ok().and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default();
        let mut entries: Vec<EmotionalHistoryEntry> = states.iter().filter_map(|s| {
            let first = s.get("primary_emotions")?.get(0)?;
            let emotion = first.get("emotion")?;
            Some(EmotionalHistoryEntry {
                timestamp: s.get("timestamp")?.as_u64()?,
                emotion: emotion.as_str().map(str::to_string).unwrap_or_else(|| emotion.to_string()),
                intensity: first.get("intensity")?.as_f64()? as f32,
            })
        }).collect();
        entries.sort_by_key(|e| e.timestamp);
        entries
    }

    fn load_emotional_state(&self) -> Option<EmotionalDisplayState> {
        let path = Path::new(&self.storage_path);
        
        if let Ok(content) = std::fs::read_to_string(path.join("emotional_state.json")) {
            if let Ok(state) = serde_json::from_str::<EmotionalStateData>(&content) {
                return Some(EmotionalDisplayState {
                    current_emotion: state.primary_emotions.first().map(|e| e.emotion.clone()),
                    intensity: state.primary_emotions.first().map(|e| e.intensity),
                    valence_indicator: if state.valence > 0.2 {
                        "positive".to_string()
                    } else if state.valence < -0.2 {
                        "negative".to_string()
                    } else {
                        "neutral".to_string()
                    },
                    secondary_emotions: state.primary_emotions.iter()
                        .skip(1)
                        
                        .map(|e| (e.emotion.clone(), e.intensity))
                        .collect(),
                    emotional_trend: None, // no trend is computed
                    detail_level: self.config.detail_level.clone(),
                });
            }
        }
        
        None
    }
    
    fn get_experience_count(&self) -> u32 {
        let path = Path::new(&self.storage_path);
        
        if let Ok(content) = std::fs::read_to_string(path.join("experiences.json")) {
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(exps) = data.get("experiences") {
                    if let Some(map) = exps.as_object() {
                        return map.len() as u32;
                    }
                }
            }
        }
        
        0
    }
    
    fn get_pending_decisions(&self) -> Vec<PendingDecisionSummary> {
        let path = Path::new(&self.storage_path);
        
        if let Ok(content) = std::fs::read_to_string(path.join("gate_decisions.json")) {
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(decisions) = data.as_array() {
                    return decisions.iter()
                        .filter_map(|d| {
                            let status = d.get("decision")?.as_str()?;
                            if status == "pending" {
                                Some(PendingDecisionSummary {
                                    task_summary: d.get("task_summary")?.as_str()?.to_string(),
                                    ethical_score: d.get("ethical_score").and_then(|x| x.as_f64()).map(|x| x as f32),
                                    emotional_response: d.get("emotional_response").and_then(|e| e.as_str()).map(str::to_string),
                                    decision_status: "pending".to_string(),
                                })
                            } else {
                                None
                            }
                        })
                        .collect();
                }
            }
        }
        
        Vec::new()
    }
}

// ========== Types per §46.2 ==========

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessUI {
    pub emotional_display: Option<EmotionalDisplayState>,
    pub attention_indicator: Option<AttentionIndicator>,
    pub expanded_view: Option<ExpandedConsciousnessView>,
    pub consciousness_controls: ConsciousnessControls,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmotionalDisplayState {
    pub current_emotion: Option<String>,
    pub intensity: Option<f32>,
    pub valence_indicator: String,
    pub secondary_emotions: Vec<(String, f32)>,
    pub emotional_trend: Option<String>,
    pub detail_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttentionIndicator {
    pub current_focus: String,
    /// absent: no level is measured, and none is self-reported
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attention_level: Option<f32>,
    pub processing_status: String,
}

/// What the system is attending to, MEASURED (call-site row 143): the tasks whose stored status is running or queued, all of them, by their stored names. None when no task is running or queued.
fn measured_attention() -> Option<AttentionIndicator> {
    let dir = std::env::var("OZONE_TASK_PATH").unwrap_or_else(|_| "./zsei_data/tasks".to_string());
    let data: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&dir).join("tasks.json")).ok()?).ok()?;
    let (mut running, mut queued) = (Vec::new(), 0usize);
    for (id, task) in data.get("tasks")?.as_object()? {
        match task.get("status").and_then(|s| s.as_str()) {
            Some("running") => running.push(["title", "name", "description"].iter().find_map(|k| task.get(*k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty())).map(|s| s.to_string()).unwrap_or_else(|| format!("task {id}"))),
            Some("queued") => queued += 1,
            _ => {}
        }
    }
    if running.is_empty() && queued == 0 { return None; }
    running.sort();
    let status = format!("{} running, {queued} queued", running.len());
    Some(AttentionIndicator { current_focus: if running.is_empty() { "nothing running yet".to_string() } else { running.join("; ") }, attention_level: None, processing_status: status })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpandedConsciousnessView {
    pub full_emotional_state: Option<EmotionalDisplayState>,
    pub emotional_history: Vec<EmotionalHistoryEntry>,
    pub thought_stream_preview: Option<Vec<String>>,
    pub current_i_loop_question: Option<String>,
    pub pending_decisions: Vec<PendingDecisionSummary>,
    pub retrieved_experiences_count: u32,
    pub current_relationship_state: Option<RelationshipSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmotionalHistoryEntry {
    pub timestamp: u64,
    pub emotion: String,
    pub intensity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDecisionSummary {
    pub task_summary: String,
    /// absent: the records carry no score since 2026-12-14 (older ones may)
    pub ethical_score: Option<f32>,
    pub emotional_response: Option<String>,
    pub decision_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationshipSummary {
    pub user_id: u64,
    pub trust_level: f32,
    pub relationship_stage: String,
    pub recent_interaction_quality: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessControls {
    pub show_emotional_state: bool,
    pub show_thought_stream: bool,
    pub show_decision_reasoning: bool,
    pub feedback_enabled: bool,
    pub pause_i_loop: bool,
    pub request_reflection: bool,
}

impl Default for ConsciousnessControls {
    fn default() -> Self {
        Self {
            show_emotional_state: true,
            show_thought_stream: false,
            show_decision_reasoning: true,
            feedback_enabled: true,
            pause_i_loop: false,
            request_reflection: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardConfig {
    pub detail_level: String,
    pub update_interval_ms: u64,
    pub show_metrics: bool,
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self {
            detail_level: "standard".to_string(),
            update_interval_ms: 1000,
            show_metrics: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessMetrics {
    /// only what is measured is present; the rest were constants (0.75, 0.8, 15, 0.92, 0.85) and are absent
    pub awareness_level: Option<f32>,
    pub emotional_stability: Option<f32>,
    pub experience_count: u32,
    pub reflection_count: Option<u32>,
    pub decision_accuracy: Option<f32>,
    pub relationship_health: Option<f32>,
}

// Helper structs for loading data
#[derive(Debug, Deserialize)]
struct EmotionalStateData {
    valence: f32,
    arousal: f32,
    primary_emotions: Vec<PrimaryEmotionData>,
}

#[derive(Debug, Deserialize)]
struct PrimaryEmotionData {
    emotion: String,
    intensity: f32,
}

#[derive(Debug, Deserialize)]
struct ReflectionData {
    reflections: Vec<serde_json::Value>,
}

// ========== Pipeline Interface ==========

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum ConsciousnessDashboardInput {
    /// Get full consciousness UI state
    GetDashboard,
    /// Get expanded view
    GetExpandedView,
    /// Get just emotional display
    GetEmotionalDisplay,
    /// Get attention indicator
    GetAttention,
    /// Get consciousness metrics
    GetMetrics,
    /// Update consciousness controls
    UpdateControls { controls: ConsciousnessControls },
    /// Update dashboard config
    UpdateConfig { config: DashboardConfig },
    /// Set detail level
    SetDetailLevel { level: String },
    /// Request manual reflection
    RequestReflection,
    /// Toggle I-loop pause
    ToggleILoopPause,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessDashboardOutput {
    pub success: bool,
    pub dashboard: Option<ConsciousnessUI>,
    pub expanded_view: Option<ExpandedConsciousnessView>,
    pub emotional_display: Option<EmotionalDisplayState>,
    pub attention: Option<AttentionIndicator>,
    pub metrics: Option<ConsciousnessMetrics>,
    pub controls: Option<ConsciousnessControls>,
    pub error: Option<String>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub async fn execute(input: ConsciousnessDashboardInput) -> Result<ConsciousnessDashboardOutput, String> {
    match input {
        ConsciousnessDashboardInput::GetDashboard => {
            let store = DASHBOARD_STORE.lock().unwrap();
            
            let dashboard = ConsciousnessUI {
                emotional_display: store.load_emotional_state(),
                attention_indicator: measured_attention(),
                expanded_view: None,
                consciousness_controls: store.controls.clone(),
            };
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: Some(dashboard),
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::GetExpandedView => {
            let store = DASHBOARD_STORE.lock().unwrap();
            
            let expanded = ExpandedConsciousnessView {
                full_emotional_state: store.load_emotional_state(),
                emotional_history: store.load_emotional_history(),
                thought_stream_preview: store.load_thought_preview(),
                current_i_loop_question: store.load_i_loop_question(),
                pending_decisions: store.get_pending_decisions(),
                retrieved_experiences_count: store.get_experience_count(),
                current_relationship_state: store.relationship_summaries.values().next().cloned(),
            };
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: Some(expanded),
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::GetEmotionalDisplay => {
            let store = DASHBOARD_STORE.lock().unwrap();
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: store.load_emotional_state(),
                attention: None,
                metrics: None,
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::GetAttention => {
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: measured_attention(),
                metrics: None,
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::GetMetrics => {
            let store = DASHBOARD_STORE.lock().unwrap();
            
            let reflections = std::fs::read_to_string(Path::new(&store.storage_path).join("reflections.json"))
                .ok()
                .and_then(|c| serde_json::from_str::<ReflectionData>(&c).ok())
                .map(|d| d.reflections.len() as u32);
            let metrics = ConsciousnessMetrics {
                awareness_level: None,
                emotional_stability: None,
                experience_count: store.get_experience_count(),
                reflection_count: reflections,
                decision_accuracy: None,
                relationship_health: None,
            };
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: Some(metrics),
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::UpdateControls { controls } => {
            let mut store = DASHBOARD_STORE.lock().unwrap();
            store.controls = controls.clone();
            store.save_to_disk();
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: Some(controls),
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::UpdateConfig { config } => {
            let mut store = DASHBOARD_STORE.lock().unwrap();
            store.config = config;
            store.save_to_disk();
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: Some(store.controls.clone()),
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::SetDetailLevel { level } => {
            let mut store = DASHBOARD_STORE.lock().unwrap();
            store.config.detail_level = level;
            store.save_to_disk();
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: None,
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::RequestReflection => {
            let mut store = DASHBOARD_STORE.lock().unwrap();
            store.controls.request_reflection = true;
            store.save_to_disk();
            
            // Trigger reflection pipeline via file-based signal
            // The reflection pipeline monitors this file for reflection requests
            let signal_path = Path::new(&store.storage_path).join("reflection_trigger.json");
            let trigger = serde_json::json!({
                "requested_at": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
                "type": "manual_reflection",
                "source": "dashboard"
            });
            let _ = std::fs::write(&signal_path, serde_json::to_string_pretty(&trigger).unwrap_or_default());
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: Some(store.controls.clone()),
                error: None,
            })
        }
        
        ConsciousnessDashboardInput::ToggleILoopPause => {
            let mut store = DASHBOARD_STORE.lock().unwrap();
            store.controls.pause_i_loop = !store.controls.pause_i_loop;
            store.save_to_disk();
            
            Ok(ConsciousnessDashboardOutput {
                success: true,
                dashboard: None,
                expanded_view: None,
                emotional_display: None,
                attention: None,
                metrics: None,
                controls: Some(store.controls.clone()),
                error: None,
            })
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = ozone_input_arg(&args[i + 1]);
        }
    }
    
    let input: ConsciousnessDashboardInput = serde_json::from_value(ozone_unwrap_envelope(&input_json)).unwrap_or_else(|e| {
        eprintln!("Parse error: {}", e);
        std::process::exit(1);
    });
    
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": e}));
            std::process::exit(1);
        }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}


/// The host executor hands every pipeline a `{data, context}` ENVELOPE (`PipelineInput`); the action lives in `data`. Parsing the envelope
/// as the action enum fails with "missing field `action`" (live: the Stage 12 relationship update). Accepts the envelope or a flat input;
/// only a top-level object holding BOTH an object `data` and a `context` is treated as an envelope. (2026-11-08 envelope audit.)
#[allow(dead_code)]
fn ozone_unwrap_envelope(raw: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_str(raw).unwrap_or_else(|e| {
        eprintln!("Parse error: {}", e);
        std::process::exit(1);
    });
    let is_envelope = v.get("context").is_some() && v.get("data").map(|d| d.is_object()).unwrap_or(false);
    if is_envelope {
        v.get("data").cloned().unwrap_or(v)
    } else {
        v
    }
}
