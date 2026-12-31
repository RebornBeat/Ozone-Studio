//! Ozone Studio - Omnidirectional Zero-Shot Neural Engine
//!
//! A systems-first platform for omnidirectional, zero-shot data traversal,
//! abstraction, and context compilation.
//!
//! # Architecture
//!
//! Ozone Studio operates as a pipeline execution engine with:
//! - ZSEI (Zero-Shot Embedded Indexer) for knowledge fabric
//! - Pipeline system for composable, executable units
//! - Task management for tracking all computation
//! - Network layer for P2P sync of methodologies, blueprints, findings
//! - Consciousness system for AGI capabilities (enabled via config)
//! - UI layer (Electron) for user interaction
//!
//! # Core Principles
//!
//! - Structure before intelligence
//! - Compression before learning
//! - Traversal before generation
//! - Pipelines over monoliths
//! - Zero-shot discovery without task-specific training
//! - LLMs are clients, not the system core
//! - Context not copies
//! - Link not duplicate
//! - Integrity always

// The bootstrap embedded methodology index (a large `serde_json::json!`
// literal, src/bootstrap.rs) grew past the default 128 macro recursion
// limit when methodologies 45+ landed — raise the ceiling, don't shrink
// the index.
#![recursion_limit = "512"]

pub mod auth;
pub mod blueprints;
pub mod bootstrap;
pub mod config;
pub mod consciousness;
pub mod context_budget;
pub mod context_needs;
pub mod cross_modal_index;
pub mod model_windows;
pub mod openrouter_quota;
pub mod model_ledger;
pub mod grpc;
pub mod history;
pub mod integrity;
pub mod methodologies;
pub mod monitor;
pub mod network;
pub mod orchestrator;
pub mod pipeline;
pub mod store_import; // 2026-12-15: import one zsei store into another through the store's own API, remapping ids (EDITED)
pub mod task;
pub mod trace;
pub mod types;
pub mod zsei;

/// K-ALGORITHM shared contracts (single host inclusion point).
#[path = "../shared/contracts/mod.rs"]
pub mod shared_contracts;

/// KEYWORD PROGRAM (hit/judgment logs, rollup, dataset builder, model hook, trainer trigger) — docs/KEYWORD_CAPTURE_AND_ML_GUIDE.md.
pub mod keyword_program;

/// K-ALGORITHM typed registry facade.
pub mod k_registry;

/// MCP TOOL registry — external tool connection surface.
pub mod mcp;

/// Agent provider: walk steps handed to participating MCP agents, answered by their report.
pub mod agent_requests;
pub mod ears; // the Ears: sound identification results as SoundEvent / SoundClass graph entities, hit-tracked — the natural-learning store (2026-11-17)
pub mod language_id; // MECHANICAL language identification (script + Lexicon hit rate): first stage of language_identify / prompt_language_handling (2026-11-24)
pub mod lexicon; // the native, graphed Lexicon of the text modality: shards per language, Lexeme containers on hit, hits, new captures (2026-11-17)
pub mod graph_derive; // 2026-12-01: data-driven derivation of measured relations over persisted modality graphs (rules: assets/graph_derivation_rules.json)
pub mod privacy; // E8 / S13 (2026-12-01): where model calls actually went — the PRIVACY indicator source
pub mod vault; // the Ozone Vault: encrypted operator secrets, leases, audit (2026-11-17)

/// Walk feed + participants: what the agents taking part in a walk read about it.
pub mod walk_feed;

// Durable bookkeeping writes: one synchronous attempt, retried in order until they succeed (no skip) — see src/durable_write.rs.
pub mod durable_write;
pub mod usage_limits;
pub mod pipeline_creds;

/// Host-side link-path guard (hardening H4).
pub mod link_guard;

/// MCP TOOL-SERVER process supervisor — real start/stop/crash-restart of
/// registered tools' backing Node processes, gated by the operator's
/// per-tool `auto_start` choice and each tool's real device/credential
/// requirement. See src/mcp_supervisor.rs.
pub mod mcp_supervisor;

/// Shared-context mirroring — coordination state as real ZSEI containers
/// under the /SharedContext root (notes, decisions, handoffs, file claims).
pub mod context_mirror;

/// GRAPH EVENT ripple — the living-graph nervous system: every graph write
/// publishes a scoped event; websockets, monitor, and hooks subscribe.
pub mod graph_events;
pub mod graph_index; // H1/H2 (2026-11-25): node-level graph query + index over modality graph files — the complete analytic reader (EDITED, not yet compiled)
pub mod orchestration_events;

/// QR DEVICE pairing — the phone as authenticator, multi-device onboarding.
pub mod pairing;

/// Hardware/OS-derived region detection for the jurisdiction gate (real
/// system signals only — timezone via tzdata's own zone.tab, locale via
/// POSIX naming — never a fabricated lookup or network geolocation call).
pub mod hardware_region;

/// FILE BEACON — real file-change → live-graph ripple for registered
/// FileReference containers. See docs/guides/file-beacon-design.md.
pub mod file_beacon;
pub mod mcp_graph;


// Re-exports
pub use config::OzoneConfig;
pub use types::*;

use bootstrap::BootstrapManager;
use std::sync::Arc;
use tokio::sync::RwLock;

use task::{RefinementConfig, TaskQueueConfig};

/// Real ISO-3166-1 alpha-2 codes of the EU's 27 member states — used only to
/// decide which national jurisdiction rulesets also relate to the "eu"
/// baseline scope during boot-time relationship-graph wiring, not asserted
/// as legal fact beyond that. Module-level (not inlined in the wiring block)
/// so `compute_jurisdiction_edges_to_add` and its tests share one real list.
pub const JURISDICTION_EU_MEMBER_CODES: &[&str] = &[
    "at", "be", "bg", "hr", "cy", "cz", "dk", "ee", "fi", "fr",
    "de", "gr", "hu", "ie", "it", "lv", "lt", "lu", "mt", "nl",
    "pl", "pt", "ro", "sk", "si", "es", "se",
];

/// Sync ONE shipped jurisdiction content file into the data dir without ever
/// silently clobbering an operator's edit. Returns a short status:
/// `copied-new`, `unchanged`, `upgraded`, or `kept-newer-available`.
/// `manifest` maps a relative key to the blake3 hex of the version this sync
/// last wrote; an existing copy is upgraded only if it still matches that
/// hash (unmodified since) or `force` is set (old copy saved as `<name>.bak`). A file with no manifest entry is adopted
/// the same way (first sync after the manifest was introduced).
pub fn sync_jurisdiction_file(
    src: &std::path::Path,
    dst: &std::path::Path,
    manifest: &mut std::collections::HashMap<String, String>,
    key: &str,
    force: bool,
) -> std::io::Result<&'static str> {
    let src_bytes = std::fs::read(src)?;
    let src_hash = blake3::hash(&src_bytes).to_hex().to_string();
    if !dst.exists() {
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(dst, &src_bytes)?;
        manifest.insert(key.to_string(), src_hash);
        return Ok("copied-new");
    }
    let dst_bytes = std::fs::read(dst)?;
    let dst_hash = blake3::hash(&dst_bytes).to_hex().to_string();
    if dst_hash == src_hash {
        manifest.insert(key.to_string(), src_hash);
        return Ok("unchanged");
    }
    let unmodified_since_last_sync = manifest.get(key).map_or(false, |h| *h == dst_hash);
    // `force` adopts a given shipped version ONCE per file: the marker `forced:<key>` records the shipped hash already force-adopted.
    let forced_key = format!("forced:{key}");
    let force = force && manifest.get(&forced_key).map_or(true, |h| *h != src_hash);
    // First-sync adoption (2026-11-01): a file with NO manifest entry predates
    // the manifest, so the shipped content is adopted (stale content was found
    // live) with the old copy preserved as `<name>.bak` — never lost.
    let no_manifest_entry = !manifest.contains_key(key);
    if force || unmodified_since_last_sync || no_manifest_entry {
        if (force || no_manifest_entry) && !unmodified_since_last_sync {
            let mut bak = dst.as_os_str().to_owned();
            bak.push(".bak");
            // The backup MUST exist before the operator's copy is overwritten: a failure propagates (nothing is overwritten) and the
            // sync retries at the next run — it used to be ignored and the overwrite went ahead without a backup.
            std::fs::write(std::path::PathBuf::from(bak), &dst_bytes)?;
        }
        std::fs::write(dst, &src_bytes)?;
        if force {
            manifest.insert(forced_key, src_hash.clone());
        }
        manifest.insert(key.to_string(), src_hash);
        return Ok("upgraded");
    }
    Ok("kept-newer-available")
}

/// Pure logic for the jurisdiction container self-heal registration —
/// extracted from the boot-time block in `OzoneRuntime::new` so its
/// idempotency guarantee is independently testable without a real ZSEI
/// store. Given the scope keywords already registered as children of
/// `JURISDICTION_ROOT_ID` and the full candidate list found on disk,
/// returns exactly the candidates that still need registering (empty when
/// every candidate is already covered — the "0 new on re-run" guarantee).
pub fn compute_new_jurisdiction_registrations(
    already_registered: &std::collections::HashSet<String>,
    candidates: &[(String, std::path::PathBuf)],
) -> Vec<(String, std::path::PathBuf)> {
    candidates
        .iter()
        .filter(|(scope, _)| !already_registered.contains(scope))
        .cloned()
        .collect()
}

/// Pure logic for the jurisdiction relationship-graph wiring — extracted
/// from the boot-time block in `OzoneRuntime::new` so both the edge shape
/// (T-J2) and its idempotency (T-J5) are independently testable. Given one
/// non-"global" scope's current relationships and the resolved global/eu
/// representative container ids, returns the NEW `Relation` edges this
/// scope should gain — empty when it already has them, which is exactly
/// what makes a second call with the first call's edges already merged in a
/// no-op (the idempotency guarantee the boot-time block relies on to be
/// safely re-run every startup).
pub fn compute_jurisdiction_edges_to_add(
    scope: &str,
    container_id: crate::types::ContainerID,
    existing_relationships: &[crate::types::container::Relation],
    global_id: Option<crate::types::ContainerID>,
    eu_id: Option<crate::types::ContainerID>,
) -> Vec<crate::types::container::Relation> {
    use crate::types::container::{DiscoveryMethod, Relation, RelationType};

    let mut new_edges = Vec::new();

    if let Some(gid) = global_id {
        if gid != container_id && !existing_relationships.iter().any(|r| r.target_id == gid) {
            new_edges.push(Relation {
                target_id: gid,
                relation_type: RelationType::RelatedTo,
                discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
            });
        }
    }

    if scope != "eu" {
        if let Some(eid) = eu_id {
            if JURISDICTION_EU_MEMBER_CODES.contains(&scope)
                && !existing_relationships.iter().any(|r| r.target_id == eid)
            {
                new_edges.push(Relation {
                    target_id: eid,
                    relation_type: RelationType::RelatedTo,
                    discovered_via: DiscoveryMethod::Manual,
                graph_hops: None,
                verification: None,
                });
            }
        }
    }

    new_edges
}

/// Result of the full AMT orchestration flow
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OrchestrationOutput {
    pub success: bool,
    pub response_text: Option<String>,
    pub task_id: Option<u64>,
    pub blueprint_id: Option<u64>,
    pub stages_completed: Vec<serde_json::Value>,
    pub needs_clarification: bool,
    pub clarification_points: Vec<String>,
    pub model_used: Option<String>,
    pub total_tokens_used: Option<u32>,
    pub amt_summary: Option<serde_json::Value>,
    /// Was silently dropped here before — build_error_response's real
    /// message never made it past this struct even though it always existed
    /// inside OrchestrationResponse.error, so a failed /orchestrate call
    /// always returned error: null over HTTP with no way to know what broke.
    pub error: Option<String>,
    /// Full "thinking cycle" — one entry per real LLM call made this run
    /// (AMT-building passes, blueprint drafting, zero-shot simulation, step
    /// execution), each carrying the FULL raw response text. See
    /// orchestrator::ThinkingEntry.
    pub thinking_log: Vec<serde_json::Value>,
}

/// Main Ozone Studio runtime
pub struct OzoneRuntime {
    /// Configuration
    pub config: OzoneConfig,

