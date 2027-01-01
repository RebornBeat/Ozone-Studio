//! Configuration module for Ozone Studio

use crate::OzoneError;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Main configuration for Ozone Studio
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OzoneConfig {
    /// General settings
    pub general: GeneralConfig,

    /// ZSEI configuration
    pub zsei: ZSEIConfig,

    /// Pipeline configuration
    pub pipelines: PipelineConfig,

    /// Methodology configuration
    /// methodologies: MethodologyConfig::default(),

    /// Blueprint configuration
    /// blueprints: BlueprintConfig::default(),

    /// Task configuration
    pub tasks: TaskConfig,

    /// Authentication configuration
    pub auth: AuthConfig,

    /// Integrity configuration
    pub integrity: IntegrityConfig,

    /// Network configuration
    pub network: NetworkConfig,

    /// gRPC server configuration
    pub grpc: GrpcConfig,

    /// UI configuration
    pub ui: UIConfig,

    /// Consciousness configuration (enable/disable at runtime via config.toml)
    #[serde(default)]
    pub consciousness: ConsciousnessConfig,

    /// Model configuration (for prompt pipeline)
    pub models: ModelConfig,

    /// Voice configuration (for speech input)
    #[serde(default)]
    pub voice: VoiceConfig,

    /// The Ears (sound identification; docs/LEXICON_AND_EARS_ARCHITECTURE_2026-11-17.md §3).
    #[serde(default)]
    pub ears: EarsConfig,

    /// Languages (written 2026-11-23, NOT yet built/tested; docs/BASELINE_V2_LANGUAGE_REPLY_AND_LIVE_TRAINING_2026-11-23.md §2): the reply language and how a prompt in
    /// another language is handled. Default English, original text always kept.
    #[serde(default)]
    pub language: LanguageConfig,

    /// K-ALGORITHM default presets (src/k_registry.rs). Only convergence and
    /// pairwise are exposed — validation/ordered_loop/search have no live
    /// consumer yet, so a config knob for them would control nothing.
    #[serde(default)]
    pub k_algorithms: KAlgorithmConfig,

    /// Jurisdiction-aware guardrail config. Deliberately a base safety layer,
    /// separate from `consciousness` — the enforcement hook runs regardless
    /// of consciousness_enabled (see stage_jurisdiction_gate). No real legal
    /// content ships here or anywhere in this codebase; instance_region is
    /// an opaque label an operator sets, used only to look up whatever real
    /// JurisdictionRuleSet containers (if any) a human has actually loaded
    /// into ZSEI for that region.
    #[serde(default)]
    pub jurisdiction: JurisdictionConfig,

    /// Real web search (pipeline 56 — see assets/pipelines/general/
    /// web_search). Disabled by default since it requires a real,
    /// user-supplied API key (api_key_env) for an actual external provider —
    /// with no key configured, the pipeline honestly reports "unavailable"
    /// rather than fabricating results.
    #[serde(default)]
    pub web_search: WebSearchConfig,

    /// OPTIMIZED ROUTES (operator 2026-11-06): opt-in latency/throughput routes for high-end hardware / ample API quota. Every
    /// optimized route has a standard (sequential/conservative) twin that stays available and is the DEFAULT — local models and
    /// constrained setups keep the standard path. Optimized routes never change a decision rule, only how the same calls are run.
    #[serde(default)]
    pub optimization: OptimizationConfig,
}

/// See OzoneConfig::optimization. `profile`: "standard" (default — every route sequential) | "high_end" (enables every optimized
/// route below unless that key is set explicitly to false). Individual keys override the profile. Exported to pipeline
/// subprocesses as OZONE_OPT_* env (an env var already set in the host's environment wins over config).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationConfig {
    #[serde(default = "default_opt_profile")]
    pub profile: String,
    /// Text modality (and any K-validation loop using `confirm_times`): the first yes/no vote gates; if it matches, the remaining
    /// votes run concurrently. Same all-N-must-agree rule, same call count on a pass; fewer sequential round trips.
    #[serde(default)]
    pub concurrent_votes: Option<bool>,
    /// K-validation votes: `"provider"` (default — the provider's own reasoning behaviour, unchanged) or `"off"` (ask for no hidden
    /// reasoning on one-word votes; measured ~1,000 tokens/vote today). Effect on vote ACCURACY is unmeasured — flip after an A/B.
    #[serde(default = "default_vote_reasoning")]
    pub vote_reasoning: String,
    /// Walk start does NOT wait for a running I-Loop reflection (it runs in the background beside the walk; the entry gate still admits
    /// User > Lane > Loop, so the walk's calls keep priority). Standard path (default): one model prompt at a time — a walk waits for a
    /// running reflection. Defaults on under `profile = "high_end"`.
    #[serde(default)]
    pub background_i_loop: Option<bool>,
}

fn default_vote_reasoning() -> String {
    "provider".to_string()
}

fn default_opt_profile() -> String {
    "standard".to_string()
}

impl Default for OptimizationConfig {
    fn default() -> Self {
        Self { profile: default_opt_profile(), concurrent_votes: None, vote_reasoning: default_vote_reasoning(), background_i_loop: None }
    }
}

impl OptimizationConfig {
    fn high_end(&self) -> bool {
        self.profile.eq_ignore_ascii_case("high_end")
    }

    pub fn concurrent_votes_enabled(&self) -> bool {
        self.concurrent_votes.unwrap_or_else(|| self.high_end())
    }

    pub fn background_i_loop_enabled(&self) -> bool {
        self.background_i_loop.unwrap_or_else(|| self.high_end())
    }

    /// Env for pipeline subprocesses (set once at boot; a pre-set env var wins).
    pub fn to_pipeline_env(&self) -> Vec<(String, String)> {
        let mut v = vec![
            ("OZONE_OPT_PROFILE".to_string(), self.profile.clone()),
            ("OZONE_OPT_VOTE_REASONING".to_string(), self.vote_reasoning.clone()),
        ];
        if std::env::var_os("OZONE_OPT_BACKGROUND_I_LOOP").is_none() {
            v.push(("OZONE_OPT_BACKGROUND_I_LOOP".to_string(), if self.background_i_loop_enabled() { "1" } else { "0" }.to_string()));
        }
        if std::env::var_os("OZONE_OPT_CONCURRENT_VOTES").is_none() {
            v.push(("OZONE_OPT_CONCURRENT_VOTES".to_string(), if self.concurrent_votes_enabled() { "1" } else { "0" }.to_string()));
        }
        v
    }
}

/// See OzoneConfig::web_search's doc comment. `provider` is a label only
/// (currently "brave" is the one real wire format the pipeline implements);
/// `api_key_env` names the environment variable holding the real API key,
/// mirroring ModelConfig::api_key_env's existing convention elsewhere in
/// this file rather than inventing a new one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_web_search_provider")]
    pub provider: String,
    #[serde(default = "default_web_search_api_key_env")]
    pub api_key_env: String,
    #[serde(default = "default_web_search_endpoint")]
    pub endpoint: String,
}

fn default_web_search_provider() -> String {
    "brave".to_string()
}
fn default_web_search_api_key_env() -> String {
    "BRAVE_SEARCH_API_KEY".to_string()
}
fn default_web_search_endpoint() -> String {
    "https://api.search.brave.com/res/v1/web/search".to_string()
}

