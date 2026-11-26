//! Pipeline registry utilities
//!
//! This is the CENTRAL SOURCE OF TRUTH for all pipeline information.
//! ThemeLoader, executor, and all other components should query this registry
//! instead of hardcoding pipeline info.

use crate::types::{OzoneResult, PipelineBlueprint, PipelineID};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// Pipeline metadata for quick lookups (no need for full blueprint)
#[derive(Debug, Clone)]
pub struct PipelineInfo {
    pub id: PipelineID,
    pub name: String,
    pub folder_name: String,
    pub category: &'static str, // "core" or "consciousness"
    pub has_ui: bool,
    pub is_tab: bool, // Is this a main tab (workspace, tasks, library, settings)
    pub description: String,
}

lazy_static::lazy_static! {
    /// Master pipeline registry - THE source of truth
    /// All pipeline info is defined HERE, not scattered across files
    pub static ref PIPELINE_INFO: HashMap<PipelineID, PipelineInfo> = {
        let mut m = HashMap::new();

        // Core System Pipelines (1-38)
        // 1 Auth REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 2 ThemeLoader REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 3 ZSEIQuery REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 4 ZSEIWrite REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(5, info(5, "TaskManager", "task_manager", "core", true, true, "Task execution and tracking"));
        m.insert(6, info(6, "WorkspaceTab", "workspace_tab", "core", true, true, "Workspace management"));
        m.insert(7, info(7, "LibraryTab", "library_tab", "core", true, true, "Pipeline and methodology library"));
        m.insert(8, info(8, "SettingsTab", "settings_tab", "core", true, true, "Application settings"));
        m.insert(9, info(9, "Prompt", "prompt", "core", false, false, "Prompt processing"));
        m.insert(10, info(10, "Voice", "voice", "core", false, false, "Voice input/output"));
        // 11 MethodologyFetch REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(12, info(12, "MethodologyCreate", "methodology_create", "core", false, false, "Create methodologies"));
        // 13 BlueprintSearch REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(14, info(14, "BlueprintCreate", "blueprint_create", "core", false, false, "Create blueprints"));
        // 15 PipelineCreation REMOVED 2026-11-26 (operator): a stale stub nothing used; creating capabilities is the meta path (tool_creation + methodology_create)
        // 16 ZeroShotSimulation REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(17, info(17, "TraversalML", "traversal_ml", "core", false, false, "ML traversal"));
        // 18 CodeAnalysis REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 19 PackageContext REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
        // 20 TextAnalysis REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(21, info(21, "ContextAggregation", "context_aggregation", "core", false, false, "Context aggregation"));
        // 22 GraphVisualization REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
        // 23 TaskRecommendation REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
        // 24 Reordering REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 25 BrowserNavigation REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 26 IntegrityCheck REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 27 Consensus REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 28 ExternalReference REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 29 PackageRelationship REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        m.insert(30, info(30, "FileLink", "file_link", "core", false, false, "Link files to projects"));
        m.insert(31, info(31, "URLLink", "url_link", "core", false, false, "Link URLs to projects"));
        m.insert(32, info(32, "PackageLink", "package_link", "core", false, false, "Link packages to projects"));
        // 33 Sync REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 34 DeviceRegister REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 35 HomeReturn REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 36 TaskViewer REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
        // 37 LogViewer REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
        // 38 DeviceStatus REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)

        // Consciousness Pipelines (39-54)
        m.insert(39, info(39, "ConsciousnessDecisionGate", "consciousness_decision_gate", "consciousness", false, false, "Decision gating"));
        m.insert(40, info(40, "ExperienceCategorization", "experience_categorization", "consciousness", false, false, "Experience categorization"));
        m.insert(41, info(41, "CoreMemoryFormation", "core_memory_formation", "consciousness", false, false, "Core memory formation"));
        m.insert(42, info(42, "ExperienceRetrieval", "experience_retrieval", "consciousness", false, false, "Experience retrieval"));
        m.insert(43, info(43, "EmotionalBaselineUpdate", "emotional_baseline_update", "consciousness", false, false, "Emotional baseline"));
        m.insert(44, info(44, "ILoop", "i_loop", "consciousness", false, false, "I-Loop self-reflection"));
        m.insert(45, info(45, "InternalLanguage", "internal_language", "consciousness", false, false, "Internal language"));
        m.insert(46, info(46, "NarrativeConstruction", "narrative_construction", "consciousness", false, false, "Narrative construction"));
        m.insert(47, info(47, "RelationshipDevelopment", "relationship_development", "consciousness", false, false, "Relationship development"));
        m.insert(48, info(48, "EthicalAssessment", "ethical_assessment", "consciousness", false, false, "Ethical assessment"));
        m.insert(49, info(49, "EthicalSimulation", "ethical_simulation", "consciousness", false, false, "Ethical simulation"));
        m.insert(50, info(50, "PlaybackReview", "playback_review", "consciousness", false, false, "Playback review"));
        m.insert(51, info(51, "UserFeedback", "user_feedback", "consciousness", false, false, "User feedback"));
        m.insert(52, info(52, "CollectiveConsciousness", "collective_consciousness", "consciousness", false, false, "Collective consciousness"));
        m.insert(53, info(53, "VoiceIdentity", "voice_identity", "consciousness", false, false, "Voice identity"));
        m.insert(54, info(54, "MetaPortionConsciousness", "meta_portion_consciousness", "consciousness", false, false, "Meta-portion consciousness"));

        // 55 ContextViewer REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)

        m
    };
}