    /// ZSEI instance
    pub zsei: Arc<RwLock<zsei::ZSEI>>,

    /// Pipeline registry
    pub pipeline_registry: Arc<RwLock<pipeline::PipelineRegistry>>,

    pub task_manager: Arc<RwLock<task::TaskManager>>,

    /// Authentication system
    pub auth: Arc<RwLock<auth::AuthSystem>>,

    /// Integrity monitor
    pub integrity: Arc<RwLock<integrity::IntegrityMonitor>>,

    /// Network manager for P2P sync
    pub network: Arc<RwLock<network::NetworkManager>>,

    /// Current session
    pub session: Arc<RwLock<Option<types::auth::Session>>>,

    /// Consciousness system (enabled/disabled via config.toml)
    pub consciousness: Option<Arc<RwLock<consciousness::ConsciousnessSystem>>>,
}

impl OzoneRuntime {
    /// Create a new Ozone runtime with the given configuration
    pub async fn new(config: OzoneConfig) -> Result<Self, OzoneError> {
        tracing::info!("Initializing Ozone Studio v{}", env!("CARGO_PKG_VERSION"));

        // Crash-safe durable-write queue: enable the on-disk journal and re-queue writes that were still pending when the process last
        // stopped (src/durable_write.rs). Before anything else writes.
        durable_write::init_journal(&config.general.data_dir);

        // Run bootstrap if first time setup
        if !config.general.setup_complete {
            tracing::info!("First-time setup detected, running bootstrap...");
            let bootstrap = BootstrapManager::new(&config);
            bootstrap.run()?;

            // Mark setup complete and save config
            // Note: We clone and modify since config is borrowed
            let mut updated_config = config.clone();
            updated_config.general.setup_complete = true;
            let config_path = std::path::Path::new("config.toml");
            if let Err(e) = updated_config.save(config_path) {
                tracing::warn!("Failed to save config after bootstrap: {}", e);
            }
        }

        // Voice pipeline (#10) reads OZONE_VOICE_* from its inherited
        // environment — export the configured voice settings once at boot
        // (and again on gRPC voice updates) so spawned children inherit them.
        for (k, v) in config.voice.to_pipeline_env() {
            std::env::set_var(&k, &v);
        }
        // Language settings (reply language, prompt-language handling) are read by the orchestrator from the environment.
        for (k, v) in config.language.to_env() {
            std::env::set_var(&k, &v);
        }
        // The Ears (audio modality `Identify`) read OZONE_EARS_* from the inherited environment.
        for (k, v) in config.ears.to_pipeline_env() {
            std::env::set_var(&k, &v);
        }
        // Prompt pipeline (#9) reads OZONE_MODEL_* / OZONE_WIRE_PROTOCOL the
        // same way (serve mode + one-shot share this config source).
        for (k, v) in config.models.to_pipeline_env() {
            std::env::set_var(&k, &v);
        }
        // Model ledger: load the table + write the derived stats snapshot at boot (model_calls/model_stats.json).
        crate::model_ledger::init();
        // E15 (2026-12-01): operator doctrines without a methodology become methodology gaps (once) for the meta loop to draft around.
        crate::orchestrator::PromptOrchestrator::seed_doctrine_methodology_gaps();
        // Optimized routes (config [optimization]) — standard sequential paths stay the default.
        for (k, v) in config.optimization.to_pipeline_env() {
            std::env::set_var(&k, &v);
        }
        // Web search pipeline (#56) — disabled by default; only forwards
        // which env var NAME holds a real search API key, never a
        // fabricated key or fabricated results (see that pipeline's own
        // doc comment).
        for (k, v) in config.web_search.to_pipeline_env() {
            std::env::set_var(&k, &v);
        }
        // K-ALGORITHM defaults (convergence/pairwise — the only families
        // with a live consumer today, orchestrator/amt.rs). The registry
        // ships with hardcoded defaults ("fast"/"default"); this applies
        // config.toml's choice on top before anything reads it.
        {
            let k = crate::k_registry::KAlgorithms::global();
            k.set_convergence_preset(&config.k_algorithms.convergence_preset);
            k.set_pairwise_preset(&config.k_algorithms.pairwise_preset);
            // vote strength: ONE source for every yes/no validation (pipelines inherit the env; k_validation::configured_strength())
            k.set_validation_preset(&config.k_algorithms.validation_preset);
            std::env::set_var("OZONE_VALIDATION_STRENGTH", k.current_validation_strength().to_string());
        }

        // RELEVANCE POLICY BRIDGE — modality pipelines read
        // OZONE_RELEVANCE_POLICY from their inherited environment (same
        // pattern as OZONE_FALLBACK_CHAIN) so the registry's live preset
        // governs how they link new graphs into the living graph without
        // any config file reaching the pipeline crates.
        {
            let k = crate::k_registry::KAlgorithms::global();
            let policy = k.current_relevance_policy();
            let wire = serde_json::json!({
                "preset": k.relevance.read().map(|p| p.default_name().to_string()).unwrap_or_default(),
                "graph_max_depth": policy.graph_max_depth,
                "neighborhood_shared_floor": policy.neighborhood_shared_floor,
                "seed_shared_floor": policy.seed_shared_floor,
            });
            std::env::set_var("OZONE_RELEVANCE_POLICY", wire.to_string());
        }

        // Initialize ZSEI
        let zsei = zsei::ZSEI::new(&config.zsei)?;

        let zsei_arc = Arc::new(RwLock::new(zsei));

        // --- Register artifacts as ZSEI containers (idempotent, runs every startup) ---
        {
            // Self-heal: installs that completed bootstrap before these index
            // files existed (bootstrap only runs once, gated on setup_complete)
            // would otherwise silently skip all methodology/blueprint
            // registration forever — same gap as the pipeline index, fixed the
            // same way, since Stage 3 (Gather Methodologies) and Stage 6
            // (Blueprint Assignment) both depend on these being registered.
            let methodology_index_path = std::path::PathBuf::from(&config.zsei.methodology_index_path);
            if !methodology_index_path.exists() {
                if let Some(parent) = methodology_index_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let index = crate::bootstrap::BootstrapManager::get_default_methodology_index();
                match serde_json::to_string_pretty(&index) {
                    Ok(content) => match std::fs::write(&methodology_index_path, content) {
                        Ok(()) => tracing::info!(
                            "Generated missing methodology index at {} (self-heal)",
                            methodology_index_path.display()
                        ),
                        Err(e) => tracing::warn!("Failed to write methodology index: {}", e),
                    },
                    Err(e) => tracing::warn!("Failed to serialize default methodology index: {}", e),
                }
            }

            let blueprint_index_path = std::path::PathBuf::from(&config.zsei.blueprint_index_path);
            if !blueprint_index_path.exists() {
                if let Some(parent) = blueprint_index_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let index = crate::bootstrap::BootstrapManager::get_default_blueprint_index();
                match serde_json::to_string_pretty(&index) {
                    Ok(content) => match std::fs::write(&blueprint_index_path, content) {
                        Ok(()) => tracing::info!(
                            "Generated missing blueprint index at {} (self-heal)",
                            blueprint_index_path.display()
                        ),
                        Err(e) => tracing::warn!("Failed to write blueprint index: {}", e),
                    },
                    Err(e) => tracing::warn!("Failed to serialize default blueprint index: {}", e),
                }
            }

            let methodology_store = crate::methodologies::store::MethodologyStore::new(
                zsei_arc.clone(),
                methodology_index_path,
            );
            match methodology_store.adopt_bundled(&crate::bootstrap::BootstrapManager::resolve_assets_dir().join("methodologies")) {
                Ok(n) if n > 0 => tracing::info!("Adopted {n} bundled methodologies the index did not list"),
                Ok(_) => {}
                Err(e) => tracing::warn!("Bundled methodology adoption: {}", e),
            }
            if let Err(e) = methodology_store.register_all().await {
                tracing::warn!("Methodology ZSEI registration: {}", e);
            }

            let blueprint_store = crate::blueprints::store::BlueprintStore::new(
                zsei_arc.clone(),
                blueprint_index_path,
            );
            if let Err(e) = blueprint_store.register_all().await {
                tracing::warn!("Blueprint ZSEI registration: {}", e);
            }

            let pipeline_store = crate::pipeline::PipelineStore::new(zsei_arc.clone());
            if let Err(e) = pipeline_store.register_all().await {
                tracing::warn!("Pipeline ZSEI registration: {}", e);
            }

            // Self-heal the remaining ZSEI structural root containers
            // (Modality, Consciousness spheres, External, runtime graph
            // roots, etc.) — bootstrap.rs used to write these as
            // local/<id>.json files, a path the real mmap-backed
            // ContainerStorage engine never reads, so they were always
            // invisible to GetContainer and their ids sat unprotected until
            // the id-allocator fix above. METHODOLOGY_ROOT_ID /
            // BLUEPRINT_ROOT_ID / PIPELINE_ROOT_ID are skipped — the stores
            // just above already self-heal those with real child_ids this
            // generic pass doesn't know how to compute. ROOT_CONTAINER_ID
            // (0) is skipped too — ContainerStorage::ensure_root already
            // self-heals it at the storage layer on every ZSEI::new.
            {
                use crate::types::container::{
                    Container, Context, GlobalState, LocalState, Metadata, Modality,
                    BLUEPRINT_ROOT_ID, METHODOLOGY_ROOT_ID, PIPELINE_ROOT_ID, ROOT_CONTAINER_ID,
                };
                let zsei = zsei_arc.write().await;
                for (id, name, mat_path, container_type) in
                    crate::bootstrap::BootstrapManager::structural_root_specs()
                {
                    if id == ROOT_CONTAINER_ID
                        || id == METHODOLOGY_ROOT_ID
                        || id == BLUEPRINT_ROOT_ID
                        || id == PIPELINE_ROOT_ID
                    {
                        continue;
                    }
                    let needs_repair = match zsei.get_container(id).await {
                        Ok(Some(existing)) => existing.local_state.metadata.container_type != container_type,
                        Ok(None) => true,
                        Err(e) => {
                            tracing::warn!("Structural root {} lookup failed: {}", id, e);
                            false
                        }
                    };
                    if !needs_repair {
                        continue;
                    }
                    let root = Container {
                        global_state: GlobalState {
                            container_id: id,
                            parent_id: 0,
                            child_ids: vec![],
                            child_count: 0,
                            version: 1,
                        },
                        local_state: LocalState {
                            metadata: Metadata {
                                container_type,
                                modality: Modality::Unknown,
                                created_at: crate::bootstrap::BootstrapManager::now(),
                                updated_at: crate::bootstrap::BootstrapManager::now(),
                                provenance: "bootstrap".to_string(),
                                permissions: 0,
                                owner_id: 0,
                                name: Some(name.to_string()),
                                materialized_path: Some(mat_path.to_string()),
                            },
                            context: Context {
                                keywords: vec![name.to_lowercase()],
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    };
                    if let Err(e) = zsei.store_container(root).await {
                        tracing::warn!("Failed to self-heal structural root {} ({}): {}", id, name, e);
                    }
                }
            }
        }

        // --- Register jurisdiction content as real ZSEI containers (idempotent,
        // runs every startup) --- Found live 2026-09-15: the structural
        // JurisdictionRoot container self-heals above, but nothing ever
        // actually read zsei_data/jurisdiction/*.json (global.json,
        // national/*.json) and registered them as real, queryable
        // JurisdictionRuleSet containers — the ORIGINAL global.json
        // container was a one-off manual creation earlier in this project's
        // history, not a repeatable mechanism, so a fresh instance (or this
        // dev instance after any restart that didn't happen to still hold
        // the old in-memory/cache state) had zero real jurisdiction
        // containers despite the content files genuinely being on disk —
        // confirmed live via GetContainer(JURISDICTION_ROOT_ID) showing
        // child_count: 0. Mirrors MethodologyStore::register_all's pattern
        // (see src/methodologies/store.rs): read real content files, check
        // for an existing container by scope keyword before creating
        // (idempotent), never fabricate content — this only registers files
        // that already exist on disk.
        {
            use crate::types::container::{
                Container, Context, GlobalState, IntegrityData, LocalState, Metadata, Modality,
                StoragePointers, TraversalHints, ContainerType, JURISDICTION_ROOT_ID,
            };

            let data_dir = std::path::PathBuf::from(&config.zsei.local_path);
            let jurisdiction_dir = std::path::PathBuf::from(&config.general.data_dir).join("jurisdiction");

            // Self-heal the copy itself, not just the container registration —
            // confirmed live 2026-09-15: bootstrap's copy_jurisdiction_content()
            // only ever runs once, gated on setup_complete, so a data_dir that
            // was set up before newer jurisdiction/national/*.json files
            // existed (or one reached via a different CWD than earlier boots —
            // this exact scenario, when the host was launched from the repo
            // root instead of target/release, so a naive relative "assets/"
            // path would silently resolve to nothing — confirmed live,
            // target/release/assets/ genuinely does not exist) silently never
            // receives them, same class of gap the methodology/blueprint
            // index self-heal above already solves. Uses the same
            // CWD-independent resolver bootstrap.rs already relies on, not a
            // relative path. Mirrors assets/jurisdiction/ into
            // <data_dir>/jurisdiction/, additive only — never deletes a file
            // that's only in the data dir (e.g. one a human added directly).
            let real_assets_jurisdiction_dir =
                crate::bootstrap::BootstrapManager::resolve_assets_dir().join("jurisdiction");
            if let Ok(entries) = std::fs::read_dir(&real_assets_jurisdiction_dir) {
                let _ = std::fs::create_dir_all(&jurisdiction_dir);
                // Upgrade-safe sync (2026-10-27): the old copy was
                // `if !dst.exists()`, so enriched shipped content (new rules in
                // an existing file) NEVER reached an already-seeded data dir.
                // Now each file is synced through `sync_jurisdiction_file`:
                // new files are copied; an existing copy is upgraded only when
                // it is byte-identical to what this sync last wrote (i.e. not
                // operator-edited), or when OZONE_JURISDICTION_FORCE_SYNC=1
                // (the old copy is kept as `<name>.bak`). Anything else is kept
                // and logged. Additive: never deletes a data-dir-only file.
                // DEFAULT ON (operator 2026-11-11), made safe by being ONCE PER SHIPPED VERSION: `sync_jurisdiction_file` adopts the shipped
                // content (old copy kept as .bak) only when it has not already force-adopted THIS shipped hash for that file, so an operator
                // edit made after the adoption survives every later boot, and the .bak is never rewritten by a boot.
                let force = crate::config::switch_on("OZONE_JURISDICTION_FORCE_SYNC");
                let manifest_path = jurisdiction_dir.join(".shipped_manifest.json");
                let mut manifest: std::collections::HashMap<String, String> =
                    std::fs::read_to_string(&manifest_path)
                        .ok()
                        .and_then(|raw| serde_json::from_str(&raw).ok())
                        .unwrap_or_default();
                let mut counts: std::collections::HashMap<&'static str, usize> =
                    std::collections::HashMap::new();
                for entry in entries.flatten() {
                    let src_path = entry.path();
                    let file_name = entry.file_name();
                    if src_path.is_dir() {
                        let dst_subdir = jurisdiction_dir.join(&file_name);
                        let _ = std::fs::create_dir_all(&dst_subdir);
                        if let Ok(sub_entries) = std::fs::read_dir(&src_path) {
                            for sub in sub_entries.flatten() {
                                let dst = dst_subdir.join(sub.file_name());
                                let key = format!(
                                    "{}/{}",
                                    file_name.to_string_lossy(),
                                    sub.file_name().to_string_lossy()
                                );
                                match sync_jurisdiction_file(&sub.path(), &dst, &mut manifest, &key, force) {
                                    Ok(status) => *counts.entry(status).or_insert(0) += 1,
                                    Err(e) => tracing::warn!(path = %dst.display(), error = %e, "Failed to self-heal jurisdiction content copy"),
                                }
                            }
                        }
                    } else {
                        let dst = jurisdiction_dir.join(&file_name);
                        let key = file_name.to_string_lossy().to_string();
                        match sync_jurisdiction_file(&src_path, &dst, &mut manifest, &key, force) {
                            Ok(status) => *counts.entry(status).or_insert(0) += 1,
                            Err(e) => tracing::warn!(path = %dst.display(), error = %e, "Failed to self-heal jurisdiction content copy"),
                        }
                    }
                }
                if let Ok(raw) = serde_json::to_string_pretty(&manifest) {
                    // Durable replace (retried until written).
                    crate::durable_write::replace(&manifest_path, raw.into_bytes());
                }
                tracing::info!(?counts, force, "Jurisdiction content sync (assets -> data dir)");
                // G9: a content sync that adopted or added rule files refreshes the gate snapshot (a no-op wake when nothing changed).
                crate::orchestrator::jurisdiction::notify_rules_changed();
                if counts.get("kept-newer-available").copied().unwrap_or(0) > 0 {
                    tracing::warn!(
                        "{} jurisdiction file(s) differ from the shipped version and were NOT overwritten (edited, or first sync without a manifest). OZONE_JURISDICTION_FORCE_SYNC is on by default and adopts each shipped version once; it is switched off on this host (=off) — remove that to adopt the shipped content (old copies are kept as .bak).",
                        counts.get("kept-newer-available").copied().unwrap_or(0)
                    );
                }
            }

            // scope keyword -> path relative to data_dir, e.g. "global" ->
            // "jurisdiction/global.json", "us" -> "jurisdiction/national/us.json"
            let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
            let global_file = jurisdiction_dir.join("global.json");
            if global_file.exists() {
                candidates.push(("global".to_string(), std::path::PathBuf::from("jurisdiction/global.json")));
            }
            let national_dir = jurisdiction_dir.join("national");
            if let Ok(entries) = std::fs::read_dir(&national_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("json") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            candidates.push((
                                stem.to_lowercase(),
                                std::path::PathBuf::from("jurisdiction/national")
                                    .join(format!("{}.json", stem)),
                            ));
                        }
                    }
                }
            }

            if !candidates.is_empty() {
                let zsei = zsei_arc.write().await;

                // Existing registered scopes, so re-running this on every
                // boot never creates duplicates.
                let mut already_registered: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                if let Ok(Some(root)) = zsei.get_container(JURISDICTION_ROOT_ID).await {
                    for child_id in &root.global_state.child_ids {
                        // the root also holds the decisions: only a rule set registers a scope
                        if let Some(child) = zsei.get_container(*child_id).await.ok().flatten().filter(|c| c.local_state.metadata.container_type == ContainerType::JurisdictionRuleSet) {
                            for kw in &child.local_state.context.keywords {
                                already_registered.insert(kw.clone());
                            }
                        }
                    }
                }

                let to_register = compute_new_jurisdiction_registrations(&already_registered, &candidates);
                let mut registered = 0usize;
                for (scope, rel_path) in to_register {
                    let container = Container {
                        global_state: GlobalState {
                            container_id: 0, // overwritten by CreateContainer
                            parent_id: JURISDICTION_ROOT_ID,
                            child_ids: vec![],
                            child_count: 0,
                            version: 1,
                        },
                        local_state: LocalState {
                            metadata: Metadata {
                                container_type: ContainerType::JurisdictionRuleSet,
                                modality: Modality::Unknown,
                                created_at: crate::bootstrap::BootstrapManager::now(),
                                updated_at: crate::bootstrap::BootstrapManager::now(),
                                provenance: "bootstrap".to_string(),
                                permissions: 0,
                                owner_id: 0,
                                name: Some(format!("Jurisdiction: {}", scope)),
                                materialized_path: Some(format!("/Jurisdiction/{}", scope)),
                            },
                            context: Context {
                                categories: vec![],
                                methodologies: vec![],
                                // GAP-C1 (CONTEXT_REGISTRY §3): real content
                                // keywords from the rules' own conditions —
                                // with only [scope, "jurisdiction"] here, no
                                // content graph ever shares >=2 terms, so
                                // content<->jurisdiction edge-mixing never
                                // fires. Conditions are the rules' actual
                                // subject matter; deriving keywords from
                                // them lets the existing uncapped linking
                                // wire content graphs to the rules that
                                // govern them.
                                keywords: {
                                    let mut kws = vec![scope.clone()];
                                    let abs = if rel_path.is_absolute() {
                                        rel_path.clone()
                                    } else {
                                        data_dir.join(&rel_path)
                                    };
                                    if let Ok(rules_raw) = std::fs::read_to_string(&abs) {
                                        if let Ok(parsed) = serde_json::from_slice::<serde_json::Value>(rules_raw.as_bytes()) {
                                            let empty = Vec::new();
                                            let rules = parsed
                                                .get("rules")
                                                .and_then(|r| r.as_array())
                                                .unwrap_or(&empty);
                                            for rule in rules.iter() {
                                                if let Some(cond) = rule.get("condition").and_then(|c| c.as_str()) {
                                                    for word in cond.split(|c: char| !c.is_alphanumeric()) {
                                                        let w = word.to_lowercase();
                                                        if w.len() >= 4 && !kws.contains(&w) {
                                                            kws.push(w);
                                                        }
                                                        if kws.len() >= 12 { break; }
                                                    }
                                                }
                                                if kws.len() >= 12 { break; }
                                            }
                                        }
                                    }
                                    kws
                                },
                                topics: vec!["jurisdiction".to_string()],
                                relationships: vec![],
                                learned_associations: vec![],
                                keyword_meta: Default::default(),
                                scope: Default::default(),
                                embedding: None,
                            },
                            storage: StoragePointers {
                                db_shard_id: None,
                                vector_index_ref: None,
                                object_store_path: Some(
                                    rel_path.to_string_lossy().replace('\\', "/"),
                                ),
                                compression_type: crate::types::container::CompressionType::None,
                            },
                            hints: TraversalHints::default(),
                            integrity: IntegrityData::default(),
                            file_context: None,
                            code_context: None,
                            text_context: None,
                            external_ref: None,
                        },
                    };
                    match zsei
                        .query(crate::types::zsei::ZSEIQuery::CreateContainer {
                            parent_id: JURISDICTION_ROOT_ID,
                            container,
                        })
                        .await
                    {
                        Ok(_) => registered += 1,
                        Err(e) => tracing::warn!(
                            scope = %scope,
                            error = %e,
                            "Failed to register jurisdiction container"
                        ),
                    }
                }
                tracing::info!(
                    "Jurisdiction store: {} new registrations ({} scopes already registered)",
                    registered,
                    already_registered.len()
                );
            }
        }