impl Default for WebSearchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: default_web_search_provider(),
            api_key_env: default_web_search_api_key_env(),
            endpoint: default_web_search_endpoint(),
        }
    }
}

impl WebSearchConfig {
    /// Same pattern as ModelConfig/VoiceConfig::to_pipeline_env — applied
    /// once at boot via std::env::set_var (see lib.rs), inherited by every
    /// spawned pipeline subprocess including web_search (56) itself. Does
    /// NOT forward the actual API key value — only which env var name holds
    /// it, so the real key only ever needs to be exported once by whoever
    /// runs the host, same as OPENROUTER_API_KEY today.
    pub fn to_pipeline_env(&self) -> Vec<(String, String)> {
        vec![
            ("OZONE_WEB_SEARCH_ENABLED".to_string(), self.enabled.to_string()),
            ("OZONE_WEB_SEARCH_PROVIDER".to_string(), self.provider.clone()),
            ("OZONE_WEB_SEARCH_API_KEY_ENV".to_string(), self.api_key_env.clone()),
            ("OZONE_WEB_SEARCH_ENDPOINT".to_string(), self.endpoint.clone()),
        ]
    }
}

/// See OzoneConfig::jurisdiction's doc comment — mechanism only, no legal
/// content. `instance_region` is free-form (e.g. "US-CA", "EU-DE") and
/// intentionally not validated against any real list of jurisdictions here;
/// it's just a lookup key into whatever real rulesets a human has loaded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionConfig {
    /// Gates ONLY the National/Local (region-specific) rule layer — never
    /// the Global (U.N.-level) layer, which is a hard invariant enforced
    /// unconditionally by stage_jurisdiction_gate regardless of this flag
    /// (per explicit direction: U.N. scope must always apply whether a
    /// location is configured or not). `enabled=false` means "don't apply
    /// region-specific rules yet", never "skip jurisdiction enforcement".
    #[serde(default = "default_jurisdiction_enabled")]
    pub enabled: bool,
    /// This instance's region, e.g. "US-CA" or a bare ISO country code
    /// like "US". None means no region-specific ruleset applies — only
    /// whatever is registered as Global scope (if anything real has been
    /// loaded).
    ///
    /// An explicit value here (set by whoever deploys the instance, via
    /// config.toml — never exposed as an in-app end-user toggle) always
    /// wins. When left unset, `OzoneConfig::load` auto-fills this from real
    /// hardware/OS signals (system timezone + locale — see
    /// `crate::hardware_region`) rather than leaving it permanently None —
    /// per explicit direction that this must not be a manual, skippable
    /// user setting. It is still never a blind guess: hardware detection
    /// only fills this in when its two independent signals agree with each
    /// other; when they disagree (confirmed to genuinely happen — a real
    /// machine's system timezone and locale pointed at two different
    /// countries during development) this stays None and both raw signals
    /// are logged, since a wrong value here can BLOCK real requests.
    #[serde(default)]
    pub instance_region: Option<String>,
    /// PER-CALL-SITE MODEL (operator 2026-11-15): the identifier of an `available_models` entry the JURISDICTION REVIEW's zero-shot call
    /// site uses (for example the subscription-class agent model "claude-code"). Unset = the normal model chain. A model named here that
    /// is not configured is ignored with a warning. Selectable only; never added to a fallback chain.
    #[serde(default)]
    pub review_model: Option<String>,
}

fn default_jurisdiction_enabled() -> bool {
    true
}

impl Default for JurisdictionConfig {
    fn default() -> Self {
        Self {
            enabled: default_jurisdiction_enabled(),
            instance_region: None,
            review_model: None,
        }
    }
}

/// Default preset names for the K-ALGORITHM families that actually have a
/// live consumer (orchestrator/amt.rs). Applied to the global KAlgorithms
/// registry at boot and on /config/set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KAlgorithmConfig {
    /// "fast" (2 passes, default) | "deep" (5 passes)
    #[serde(default = "default_convergence_preset")]
    pub convergence_preset: String,
    /// "default" (window 8 / 50 pairs) | "wide" (16 / 100)
    #[serde(default = "default_pairwise_preset")]
    pub pairwise_preset: String,
    /// Consecutive-agreement strength for EVERY yes/no validation vote in the system (text-pipeline 5x checks, AMT neighbourhood merge,
    /// capability-closure necessity judgement): "strict-5" (default) | "lenient-3" | "paranoid-7". Exported to pipelines as
    /// OZONE_VALIDATION_STRENGTH and read through `k_validation::configured_strength()` — one source, no per-site literals.
    #[serde(default = "default_validation_preset")]
    pub validation_preset: String,
}

fn default_convergence_preset() -> String {
    "fast".to_string()
}
fn default_pairwise_preset() -> String {
    "default".to_string()
}
fn default_validation_preset() -> String {
    "strict-5".to_string()
}

impl Default for KAlgorithmConfig {
    fn default() -> Self {
        Self {
            convergence_preset: default_convergence_preset(),
            pairwise_preset: default_pairwise_preset(),
            validation_preset: default_validation_preset(),
        }
    }
}

impl Default for OzoneConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            zsei: ZSEIConfig::default(),
            pipelines: PipelineConfig::default(),
            tasks: TaskConfig::default(),
            auth: AuthConfig::default(),
            integrity: IntegrityConfig::default(),
            network: NetworkConfig::default(),
            grpc: GrpcConfig::default(),
            ui: UIConfig::default(),
            consciousness: ConsciousnessConfig::default(),
            models: ModelConfig::default(),
            voice: VoiceConfig::default(),
            language: LanguageConfig::default(),
            ears: EarsConfig::default(),
            k_algorithms: KAlgorithmConfig::default(),
            optimization: OptimizationConfig::default(),
            jurisdiction: JurisdictionConfig::default(),
            web_search: WebSearchConfig::default(),
        }
    }
}

impl OzoneConfig {
    /// Load configuration from a TOML file. Async since hardware-region
    /// detection now includes one real (short-timeout, non-fatal) IP
    /// geolocation call alongside the OS signals — see
    /// `apply_hardware_region_detection` and `crate::hardware_region`.
    pub async fn load(path: &Path) -> Result<Self, OzoneError> {
        let mut config = if path.exists() {
            let content = std::fs::read_to_string(path)
                .map_err(|e| OzoneError::ConfigError(format!("Failed to read config: {}", e)))?;
            toml::from_str(&content)
                .map_err(|e| OzoneError::ConfigError(format!("Failed to parse config: {}", e)))?
        } else {
            // Create default config
            let config = Self::default();
            config.save(path)?;
            config
        };
        config.apply_hardware_region_detection().await;
        Self::publish_model_windows(&config.models);
        Ok(config)
    }