// Runtime registry (loaded from index.json)
static RUNTIME_PIPELINE_INFO: OnceLock<HashMap<PipelineID, PipelineInfo>> = OnceLock::new();

/// Load the runtime pipeline registry from index.json
/// Called once at startup by PipelineRegistry::new()
pub fn load_pipeline_registry_from_index(index_path: &std::path::Path) -> OzoneResult<()> {
    if RUNTIME_PIPELINE_INFO.get().is_some() {
        return Ok(()); // already loaded
    }

    let content = std::fs::read_to_string(index_path).map_err(|e| {
        crate::OzoneError::PipelineError(format!("Failed to read pipeline index: {}", e))
    })?;

    let index: serde_json::Value = serde_json::from_str(&content).map_err(|e| {
        crate::OzoneError::PipelineError(format!("Failed to parse pipeline index: {}", e))
    })?;

    let mut map = HashMap::new();

    if let Some(pipelines) = index.get("pipelines").and_then(|p| p.as_array()) {
        for pipeline in pipelines {
            let id = pipeline
                .get("pipeline_id")
                .and_then(|i| i.as_u64())
                .unwrap_or(0) as PipelineID;
            if id == 0 {
                continue;
            }

            let info = PipelineInfo {
                id,
                name: pipeline
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string(),
                folder_name: pipeline
                    .get("folder_name")
                    .and_then(|f| f.as_str())
                    .unwrap_or("")
                    .to_string(),
                // Preserve the real category string from index.json (general/
                // modalities/consciousness/...) instead of collapsing everything
                // non-consciousness to "core" — execute_builtin's path lookup
                // (builtin_path.join(category).join(folder_name)) needs this to
                // actually match the real assets/pipelines/<category>/ layout.
                // Leaked once at load time (this only runs once, gated by
                // RUNTIME_PIPELINE_INFO's OnceLock) to get a `&'static str` from
                // otherwise-owned JSON content.
                category: {
                    let raw = pipeline
                        .get("category")
                        .and_then(|c| c.as_str())
                        .unwrap_or("core");
                    let normalized = if raw.is_empty() { "core" } else { raw };
                    Box::leak(normalized.to_string().into_boxed_str())
                },
                has_ui: pipeline
                    .get("has_ui")
                    .and_then(|h| h.as_bool())
                    .unwrap_or(false),
                is_tab: pipeline
                    .get("is_tab")
                    .and_then(|t| t.as_bool())
                    .unwrap_or(false),
                description: pipeline
                    .get("description")
                    .and_then(|d| d.as_str())
                    .unwrap_or("")
                    .to_string(),
            };

            map.insert(id, info);
        }
    }

    RUNTIME_PIPELINE_INFO.set(map).map_err(|_| {
        crate::OzoneError::PipelineError("Failed to set runtime pipeline info".into())
    })?;

    Ok(())
}

/// Get pipeline info — prefers runtime index, falls back to compile-time
pub fn get_pipeline_info(id: PipelineID) -> Option<&'static PipelineInfo> {
    // Try runtime first
    if let Some(runtime) = RUNTIME_PIPELINE_INFO.get() {
        if let Some(info) = runtime.get(&id) {
            return Some(info); // Note: this is fine since OnceLock has static lifetime
        }
    }
    // Fall back to compile-time
    PIPELINE_INFO.get(&id)
}