        // --- Wire real jurisdiction relationship edges (graph, not just a
        // flat list) --- Found live 2026-09-15: traversal.rs's 6 modes never
        // read Context.relationships (structural_traversal just fixed above
        // in the same pass to follow Relation edges), but nothing ever
        // POPULATED jurisdiction relationships either — every
        // JurisdictionRuleSet container created above starts with
        // `relationships: vec![]`. This wires the real structural fact that
        // a national ruleset is layered on top of (not a replacement for) a
        // broader baseline: every non-global scope gets a RelatedTo edge to
        // "global", and any EU member state additionally gets a RelatedTo
        // edge to "eu" (the EU baseline is itself layered on "global" the
        // same way). This is what makes jurisdiction an actual graphed meta
        // workspace instead of a flat list only connected by shared
        // keywords. Idempotent (skips a relation that already exists), runs
        // every boot so it self-heals for content added after this code
        // first ran.
        {
            use crate::types::ContainerID;
            use crate::types::container::JURISDICTION_ROOT_ID;

            let zsei = zsei_arc.write().await;
            if let Ok(Some(root)) = zsei.get_container(JURISDICTION_ROOT_ID).await {
                // GAP-C1 COMPLETION (2026-09-22): the registration-side
                // keyword derivation only fires for NEW registrations
                // ("0 new registrations" every boot), so all 41 existing
                // scope containers still carry the bare [scope,
                // "jurisdiction"] keywords and content<->jurisdiction
                // edge-mixing never fires for them. One-time enrichment,
                // idempotent by the thin-keywords condition: any scope
                // container whose keywords are still the bare pair gets
                // the real content keywords derived from its own rules
                // file (same derivation as registration). Containers that
                // already enriched (or were registered with derived
                // keywords) are untouched.
                {
                    let data_dir =
                        std::path::PathBuf::from(&config.general.data_dir);
                    let mut enriched = 0usize;
                    if let Ok(Some(root)) = zsei.get_container(JURISDICTION_ROOT_ID).await {
                        for child_id in &root.global_state.child_ids {
                            let child = match zsei.get_container(*child_id).await {
                                Ok(Some(c)) if c.local_state.metadata.container_type == crate::types::container::ContainerType::JurisdictionRuleSet => c,
                                _ => continue,
                            };
                            let kws: Vec<String> = child
                                .local_state
                                .context
                                .keywords
                                .clone();
                            if kws.len() > 2 {
                                continue; // already enriched (or genuinely rich)
                            }
                            let scope = match kws.first() {
                                Some(s) => s.clone(),
                                None => continue,
                            };
                            let rel = if scope == "global" {
                                std::path::PathBuf::from("jurisdiction/global.json")
                            } else {
                                std::path::PathBuf::from("jurisdiction/national")
                                    .join(format!("{}.json", scope))
                            };
                            let abs = if rel.is_absolute() {
                                rel.clone()
                            } else {
                                data_dir.join(&rel)
                            };
                            let Ok(rules_raw) = std::fs::read_to_string(&abs) else {
                                continue;
                            };
                            let Ok(parsed) =
                                serde_json::from_slice::<serde_json::Value>(rules_raw.as_bytes())
                            else {
                                continue;
                            };
                            let mut new_kws = kws.clone();
                            if let Some(rules) =
                                parsed.get("rules").and_then(|r| r.as_array())
                            {
                                for rule in rules {
                                    if let Some(cond) =
                                        rule.get("condition").and_then(|c| c.as_str())
                                    {
                                        for word in
                                            cond.split(|c: char| !c.is_alphanumeric())
                                        {
                                            let w = word.to_lowercase();
                                            if w.len() >= 4 && !new_kws.contains(&w) {
                                                new_kws.push(w);
                                            }
                                            if new_kws.len() >= 12 {
                                                break;
                                            }
                                        }
                                    }
                                    if new_kws.len() >= 12 {
                                        break;
                                    }
                                }
                            }
                            if new_kws.len() > kws.len() {
                                let mut new_context = child.local_state.context.clone();
                                new_context.keywords = new_kws;
                                match zsei
                                    .query(crate::types::zsei::ZSEIQuery::UpdateContainer {
                                        container_id: *child_id,
                                        updates: crate::types::zsei::ContainerUpdate {
                                            context: Some(new_context),
                                            ..Default::default()
                                        },
                                    })
                                    .await
                                {
                                    Ok(_) => enriched += 1,
                                    Err(e) => tracing::warn!(
                                        container_id = *child_id,
                                        error = %e,
                                        "Jurisdiction keyword enrichment failed"
                                    ),
                                }
                            }
                        }
                    }
                    if enriched > 0 {
                        tracing::info!(
                            "Jurisdiction keyword enrichment: {} scope containers gained real content keywords (GAP-C1)",
                            enriched
                        );
                    }
                }

                let mut scope_to_id: std::collections::HashMap<String, ContainerID> =
                    std::collections::HashMap::new();
                for child_id in &root.global_state.child_ids {
                    if let Some(child) = zsei.get_container(*child_id).await.ok().flatten().filter(|c| c.local_state.metadata.container_type == crate::types::container::ContainerType::JurisdictionRuleSet) {
                        if let Some(kw) = child.local_state.context.keywords.first() {
                            // CANONICAL resolution (found live 2026-09-20): the
                            // tree holds historical duplicate scope containers
                            // from pre-dedup-fix boots (root 7: 298 children,
                            // 67 unique names — up to 8 copies per scope).
                            // `insert` kept the LAST match = the newest
                            // duplicate every boot. First-occurrence-in-
                            // child_ids ALSO proved unstable (live: wired 27
                            // then 30 on consecutive boots — child_ids ORDER
                            // itself reshuffles across restarts), so the only
                            // order-independent canonical is the MINIMUM
                            // container id per scope: oldest creation, stable
                            // regardless of how child_ids come back.
                            scope_to_id
                                .entry(kw.clone())
                                .and_modify(|e| {
                                    if *child_id < *e {
                                        *e = *child_id;
                                    }
                                })
                                .or_insert(*child_id);
                        }
                    }
                }

                let global_id = scope_to_id.get("global").copied();
                let eu_id = scope_to_id.get("eu").copied();
                let scopes: Vec<(String, ContainerID)> =
                    scope_to_id.iter().map(|(s, id)| (s.clone(), *id)).collect();

                let mut wired = 0usize;
                for (scope, container_id) in scopes {
                    if scope.as_str() == "global" {
                        continue;
                    }
                    let container = match zsei.get_container(container_id).await {
                        Ok(Some(c)) => c,
                        _ => continue,
                    };

                    let mut relationships = container.local_state.context.relationships.clone();
                    let new_edges = compute_jurisdiction_edges_to_add(
                        &scope,
                        container_id,
                        &relationships,
                        global_id,
                        eu_id,
                    );
                    let changed = !new_edges.is_empty();
                    relationships.extend(new_edges);

                    if changed {
                        let mut new_context = container.local_state.context.clone();
                        new_context.relationships = relationships;
                        if let Err(e) = zsei
                            .query(crate::types::zsei::ZSEIQuery::UpdateContainer {
                                container_id,
                                updates: crate::types::zsei::ContainerUpdate {
                                    context: Some(new_context),
                                    ..Default::default()
                                },
                            })
                            .await
                        {
                            tracing::warn!(scope = %scope, error = %e, "Failed to wire jurisdiction relationship edge");
                        } else {
                            wired += 1;
                        }
                    }
                }
                if wired > 0 {
                    tracing::info!("Jurisdiction graph: wired {} relationship edges", wired);
                }
            }
        }