    /// Auto-fills `jurisdiction.instance_region` from real signals — system
    /// timezone, system locale, and IP geolocation (see
    /// `crate::hardware_region`) — when an operator hasn't explicitly set
    /// one in config.toml. This is a deliberate reversal of this field's
    /// original "never guessed, a human sets this explicitly or it stays
    /// None" design — see `JurisdictionConfig`'s doc comment for why, and
    /// for what still makes this safe: an explicit `instance_region` in
    /// config.toml always wins (this never overwrites an operator's real
    /// choice), and this only ever fills the field when at least two of the
    /// (up to three) available real signals agree with each other — see
    /// `HardwareRegionSignals::agreed_region`'s doc comment for the exact
    /// rule. A wrong silent guess is worse than no guess for a value that
    /// can BLOCK requests. Always logged, either way.
    async fn apply_hardware_region_detection(&mut self) {
        if self.jurisdiction.instance_region.is_some() {
            tracing::info!(
                region = ?self.jurisdiction.instance_region,
                "Jurisdiction region: using explicit config.toml value (hardware detection not consulted)"
            );
            return;
        }
        let signals = crate::hardware_region::detect().await;
        // the same place `requirements` and the gate read their data from
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| self.general.data_dir.clone());
        match signals.region_with_memory(crate::hardware_region::settled_region(&data_dir).as_deref()) {
            Some(region) => {
                crate::hardware_region::remember_region(&data_dir, &region);
                tracing::info!(
                    region = %region,
                    timezone = ?signals.timezone_name,
                    locale = ?signals.locale_raw,
                    ip_country = ?signals.ip_country,
                    "Jurisdiction region: auto-detected (two of timezone/locale/IP agreed, now or at an earlier boot with the same timezone)"
                );
                self.jurisdiction.instance_region = Some(region);
            }
            None => {
                tracing::warn!(
                    timezone = ?signals.timezone_name,
                    timezone_country = ?signals.timezone_country,
                    locale = ?signals.locale_raw,
                    locale_country = ?signals.locale_country,
                    ip_country = ?signals.ip_country,
                    "Jurisdiction region: fewer than two available signals agreed — leaving \
                     instance_region unset (only Global/U.N.-scope rules apply). Set \
                     [jurisdiction] instance_region explicitly in config.toml to resolve."
                );
            }
        }
    }

    /// Save configuration to a TOML file
    pub fn save(&self, path: &Path) -> Result<(), OzoneError> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| OzoneError::ConfigError(format!("Failed to serialize config: {}", e)))?;
        std::fs::write(path, content)
            .map_err(|e| OzoneError::ConfigError(format!("Failed to write config: {}", e)))?;
        Self::publish_model_windows(&self.models);
        Ok(())
    }

    /// Publish each model's context window to the process-wide registry
    /// (`crate::context_budget::model_windows`). Per-model entries register
    /// their identifier and local_model_path and always win; the global
    /// `[models]` block registers its api_model and local_model_path only
    /// for keys no per-model entry claimed.
    fn publish_model_windows(models: &ModelConfig) {
        let mut per_model: Vec<(String, u32)> = Vec::new();
        for m in &models.available_models {
            per_model.push((m.identifier.clone(), m.context_length as u32));
            if let Some(p) = &m.local_model_path {
                per_model.push((p.clone(), m.context_length as u32));
            }
        }
        let mut global: Vec<(String, u32)> = Vec::new();
        if let Some(api) = &models.api_model {
            global.push((api.clone(), models.context_length as u32));
        }
        if let Some(p) = &models.local_model_path {
            global.push((p.clone(), models.context_length as u32));
        }
        crate::context_budget::model_windows::replace(per_model, global);
        crate::context_budget::model_windows::set_pool(
            &models.openrouter_pool,
            models.openrouter_pool_size,
        );
    }
}

/// General configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub data_dir: String,
    pub log_level: String,
    #[serde(default)]
    pub setup_complete: bool,
    #[serde(default)]
    pub user_setup_complete: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            data_dir: "zsei_data".into(),
            log_level: "info".into(),
            setup_complete: false,
            user_setup_complete: false,
        }
    }
}

/// ZSEI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZSEIConfig {
    pub global_path: String,
    pub local_path: String,
    pub cache_path: String,
    pub ml_path: String,
    pub max_containers_in_memory: usize,
    pub mmap_enabled: bool,
    pub embedding_dimension: usize,
    pub pipeline_index_path: String,
    pub methodology_index_path: String,
    pub blueprint_index_path: String,
}

impl Default for ZSEIConfig {
    fn default() -> Self {
        Self {
            global_path: "zsei_data/global.mmap".into(),
            local_path: "zsei_data/local".into(),
            cache_path: "zsei_data/cache".into(),
            ml_path: "zsei_data/ml".into(),
            max_containers_in_memory: 10000,
            mmap_enabled: true,
            embedding_dimension: 384,
            pipeline_index_path: "zsei_data/pipelines/index.json".into(),
            methodology_index_path: "zsei_data/methodologies/index.json".into(),
            blueprint_index_path: "zsei_data/blueprints/index.json".into(),
        }
    }
}

fn default_graph_lanes() -> usize { 4 }

/// Pipeline configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub builtin_path: String,
    pub custom_path: String,
    pub max_concurrent_pipelines: usize,
    /// Ceiling on graph-building lanes working at once, over every pool. There is one lane per modality (arrival order within it).
    #[serde(default = "default_graph_lanes")]
    pub graph_lanes: usize,
    /// A workspace with its own lane cap (workspace container id → cap): at most that many, inside the global ceiling. Applies to graph
    /// building and to the pipeline gate.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub graph_lanes_workspace: std::collections::BTreeMap<String, usize>,
    /// The same per project (project container id → cap); a project entry wins over its workspace's.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub graph_lanes_project: std::collections::BTreeMap<String, usize>,
    pub index_path: String,
}

impl PipelineConfig {
    /// Every scoped cap, keyed as the pipeline gate and the graph lanes name scopes.
    pub fn scope_caps(&self) -> std::collections::HashMap<String, usize> {
        self.graph_lanes_project.iter().map(|(id, n)| (format!("project:{id}"), *n))
            .chain(self.graph_lanes_workspace.iter().map(|(id, n)| (format!("workspace:{id}"), *n)))
            .collect()
    }

    /// The capped levels above a piece of work, outermost first: its workspace, then its project (only those with a cap of their own).
    pub fn levels(&self, project_id: u64, workspace_id: u64) -> Vec<(String, usize)> {
        [(&self.graph_lanes_workspace, "workspace", workspace_id), (&self.graph_lanes_project, "project", project_id)]
            .into_iter()
            .filter_map(|(caps, level, id)| caps.get(&id.to_string()).map(|n| (format!("{level}:{id}"), (*n).max(1))))
            .collect()
    }
}

#[cfg(test)]
mod lane_level_tests {
    #[test]
    fn a_project_sits_under_its_workspace() {
        let mut c = super::PipelineConfig::default();
        assert!(c.levels(7, 3).is_empty(), "no own cap: only the global ceiling");
        c.graph_lanes_project.insert("7".into(), 0);
        c.graph_lanes_workspace.insert("3".into(), 2);
        assert_eq!(c.levels(7, 3), vec![("workspace:3".to_string(), 2), ("project:7".to_string(), 1)], "both apply, workspace first; 0 would stop the work");
    }
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            builtin_path: "pipelines".into(),
            custom_path: "pipelines/custom".into(),
            max_concurrent_pipelines: 10,
            graph_lanes: default_graph_lanes(),
            graph_lanes_workspace: Default::default(),
            graph_lanes_project: Default::default(),
            index_path: "zsei_data/pipelines/index.json".into(),
        }
    }
}

/// Methodology configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodologyConfig {
    pub builtin_path: String,
    pub custom_path: String,
    pub index_path: String,
}