/// Registered `folder_name` -> real crate / binary name, for pipelines whose
/// index (or compile-time) folder name differs from the directory and binary
/// that actually exist. Verified against `assets/pipelines/**` and
/// `target/pipelines/release` (2026-10-23): the modality index uses
/// descriptive names (`3d_engine`, `imu`, ...) while the crates are named
/// `3D`, `IMU`, ... — on Linux (case-sensitive) the exact lookup never found
/// them, so those pipelines were unreachable by id. The consciousness rows
/// map only where a crate with the same job exists (extended 2026-11-02 after checking each
/// crate's action vocabulary); only 48/49 (ethical_assessment / ethical_simulation)
/// have no crate and are still unmapped.
/// The exact registered name is always tried first; this table only adds
/// candidates, it never replaces one.
pub fn binary_alias(folder_name: &str) -> Option<&'static str> {
    match folder_name {
        // modalities (index name -> real crate dir / binary)
        "3d_engine" => Some("3D"),
        "sound_reconstruction" => Some("sound"),
        "depth_sensing" => Some("depth"),
        "imu" => Some("IMU"),
        "bci" => Some("BCI"),
        "parametric_cad" => Some("CAD"),
        "control_systems" => Some("control"),
        "network_topology" => Some("network"),
        // consciousness (registered name -> crate with the same job)
        "consciousness_decision_gate" => Some("decision_gate"),
        "core_memory_formation" => Some("experience_memory"),
        "experience_retrieval" => Some("experience_search"),
        "emotional_baseline_update" => Some("emotional_state"),
        "relationship_development" => Some("relationship"),
        // 2026-11-02 — verified by each crate's own action vocabulary / doc header (the
        // earlier "deliberately NOT guessed" list): the crates exist and do these jobs.
        //   emotional_state     : ProcessTrigger            (stage 12 emotion call, id 43)
        //   relationship        : RecordInteraction         (stage 12, id 47)
        //   self_model          : GetVoice / narrative      (stage 13 voice identity, ids 45/46/53)
        //   reflection          : the I-Loop                (id 44)
        //   experience_memory   : categorization / core memory / retrieval (ids 40-42)
        //   experience_playback : playback review           (id 50)
        //   emotional_response  : user feedback integration (id 51)
        //   consciousness_dashboard : dashboard metrics     (id 54)
        // NOTE: linking by name only makes the binary FINDABLE; the host store is still the
        // working implementation and several of these crates' action vocabularies differ from
        // what the orchestrator sends (see docs/CALL_ROUTE_REGISTRY.md §5).
        "experience_categorization" => Some("experience_memory"),
        "narrative_construction" => Some("self_model"),
        "internal_language" => Some("self_model"),
        "voice_identity" => Some("self_model"),
        "i_loop" => Some("reflection"),
        "playback_review" => Some("experience_playback"),
        "user_feedback" => Some("emotional_response"),
        "meta_portion_consciousness" => Some("consciousness_dashboard"),
        _ => None,
    }
}

fn info(
    id: PipelineID,
    name: &str,
    folder: &str,
    category: &'static str,
    has_ui: bool,
    is_tab: bool,
    desc: &str,
) -> PipelineInfo {
    PipelineInfo {
        id,
        name: name.to_string(),
        folder_name: folder.to_string(),
        category,
        has_ui,
        is_tab,
        description: desc.to_string(),
    }
}

/// Get pipeline name by ID
pub fn get_pipeline_name(id: PipelineID) -> Option<&'static str> {
    PIPELINE_INFO.get(&id).map(|p| p.name.as_str())
}

/// Get pipeline folder name by ID
pub fn get_pipeline_folder(id: PipelineID) -> Option<&'static str> {
    PIPELINE_INFO.get(&id).map(|p| p.folder_name.as_str())
}

/// Get pipeline category by ID
pub fn get_pipeline_category(id: PipelineID) -> Option<&'static str> {
    PIPELINE_INFO.get(&id).map(|p| p.category)
}

/// Check if pipeline has UI
pub fn pipeline_has_ui(id: PipelineID) -> bool {
    PIPELINE_INFO.get(&id).map(|p| p.has_ui).unwrap_or(false)
}

/// Check if pipeline is a main tab
pub fn pipeline_is_tab(id: PipelineID) -> bool {
    PIPELINE_INFO.get(&id).map(|p| p.is_tab).unwrap_or(false)
}

/// Get all pipeline IDs
pub fn get_all_pipeline_ids() -> Vec<PipelineID> {
    PIPELINE_INFO.keys().copied().collect()
}

/// Every pipeline id known via the runtime index (index.json) — includes
/// modality pipelines (100+) that the compile-time PIPELINE_INFO table
/// never covered. Empty until load_pipeline_registry_from_index has run.
pub fn get_runtime_pipeline_ids() -> Vec<PipelineID> {
    RUNTIME_PIPELINE_INFO
        .get()
        .map(|m| m.keys().copied().collect())
        .unwrap_or_default()
}

/// Get all core pipeline IDs
pub fn get_core_pipeline_ids() -> Vec<PipelineID> {
    PIPELINE_INFO
        .iter()
        .filter(|(_, p)| p.category == "core")
        .map(|(id, _)| *id)
        .collect()
}

/// Get all consciousness pipeline IDs
pub fn get_consciousness_pipeline_ids() -> Vec<PipelineID> {
    PIPELINE_INFO
        .iter()
        .filter(|(_, p)| p.category == "consciousness")
        .map(|(id, _)| *id)
        .collect()
}