        // Wire ZSEI into ConsciousnessStore (so experiences persist to ZSEI)
        {
            if let Ok(mut store) = crate::consciousness::CONSCIOUSNESS_STORE.lock() {
                let consciousness_store: Arc<dyn crate::orchestrator::StoreAccess> =
                    Arc::new(crate::orchestrator::ZseiStoreAdapter { zsei: zsei_arc.clone() });
                store.set_store(consciousness_store);
                store.apply_config(&config.consciousness);
            }
        }

        // Initialize pipeline registry
        let pipeline_registry = pipeline::PipelineRegistry::new(&config.pipelines)?;

        // Give every spawned pipeline subprocess a real way to make its own
        // internal LLM calls (keyword/topic extraction, etc.) without any
        // host auth bypass: point at pipeline 9's own binary, which already
        // does complete standalone LLM dispatch (BitNet/OpenRouter) with no
        // host callback. A pipeline that needs this spawns this binary
        // itself, exactly like the orchestrator spawns pipelines — never via
        // the user-session-gated /pipeline/execute HTTP route. Command
        // inherits the full parent environment by default (no env_clear
        // anywhere in executor.rs), so setting this once here reaches every
        // spawned pipeline without touching invoke_pipeline itself.
        //
        // MUST run after PipelineRegistry::new() above, not before it —
        // confirmed live this session as a real bug: get_pipeline_info(9)
        // prefers the runtime registry (loaded from index.json, correctly
        // says category "general") but falls back to the compile-time
        // PIPELINE_INFO table (which labels pipeline 9 "core" — a stale
        // logical grouping that every OTHER caller of get_pipeline_info,
        // e.g. pipeline/executor.rs's get_builtin_info, only ever reads
        // AFTER this same registry init, so the mismatch was invisible until
        // this specific lookup ran too early and used the wrong category).
        // Left unset (never a guessed/fake path) if pipeline 9 isn't built
        // on this instance — callers must treat "not set" as "no real
        // executor available", same as today's stub fallback.
        // Same candidate search as the executor (workspace target/pipelines/release
        // first, then per-crate target dirs) so the boot check cannot disagree with
        // what execute_builtin will actually spawn (edit fork 2 / coordinator 2026-11-02).
        {
            let builtin_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pipelines");
            if let Some(found) = crate::pipeline::PipelineExecutor::find_builtin_binary(&builtin_root, 9) {
                // Never hand pipelines a prompt binary that predates the outbound clearance: their internal model calls (text modality
                // and every other modality spawn it directly) would bypass the jurisdiction hold.
                if crate::pipeline::PipelineExecutor::prompt_binary_has_clearance(&found) {
                    std::env::set_var("OZONE_PROMPT_PIPELINE_PATH", found);
                } else {
                    tracing::error!(
                        path = %found.display(),
                        "Pipeline 9 (prompt) binary PREDATES the jurisdiction outbound clearance — OZONE_PROMPT_PIPELINE_PATH left unset (modality-internal model calls are unavailable until it is rebuilt); a stale binary would send content outbound without asking the hold"
                    );
                }
            } else {
                tracing::warn!(
                    "Pipeline 9 (prompt) binary not found — OZONE_PROMPT_PIPELINE_PATH left \
                     unset; pipelines needing an internal LLM call will report unavailable"
                );
            }
        }

        // Initialize task manager
        let refinement_config = RefinementConfig {
            interval_secs: config.tasks.refinement_interval_secs,
            enabled: config.tasks.refinement_enabled,
            ..RefinementConfig::default()
        };
        let task_manager = task::TaskManager::new(TaskQueueConfig::default(), refinement_config)?;

        // Initialize auth system
        let auth = auth::AuthSystem::new(&config.auth)?;

        // Initialize integrity monitor
        // The monitor's snapshots live in the native history store (src/history), at the SAME root the file beacon and git-mcp use. The default
        // config path resolves to <OZONE_ZSEI_DATA_DIR>/history so an env override is honoured; an explicit operator path is kept as given.
        let mut integrity_cfg = config.integrity.clone();
        if integrity_cfg.rollback_path == "zsei_data/history" || integrity_cfg.rollback_path == "zsei_data/integrity/rollback" {
            integrity_cfg.rollback_path = history::default_root().to_string_lossy().into_owned();
        }
        let integrity = Arc::new(RwLock::new(integrity::IntegrityMonitor::new(
            &integrity_cfg,
        )?));
        // T-I4 call site — feed every container mutation's pre-write content
        // into the monitor's blake3-verified rollback layer (see
        // ZSEI::pre_write_snapshot). Until now create_snapshot had no caller
        // and the periodic check verified an empty version set.
        zsei_arc.write().await.set_integrity(integrity.clone());

        // Initialize network manager
        let mut network = network::NetworkManager::new(
            config.network.clone(),
            std::path::PathBuf::from(&config.general.data_dir),
        )
        .await?;
        network.initialize().await?;
        // Bootstrap peers (config `network.bootstrap_peers`): dialled once at start; a failure is logged per peer and never blocks startup.
        for addr in config.network.bootstrap_peers.clone() {
            match network.connect_peer(&addr).await {
                Ok(()) => tracing::info!(peer = %addr, "bootstrap peer dialled"),
                Err(e) => tracing::warn!(peer = %addr, error = %e, "bootstrap peer dial failed (startup continues; retry with /network/connect-peer)"),
            }
        }

        // Initialize consciousness if enabled in config
        let consciousness = if config.consciousness.enabled {
            tracing::info!("Consciousness system: ENABLED");
            Some(Arc::new(RwLock::new(
                consciousness::ConsciousnessSystem::new(),
            )))
        } else {
            tracing::info!("Consciousness system: DISABLED (enable in config.toml)");
            None
        };