impl Default for MethodologyConfig {
    fn default() -> Self {
        Self {
            builtin_path: "methodologies".into(),
            custom_path: "methodologies/custom".into(),
            index_path: "zsei_data/methodologies/index.json".into(),
        }
    }
}

/// Blueprint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintConfig {
    pub builtin_path: String,
    pub custom_path: String,
    pub index_path: String,
}

impl Default for BlueprintConfig {
    fn default() -> Self {
        Self {
            builtin_path: "blueprints".into(),
            custom_path: "blueprints/custom".into(),
            index_path: "zsei_data/blueprints/index.json".into(),
        }
    }
}

/// Task configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskConfig {
    pub max_queued_tasks: usize,
    pub task_timeout_secs: u64,
    pub preserve_completed_tasks: bool,
    pub max_task_history: usize,
    /// Interval between methodology meta-loop / AMT re-expansion loop runs.
    /// Config-driven so this never needs a rebuild to change again.
    #[serde(default = "default_refinement_interval_secs")]
    pub refinement_interval_secs: u64,
    #[serde(default = "default_refinement_enabled")]
    pub refinement_enabled: bool,
}

fn default_refinement_interval_secs() -> u64 {
    1800 // 30 minutes
}

fn default_true() -> bool {
    true
}

/// THE ONE READER OF A SWITCH ENV VAR (operator 2026-11-11: "all switches default ON; the EU leaves them on; local turns some off in its own
/// config"). Unset or any value other than an explicit off (`off` / `0` / `false` / `no`, case-insensitive) = ON. A host opts out by setting the
/// variable (or its config key) in ITS OWN environment; the code default is never off.
pub fn switch_on(name: &str) -> bool {
    !matches!(
        std::env::var(name).ok().as_deref().map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off") | Some("0") | Some("false") | Some("no")
    )
}

fn default_refinement_enabled() -> bool {
    true
}

impl Default for TaskConfig {
    fn default() -> Self {
        Self {
            max_queued_tasks: 100,
            task_timeout_secs: 3600, // 1 hour
            preserve_completed_tasks: true,
            max_task_history: 1000,
            refinement_interval_secs: default_refinement_interval_secs(),
            refinement_enabled: default_refinement_enabled(),
        }
    }
}

/// Authentication configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub keystore_path: String,
    pub session_duration_secs: u64,
    pub challenge_expiry_secs: u64,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            keystore_path: "zsei_data/keystore".into(),
            session_duration_secs: 86400, // 24 hours
            challenge_expiry_secs: 300,   // 5 minutes
        }
    }
}

/// Integrity configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityConfig {
    pub enabled: bool,
    pub check_interval_secs: u64,
    pub rollback_path: String,
    /// IGNORED since 2026-11-12 (no-caps doctrine): snapshots are content-addressed and deduplicated, history is not pruned. Kept so old configs parse.
    pub max_versions: u32,
}

impl Default for IntegrityConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            check_interval_secs: 3600, // 1 hour
            rollback_path: "zsei_data/history".into(),
            max_versions: 100,
        }
    }
}

/// Network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    /// Enable P2P networking
    pub enable_p2p: bool,
    /// Enable cloud sync (separate from P2P)
    pub enable_cloud_sync: bool,
    /// P2P listen port
    pub p2p_port: u16,
    /// Maximum connected peers
    pub max_peers: u32,
    /// Enable mDNS local discovery
    pub enable_mdns: bool,
    /// Sync interval in seconds for batch sync
    pub batch_sync_interval_secs: u64,
    /// MARKETPLACE — PUBLISH (operator 2026-11-10: notify and gate). When true, creation of a methodology, jurisdiction rule set or pipeline
    /// is published as a MANIFEST (type, name, body hash, keywords — no content) to THIS instance's marketplace listing, and ONE notification
    /// (no names, no content) is pushed to every connected peer on the shared marketplace topic — one push per batch of creations, never a
    /// message per peer. Blueprints, user data, tool-result nodes and every other container are never published. A connected peer that
    /// asks for an item you published is served it (chunked) only if the operator on THEIR side approved the download. Default TRUE
    /// (operator 2026-11-11: every switch defaults on in code; a host that wants it off, e.g. the local one, sets `marketplace_publish = false`
    /// in ITS config).
    #[serde(default = "default_true")]
    pub marketplace_publish: bool,
    /// MARKETPLACE — ACCEPT OFFERS (operator 2026-11-10). When true, this instance pulls the manifests connected peers have published, lists
    /// each as an OFFER (with a local have / same_name / conflict / new classification and an advisory zero-shot recommendation), and
    /// downloads an item ONLY after the operator decided `download` on that offer; a download is re-verified against the announced hash and
    /// then imported through the normal create path (methodology), staged (jurisdiction) or recorded as approval-only (tools, pipelines).
    /// Nothing is ever downloaded, applied or synced automatically (the operator download decision stays the gate). Default TRUE (operator
    /// 2026-11-11; a host turns it off in its own config).
    #[serde(default = "default_true")]
    pub marketplace_accept_offers: bool,
    /// DEPRECATED ALIAS (kept so existing configs behave the same): `auto_broadcast_sync = true` turns on BOTH `marketplace_publish` and
    /// `marketplace_accept_offers`. The name is historical — nothing syncs automatically; use the two explicit switches. Default false.
    #[serde(default)]
    pub auto_broadcast_sync: bool,
    /// BOOTSTRAP PEERS (2026-11-26; gap recorded when the Sync pipeline 33 was removed — its ConnectBootstrap only wrote a flag file).
    /// libp2p multiaddrs (with /p2p/<peer id>) the host DIALS after the network starts. Dialling only connects: pairing / approval of a peer
    /// stays the operator's (`/network/approve-peer`), and marketplace offers stay notify-and-gate. Empty by default.
    #[serde(default)]
    pub bootstrap_peers: Vec<String>,
}

impl NetworkConfig {
    /// Publish this instance's own creations to the marketplace listing (`marketplace_publish`, or the deprecated alias).
    pub fn publish_enabled(&self) -> bool {
        self.marketplace_publish || self.auto_broadcast_sync
    }

    /// Collect peers' offers, serve fetches for items this instance published, review offers and run the import loop for operator-approved
    /// downloads (`marketplace_accept_offers`, or the deprecated alias).
    pub fn accept_offers_enabled(&self) -> bool {
        self.marketplace_accept_offers || self.auto_broadcast_sync
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            enable_p2p: true,         // Enabled by default for P2P
            enable_cloud_sync: false, // Disabled - local first
            p2p_port: 9090,
            max_peers: 50,
            enable_mdns: true,
            batch_sync_interval_secs: 60,
            marketplace_publish: true,
            marketplace_accept_offers: true,
            auto_broadcast_sync: false,
            bootstrap_peers: Vec::new(),
        }
    }
}

/// gRPC server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrpcConfig {
    pub address: String,
    pub port: u16,
}

impl Default for GrpcConfig {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".into(),
            port: 50051,
        }
    }
}

/// UI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIConfig {
    pub theme: String,
    pub default_tabs: Vec<String>,
    pub meta_portion_width_percent: u8,
}

impl Default for UIConfig {
    fn default() -> Self {
        Self {
            theme: "home_dashboard".into(),
            default_tabs: vec!["workspace".into(), "library".into(), "settings".into()],
            meta_portion_width_percent: 20,
        }
    }
}