/// Get all tab pipeline IDs (workspace, tasks, library, settings)
pub fn get_tab_pipeline_ids() -> Vec<PipelineID> {
    PIPELINE_INFO
        .iter()
        .filter(|(_, p)| p.is_tab)
        .map(|(id, _)| *id)
        .collect()
}

/// Get all pipelines with UIs
pub fn get_pipelines_with_ui() -> Vec<PipelineID> {
    PIPELINE_INFO
        .iter()
        .filter(|(_, p)| p.has_ui)
        .map(|(id, _)| *id)
        .collect()
}

/// Load pipeline blueprint from file
pub fn load_blueprint_from_file(path: &Path) -> OzoneResult<PipelineBlueprint> {
    let content = std::fs::read_to_string(path).map_err(|e| {
        crate::OzoneError::PipelineError(format!("Failed to read blueprint: {}", e))
    })?;

    // Try TOML first, then JSON
    if path.extension().map(|e| e == "toml").unwrap_or(false) {
        toml::from_str(&content).map_err(|e| {
            crate::OzoneError::PipelineError(format!("Failed to parse TOML blueprint: {}", e))
        })
    } else {
        serde_json::from_str(&content).map_err(|e| {
            crate::OzoneError::PipelineError(format!("Failed to parse JSON blueprint: {}", e))
        })
    }
}

/// Save pipeline blueprint to file
pub fn save_blueprint_to_file(blueprint: &PipelineBlueprint, path: &Path) -> OzoneResult<()> {
    let content = if path.extension().map(|e| e == "toml").unwrap_or(false) {
        toml::to_string_pretty(blueprint).map_err(|e| {
            crate::OzoneError::PipelineError(format!("Failed to serialize TOML: {}", e))
        })?
    } else {
        serde_json::to_string_pretty(blueprint).map_err(|e| {
            crate::OzoneError::PipelineError(format!("Failed to serialize JSON: {}", e))
        })?
    };

    std::fs::write(path, content).map_err(|e| {
        crate::OzoneError::PipelineError(format!("Failed to write blueprint: {}", e))
    })?;

    Ok(())
}

/// Scan directory for pipeline blueprints
pub fn scan_pipeline_directory(dir: &Path) -> OzoneResult<Vec<PipelineBlueprint>> {
    let mut blueprints = Vec::new();

    if !dir.exists() {
        return Ok(blueprints);
    }

    for entry in std::fs::read_dir(dir)
        .map_err(|e| crate::OzoneError::PipelineError(format!("Failed to read directory: {}", e)))?
    {
        let entry = entry.map_err(|e| {
            crate::OzoneError::PipelineError(format!("Failed to read entry: {}", e))
        })?;
        let path = entry.path();

        // Look for blueprint files
        if path.is_file() {
            let ext = path.extension().and_then(|e| e.to_str());
            if ext == Some("toml") || ext == Some("json") {
                if let Ok(blueprint) = load_blueprint_from_file(&path) {
                    blueprints.push(blueprint);
                }
            }
        }

        // Also check subdirectories for pipeline.toml/pipeline.json
        if path.is_dir() {
            let toml_path = path.join("pipeline.toml");
            let json_path = path.join("pipeline.json");

            if toml_path.exists() {
                if let Ok(blueprint) = load_blueprint_from_file(&toml_path) {
                    blueprints.push(blueprint);
                }
            } else if json_path.exists() {
                if let Ok(blueprint) = load_blueprint_from_file(&json_path) {
                    blueprints.push(blueprint);
                }
            }
        }
    }

    Ok(blueprints)
}

/// Validate pipeline blueprint
pub fn validate_blueprint(blueprint: &PipelineBlueprint) -> OzoneResult<Vec<String>> {
    let mut warnings = Vec::new();

    // Check required fields
    if blueprint.name.is_empty() {
        return Err(crate::OzoneError::ValidationError(
            "Pipeline name is required".into(),
        ));
    }

    if blueprint.description.is_empty() {
        warnings.push("Pipeline description is empty".into());
    }

    // Check for circular dependencies
    if blueprint
        .specification
        .dependencies
        .contains(&blueprint.pipeline_id)
    {
        return Err(crate::OzoneError::ValidationError(
            "Pipeline cannot depend on itself".into(),
        ));
    }

    // Check for duplicate sub-pipelines
    let mut seen = std::collections::HashSet::new();
    for sub in &blueprint.specification.sub_pipelines {
        if !seen.insert(sub) {
            warnings.push(format!("Duplicate sub-pipeline: {}", sub));
        }
    }

    Ok(warnings)
}

/// Category lookup for contract gating — consciousness-category pipelines
/// are INTERNAL META (operator directive, 2026-10-01): never callable from
/// orchestrate/blueprint steps or the external /pipeline/execute contract.
pub fn category_of(id: PipelineID) -> Option<&'static str> {
    PIPELINE_INFO.get(&id).map(|p| p.category)
}