        Ok(Self {
            config,
            zsei: zsei_arc.clone(),
            pipeline_registry: Arc::new(RwLock::new(pipeline_registry)),
            task_manager: Arc::new(RwLock::new(task_manager)),
            auth: Arc::new(RwLock::new(auth)),
            integrity: integrity.clone(),
            network: Arc::new(RwLock::new(network)),
            session: Arc::new(RwLock::new(None)),
            consciousness,
        })
    }

    /// Start the runtime (gRPC server for UI communication)
    pub async fn start(self) -> Result<(), OzoneError> {
        tracing::info!("Starting Ozone Studio runtime");

        // OpenRouter live catalog: context windows and the free/paid pool
        // come from it. Spawned, so start is not blocked; a failed fetch
        // falls back to the persisted copy, loudly (model_windows.rs).
        crate::context_budget::model_windows::spawn_catalog_refresh();

        // OpenRouter free-model quota: OpenRouter's own count of today's
        // free-model requests, polled and warned on (openrouter_quota.rs).
        // Metadata call only; spends none of the quota it reports.
        if let Ok(key) = std::env::var("OPENROUTER_API_KEY") {
            if !key.trim().is_empty() {
                crate::openrouter_quota::spawn_monitor(key.clone());
                // One-shot free-model probe (model_ledger.rs). DEFAULT ON (operator 2026-11-11; a host opts out with OZONE_PROBE_FREE_MODELS=off):
                // it calls every catalog free model once per boot and spends free-model quota.
                if crate::config::switch_on("OZONE_PROBE_FREE_MODELS") {
                    tracing::warn!("OZONE_PROBE_FREE_MODELS is on — free-model probe starts once the catalog is loaded");
                    tokio::spawn(crate::model_ledger::probe_free_models(key));
                }
            }
        }

        // Wrap self in Arc<RwLock<...>> for sharing with server handlers
        let runtime = Arc::new(RwLock::new(self));

        // Start integrity monitoring
        // DEADLOCK FIX (found live 2026-09-19): this used to be
        // `integrity.write().await.start_monitoring()` — the write guard is
        // a temporary held across the await, and start_monitoring loops
        // until stopped, so the monitor's OWN outer RwLock stayed
        // write-locked forever. The first ZSEI pre-write snapshot (T-I4,
        // takes integrity.read()) then blocked forever, hanging every
        // UpdateContainer and, through the link fan-out, every pipeline
        // execution behind the executor lock. start_monitoring only needs
        // &self (all state is interior Arc/RwLock), so take a READ guard;
        // nothing else ever takes the outer write lock.
        let integrity = runtime.read().await.integrity.clone();
        tokio::spawn(async move {
            if let Err(e) = integrity.read().await.start_monitoring().await {
                tracing::error!("Integrity monitoring failed: {}", e);
            }
        });

        // Start the real methodology meta-loop — previously TaskManager::
        // start_refinement_daemon existed as real code but had zero callers
        // anywhere, so it never ran once; that daemon's own sub-tasks were
        // also stubs (log-only "consider splitting", no actual gap
        // detection or methodology creation). This is a separate loop
        // (src/orchestrator/meta_loop.rs) because drafting a genuine new
        // methodology needs a real LLM call, which TaskManager has no way
        // to make (it only holds ZSEI access) — PromptOrchestrator's own
        // executor/store adapters do. Respects the same RefinementConfig
        // (enabled/interval_secs) the dormant daemon uses.
        {
            // CALL-INDEX COVERAGE (2026-11-02 audit): the background loops
            // (amt re-expansion, meta, I-Loop, assistant) used the bare registry
            // adapter, so their model calls left no capture/call_spans.jsonl row.
            // Same decorator the walk uses; shape-only, rows durable (durable_write).
            let executor_adapter: Arc<dyn crate::orchestrator::PipelineExecutor> =
                Arc::new(crate::orchestrator::instrumented::InstrumentedExecutor::new(Arc::new(
                    crate::orchestrator::RegistryExecutorAdapter {
                        registry: runtime.read().await.pipeline_registry.clone(),
                    },
                )));
            let store_adapter: Arc<dyn crate::orchestrator::StoreAccess> =
                Arc::new(crate::orchestrator::ZseiStoreAdapter {
                    zsei: runtime.read().await.zsei.clone(),
                });
            let refinement_config = runtime
                .read()
                .await
                .task_manager
                .read()
                .await
                .refinement_config()
                .clone();
            // Both background loops are genuinely detached meta work (not
            // live request-answering — see the explicit distinction made
            // elsewhere this session for why stage_3_blueprint_assignment
            // does NOT use meta_fallback), so they use config.models.
            // meta_fallback (local+free by default) rather than the
            // user-facing fallback chain, and need the real model list to
            // resolve identifiers against.
            let available_models = runtime.read().await.config.models.available_models.clone();
            let meta_fallback = runtime.read().await.config.models.meta_fallback.clone();
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::orchestrator::meta_loop::run_methodology_meta_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
                refinement_config.clone(),
                available_models.clone(),
                meta_fallback.clone(),
                runtime.read().await.task_manager.clone(),
            )));

            // SYSTEM CALL GRAPHS (2026-11-11): the walk / loops / routes call graphs become graph containers at boot (idempotent: existing
            // containers are kept, a changed asset refreshes the body in place). Boot is never blocked, but a failure is NOT dropped (no skip,
            // operator 2026-11-11): the pass is RETRIED (5 s doubling, held at 60 s) until every graph is ensured and the asset is found.
            {
                let cg_store = store_adapter.clone();
                tokio::spawn(async move {
                    let mut delay = 5u64;
                    loop {
                        let report = crate::orchestrator::call_graph::ensure_system_call_graphs(&cg_store).await;
                        if report.failed.is_empty() && !report.asset_missing {
                            break;
                        }
                        tracing::warn!(failed = ?report.failed, asset_missing = report.asset_missing, retry_in_s = delay, "call graphs: not fully ensured — retrying until it is");
                        tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
                        delay = (delay * 2).min(60);
                    }
                });
            }

            // GRAPH ON LINK (2026-11-11): the full graph creation process (modality Analyze → CreateGraph → entries) runs by itself when a file is
            // linked, a linked file changes, and once at workspace load — as `wo_graph` work-order tasks. ON unless OZONE_GRAPH_ON_LINK=off.
            crate::orchestrator::graph_on_link::spawn(
                store_adapter.clone(),
                executor_adapter.clone(),
                runtime.read().await.task_manager.clone(),
                runtime.read().await.config.pipelines.clone(),
            );

            // KEYWORD PROGRAM ACTORS (2026-11-08): housekeeping (rollup + typed-scope backfill + CONTINUOUS training) and settlement run as their
            // own actors, off the meta pass that settlement used to starve for hours (orchestrator/keyword_loops.rs).
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::orchestrator::keyword_loops::run_keyword_housekeeping_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
            )));
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::orchestrator::keyword_loops::run_keyword_settlement_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
                available_models.clone(),
                meta_fallback.clone(),
            )));

            // Real AMT re-expansion loop (orchestrator/amt_loop.rs) — same
            // shape as the methodology meta-loop above, same
            // executor/store contracts, same RefinementConfig. Reviews
            // real re-expansion candidates recorded live by
            // amt.rs::record_amt_reexpansion_candidate whenever a
            // project-anchored AMT still has an unverified node.
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::keyword_program::with_origin(crate::keyword_program::Origin::actor("amt-loop"), crate::orchestrator::amt_loop::run_amt_reexpansion_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
                refinement_config,
                available_models,
                meta_fallback,
                runtime.read().await.task_manager.clone(),
            ))));

            // GRAPH RIPPLE → AMT SYNC (task 43 groundwork): graph writes in
            // a project's scope convert into AMT re-expansion candidates and
            // wake the loop above instantly — the AMT stays context-aligned
            // with the living graph instead of waiting for the interval.
            crate::orchestrator::amt_loop::spawn_graph_ripple_sync(
                store_adapter.clone(),
                format!(
                    "{}/amt_reexpansion_candidates.json",
                    std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())
                ),
            );

            // RIPPLE ACTORS (docs/ACTING_LOOP_GUIDE.md §6 step 4): the real
            // "what acts on a security finding / a coordination note / a
            // failed task" answer — subscribes the SAME GraphEventHub the
            // graph-ripple sync above does, and a real match wakes the
            // SAME amt_loop consumption (unchanged, still the only real
            // cost center). Same store_adapter/task_manager clones, same
            // boot-spawn convention as everything else in this block.
            crate::orchestrator::actors::spawn_ripple_actor_dispatch(
                store_adapter.clone(),
                runtime.read().await.task_manager.clone(),
                std::sync::Arc::new(crate::orchestrator::actors::ActorRegistry::new()),
            );

            // META RIPPLE DISPATCHER (2026-11-04): one subscriber to the ripple; a meta event (a real
            // finding, a task transition, a new experience, a methodology gap) wakes the I-Loop, the
            // methodology meta-loop, the assistant and the AMT loop — they are event-driven, not timers.
            crate::orchestrator::ripple_class::spawn_meta_ripple_dispatcher();

            // CALL REVIEW (2026-12-31): an in-process tool call whose content no review has covered is reviewed like `/mcp/call`, before any loop or walk can make one
            crate::mcp::install_call_review(crate::grpc::in_process_call_review(runtime.clone()));

            // POST-CALL HOOK (2026-11-04): the orchestrator's in-process MCP calls (provider steps, tool routing, actors) now leave the same trail as
            // `/mcp/call`: the S13 `tool_calls.jsonl` capture row (success AND failure) and the persisted `graph` block with `called_from` provenance.
            {
                let zsei_h = runtime.read().await.zsei.clone();
                let data_dir_h = runtime.read().await.config.general.data_dir.clone();
                crate::mcp::install_post_call_hook(std::sync::Arc::new(
                    move |tool: String, agent: String, ctx: Option<serde_json::Value>, success: bool, error: Option<String>, output: Option<serde_json::Value>| {
                        let zsei = zsei_h.clone();
                        let data_dir = data_dir_h.clone();
                        Box::pin(async move {
                            let mut from = crate::mcp_graph::CalledFrom::from_context(&tool, "orchestrator", ctx.as_ref());
                            if from.provider.is_none() {
                                from.provider = crate::orchestrator::tool_binding::provider_of_tool(&tool).await;
                            }
                            // S13 capture row (parity with /mcp/call)
                            {
                                let dir = std::path::PathBuf::from(&data_dir).join("model_calls");
                                let row = serde_json::json!({
                                    "ts": chrono::Utc::now().to_rfc3339(),
                                    "tool": tool, "agent": agent, "success": success, "error": error.clone().unwrap_or_default(),
                                    "transport": "call_global",
                                    "called_from": { "provider": from.provider, "site": from.site, "task_id": from.task_id, "step_index": from.step_index, "rule_refs": from.rule_refs },
                                });
                                // Durable (creates the directory; retried in order until written).
                                crate::durable_write::append_json(dir.join("tool_calls.jsonl"), &row);
                            }
                            if let (true, Some(out)) = (success, output.as_ref()) {
                                let ws = ctx.as_ref().and_then(|c| c.get("workspace_id")).and_then(|v| v.as_u64());
                                let proj = ctx.as_ref().and_then(|c| c.get("project_id")).and_then(|v| v.as_u64());
                                let z = zsei.read().await;
                                let _ = crate::mcp_graph::persist_from_output_called(&z, &data_dir, &tool, &agent, out, ws, proj, &from).await;
                            }
                        }) as std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>
                    },
                ));
            }

            // I-LOOP (docs/ACTING_LOOP_GUIDE.md §5/§6 step 6): the real
            // self-reflection cycle — registered as metadata since early
            // in this project (pipeline_id 44) but never implemented until
            // now. Long, budget-safe interval (clamped floor, see
            // i_loop.rs's own doc comment for why the documented 60s
            // default is never honored literally).
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::orchestrator::i_loop::run_i_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
                runtime.read().await.config.consciousness.enabled,
                runtime.read().await.config.consciousness.i_loop_interval_ms,
                // available_models/meta_fallback were moved (not cloned)
                // into the amt_loop spawn above — re-derive fresh copies
                // from config rather than reusing those now-moved bindings.
                runtime.read().await.config.models.available_models.clone(),
                runtime.read().await.config.models.meta_fallback.clone(),
            )));

            // PERSONAL ASSISTANT (docs/PERSONAL_ASSISTANT_GUIDE.md §4):
            // the consciousness's operator-facing voice — watches the
            // ORDER (overdue/stalled/paused/meetings/cascades) with a
            // FREE local filter, ONE batched pipeline-9 digest only when
            // something fires. Same consciousness.enabled gate as the
            // I-Loop (there are not two self-awareness toggles), same
            // 1800s budget-safety floor, woken instantly by real task
            // ripples via emit_task_ripple → notify_wake. The derived
            // /assistant/feed route works regardless of this gate.
            tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::consciousness::assistant::run_assistant_loop(
                executor_adapter.clone(),
                store_adapter.clone(),
                runtime.read().await.task_manager.clone(),
                runtime.read().await.config.consciousness.enabled,
                runtime.read().await.config.consciousness.assistant_interval_ms,
                runtime.read().await.config.models.available_models.clone(),
                runtime.read().await.config.models.meta_fallback.clone(),
            )));

            // VOICE LOOP (2026-11-17): the consciousness speaks its OWN responses (assistant check-ups, I-Loop reflections) through the Voice Box;
            // the voice is chosen per response by the zero-shot call site `voice_profile_select` over the VoiceProfile graph. Off unless
            // `[voice] consciousness_speech = "local"`.
            {
                let (vmode, vgap) = {
                    let rt = runtime.read().await;
                    (rt.config.voice.consciousness_speech.clone(), rt.config.voice.consciousness_gap_secs)
                };
                tokio::spawn(crate::pipeline::gate::with_priority(crate::pipeline::gate::CallPriority::Loop, crate::consciousness::voice_loop::run_voice_loop(
                    executor_adapter.clone(),
                    store_adapter.clone(),
                    vmode,
                    vgap,
                    runtime.read().await.config.models.available_models.clone(),
                    runtime.read().await.config.models.meta_fallback.clone(),
                )));
            }

            // PER-STEP JURISDICTION GATE (2026-11-02): tool_routing's process-global
            // step gate was never installed, so per-step tool calls relied only on
            // the stage-0/8b passes. Install it from the SAME rule loader the other
            // gates use, then refresh periodically so rule syncs take effect
            // without a restart. Honest fallback if no rules load: gate stays
            // uninstalled and tool_routing logs that it is (not silently open).
            {
                let sg_store: Arc<dyn crate::orchestrator::StoreAccess> =
                    Arc::new(crate::orchestrator::ZseiStoreAdapter {
                        zsei: runtime.read().await.zsei.clone(),
                    });
                let sg_region = {
                    let rt = runtime.read().await;
                    if rt.config.jurisdiction.enabled {
                        rt.config.jurisdiction.instance_region.clone()
                    } else {
                        None
                    }
                };
                // The per-jurisdiction requirements resolver (jurisdiction/requirements.rs) reads the same instance region the gates do.
                crate::orchestrator::jurisdiction::requirements::set_instance_region(sg_region.clone());
                // The jurisdiction review's zero-shot call site may use its own model (e.g. the agent as an MCP/subscription model).
                {
                    let rt = runtime.read().await;
                    crate::orchestrator::decision_review::set_call_site_models(crate::orchestrator::decision_review::resolve_call_site_models(
                        &rt.config.models.available_models,
                        &rt.config.models.call_sites,
                        rt.config.jurisdiction.review_model.as_deref(),
                    ));
                }
                // G9 (jurisdiction phase 2): the gates are installed SYNCHRONOUSLY here, before anything is served, from the compiled Global
                // set (the unconditional layer) — never an uninstalled window. The loaded rules replace the snapshot as soon as the store can
                // answer, and the snapshot is rebuilt on every rule / policy change (`jurisdiction::notify_rules_changed`), not only on the
                // 10-minute timer (which stays as the backstop).
                {
                    let boot_rules = crate::orchestrator::jurisdiction::compiled_global_fallback_rules();
                    crate::mcp::set_call_gate(Some(crate::orchestrator::jurisdiction::build_step_gate(boot_rules.clone())));
                    crate::orchestrator::jurisdiction::install_step_gate(boot_rules);
                }
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    let mut last_fp: Option<String> = None;
                    loop {
                        let (rules, source) =
                            crate::orchestrator::jurisdiction::load_rules_from_store(&sg_store, sg_region.as_deref()).await;
                        if rules.is_empty() {
                            tracing::warn!("step gate: no jurisdiction rules loaded from the store — the compiled Global set stays installed");
                        } else {
                            tracing::info!("step gate: installed with {} rules (source {})", rules.len(), source);
                            // a law of this instance changed while it runs: the meta loops and the consciousness are told (2026-12-31)
                            let fp = crate::orchestrator::jurisdiction::policy::rules_fingerprint(&rules);
                            if last_fp.as_ref().map_or(false, |l| *l != fp) {
                                crate::orchestrator::ripple_class::emit_finding("LegalChange");
                            }
                            last_fp = Some(fp);
                            // Same snapshot gates in-process MCP calls (mcp::call_global).
                            crate::mcp::set_call_gate(Some(crate::orchestrator::jurisdiction::build_step_gate(rules.clone())));
                            crate::orchestrator::jurisdiction::install_step_gate(rules);
                        }
                        tokio::select! {
                            _ = tokio::time::sleep(std::time::Duration::from_secs(600)) => {}
                            _ = crate::orchestrator::jurisdiction::rules_changed().notified() => {
                                tracing::info!("step gate: rule or policy change — rebuilding the snapshot now");
                            }
                        }
                    }
                });
            }

            // AWAITING DRIVER (2026-11-02 doctrine): consciousness/meta gates are
            // decided ONLY by meta — when it cannot judge, the walk parks as an
            // awaiting item (durable, restart-safe). This tick (a) wakes every
            // walk whose backoff elapsed so it re-asks meta, and (b) applies
            // resolved items' resume requests by flipping the parked task
            // awaiting -> running. No model call here; no human involved.
            {
                let aw_task_manager = runtime.read().await.task_manager.clone();
                let aw_data_dir = runtime.read().await.config.general.data_dir.clone();
                let aw_store = store_adapter.clone();
                tokio::spawn(async move {
                    // BOOT CLEANUP: a meta/consciousness gate item belongs to a walk that lived
                    // in the previous process; that walk is gone and is not resumable. Cancel
                    // such items (loudly) instead of leaving phantom "awaiting" rows.
                    // jurisdiction_confirm items are operator-held reviews and stay.
                    for item in crate::orchestrator::awaiting::pending_actions(&aw_data_dir) {
                        if !crate::orchestrator::awaiting::waits_on_a_person(&item.kind) {
                            tracing::warn!(await_id = %item.await_id, kind = %item.kind, "boot: awaiting item's walk did not survive the restart — cancelled (resubmit the prompt)");
                            crate::orchestrator::awaiting::mark_cancelled(
                                &aw_data_dir,
                                &item.await_id,
                                "host restarted while awaiting; the in-flight walk was not resumable",
                            );
                        }
                    }
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                        let _woken = crate::orchestrator::meta_loop::drain_awaiting_once(&aw_data_dir);
                        // a walk waiting inside a gate says so on its task (the window), before anything is surfaced beside it
                        let _mirrored = crate::orchestrator::meta_loop::mirror_gate_waits_once(&aw_data_dir, &aw_task_manager).await;
                        // 2026-12-31: a jurisdiction hold is a real finding the meta loops and the assistant hear (once), with an order item when a person must clear it
                        let _surfaced = crate::orchestrator::meta_loop::surface_held_items_once(&aw_data_dir, &aw_task_manager).await;
                        // every judged jurisdiction review becomes a node of the jurisdiction space, kept indefinitely (jurisdiction/decisions.rs)
                        // and the consciousness reviews the new ones
                        let graphed = crate::orchestrator::jurisdiction::decisions::graph_once(&*aw_store, &aw_data_dir).await;
                        let _insight = crate::consciousness::review::review_jurisdiction_decisions(&aw_store, &graphed).await;
                        for item in crate::orchestrator::awaiting::take_resume_requests(&aw_data_dir) {
                            let tid = item.task_id.as_deref().and_then(|t| t.parse::<u64>().ok());
                            if let Some(tid) = tid {
                                let tm = aw_task_manager.read().await;
                                // false = task not parked (already running/finished): still mark applied.
                                let _ = tm.resume_awaiting(&tid).await;
                            }
                            crate::orchestrator::awaiting::mark_applied(&aw_data_dir, &item.await_id);
                        }
                    }
                });
            }

            // FILE BEACON (docs/guides/file-beacon-design.md): real
            // external file-change -> live-graph ripple for registered
            // FileReference containers. Same store_adapter, same
            // boot-spawn convention as the two loops above.
            // LINK-PASS RESUME (2026-11-12): a background stage-13 link pass interrupted by a restart is journaled; re-run it now.
            {
                let (lp_store, lp_tm) = (store_adapter.clone(), runtime.read().await.task_manager.clone());
                tokio::spawn(async move { crate::orchestrator::resume_link_passes(lp_store, lp_tm).await });
            }
            crate::file_beacon::spawn(store_adapter);

            // SENSOR TICK (actors.rs): the actors' eyes — every 15 min one
            // read-only security posture tool runs through call_global and
            // mirrors as a real tool_call event. Honest no-op when the tool
            // isn't registered; failures are mirrored as data.
            crate::orchestrator::actors::spawn_sensor_tick(
                runtime.read().await.zsei.clone(),
                runtime.read().await.config.general.data_dir.clone(),
            );

            // PEER SYNC REVIEW (network/mod.rs): drain envelopes received
            // from PAIRED peers into real finding containers (bookkeeping
            // only — no model calls, no content replication). This is the
            // receive-side acting wire: a paired peer's signal becomes work.
            if runtime.read().await.config.network.enable_p2p {
                crate::network::spawn_peer_sync_review(
                    runtime.read().await.zsei.clone(),
                    runtime.read().await.config.general.data_dir.clone(),
                );

            }

            // APPROVAL-GATED TASK EXECUTOR: queued tasks never executed —
            // deliberately (an un-gated executor is an unattended action
            // path). Opt-in via OZONE_AUTO_EXECUTE_TASKS=1: one queued
            // prompt task per pass runs the FULL gated walk (jurisdiction,
            // consciousness, steps — every gate a chat request passes).
            // Non-prompt queued tasks stay records: no un-gated action path.
            if crate::config::switch_on("OZONE_AUTO_EXECUTE_TASKS") {
                tracing::info!(
                    "Task executor ENABLED (OZONE_AUTO_EXECUTE_TASKS is on by default since 2026-11-11): queued prompt tasks run through the full gated walk, one per pass"
                );
                let executor_runtime = runtime.clone();
                tokio::spawn(async move {
                    let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
                    loop {
                        tick.tick().await;
                        // RESOURCE GATE (2026-10-26 — the two silent-death
                        // walks): a full walk fans out lane subprocesses; on
                        // this box that spiked past the memory envelope and
                        // the kernel/oomd killed the host silently. No walk
                        // launches unless MemAvailable clears the floor
                        // (OZONE_MIN_AVAIL_MB, default 1536). Skips are loud.
                        let avail_mb = mem_available_mb();
                        let floor: u64 = std::env::var("OZONE_MIN_AVAIL_MB")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1536);
                        if avail_mb < floor {
                            tracing::warn!(
                                avail_mb,
                                floor,
                                "task executor: memory gate CLOSED — walk skipped this tick (the silent-death guard)"
                            );
                            continue;
                        }
                        // T7 / S6 (2026-12-01): an `amt-loop` task is the LIFECYCLE RECORD of a re-expansion the AMT loop runs inline
                        // (amt_loop.rs: enqueue → try_reexpand_one → complete/fail). Walking it here ran the same work a second time as a
                        // full walk, which built a NEW AMT, which appended a new "InitialBuild" candidate, which registered a new task:
                        // a self-feeding loop (AMT 54050 was built from AMT 53962's own label). The executor takes the first queued task
                        // that is a real prompt and never walks an amt-loop record.
                        let queued = {
                            let rt = executor_runtime.read().await;
                            let tm = rt.task_manager.read().await;
                            tm.list_tasks(Some("queued"), None, usize::MAX, 0).await
                        };
                        // 2026-12-31: which queued tasks are prompts to run (never an operator's order item, a calendar record or a walk's own task): task::executor_may_run
                        let Some(task) = queued.into_iter().find(crate::task::executor_may_run) else {
                            continue;
                        };
                        let Some(inputs) = task.inputs.as_ref() else {
                            continue;
                        };
                        let Some(prompt) = inputs.get("prompt").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let mut data = std::collections::HashMap::new();
                        data.insert(
                            "prompt".to_string(),
                            crate::types::Value::String(prompt.to_string()),
                        );
                        if let Some(pid) = task.project_id {
                            data.insert(
                                "project_id".to_string(),
                                crate::types::Value::Int(pid as i64),
                            );
                        }
                        let pipeline_input = crate::types::pipeline::PipelineInput {
                            data,
                            context: std::default::Default::default(),
                        };
                        let task_id = task.task_id;
                        let user_id = task.user_id;
                        let device_id = task.device_id;
                        tracing::info!(
                            task = task_id,
                            "task executor: running queued prompt task through the full gated walk"
                        );
                        // Guard dropped before the walk (see prepare_orchestration).
                        let prepared = {
                            executor_runtime
                                .read()
                                .await
                                .prepare_orchestration(pipeline_input, user_id, device_id)
                                .await
                        };
                        let outcome = match prepared {
                            Ok((orchestrator, request)) => Ok(OzoneRuntime::output_from_response(
                                orchestrator.orchestrate(request).await,
                            )),
                            Err(e) => Err(e),
                        };
                        // Link the queued record to the real outcome — the
                        // walk itself is Result-typed: an Err IS the failure
                        // outcome (recorded honestly, never unwrapped).
                        let (success, orch_task, err_text) = match outcome {
                            Ok(o) => (o.success, o.task_id, o.error),
                            Err(e) => (false, None, Some(e.to_string())),
                        };
                        let rt = executor_runtime.read().await;
                        let tm = rt.task_manager.read().await;
                        // 2026-12-31: `.await` was missing, so the record was never completed and the same to-do was walked again on every pass (one stress-test
                        // item: 18 times). The queued record is done once its walk has run; the walk's own task carries the outcome (completed, paused, failed).
                        if let Err(e) = tm.complete_task(
                            task_id,
                            Some(serde_json::json!({
                                "executed_via": "auto-task-executor",
                                "orchestration_task_id": orch_task,
                                "success": success,
                                "error": err_text,
                            })),
                            0,
                        )
                        .await
                        {
                            tracing::warn!(task = task_id, error = %e, "task executor: the queued record could not be completed");
                        }
                    }
                });
            } else {
                tracing::info!(
                    "Task executor disabled (OZONE_AUTO_EXECUTE_TASKS=off on this host) — queued tasks remain records"
                );
            }

            // P2P MARKETPLACE (operator 2026-11-10: NOTIFY AND GATE; nothing syncs automatically). Two explicit opt-in switches
            // (`auto_broadcast_sync = true` is a deprecated alias that turns on both):
            //   marketplace_publish       — spawn_network_hook_bridge turns real creation events of the ALLOWED kinds (methodology, jurisdiction
            //                               rule set, pipeline — never blueprints, tool-result nodes or user data) into MANIFESTS on this instance's
            //                               listing and ONE push notification per batch; the exchange SERVES the listing and chunked fetches of items
            //                               WE published.
            //   marketplace_accept_offers — the exchange PULLS peers' listings, the review loop gives an ADVISORY recommendation per offer, and the
            //                               import loop downloads ONLY offers the operator decided `download` on.
            let (publish_on, accept_on) = {
                let rt = runtime.read().await;
                (rt.config.network.publish_enabled(), rt.config.network.accept_offers_enabled())
            };
            if publish_on || accept_on {
                tracing::info!(publish = publish_on, accept_offers = accept_on, "P2P marketplace: ENABLED (nothing is downloaded, applied or synced automatically)");
                let bridge_store: Arc<dyn crate::orchestrator::StoreAccess> =
                    Arc::new(crate::orchestrator::ZseiStoreAdapter { zsei: runtime.read().await.zsei.clone() });
                if publish_on {
                    crate::orchestrator::amt_loop::spawn_network_hook_bridge(
                        crate::graph_events::GraphEventHub::global(),
                        runtime.read().await.network.clone(),
                        bridge_store.clone(),
                    );
                }
                // the data dir the marketplace files live in: the NETWORK's own (`config.general.data_dir`) — the swarm writes the inbox, the listing and
                // `paired_peers.json` there, and the marketplace HTTP handlers read it from the same config value, so the exchange / review / import
                // loops must too (an `OZONE_ZSEI_DATA_DIR` override that differed would make them read a different, empty inbox)
                let exchange_dir = runtime.read().await.config.general.data_dir.clone();
                // the exchange between CONNECTED peers (manifests and approved fetches only, never anything else): serve = publish side, pull = accept side
                crate::network::spawn_marketplace_exchange(runtime.read().await.network.clone(), exchange_dir.clone(), publish_on, accept_on);
                if accept_on {
                    // the zero-shot half of the gate: an ADVISORY recommendation per offer (download / ignore / review) — the operator's decision acts
                    crate::orchestrator::offer_review::spawn_offer_review_loop(executor_adapter.clone(), bridge_store.clone(), exchange_dir.clone());
                    // the download half: only offers the operator decided `download` on; methodologies imported, jurisdiction files staged, tools approval-only
                    crate::orchestrator::peer_import::spawn_peer_import_loop(runtime.read().await.network.clone(), bridge_store, exchange_dir);
                }
                // (the old periodic batch driver is gone: nothing feeds the Normal-priority per-peer queue any more — announcements are a single
                // marketplace publish, see network::NetworkManager::on_items_announced)
            } else {
                tracing::info!("P2P marketplace: disabled (marketplace_publish / marketplace_accept_offers / auto_broadcast_sync all false — turned off in this host's config; the code default is ON) — nothing is published or pulled");
            }
        }

        // Start gRPC server. Ctrl+C or SIGTERM first drains the ZSEI
        // local-state write queue: those JSON writes are queued in memory and
        // would be lost if the process simply exited. A drain failure is
        // returned, so the process exits with an error instead of silently.
        let shutdown = async {
            let ctrl_c = tokio::signal::ctrl_c();
            #[cfg(unix)]
            {
                match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                    Ok(mut term) => {
                        tokio::select! {
                            _ = ctrl_c => {}
                            _ = term.recv() => {}
                        }
                    }
                    Err(_) => {
                        let _ = ctrl_c.await;
                    }
                }
            }
            #[cfg(not(unix))]
            {
                let _ = ctrl_c.await;
            }
        };
        tokio::select! {
            served = grpc::start_server(runtime) => served?,
            _ = shutdown => {
                tracing::info!("Shutdown signal received: draining ZSEI local-state writes");
                // The ZSEI drain's error is held until the durable queue has ALSO been drained: a `?` here used to return before the
                // durable drain ran at all (a timeout or a failed write in one queue starved the other).
                let zsei_drain = zsei::drain_local_writes(std::time::Duration::from_secs(60));
                // Drain the durable bookkeeping queue too (src/durable_write.rs): rows whose write is still being retried are written
                // now if the disk allows. Run on a blocking thread (it waits on a std Condvar for up to 30 s). What is still pending is
                // named: it is kept in the on-disk journal and replayed at the next boot (when the journal itself is writable).
                let left = match tokio::task::spawn_blocking(|| durable_write::flush_for(std::time::Duration::from_secs(30))).await {
                    Ok(n) => n,
                    Err(e) => {
                        tracing::error!(error = %e, "shutdown: the durable-write drain task failed");
                        durable_write::pending()
                    }
                };
                if left > 0 {
                    tracing::error!(pending = left, "shutdown: durable writes still pending (the disk refused them) — they stay in the durable-write journal and replay at the next boot (memory-only, i.e. lost, only if the journal itself could not be written: see GET /durable_writes)");
                }
                zsei_drain?;
            }
        }

        Ok(())
    }

    /// Authenticate a user
    pub async fn authenticate(
        &self,
        public_key: &[u8],
        signature: &[u8],
    ) -> Result<types::auth::Session, OzoneError> {
        // KEY APPROVAL (operator 2026-11-12): on a strict host whose setup is complete, an unknown key does not enrol itself — it is recorded
        // PENDING and refused until the operator approves it (src/auth key registry). First run / non-strict hosts keep auto-enrolling.
        let require_approval = config::switch_on("OZONE_REQUIRE_SESSION")
            && self.config.general.setup_complete
            && self.config.general.user_setup_complete;
        let session = self
            .auth
            .write()
            .await
            .authenticate_gated(public_key, signature, require_approval)
            .await?;
        *self.session.write().await = Some(session.clone());
        Ok(session)
    }

    /// Execute a pipeline
    pub async fn execute_pipeline(
        &self,
        pipeline_id: PipelineID,
        input: types::pipeline::PipelineInput,
    ) -> Result<types::pipeline::PipelineOutput, OzoneError> {
        // Ensure user is authenticated
        let session = self.session.read().await;
        let _session = session
            .as_ref()
            .ok_or_else(|| OzoneError::AuthError("Not authenticated".into()))?;

        // Execute pipeline — under the ENTRY GATE (gated-entry decorator,
        // finalized design review 2026-10-23): external dispatches get a
        // trace root (or a joined child when re-entering from a walk, e.g.
        // file_link over HTTP) and one external-pipeline span row; the
        // dispatch itself is unchanged.
        let registry = self.pipeline_registry.read().await;
        crate::orchestrator::entry_gate::gated(pipeline_id, registry.execute(pipeline_id, input, None))
            .await
    }

    /// Query ZSEI
    pub async fn query_zsei(
        &self,
        query: types::zsei::ZSEIQuery,
    ) -> Result<types::zsei::ZSEIQueryResult, OzoneError> {
        self.zsei.read().await.query(query).await
    }

    /// Check if consciousness is enabled
    pub fn is_consciousness_enabled(&self) -> bool {
        self.consciousness.is_some()
    }

    /// Run the full 14-stage AMT orchestration flow.
    /// This is the ONLY entry point for prompt-driven task execution.
    /// Everything `orchestrate` needs, built under the caller's runtime guard so the walk itself
    /// can run WITHOUT that guard. A walk used to hold the runtime read lock for its whole duration
    /// (minutes): any request needing the write lock queued behind it and — the lock being
    /// write-preferring — every later reader (even /health) queued behind THAT writer, so the host
    /// appeared hung (reproduced in the 2026-11-03 E2E; killing the queued writer freed it).
    pub async fn prepare_orchestration(
        &self,
        input: crate::types::pipeline::PipelineInput,
        user_id: u64,
        device_id: u64,
    ) -> OzoneResult<(crate::orchestrator::PromptOrchestrator, crate::orchestrator::OrchestrationRequest)> {
        let prompt = input
            .data
            .get("prompt")
            .and_then(|v| {
                if let crate::types::Value::String(s) = v {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();

        if prompt.trim().is_empty() {
            return Err(OzoneError::ValidationError("Prompt cannot be empty".into()));
        }

        let project_id = input.data.get("project_id").and_then(|v| {
            if let crate::types::Value::Int(i) = v {
                Some(*i as u64)
            } else {
                None
            }
        });

        let workspace_id = input.data.get("workspace_id").and_then(|v| {
            if let crate::types::Value::Int(i) = v {
                Some(*i as u64)
            } else {
                None
            }
        });

        let token_budget = input
            .data
            .get("token_budget")
            .and_then(|v| {
                if let crate::types::Value::Int(i) = v {
                    Some(*i as u32)
                } else {
                    None
                }
            })
            .unwrap_or(100_000);

        // SERVER POLICY (gate-semantics bundle, 2026-10-23): the stage-8
        // gate is the SERVER's decision, not the caller's — any request
        // used to be able to disable it with a field (and the chat hook
        // hardcoded it off). The configured `[consciousness].enabled` wins;
        // the request field is accepted for wire compatibility and ignored.
        let consciousness_enabled = self.config.consciousness.enabled;

        // The orchestrator owns task creation (Stage: Task Creation) —
        // no pre-enqueue here. Adapters wire the orchestrator's abstract
        // contracts to the concrete pipeline registry and ZSEI store.
        let attached_files: Vec<crate::orchestrator::AttachedFileSpec> = input
            .data
            .get("attached_files")
            .and_then(|v| serde_json::to_value(v).ok())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        let model_config = input
            .data
            .get("model_config")
            .and_then(|v| serde_json::to_value(v).ok())
            .and_then(|v| serde_json::from_value(v).ok());

        let walk_chain = self.config.models.walk_chain_for(workspace_id).clone();
        let request = crate::orchestrator::OrchestrationRequest {
            prompt: prompt.clone(),
            project_id,
            workspace_id,
            user_id,
            device_id,
            consciousness_enabled,
            token_budget: Some(token_budget),
            model_config,
            attached_files,
            processing_path: Default::default(),
            executor_model: Default::default(),
            voice_input: None,
            available_models: self.config.models.available_models.clone(),
            fallback_order: walk_chain.order,
            fallback_free_only: walk_chain.free_only,
            // system-created tasks stamp `source` (amt-loop, sensor-tick …); a user/UI request never does
            internal_source: input.data.get("source").and_then(|v| if let crate::types::Value::String(s) = v { Some(s.trim().to_string()) } else { None }).filter(|s| !s.is_empty()),
            meta_fallback_order: self.config.models.meta_fallback.order.clone(),
            meta_fallback_free_only: self.config.models.meta_fallback.free_only,
            allow_paid_models: self.config.models.allow_paid_models,
            allow_subscription_models: self.config.models.allow_subscription_models,
            // The primary attempt runs config's api_model when the call carries no
            // per-call override; the walk uses it to avoid re-requesting that model.
            primary_default_model: if self.config.models.model_type == "api" {
                self.config.models.api_model.clone()
            } else {
                None
            },
        };

        let base_executor_adapter = Arc::new(crate::orchestrator::RegistryExecutorAdapter {
            registry: self.pipeline_registry.clone(),
        });
        // WIRE-BEFORE-DROP (docs/TOP_DOWN_REVIEW_GUIDE.md §3.3): pipeline 39
        // is intercepted at the executor layer — jurisdiction's confirmation
        // reviews and the stage-8 consciousness gate keep calling
        // execute(39) UNCHANGED, but the decision now comes from a real
        // model (fallback walk, balanced-scan gates, ReviewPending on
        // total failure) instead of decision_gate's hardcoded simulation.
        // Every review is captured to
        // {data_dir}/model_calls/decision_review.jsonl.
        let executor_adapter: Arc<dyn crate::orchestrator::PipelineExecutor> =
            Arc::new(crate::orchestrator::decision_review::DecisionReviewExecutor {
                inner: base_executor_adapter,
                available_models: self.config.models.available_models.clone(),
                fallback_order: self.config.models.fallback.order.clone(),
                fallback_free_only: self.config.models.fallback.free_only,
                data_dir: self.config.general.data_dir.clone(),
            });
        // FULL CALL INDEX (2026-10-23): every call the walk makes — step
        // primaries, sub-steps, graph builders, strength-N votes, the sites
        // the 28-row audit found unrecorded — is indexed (SHAPE only:
        // pipeline, outcome, latency, trace ids) into capture/
        // call_spans.jsonl by this decorator. Content stays in the existing
        // sinks, joined by the same trace ids. Best-effort: can never fail
        // or slow a real call.
        let executor_adapter: Arc<dyn crate::orchestrator::PipelineExecutor> =
            Arc::new(crate::orchestrator::instrumented::InstrumentedExecutor::new(executor_adapter));
        let zsei_adapter = Arc::new(crate::orchestrator::ZseiStoreAdapter {
            zsei: self.zsei.clone(),
        });

        let orchestrator = crate::orchestrator::PromptOrchestrator::new(
            executor_adapter,
            zsei_adapter,
            self.task_manager.clone(),
            Arc::new(RwLock::new(None)),
            self.config.models.context_length as u32,
            self.config.jurisdiction.clone(),
            self.config.general.data_dir.clone(),
        );

        Ok((orchestrator, request))
    }

    /// Map the orchestrator's response onto the wire output.
    pub fn output_from_response(response: crate::orchestrator::OrchestrationResponse) -> OrchestrationOutput {
        OrchestrationOutput {
            success: response.success,
            response_text: response.response,
            task_id: response.task_id,
            blueprint_id: response.blueprint_id,
            stages_completed: response
                .stages_completed
                .iter()
                .map(|s| serde_json::to_value(s).unwrap_or_default())
                .collect(),
            needs_clarification: response.needs_clarification,
            clarification_points: response.clarification_points,
            model_used: response.model_used,
            total_tokens_used: response.total_tokens_used,
            amt_summary: response
                .amt_summary
                .as_ref()
                .and_then(|s| serde_json::to_value(s).ok()),
            error: response.error,
            thinking_log: response
                .thinking_log
                .iter()
                .map(|t| serde_json::to_value(t).unwrap_or_default())
                .collect(),
        }
    }

    /// Convenience wrapper (prepare + run + map). Callers that run inside a request handler MUST NOT
    /// hold the runtime guard across this: use `prepare_orchestration`, drop the guard, then run.
    pub async fn orchestrate(
        &self,
        input: crate::types::pipeline::PipelineInput,
        user_id: u64,
        device_id: u64,
    ) -> OzoneResult<OrchestrationOutput> {
        let (orchestrator, request) = self.prepare_orchestration(input, user_id, device_id).await?;
        Ok(Self::output_from_response(orchestrator.orchestrate(request).await))
    }

    /// Resume a failure-paused task from the step it stopped at (see
    /// `orchestrator::run_checkpoint`). Same executor chain, store and gates as a normal
    /// walk; the saved request is replayed, completed steps are restored, not re-run.
    pub fn prepare_resume(&self) -> crate::orchestrator::PromptOrchestrator {
        let base_executor_adapter = Arc::new(crate::orchestrator::RegistryExecutorAdapter {
            registry: self.pipeline_registry.clone(),
        });
        let executor_adapter: Arc<dyn crate::orchestrator::PipelineExecutor> =
            Arc::new(crate::orchestrator::decision_review::DecisionReviewExecutor {
                inner: base_executor_adapter,
                available_models: self.config.models.available_models.clone(),
                fallback_order: self.config.models.fallback.order.clone(),
                fallback_free_only: self.config.models.fallback.free_only,
                data_dir: self.config.general.data_dir.clone(),
            });
        let executor_adapter: Arc<dyn crate::orchestrator::PipelineExecutor> =
            Arc::new(crate::orchestrator::instrumented::InstrumentedExecutor::new(executor_adapter));
        let zsei_adapter = Arc::new(crate::orchestrator::ZseiStoreAdapter {
            zsei: self.zsei.clone(),
        });
        let orchestrator = crate::orchestrator::PromptOrchestrator::new(
            executor_adapter,
            zsei_adapter,
            self.task_manager.clone(),
            Arc::new(RwLock::new(None)),
            self.config.models.context_length as u32,
            self.config.jurisdiction.clone(),
            self.config.general.data_dir.clone(),
        );
        orchestrator
    }

    /// Resume wrapper (prepare + run + map); handlers use `prepare_resume`, drop the guard, then run.
    pub async fn resume_run(&self, task_id: u64) -> OzoneResult<OrchestrationOutput> {
        let orchestrator = self.prepare_resume();
        Ok(Self::output_from_response(orchestrator.resume_run(task_id).await))
    }
}

/// Initialize logging with default settings
pub fn init_logging() {
    init_logging_with_level("info");
}

/// Initialize logging with specified level
pub fn init_logging_with_level(level: &str) {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let env_filter = std::env::var("RUST_LOG")
        .unwrap_or_else(|_| format!("ozone_studio={},hyper=warn,tonic=warn", level));

    use std::io::IsTerminal;
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| env_filter.into()),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(true)
                .with_thread_ids(false)
                .with_file(false)
                // colours only for a real terminal: redirects and the persistent file stay plain text
                .with_ansi(std::io::stdout().is_terminal())
                .with_writer(|| PersistentLogWriter),
        )
        .init();
}