/// Consciousness configuration (enable/disable at runtime via config.toml)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessConfig {
    pub enabled: bool,
    pub emotional_system_enabled: bool,
    pub experience_memory_enabled: bool,
    pub identity_system_enabled: bool,
    pub relationship_system_enabled: bool,
    pub ethical_system_enabled: bool,
    pub collective_enabled: bool,
    pub show_emotional_state: bool,
    pub show_decision_reasoning: bool,
    pub i_loop_interval_ms: u64,
    /// Personal-assistant check-up pass interval (docs/PERSONAL_ASSISTANT_GUIDE.md
    /// §4) — clamped to a real 1800s budget-safety floor by the loop itself,
    /// exactly like i_loop_interval_ms. serde-defaulted: existing config.toml
    /// files parse unchanged.
    #[serde(default = "default_assistant_interval_ms")]
    pub assistant_interval_ms: u64,
    pub playback_enabled: bool,
}

fn default_assistant_interval_ms() -> u64 {
    60000
}

impl Default for ConsciousnessConfig {
    fn default() -> Self {
        Self {
            enabled: false, // Disabled by default, enable in config.toml
            emotional_system_enabled: true,
            experience_memory_enabled: true,
            identity_system_enabled: true,
            relationship_system_enabled: true,
            ethical_system_enabled: true,
            collective_enabled: false,
            show_emotional_state: true,
            show_decision_reasoning: true,
            i_loop_interval_ms: 60000, // 1 minute
            assistant_interval_ms: 60000, // 1 minute — clamped to 1800s by the loop
            playback_enabled: true,
        }
    }
}

/// Model configuration for prompt pipeline
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    /// Model type: "api", "gguf", "onnx"
    pub model_type: String,

    /// For API models
    pub api_endpoint: Option<String>,
    /// Name of an env var holding the key — the value is looked up from the
    /// process environment at request time. Set this OR `api_key` below.
    pub api_key_env: Option<String>,
    /// Raw key value persisted directly to config.toml (gitignored — see
    /// Phase 0). When set, `to_pipeline_env()` exports it under the env var
    /// name `api_key_env` designates, so pipeline 9's own `env::var(...)`
    /// lookup keeps working unchanged either way.
    #[serde(default)]
    pub api_key: Option<String>,
    pub api_model: Option<String>,

    /// For local models (GGUF/ONNX)
    pub local_model_type: Option<String>,
    pub local_model_path: Option<String>,
    pub context_length: usize,
    pub gpu_layers: Option<u32>,

    /// Model selection UI setting
    pub allow_user_selection: bool,
    pub available_models: Vec<AvailableModel>,

    /// Named wire protocol for the prompt pipeline (#9): "anthropic" |
    /// "chat_completions". Unset → endpoint-sniffed (backward compatible).
    #[serde(default)]
    pub wire_protocol: Option<String>,

    /// BitNet tier: path to the llama.cpp-fork CLI (BitNet i2_s kernels)
    /// pipeline #9 spawns when model_type is "bitnet".
    #[serde(default)]
    pub bitnet_cli_path: Option<String>,

    /// User-defined multi-provider fallback chain. When a step's own
    /// model_override fails (or none was set), the orchestrator walks this
    /// list of `AvailableModel.identifier` values in order, trying the next
    /// on failure, rather than giving up or blindly retrying the same
    /// backend. Empty means today's single-backend behavior (no fallback).
    #[serde(default)]
    pub fallback: ModelFallbackConfig,

    /// Fallback chain for "meta work" — drafting reusable methodologies and
    /// blueprints (the knowledge-base layer, not answering the user's
    /// immediate request) — kept separate from `fallback` above because meta
    /// work doesn't need to match whatever model the user picked for
    /// conversation; it can always run on the cheapest/most available
    /// option. Defaults to local+free only (never a paid API), per explicit
    /// preference: BitNet (local) first, then OpenRouter's free router.
    #[serde(default = "default_meta_fallback")]
    pub meta_fallback: ModelFallbackConfig,

    /// The operator's per-workspace chains for walks, keyed by workspace id (2026-12-13). No entry = the workspace follows `fallback`.
    /// An entry with an empty `order` = no fallback in that workspace.
    #[serde(default)]
    pub workspace_fallbacks: std::collections::HashMap<String, ModelFallbackConfig>,

    /// OpenRouter pool: "off" | "free" | "paid". When not "off", the fallback
    /// walk appends up to `openrouter_pool_size` concrete models from the
    /// live OpenRouter catalog (free-priced or paid-priced), each sized from
    /// its own catalog context_length. Default "off": nothing changes until
    /// config sets it. Router ids are never pool members.
    #[serde(default = "default_openrouter_pool")]
    pub openrouter_pool: String,
    /// How many catalog models the pool adds per walk. Default 3.
    #[serde(default = "default_openrouter_pool_size")]
    pub openrouter_pool_size: usize,
    /// Per-user choice. false (default): only free OpenRouter models and local
    /// models are selectable. true: paid models may be selected as well.
    #[serde(default)]
    pub allow_paid_models: bool,
    /// SUBSCRIPTION class (operator 2026-11-15): an MCP tool or agent used AS a model (`model_type "mcp"`, endpoint `mcp:<tool>` /
    /// `mcp:agent:<name>`) runs on a subscription the operator already holds, so it is neither "free" nor "paid per call". It has its own
    /// switch (default ON like every switch) and is selectable only — never added to a fallback chain, never in the free auto-batch.
    /// Turning `allow_paid_models` on is NOT required for it, and turning this off refuses `mcp:` selections.
    #[serde(default = "default_true")]
    pub allow_subscription_models: bool,
    /// PER-CALL-SITE MODEL ROUTING (operator 2026-11-15, edit #565): call-site key (the label passed to `metered_execute_resilient`, e.g.
    /// "zero_shot_simulation", or "decision_review" for the pipeline-39 review path incl. the consciousness gate, or "jurisdiction_review")
    /// → the identifier of an `available_models` entry. The agent (subscription-class MCP model) can answer the JUDGMENT sites while the
    /// mechanical extraction sites keep the normal chain. Selectable only; an unknown identifier is ignored with a warning. Empty = nothing
    /// changes.
    #[serde(default)]
    pub call_sites: std::collections::HashMap<String, String>,
}

fn default_openrouter_pool() -> String {
    "off".to_string()
}

fn default_openrouter_pool_size() -> usize {
    3
}

fn default_meta_fallback() -> ModelFallbackConfig {
    ModelFallbackConfig {
        order: vec!["bitnet-i2_s".to_string(), "openrouter/free".to_string()],
        free_only: true,
    }
}

/// Ordered fallback chain across registered models/providers (company then
/// model, per the user's preference — e.g. try Anthropic's models first,
/// then OpenAI's, then OpenRouter's) plus a free/paid gate.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelFallbackConfig {
    /// Ordered `AvailableModel.identifier` values to try in sequence.
    #[serde(default)]
    pub order: Vec<String>,
    /// When true, the effective chain used at request time is `order`
    /// filtered down to entries with `is_free == true` — set this when the
    /// user has selected free-only, or automatically when no paid provider
    /// has a usable key configured (no funds / no key set).
    #[serde(default)]
    pub free_only: bool,
}