/// PERSISTENT HOST LOG (operator 2026-11-06: host logs must not depend on how the process was launched). Every log line goes to
/// stdout AND is appended to `<OZONE_HOST_LOG | OZONE_ZSEI_DATA_DIR/logs/host.log | zsei_data/logs/host.log>`. Nothing is dropped:
/// at start a file over 256 MiB is ROTATED (renamed with a timestamp suffix), never truncated. Best-effort — a file error never
/// blocks logging to stdout. The meta layer can link this file (file beacon / ripple) to watch the host live.
struct PersistentLogWriter;

fn host_log_file() -> &'static std::sync::Mutex<Option<std::fs::File>> {
    static FILE: std::sync::OnceLock<std::sync::Mutex<Option<std::fs::File>>> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        let path = std::env::var("OZONE_HOST_LOG").unwrap_or_else(|_| {
            let data = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
            format!("{data}/logs/host.log")
        });
        let p = std::path::Path::new(&path);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(p).map(|m| m.len() > 256 * 1024 * 1024).unwrap_or(false) {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = std::fs::rename(p, format!("{path}.{stamp}"));
        }
        std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(p).ok())
    })
}

impl std::io::Write for PersistentLogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut guard) = host_log_file().lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.write_all(buf);
            }
        }
        std::io::stdout().write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if let Ok(mut guard) = host_log_file().lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.flush();
            }
        }
        std::io::stdout().flush()
    }
}