impl ModelConfig {
    /// The chain a walk in this workspace follows: its own entry if it has one, else the global `fallback`.
    pub fn walk_chain_for(&self, workspace_id: Option<u64>) -> &ModelFallbackConfig {
        workspace_id.and_then(|w| self.workspace_fallbacks.get(&w.to_string())).unwrap_or(&self.fallback)
    }

    /// Export the model settings as the OZONE_MODEL_* / OZONE_WIRE_PROTOCOL
    /// environment variables the prompt pipeline (#9) reads. If `api_key` is
    /// set, its raw value is exported here under the env var name
    /// `api_key_env` designates — otherwise only the NAME crosses and the
    /// value must already be present in the launching shell's environment.
    pub fn to_pipeline_env(&self) -> Vec<(String, String)> {
        let api_key_env_name = self
            .api_key_env
            .clone()
            .unwrap_or_else(|| "OPENROUTER_API_KEY".into());
        let mut env = vec![
            ("OZONE_MODEL_TYPE".to_string(), self.model_type.clone()),
            ("OZONE_API_KEY_ENV".to_string(), api_key_env_name.clone()),
            ("OZONE_CONTEXT_LENGTH".to_string(), self.context_length.to_string()),
        ];
        if let Some(key) = &self.api_key {
            env.push((api_key_env_name, key.clone()));
        }
        if let Some(e) = &self.api_endpoint {
            env.push(("OZONE_API_ENDPOINT".to_string(), e.clone()));
        }
        if let Some(m) = &self.api_model {
            env.push(("OZONE_API_MODEL".to_string(), m.clone()));
        }
        if let Some(p) = &self.local_model_path {
            env.push(("OZONE_LOCAL_MODEL_PATH".to_string(), p.clone()));
        }
        if let Some(w) = &self.wire_protocol {
            env.push(("OZONE_WIRE_PROTOCOL".to_string(), w.clone()));
        }
        if let Some(c) = &self.bitnet_cli_path {
            env.push(("BITNET_CLI_PATH".to_string(), c.clone()));
        }
        // Nested pipeline-9 consumers (text/code modality extraction, etc.)
        // need the same fallback chain the orchestrator walks — without it,
        // one free-tier failure silently empties their extraction results.
        let chain = serde_json::json!({
            "order": self.fallback.order,
            "free_only": self.fallback.free_only,
            "models": self.available_models,
        });
        env.push(("OZONE_FALLBACK_CHAIN".to_string(), chain.to_string()));
        // E9 (2026-12-01, operator: "windows and chunks appropriate for ALL pipelines, MCPs and tools that traverse context"): the READING
        // window = the smallest real window among the models a pipeline call can land on (the base model + every chain entry with a known
        // context_length). Pipelines size their batches / chunks to it (assets/pipelines/shared/window_batch.rs), so whichever chain model
        // ends up reading the prompt can hold it. Unknown windows (0) are not guessed.
        if let Some(w) = self.reading_window_tokens() {
            env.push(("OZONE_READING_WINDOW".to_string(), w.to_string()));
        }
        env
    }

    /// E9 (2026-12-01): the READING window in tokens — the smallest real window among the models a pipeline call can land on (the base
    /// model and every chain entry with a known context_length). `None` when no window is known. The host sizes what it hands a pipeline
    /// by it (the text pipeline's chunk size), as the pipelines size their own batches by it.
    pub fn reading_window_tokens(&self) -> Option<usize> {
        std::iter::once(self.context_length)
            .chain(
                self.fallback
                    .order
                    .iter()
                    .filter_map(|id| self.available_models.iter().find(|m| &m.identifier == id))
                    .map(|m| m.context_length),
            )
            .filter(|w| *w > 0)
            .min()
    }
}

/// A direct model-vendor preset (bridges incorporation 2026-11-12). The standalone provider console in tools/bridges carried
/// openai / anthropic / z.ai / minimax (and the web proxy google) behind its own keys; the host's provider layer already speaks both wire
/// protocols these need (pipeline 9: `anthropic` Messages and `chat_completions`), so a vendor is DATA — an endpoint, a wire protocol, a
/// key variable — not new code. Every row is a paid direct provider: selectable only while the user's `allow_paid_models` is on (the
/// user-defined chain doctrine: options, never defaults), judged by the jurisdiction gate like any other destination.
pub struct VendorPreset {
    pub provider: &'static str,
    pub label: &'static str,
    pub endpoint: &'static str,
    pub wire_protocol: &'static str,
    pub key_env: &'static str,
}

pub const VENDOR_PRESETS: &[VendorPreset] = &[
    VendorPreset { provider: "openrouter", label: "OpenRouter", endpoint: "https://openrouter.ai/api/v1/chat/completions", wire_protocol: "chat_completions", key_env: "OPENROUTER_API_KEY" },
    VendorPreset { provider: "anthropic", label: "Anthropic", endpoint: "https://api.anthropic.com/v1/messages", wire_protocol: "anthropic", key_env: "ANTHROPIC_API_KEY" },
    VendorPreset { provider: "openai", label: "OpenAI", endpoint: "https://api.openai.com/v1/chat/completions", wire_protocol: "chat_completions", key_env: "OPENAI_API_KEY" },
    // Gemini through Google's OpenAI-compatible endpoint (the console's web proxy used native generateContent with engine tool calls; tool
    // use is the walk's job here, so the chat-completions surface is the right one).
    VendorPreset { provider: "google", label: "Google (Gemini)", endpoint: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions", wire_protocol: "chat_completions", key_env: "GEMINI_API_KEY" },
    VendorPreset { provider: "zai", label: "z.ai", endpoint: "https://api.z.ai/api/coding/paas/v4/chat/completions", wire_protocol: "chat_completions", key_env: "ZAI_API_KEY" },
    VendorPreset { provider: "minimax", label: "MiniMax", endpoint: "https://api.minimax.io/v1/text/chatcompletion_v2", wire_protocol: "chat_completions", key_env: "MINIMAX_API_KEY" },
];

pub fn vendor_preset(provider: &str) -> Option<&'static VendorPreset> {
    VENDOR_PRESETS.iter().find(|p| p.provider.eq_ignore_ascii_case(provider))
}

/// Providers whose models cost money per call (paid direct APIs and the vendors' CLI agents) — refused by `set_config` while the user's
/// `allow_paid_models` is off. `openrouter` is NOT here: its free catalog is policed separately.
pub const PAID_PROVIDERS: &[&str] = &["anthropic", "openai", "google", "zai", "minimax", "codex", "claude", "claude-code", "zcode"];

/// Paid direct endpoints (substring match on the model's `api_endpoint`).
pub const PAID_ENDPOINT_HOSTS: &[&str] = &[
    "api.anthropic.com",
    "api.openai.com",
    "generativelanguage.googleapis.com",
    "api.z.ai",
    "api.minimax.io",
    "api.minimaxi.com",
];