/// MemAvailable from /proc/meminfo (kB → MB) — the kernel's own estimate of
/// allocatable memory (free + reclaimable caches), the right signal for
/// "can this box survive another walk fan-out". 0 when unreadable (gate
/// then stays CLOSED: refuse-to-launch beats silent death).
/// The memory floor (MB): `OZONE_MIN_AVAIL_MB`, default 1536 — the one guard every walk-sized fan-out respects.
pub(crate) fn mem_floor_mb() -> u64 {
    std::env::var("OZONE_MIN_AVAIL_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(1536)
}

/// True when MemAvailable is readable and below the floor (an unreadable `/proc/meminfo` reads 0 = not measurable = not "below").
pub(crate) fn mem_below_floor() -> bool {
    let avail = mem_available_mb();
    avail != 0 && avail < mem_floor_mb()
}

/// MEMORY FLOOR WAIT (operator 2026-11-11): interactive walks respect the floor too — they PAUSE here until MemAvailable clears it and then
/// RESUME. Never skip the work, never stop it, never fail it (a wait, not an error; the wait is logged once and again when it ends).
/// An unreadable `/proc/meminfo` (reads 0 — not a Linux host) means memory cannot be measured, so there is nothing to wait for.
pub(crate) async fn wait_for_memory_floor(label: &str) {
    let floor = mem_floor_mb();
    let mut waited_ms: u64 = 0;
    loop {
        let avail = mem_available_mb();
        if avail == 0 || avail >= floor {
            break;
        }
        if waited_ms == 0 {
            tracing::warn!(label, avail_mb = avail, floor, "memory floor: {label} is PAUSED until MemAvailable clears the floor (it resumes by itself; nothing is skipped or failed)");
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        waited_ms += 5_000;
    }
    if waited_ms > 0 {
        tracing::info!(label, waited_ms, "memory floor cleared: {label} resumes");
    }
}

fn mem_available_mb() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines().find(|l| l.starts_with("MemAvailable:")).and_then(|l| {
                l.split_whitespace().nth(1).and_then(|kb| kb.parse::<u64>().ok())
            })
        })
        .map(|kb| kb / 1024)
        .unwrap_or(0)
}
// TEST DATA ISOLATION (found 2026-11-15): `cargo test --lib` used the repo-relative default data dirs (`./zsei_data`, `./zsei_data/consciousness`)
// and wrote mock rows into the operator's REAL store for weeks — 644 mock rows in model_calls/zero_shot_calls.jsonl, and writes to
// consciousness/{experiences,gate_decisions,emotional_state,perception_window}.json, jurisdiction_decisions.jsonl, keyword_hits.jsonl and
// tasks/tasks.json. Before any test runs, point every defaulted data location at a throw-away directory. Tests that set these variables
// themselves (under ENV_LOCK) still override. Linux `.init_array` runs this before `main` while the process is single-threaded.
#[cfg(all(test, target_os = "linux"))]
#[used]
#[link_section = ".init_array"]
static TEST_DATA_ISOLATION: extern "C" fn() = {
    extern "C" fn isolate_test_data() {
        let root = std::env::temp_dir().join(format!("ozone-lib-test-data-{}", std::process::id()));
        let _ = std::fs::create_dir_all(root.join("consciousness"));
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &root);
        std::env::set_var("OZONE_CONSCIOUSNESS_PATH", root.join("consciousness"));
        std::env::set_var("OZONE_DATA_PATH", &root);
    }
    isolate_test_data
};