impl Default for ModelConfig {
    fn default() -> Self {
        // Policy default: the OpenRouter FREE router. Paid direct providers
        // (Anthropic, OpenAI, Google) are not used by default and are refused
        // by set_config; local BitNet remains the fallback (see models.fallback).
        Self {
            model_type: "api".into(),
            api_endpoint: Some("https://openrouter.ai/api/v1/chat/completions".into()),
            api_key_env: Some("OPENROUTER_API_KEY".into()),
            api_key: None,
            api_model: Some("openrouter/free".into()),
            local_model_type: None,
            local_model_path: None,
            context_length: 8192, // Default, overridden by per-model setting
            gpu_layers: None,
            allow_user_selection: true,
            available_models: vec![
                AvailableModel {
                    name: "OpenRouter (Free router)".into(),
                    model_type: "api".into(),
                    identifier: "openrouter/free".into(),
                    context_length: 200000,
                    api_endpoint: None,
                    api_key_env: None,
                    api_key: None,
                    wire_protocol: None,
                    bitnet_cli_path: None,
                    local_model_path: None,
                    gpu_layers: None,
                    provider: "openrouter".into(),
                    is_free: true,
                },
                // Local models are added by user via UI or config
            ],
            wire_protocol: Some("chat_completions".into()),
            bitnet_cli_path: None,
            fallback: ModelFallbackConfig::default(),
            meta_fallback: default_meta_fallback(),
            workspace_fallbacks: Default::default(),
            openrouter_pool: default_openrouter_pool(),
            openrouter_pool_size: default_openrouter_pool_size(),
            allow_paid_models: false,
            allow_subscription_models: true,
            call_sites: std::collections::HashMap::new(),
        }
    }
}

/// Available model configuration — a named, independently-dispatchable
/// model profile. Connection fields mirror ModelConfig's overridable subset;
/// all optional/`#[serde(default)]` so the one pre-existing default entry
/// (name+type+identifier+context_length only) keeps deserializing fine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvailableModel {
    pub name: String,
    pub model_type: String,
    pub identifier: String,
    /// Model-specific context length (overrides global setting when this model is active)
    #[serde(default = "default_context_length")]
    pub context_length: usize,
    #[serde(default)]
    pub api_endpoint: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub wire_protocol: Option<String>,
    #[serde(default)]
    pub bitnet_cli_path: Option<String>,
    #[serde(default)]
    pub local_model_path: Option<String>,
    #[serde(default)]
    pub gpu_layers: Option<u32>,
    /// Company/provider this model belongs to (e.g. "anthropic", "openai",
    /// "z.ai", "openrouter", "bitnet") — groups entries for the user-defined
    /// fallback order (ModelConfig::fallback) and for company-then-model
    /// selection UI. Free-text, not an enum, since providers are added via
    /// config, not compiled in.
    #[serde(default)]
    pub provider: String,
    /// True for entries known to cost nothing per token (e.g. a local model,
    /// or an OpenRouter entry pinned to a ":free"-suffixed model / the
    /// "openrouter/free" router). Drives ModelConfig::fallback.free_only
    /// filtering — OpenRouter's free lineup rotates over time, so this is a
    /// per-entry flag the user (or a future live /models sync) sets, not a
    /// hardcoded model list.
    #[serde(default)]
    pub is_free: bool,
}

impl AvailableModel {
    /// Subscription class: an MCP tool / agent used as a model (see `ModelsConfig::allow_subscription_models`).
    pub fn is_subscription(&self) -> bool {
        self.model_type == "mcp" || self.api_endpoint.as_deref().map(|e| e.starts_with("mcp:")).unwrap_or(false)
    }
}

fn default_context_length() -> usize {
    8192
}

/// The Ears — sound-event detection run as a TOOL by the audio modality (`Identify`). Unset = the Ears are off (the action says so).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EarsConfig {
    /// the user-space Python that has the detector's runtime (e.g. ~/ozone-models/ears/ears-venv/bin/python)
    #[serde(default)]
    pub python: Option<String>,
    /// the detector script (tools/ears/yamnet_detect.py)
    #[serde(default)]
    pub script: Option<String>,
    /// optional model / class-map paths for the detector (defaults live beside the script's venv)
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub classes: Option<String>,
}

impl EarsConfig {
    pub fn to_pipeline_env(&self) -> Vec<(String, String)> {
        let mut v = Vec::new();
        if let Some(p) = &self.python {
            v.push(("OZONE_EARS_PYTHON".to_string(), p.clone()));
        }
        if let Some(p) = &self.script {
            v.push(("OZONE_EARS_SCRIPT".to_string(), p.clone()));
        }
        if let Some(p) = &self.model {
            v.push(("OZONE_EARS_MODEL".to_string(), p.clone()));
        }
        if let Some(p) = &self.classes {
            v.push(("OZONE_EARS_CLASSES".to_string(), p.clone()));
        }
        v
    }
}

/// LANGUAGE settings (operator 2026-11-23). The Lexicon is per language (`src/lexicon.rs` shards); a language with no pack is an honest error, never English rules.
/// `reply_language`: language of Ozone's replies ("en" default; an ISO 639-1 code; "auto" = the prompt's detected language). `prompt_language_handling`: what to do with a prompt
/// whose language is not English — "native" (understand it with that language's Lexicon through the text modality), "pivot" (translate to English for internal processing, reply
/// in `reply_language`), "both" (default: the ORIGINAL text is the source of truth in the graph and an English pivot is stored as a derived view). `detect_language`: identify
/// the prompt language (script + Lexicon hit rate first, the `language_identify` call site only when ambiguous). `languages_installed` is informational (read from the Lexicon).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageConfig {
    #[serde(default = "default_reply_language")]
    pub reply_language: String,
    #[serde(default = "default_prompt_language_handling")]
    pub prompt_language_handling: String,
    #[serde(default = "default_true_voice")]
    pub detect_language: bool,
}
fn default_reply_language() -> String { "en".to_string() }
fn default_prompt_language_handling() -> String { "both".to_string() }
impl Default for LanguageConfig {
    fn default() -> Self {
        LanguageConfig { reply_language: default_reply_language(), prompt_language_handling: default_prompt_language_handling(), detect_language: true }
    }
}
impl LanguageConfig {
    /// Exported once at boot (like the voice/ears settings) so the orchestrator reads them without holding the whole config.
    pub fn to_env(&self) -> Vec<(String, String)> {
        vec![
            ("OZONE_REPLY_LANGUAGE".to_string(), self.reply_language.clone()),
            ("OZONE_PROMPT_LANGUAGE_HANDLING".to_string(), self.prompt_language_handling.clone()),
            ("OZONE_DETECT_LANGUAGE".to_string(), if self.detect_language { "1" } else { "0" }.to_string()),
        ]
    }
    /// Validation used by the settings route: unknown handling values are refused with the allowed list (never silently replaced).
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.prompt_language_handling.as_str(), "native" | "pivot" | "both") {
            return Err(format!("prompt_language_handling must be native | pivot | both, not '{}'", self.prompt_language_handling));
        }
        let r = self.reply_language.trim();
        if r != "auto" && !(r.len() >= 2 && r.len() <= 8 && r.chars().all(|c| c.is_ascii_alphabetic() || c == '-')) {
            return Err(format!("reply_language must be 'auto' or a language code like en, es, ja, zh-Hans, not '{}'", self.reply_language));
        }
        Ok(())
    }
}

/// Voice configuration for speech input
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceConfig {
    pub enabled: bool,

    /// The consciousness speaks its own responses (assistant check-ups, I-Loop reflections) through the Voice Box: "off" (default) | "local"
    /// (rendered, then played on THIS machine with a user-level player). The VOICE itself is chosen by a zero-shot call site per response
    /// (`voice_profile_select`) from the graph of voice profiles — never a fixed setting.
    #[serde(default = "default_consciousness_speech")]
    pub consciousness_speech: String,
    /// Minimum seconds between two spoken responses (the rest are recorded as superseded, never silently dropped).
    #[serde(default = "default_consciousness_gap_secs")]
    pub consciousness_gap_secs: u64,
    /// OPTIONAL neural renderer plug-in (Piper, installed in user space): path to the `piper` executable and its `.onnx` voice model. Unset = the
    /// owned formant engine renders (always available). This is an INTERIM renderer behind the Voice Box's control layer (docs/VOICE_BOX_GUIDE.md §8
    /// chain), not the Voice Box itself.
    #[serde(default)]
    pub piper_path: Option<String>,
    #[serde(default)]
    pub piper_model: Option<String>,
    /// "auto" (neural when configured and the profile is not a whisper, else formant) | "neural" | "formant"
    #[serde(default = "default_voice_renderer")]
    pub renderer: String,
    /// Which consciousness responses are spoken, by SOURCE: `i-loop-reflection`, `assistant-check-up` (and any later loop). Empty (default) = all of them.
    #[serde(default)]
    pub consciousness_sources: Vec<String>,
    /// Speak the consciousness's responses that were triggered by a CHAT prompt (meta chat / project chat — records carrying chat `scopes`). Default true.
    #[serde(default = "default_true_voice")]
    pub speak_chat_replies: bool,

    /// Voice backend: "whisper_rs" (integrated), "whisper_cpp" (standalone), "api"
    pub backend: String,

    /// Path to whisper model file (for whisper_rs or whisper_cpp)
    pub whisper_model_path: Option<String>,

    /// Path to whisper-cli binary (for whisper_cpp backend)
    pub whisper_cpp_path: Option<String>,

    /// API endpoint for voice transcription (if using API backend)
    pub api_endpoint: Option<String>,

    /// API key environment variable (if using API backend)
    pub api_key_env: Option<String>,

    /// Raw key value persisted directly to config.toml (gitignored). Same
    /// convention as ModelConfig.api_key — preferred over api_key_env when set.
    #[serde(default)]
    pub api_key: Option<String>,

    /// Transcription language hint (e.g. "en"). The shipped base.en model is
    /// English-only — set this to avoid auto-detect misfires. Forwarded to
    /// the voice pipeline as OZONE_VOICE_LANGUAGE.
    #[serde(default)]
    pub language: Option<String>,

    /// ffmpeg binary for transcoding compressed captures (webm/opus from
    /// MediaRecorder) into the 16 kHz mono WAV whisper requires. Forwarded
    /// as OZONE_VOICE_FFMPEG.
    #[serde(default = "default_ffmpeg_path")]
    pub ffmpeg_path: String,
}

fn default_ffmpeg_path() -> String {
    "ffmpeg".into()
}

impl VoiceConfig {
    /// Export the voice settings as the OZONE_VOICE_* environment variables
    /// the voice pipeline (#10) reads. Called at bootstrap and whenever the
    /// gRPC voice-settings update lands — spawned pipeline children inherit
    /// the process environment, so no per-pipeline host code is needed.
    pub fn to_pipeline_env(&self) -> Vec<(String, String)> {
        let mut env = vec![
            (
                "OZONE_VOICE_BACKEND".to_string(),
                self.backend.clone(),
            ),
            (
                "OZONE_VOICE_FFMPEG".to_string(),
                self.ffmpeg_path.clone(),
            ),
        ];
        if let Some(p) = &self.whisper_model_path {
            env.push(("OZONE_VOICE_MODEL_PATH".to_string(), p.clone()));
        }
        if let Some(p) = &self.whisper_cpp_path {
            env.push(("OZONE_VOICE_CPP_PATH".to_string(), p.clone()));
        }
        if let Some(e) = &self.api_endpoint {
            env.push(("OZONE_VOICE_API_ENDPOINT".to_string(), e.clone()));
        }
        if let Some(key) = &self.api_key {
            env.push(("OZONE_VOICE_API_KEY".to_string(), key.clone()));
        } else if let Some(k) = &self.api_key_env {
            if let Ok(key) = std::env::var(k) {
                env.push(("OZONE_VOICE_API_KEY".to_string(), key));
            }
        }
        if let Some(l) = &self.language {
            env.push(("OZONE_VOICE_LANGUAGE".to_string(), l.clone()));
        }
        if let Some(p) = &self.piper_path {
            env.push(("OZONE_VOICE_PIPER_PATH".to_string(), p.clone()));
        }
        if let Some(m) = &self.piper_model {
            env.push(("OZONE_VOICE_PIPER_MODEL".to_string(), m.clone()));
        }
        env.push(("OZONE_VOICE_RENDERER".to_string(), self.renderer.clone()));
        env.push(("OZONE_VOICE_SOURCES".to_string(), self.consciousness_sources.join(",")));
        env.push(("OZONE_VOICE_SPEAK_CHAT".to_string(), if self.speak_chat_replies { "1" } else { "0" }.to_string()));
        env
    }
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            backend: "whisper_rs".into(), // Integrated by default
            whisper_model_path: None,     // User sets via UI
            whisper_cpp_path: Some("/usr/local/bin/whisper-cli".into()),
            api_endpoint: None,
            api_key_env: None,
            api_key: None,
            language: None,
            ffmpeg_path: default_ffmpeg_path(),
            consciousness_speech: default_consciousness_speech(),
            consciousness_gap_secs: default_consciousness_gap_secs(),
            piper_path: None,
            piper_model: None,
            renderer: default_voice_renderer(),
            consciousness_sources: Vec::new(),
            speak_chat_replies: true,
        }
    }
}

fn default_consciousness_speech() -> String {
    "off".to_string()
}

fn default_consciousness_gap_secs() -> u64 {
    120
}

fn default_true_voice() -> bool {
    true
}

fn default_voice_renderer() -> String {
    "auto".to_string()
}

// GRAPH_TEST_PLAN.md T-J3 (half): explicit config value always wins over
// hardware region auto-detection.
#[cfg(test)]
mod graph_tests {
    use super::*;

    #[tokio::test]
    async fn t_j3_explicit_config_value_always_wins() {
        // An explicit instance_region must survive a real call to
        // apply_hardware_region_detection completely unchanged — this is
        // also what guarantees the detection path (including its real
        // outbound IP-geolocation call) is never even consulted once an
        // operator has set a value, not just that it would be overridden
        // after the fact.
        let mut config = OzoneConfig::default();
        config.jurisdiction.instance_region = Some("US-CA".to_string());
        config.apply_hardware_region_detection().await;
        assert_eq!(config.jurisdiction.instance_region, Some("US-CA".to_string()));
    }

    #[tokio::test]
    async fn t_j3_unset_region_gets_a_real_detection_attempt() {
        // Not asserting a specific outcome (this machine's real signals are
        // environment-dependent and may or may not agree) — only that the
        // detection path actually runs and never panics or silently leaves
        // the field in some invalid state when no explicit value is set.
        let mut config = OzoneConfig::default();
        assert_eq!(config.jurisdiction.instance_region, None);
        config.apply_hardware_region_detection().await;
        // Either a real agreed region string, or still None if signals
        // didn't agree — both are valid, honest outcomes; a panic is not.
    }
}
