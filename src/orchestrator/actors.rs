//! Ripple actors — free, local, no-LLM responders to the living graph's own
//! ripple (docs/ACTING_LOOP_GUIDE.md §3). This is the real answer to "what
//! acts on a security finding / a coordination note / a failed task": a
//! small, registered set of `RippleActor`s subscribed to the SAME
//! `GraphEventHub` the AMT re-expansion loop already subscribes to
//! (`amt_loop.rs`'s `spawn_graph_ripple_sync` — the exact pattern this
//! module's own dispatch loop mirrors, not duplicates). Every stage here is
//! free (local reads only, never a model call) — a match appends to the
//! EXISTING `amt_candidates` store, and the existing, unchanged `amt_loop`
//! consumption spends the one real LLM call per candidate, same as always.
//!
//! Mirrors two existing registry idioms in this codebase, per the
//! operator's own direction ("remember scaling and contracts... clean
//! architectures"):
//!   - `shared/contracts/k_registry.rs`'s taxonomy-plus-registration idiom.
//!   - `src/zsei/search.rs`'s `SearchStrategy` trait-object registry — sync
//!     trait methods, the calling loop does the async I/O, not the trait
//!     itself (no `async_trait` dependency introduced).
//!
//! "Where applicable, not forced" (§3.3): only sources `amt_loop`'s
//! existing `GraphRipple` route doesn't already cover get an actor here —
//! global (non-project) tool-call findings, coordination notes, and task
//! failures. A plain `FileReference`/`ModalityGraph` write already flows
//! through the existing project-scoped mechanism; adding a redundant actor
//! for it would double-process the same signal through two paths.
//!
//! Global (project-less) candidate handling (§4/§6 step 5, resolved here):
//! a finding with no real project anchor deepens a dedicated, lazily
//! created "Global Findings AMT" under `SharedContext` instead — the exact
//! same AMT JSON contract (an `AMTNode` tree) and the exact same unchanged
//! `amt_loop` consumption path as any project's own AMT, just anchored
//! somewhere real and discoverable rather than nowhere at all.

use crate::graph_events::GraphEvent;
use crate::orchestrator::amt_loop::{extract_proj_id, notify_wake, resolve_anchor_amt};
use crate::orchestrator::{amt_candidates, AMTNode, AMTNodeType, StoreAccess};
use crate::types::container::{
    CompressionType, Container, Context, ContainerType, GlobalState, IntegrityData, LocalState,
    Metadata, Modality, StoragePointers, TraversalHints, SHARED_CONTEXT_ROOT_ID,
};
use std::sync::Arc;

/// What an actor found — appended to the existing `amt_candidates` store
/// exactly as any other candidate is (deduped, capped, consumed by the
/// unchanged `amt_loop` review pass).
pub struct ActorFinding {
    pub route: &'static str,
    pub detail: String,
}

/// A registered responder to the living graph's ripple. Sync, matching
/// `SearchStrategy`'s convention — `evaluate()` never does I/O itself; the
/// dispatch loop below fetches the one real payload an interested actor
/// needs, once, and hands it to every actor that wanted it.
pub trait RippleActor: Send + Sync {
    /// Registry name ("security-finding", "coordination-finding", ...).
    fn kind(&self) -> &'static str;

    /// Cheap, sync, `container_type`-only check — skips a fetch entirely
    /// for events this actor could never care about.
    fn interested_in(&self, evt: &GraphEvent) -> bool;

    /// Real rule, no LLM — a match means "queue a candidate", not "this is
    /// definitely important" (that judgment stays in the existing paid LLM
    /// step once queued, per §3.3's explicit non-goal).
    fn evaluate(&self, evt: &GraphEvent, payload: &serde_json::Value) -> Option<ActorFinding>;
}

// ── §3.2: the three concrete real actors ────────────────────────────────

/// A real MCP tool call that reported failure — the security-mcp family
/// specifically (net_connections/listening_ports/firewall_status/
/// process_top, including their `sec_`-prefixed registration aliases).
pub struct SecurityFindingActor;

impl RippleActor for SecurityFindingActor {
    fn kind(&self) -> &'static str {
        "security-finding"
    }

    fn interested_in(&self, evt: &GraphEvent) -> bool {
        // 2026-11-30: a CoordinationEvent's fact (a tool call's success / failure, a coordination finding) is fixed when it is CREATED.
        // Reacting to `updated` / `linked` re-raised OLD failures as new findings whenever an old event was touched (keyword rollup,
        // scope backfill): findings 40123 / 40186 / 40196 kept being re-queued for hours after their tools succeeded.
        evt.container_type == "CoordinationEvent" && evt.event == "created"
    }

    fn evaluate(&self, _evt: &GraphEvent, container: &serde_json::Value) -> Option<ActorFinding> {
        if !crate::keyword_program::has_tag(&container_keywords(container), "kind", "tool_call") {
            return None;
        }
        // The content-pointer file is the whole real MirrorRequest body
        // (context_mirror.rs) — {agent, body, detail, files, kind,
        // mirrored_at, title} — the real {tool, success, error} payload is
        // nested one level deeper under its own "detail" key, not at the
        // top level (found live: a real firewall_status call's file had
        // detail.tool/detail.success, not tool/success directly).
        let mirrored = read_content_pointer(container)?;
        let detail = mirrored.get("detail")?;
        let tool = detail.get("tool").and_then(|t| t.as_str())?;
        let is_security_tool = matches!(
            tool,
            "net_connections"
                | "listening_ports"
                | "firewall_status"
                | "process_top"
                | "sec_net_connections"
                | "sec_listening_ports"
                | "sec_firewall_status"
                | "sec_process_top"
        );
        let success = detail.get("success").and_then(|s| s.as_bool()).unwrap_or(true);
        if is_security_tool && !success {
            Some(ActorFinding {
                route: "SecurityFinding",
                detail: format!("security-mcp tool '{}' reported failure", tool),
            })
        } else {
            None
        }
    }
}

/// A real coordination note tagged `kind:"finding"` — ZCode's and this
/// session's own existing convention for "this is worth someone's
/// attention," not a new signal invented here.
pub struct CoordinationFindingActor;

impl RippleActor for CoordinationFindingActor {
    fn kind(&self) -> &'static str {
        "coordination-finding"
    }

    fn interested_in(&self, evt: &GraphEvent) -> bool {
        // 2026-11-30: a CoordinationEvent's fact (a tool call's success / failure, a coordination finding) is fixed when it is CREATED.
        // Reacting to `updated` / `linked` re-raised OLD failures as new findings whenever an old event was touched (keyword rollup,
        // scope backfill): findings 40123 / 40186 / 40196 kept being re-queued for hours after their tools succeeded.
        evt.container_type == "CoordinationEvent" && evt.event == "created"
    }

    fn evaluate(&self, _evt: &GraphEvent, container: &serde_json::Value) -> Option<ActorFinding> {
        if !crate::keyword_program::has_tag(&container_keywords(container), "kind", "finding") {
            return None;
        }
        let name = container
            .get("local_state")
            .and_then(|l| l.get("metadata"))
            .and_then(|m| m.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("coordination finding");
        Some(ActorFinding {
            route: "CoordinationReceived",
            detail: format!("coordination finding received: {}", name),
        })
    }
}

/// A real background task whose status is "failed" — closes a real gap: a
/// failed task today is only visible if someone checks `/order/global`.
/// Task ripples (`task/mod.rs::emit_task_ripple`) aren't backed by a real
/// ZSEI container — `container_id` carries the real task id instead — so
/// the dispatch loop fetches via the task store, not `StoreAccess`; the
/// `payload` here is a real `TaskData` (task/mod.rs), top-level fields.
pub struct TaskFailedActor;

impl RippleActor for TaskFailedActor {
    fn kind(&self) -> &'static str {
        "task-failed"
    }

    fn interested_in(&self, evt: &GraphEvent) -> bool {
        evt.container_type == "Task"
    }

    fn evaluate(&self, evt: &GraphEvent, task: &serde_json::Value) -> Option<ActorFinding> {
        let status = task.get("status").and_then(|s| s.as_str()).unwrap_or("");
        if status != "failed" {
            return None;
        }
        // Real feedback-loop found live, 2026-09-30: amt_loop's own review
        // pass registers a real task (source:"amt-loop") for every
        // candidate it attempts (task/mod.rs's review_amt_candidates_once).
        // Without this check, this actor reacted to THOSE tasks failing
        // too — queuing a NEW TaskFailure candidate that amt_loop then
        // processes, which can itself spawn another such task, feeding
        // back into the very loop this actor watches. Bounded (amt_loop's
        // own MAX_REEXPAND_ATTEMPTS cap still applies), but a real,
        // avoidable multiplier on real LLM-call cost for every already-
        // failing candidate. amt_loop's own retry/cap handling is already
        // the correct response to ITS OWN task failures — this actor is
        // for genuine external background-task failures only (§3.3:
        // "where applicable, not forced").
        let source = task
            .get("inputs")
            .and_then(|i| i.get("source"))
            .and_then(|s| s.as_str());
        if source == Some("amt-loop") {
            return None;
        }
        let error = task
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("no error detail recorded");
        Some(ActorFinding {
            route: "TaskFailure",
            detail: format!("background task {} failed: {}", evt.container_id, error),
        })
    }
}

/// A registered code file changed under the file beacon's watch — the
/// "edit → call graph may be stale" workflow (operator: "we have the call
/// graphs … when you are editing code … ensure ozone-studio can do what
/// you do"). Real ripple source: `file_beacon::ripple_change` fires an
/// UpdateContainer on the file's FileReference container, so these events
/// carry `container_type == "FileReference"` with the real path in the
/// container's `metadata.name` under the beacon's own `"File: "` naming
/// convention. Like every actor: queues a candidate, never calls a
/// pipeline directly — whether/what to re-analyze stays in the AMT's
/// existing paid review step (§3.3 non-goal respected), which registers
/// real source-tagged tasks (amt-loop path).
pub struct CodeStalenessActor;

impl RippleActor for CodeStalenessActor {
    fn kind(&self) -> &'static str {
        "code-staleness"
    }

    fn interested_in(&self, evt: &GraphEvent) -> bool {
        evt.container_type == "FileReference"
    }

    fn evaluate(&self, evt: &GraphEvent, container: &serde_json::Value) -> Option<ActorFinding> {
        // Only genuine change events, not the beacon's baseline ticks.
        if evt.event != "updated" {
            return None;
        }
        const FILE_NAME_PREFIX: &str = "File: ";
        let name = container
            .get("local_state")?
            .get("metadata")?
            .get("name")?
            .as_str()?;
        let path = name.strip_prefix(FILE_NAME_PREFIX)?;
        const CODE_EXTS: &[&str] = &[
            ".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".go", ".c", ".h", ".cpp", ".hpp", ".java",
        ];
        if !CODE_EXTS.iter().any(|e| path.ends_with(e)) {
            return None;
        }
        Some(ActorFinding {
            route: "CodeStaleness",
            detail: format!(
                "code file changed — call graph / code analysis may be stale: {} (container {})",
                path, evt.container_id
            ),
        })
    }
}

// UNCOMPILED (fork 6, 2026-10-31): McpFailureActor and its registry entry
// below are pending the build gate.

/// Tool-name prefixes of the execution families whose REAL failures nothing
/// reacted to before (browser / Browser-Farm / android / terminal /
/// domorpher). Security-mcp keeps its own `SecurityFindingActor`.
const MCP_FAILURE_PREFIXES: &[&str] =
    &["browser_", "farm_", "android_", "terminal_", "domorpher_"];

/// Error text that marks an EXPECTED policy refusal (locked-by-default,
/// allowlist, jurisdiction, declared-but-pending). Those are data the tool
/// is designed to return — not a failure worth a candidate.
const MCP_EXPECTED_REFUSAL_MARKERS: &[&str] = &[
    "locked",
    "allowlist",
    "allow list",
    "refus",
    "not allowed",
    "not permitted",
    "forbidden",
    "blocked by",
    "harvest pending",
    "unknown terminal tool",
    "unknown tool",
    "is not in the allowlist",
];

/// Minimum seconds between two candidates for the same tool + error class.
const MCP_FAILURE_COOLDOWN_SECS: u64 = 600;

/// A real failed call from the browser / farm / android / terminal /
/// domorpher families (`success:false`, and not an expected policy
/// refusal). Same data path as `SecurityFindingActor`: the tool-call mirror
/// (`grpc::mcp_call`) is a `CoordinationEvent` tagged `tool_call` whose
/// content file carries `detail.{tool,success,error}`. Emits a
/// `CoordinationReceived`-route candidate (a finding route in
/// `amt_candidates`), with a STABLE detail — tool + normalized error class,
/// no variable text — so identical failures collapse, plus a per-key
/// cooldown so a flapping tool cannot spam candidates. Free: local reads
/// only; the one paid call per candidate stays in the unchanged amt_loop.
pub struct McpFailureActor {
    /// "tool|error_class" → last time (secs) a candidate was emitted.
    last_fired: std::sync::Mutex<std::collections::HashMap<String, u64>>,
}

impl McpFailureActor {
    pub fn new() -> Self {
        Self {
            last_fired: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// Normalize an error string into a short, stable class: lowercase,
    /// first 80 chars, digit runs collapsed to '#', so ports / pids / byte
    /// counts do not make every failure look distinct.
    fn error_class(error: &str) -> String {
        let mut out = String::new();
        let mut last_hash = false;
        for ch in error.to_lowercase().chars().take(80) {
            if ch.is_ascii_digit() {
                if !last_hash {
                    out.push('#');
                    last_hash = true;
                }
            } else {
                out.push(ch);
                last_hash = false;
            }
        }
        let class = out.trim().to_string();
        if class.is_empty() {
            "unspecified".to_string()
        } else {
            class
        }
    }
}

impl Default for McpFailureActor {
    fn default() -> Self {
        Self::new()
    }
}

impl RippleActor for McpFailureActor {
    fn kind(&self) -> &'static str {
        "mcp-failure"
    }

    fn interested_in(&self, evt: &GraphEvent) -> bool {
        // 2026-11-30: a CoordinationEvent's fact (a tool call's success / failure, a coordination finding) is fixed when it is CREATED.
        // Reacting to `updated` / `linked` re-raised OLD failures as new findings whenever an old event was touched (keyword rollup,
        // scope backfill): findings 40123 / 40186 / 40196 kept being re-queued for hours after their tools succeeded.
        evt.container_type == "CoordinationEvent" && evt.event == "created"
    }

    fn evaluate(&self, _evt: &GraphEvent, container: &serde_json::Value) -> Option<ActorFinding> {
        if !crate::keyword_program::has_tag(&container_keywords(container), "kind", "tool_call") {
            return None;
        }
        // Same nesting as SecurityFindingActor: the real {tool, success,
        // error} payload sits under the mirrored request's "detail" key.
        let mirrored = read_content_pointer(container)?;
        let detail = mirrored.get("detail")?;
        let tool = detail.get("tool").and_then(|t| t.as_str())?;
        if !MCP_FAILURE_PREFIXES.iter().any(|p| tool.starts_with(p)) {
            return None;
        }
        let success = detail.get("success").and_then(|s| s.as_bool()).unwrap_or(true);
        if success {
            return None;
        }
        let error = detail.get("error").and_then(|e| e.as_str()).unwrap_or("");
        let lowered = error.to_lowercase();
        // A refusal the tool itself DECLARES is data. Refusal-looking wording is only a nomination (2026-12-17, call-site row 6: "database is locked"
        // is a real failure and was dropped on the word "locked"): the finding is raised with the match named, and the review of the candidate decides.
        if detail.get("refused").and_then(|r| r.as_bool()) == Some(true) {
            return None;
        }
        let resembles_refusal = MCP_EXPECTED_REFUSAL_MARKERS.iter().find(|m| lowered.contains(*m));
        let class = Self::error_class(error);
        let key = format!("{}|{}", tool, class);
        let now = now_secs();
        {
            let mut last = self.last_fired.lock().ok()?;
            if let Some(prev) = last.get(&key) {
                if now.saturating_sub(*prev) < MCP_FAILURE_COOLDOWN_SECS {
                    return None; // inside the cooldown for this tool + class
                }
            }
            last.insert(key, now);
        }
        Some(ActorFinding {
            route: "CoordinationReceived",
            detail: match resembles_refusal {
                Some(m) => format!("MCP tool '{}' did not succeed (class: {}). The message contains '{}': this may be an expected policy refusal or a real failure; decide which from the message before acting.", tool, class, m),
                None => format!("MCP tool '{}' failed (class: {})", tool, class),
            },
        })
    }
}

// ── shared helpers ───────────────────────────────────────────────────────

fn container_keywords(container: &serde_json::Value) -> Vec<String> {
    container
        .get("local_state")
        .and_then(|l| l.get("context"))
        .and_then(|c| c.get("keywords"))
        .and_then(|k| serde_json::from_value(k.clone()).ok())
        .unwrap_or_default()
}

/// Read the real content-pointer file a `CoordinationEvent` container's
/// `storage.object_store_path` references (`context_mirror::mirror`'s own
/// content-pointer pattern, `src/grpc/mod.rs`'s tool-call mirror included)
/// — needed for tool-call-specific detail (tool name, success/error) that
/// isn't on the container itself (§3.1's verified live container shape).
fn read_content_pointer(container: &serde_json::Value) -> Option<serde_json::Value> {
    let rel_path = container
        .get("local_state")?
        .get("storage")?
        .get("object_store_path")?
        .as_str()?;
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let full_path = if std::path::Path::new(rel_path).is_absolute() {
        rel_path.to_string()
    } else {
        format!("{}/{}", data_dir, rel_path)
    };
    let raw = std::fs::read_to_string(full_path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

const GLOBAL_AMT_NAME: &str = "Global Findings AMT";

/// Resolve (or create, once) the dedicated global-findings AMT anchor.
/// Explicitly name-scanned rather than reusing `resolve_anchor_amt`'s
/// first-Derived-child heuristic: `SharedContext`'s root already has other
/// real `Derived` children unrelated to this (RE-MCP's `RETarget`
/// containers, for one) — grabbing the first one would be wrong.
pub async fn resolve_or_create_global_amt(store: &dyn StoreAccess) -> Result<u64, String> {
    let root = store
        .get_container(SHARED_CONTEXT_ROOT_ID)
        .await?
        .ok_or_else(|| "SharedContext root container missing".to_string())?;
    let child_ids: Vec<u64> = root
        .get("global_state")
        .and_then(|g| g.get("child_ids"))
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();
    for child in child_ids {
        if let Some(c) = store.get_container(child).await? {
            let name = c
                .get("local_state")
                .and_then(|l| l.get("metadata"))
                .and_then(|m| m.get("name"))
                .and_then(|n| n.as_str());
            if name == Some(GLOBAL_AMT_NAME) {
                return Ok(child);
            }
        }
    }
    create_global_amt(store).await
}

async fn create_global_amt(store: &dyn StoreAccess) -> Result<u64, String> {
    let now = now_secs();
    let root_node = AMTNode {
        id: 0,
        node_type: AMTNodeType::Root,
        content: "Global findings — non-project-scoped monitored events the acting loop has flagged for review".to_string(),
        source_chunk_indices: vec![],
        children: vec![],
        relationships: vec![],
        methodology_ids: vec![],
        metadata: Default::default(),
        depth: 0,
        verified: true,
    };
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let store_dir = std::path::PathBuf::from(&data_dir).join("shared_context");
    let rel_path = "shared_context/global_findings_amt.json".to_string();
    let body_path = std::path::PathBuf::from(&data_dir).join(&rel_path);
    let body = serde_json::to_string_pretty(&root_node).map_err(|e| e.to_string())?;
    // No skip: a failing directory/body write PAUSES here and is retried until it succeeds (src/durable_write.rs), so the container
    // below never points at a body that was not written and the error is not dropped by the caller.
    crate::durable_write::retry_until_ok("global findings AMT body", || {
        let (dir, path, body) = (store_dir.clone(), body_path.clone(), body.clone());
        async move {
            std::fs::create_dir_all(&dir)?;
            std::fs::write(&path, body)
        }
    })
    .await;

    let container = Container {
        global_state: GlobalState {
            container_id: 0,
            parent_id: SHARED_CONTEXT_ROOT_ID,
            child_ids: vec![],
            child_count: 0,
            version: 1,
        },
        local_state: LocalState {
            metadata: Metadata {
                container_type: ContainerType::Derived,
                modality: Modality::Unknown,
                created_at: now,
                updated_at: now,
                provenance: "ripple-actor-dispatch".to_string(),
                permissions: 0,
                owner_id: 0,
                name: Some(GLOBAL_AMT_NAME.to_string()),
                materialized_path: Some("/SharedContext/global/amt/global-findings".to_string()),
            },
            context: Context {
                categories: vec![],
                methodologies: vec![],
                keywords: vec![
                    "amt".to_string(),
                    "global-findings".to_string(),
                    "scope:global".to_string(),
                ],
                topics: vec![],
                relationships: vec![],
                learned_associations: vec![],
                keyword_meta: Default::default(),
                scope: Default::default(),
                embedding: None,
            },
            storage: StoragePointers {
                db_shard_id: None,
                vector_index_ref: None,
                object_store_path: Some(rel_path),
                compression_type: CompressionType::None,
            },
            hints: TraversalHints::default(),
            integrity: IntegrityData::default(),
            file_context: None,
            code_context: None,
            text_context: None,
            external_ref: None,
        },
    };
    let container_json = serde_json::to_value(&container).map_err(|e| e.to_string())?;
    store.create_container(SHARED_CONTEXT_ROOT_ID, container_json).await
}

/// PER-FINDING TARGET (2026-11-01, starvation fix). Before this, EVERY
/// non-project finding resolved to the single "Global Findings AMT"
/// container, so one failing/parked container (40560 in the live log: 43 of
/// 45 retry lines, all 8 actor findings) starved every other finding and
/// nothing else benefited. Now each distinct finding (route + detail digest)
/// gets its OWN small Derived container under the Global Findings AMT, with
/// its own AMT body (a childless verified root whose content is the finding
/// text — the ThinTree shape the loop already deepens). Deterministic per
/// (route, digest) so an identical finding reuses the same container and the
/// candidate store's dedupe key (container, route, digest) keeps working.
async fn resolve_or_create_finding_target(
    store: &dyn StoreAccess,
    global_amt: u64,
    route: &str,
    detail: &str,
) -> Result<u64, String> {
    let digest = amt_candidates::detail_digest(Some(detail));
    let key = format!("finding:{}:{}", route, digest);
    // Existing? (search by the exact keyword; verify the keyword really is
    // present — keyword search can be fuzzy.)
    if let Ok(ids) = store.search_ranked(&[key.clone()], None).await { // `finding:…` is a namespaced marker: the token strategy matches it exactly (2026-11-08)
        for id in ids {
            if let Ok(Some(c)) = store.get_container(id).await {
                let has = c
                    .get("local_state")
                    .and_then(|l| l.get("context"))
                    .and_then(|x| x.get("keywords"))
                    .and_then(|k| k.as_array())
                    .map(|a| a.iter().any(|v| v.as_str() == Some(key.as_str())))
                    .unwrap_or(false);
                if has {
                    return Ok(id);
                }
            }
        }
    }
    let now = now_secs();
    let root_node = AMTNode {
        id: 0,
        node_type: AMTNodeType::Root,
        content: format!("[{}] {}", route, detail), // whole (no-cap doctrine, audit #27)
        source_chunk_indices: vec![],
        children: vec![],
        relationships: vec![],
        methodology_ids: vec![],
        metadata: Default::default(),
        depth: 0,
        verified: true,
    };
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel_dir = "shared_context/findings".to_string();
    let rel_path = format!("{}/{}_{}.json", rel_dir, route, digest);
    let dir_path = std::path::PathBuf::from(&data_dir).join(&rel_dir);
    let body_path = std::path::PathBuf::from(&data_dir).join(&rel_path);
    let body = serde_json::to_string_pretty(&root_node).map_err(|e| e.to_string())?;
    // No skip: pause and retry until the finding body is on disk (see create_global_amt).
    crate::durable_write::retry_until_ok("global finding body", || {
        let (dir, path, body) = (dir_path.clone(), body_path.clone(), body.clone());
        async move {
            std::fs::create_dir_all(&dir)?;
            std::fs::write(&path, body)
        }
    })
    .await;
    let container = Container {
        global_state: GlobalState {
            container_id: 0,
            parent_id: global_amt,
            child_ids: vec![],
            child_count: 0,
            version: 1,
        },
        local_state: LocalState {
            metadata: Metadata {
                container_type: ContainerType::Derived,
                modality: Modality::Unknown,
                created_at: now,
                updated_at: now,
                provenance: "ripple-actor-dispatch".to_string(),
                permissions: 0,
                owner_id: 0,
                name: Some(format!("Finding: {} {}", route, digest)),
                materialized_path: Some(format!("/SharedContext/global/amt/global-findings/{}", digest)),
            },
            context: Context {
                categories: vec![],
                methodologies: vec![],
                keywords: vec![
                    "amt".to_string(),
                    "global-finding".to_string(),
                    "scope:global".to_string(),
                    key,
                ],
                topics: vec![],
                relationships: vec![],
                learned_associations: vec![],
                keyword_meta: Default::default(),
                scope: Default::default(),
                embedding: None,
            },
            storage: StoragePointers {
                db_shard_id: None,
                vector_index_ref: None,
                object_store_path: Some(rel_path),
                compression_type: CompressionType::None,
            },
            hints: TraversalHints::default(),
            integrity: IntegrityData::default(),
            file_context: None,
            code_context: None,
            text_context: None,
            external_ref: None,
        },
    };
    let container_json = serde_json::to_value(&container).map_err(|e| e.to_string())?;
    store.create_container(global_amt, container_json).await
}

// ── the registry + dispatch loop ─────────────────────────────────────────

/// The set of actors, registered once at boot — mirrors
/// `shared/contracts/k_registry.rs`'s taxonomy-plus-registration idiom.
pub struct ActorRegistry {
    actors: Vec<Arc<dyn RippleActor>>,
}

impl ActorRegistry {
    /// Ships with the real actors from ACTING_LOOP_GUIDE.md §3.2
    /// registered by default, plus the code-staleness actor (the
    /// edit→re-analysis workflow).
    pub fn new() -> Self {
        Self {
            actors: vec![
                Arc::new(SecurityFindingActor),
                Arc::new(CoordinationFindingActor),
                Arc::new(TaskFailedActor),
                Arc::new(CodeStalenessActor),
                Arc::new(McpFailureActor::new()),
            ],
        }
    }

    /// Register another actor — "actors defined per or as needed"
    /// (operator's own words), not a fixed, closed set.
    pub fn register(&mut self, actor: Arc<dyn RippleActor>) {
        self.actors.push(actor);
    }

    fn interested(&self, evt: &GraphEvent) -> Vec<&Arc<dyn RippleActor>> {
        self.actors.iter().filter(|a| a.interested_in(evt)).collect()
    }
}

impl Default for ActorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Boot-spawned subscriber — same shape as
/// `amt_loop::spawn_graph_ripple_sync`, subscribing to the SAME
/// `GraphEventHub` (docs/ACTING_LOOP_GUIDE.md §6 step 4).
pub fn spawn_ripple_actor_dispatch(
    store: Arc<dyn StoreAccess>,
    tasks: Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
    registry: Arc<ActorRegistry>,
) {
    let mut rx = crate::graph_events::GraphEventHub::global().subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(evt) => {
                    if let Err(e) = dispatch_event(&registry, &*store, &tasks, &evt).await {
                        tracing::warn!(error = %e, "ripple actor dispatch: event processing failed");
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(lagged = n, "ripple actor dispatch: missed graph events");
                }
                Err(_) => break,
            }
        }
    });
}

/// Process one real graph event: cheap interest check for every registered
/// actor, ONE real fetch if any matched, then each interested actor's free
/// local `evaluate()` — a match becomes a real `amt_candidates` entry,
/// routed to the finding's project AMT if it has one, else the shared
/// Global Findings AMT (§4's open design question, resolved).
///
/// Real bug found + fixed here while stress-testing under concurrent
/// mixed-tool load, 2026-09-30/10-02 (operator directive: "these should
/// all be fully stress tested"): a burst of several DIFFERENT real MCP
/// tool calls firing concurrently (some failing, some succeeding)
/// reproducibly dropped a real failure's finding — no error, no crash,
/// just a silently missed candidate. First suspected a transient
/// container-visibility race here and added a bounded retry — real
/// diagnostic logging proved that theory wrong (every fetch succeeded on
/// the first attempt, every time, including the failing runs) and
/// pinpointed the ACTUAL cause one layer down: `context_mirror::mirror`'s
/// content-pointer file-naming collided under concurrent same-agent-
/// same-kind calls within the same wall-clock second (confirmed: 12 real
/// concurrent events produced only 6 distinct files), so a container's
/// `object_store_path` could resolve to a DIFFERENT event's overwritten
/// content by the time an actor read it back. Fixed at the real source
/// (`src/context_mirror.rs`'s `MIRROR_SEQ` counter) — the retry/logging
/// that lived here was treating the wrong symptom and has been removed;
/// this is back to the original single-shot fetch.
async fn dispatch_event(
    registry: &ActorRegistry,
    store: &dyn StoreAccess,
    tasks: &tokio::sync::RwLock<crate::task::TaskManager>,
    evt: &GraphEvent,
) -> Result<(), String> {
    if evt.event == "deleted" {
        return Ok(());
    }
    let interested = registry.interested(evt);
    if interested.is_empty() {
        return Ok(());
    }

    let payload = if evt.container_type == "Task" {
        tasks
            .read()
            .await
            .get_task(evt.container_id)
            .await
            .and_then(|t| serde_json::to_value(t).ok())
    } else {
        store.get_container(evt.container_id).await?
    };
    let Some(payload) = payload else {
        return Ok(()); // gone, or never a real container/task — nothing to evaluate
    };

    for actor in interested {
        let Some(finding) = actor.evaluate(evt, &payload) else {
            continue;
        };

        let proj_id = extract_proj_id(&evt.scope_keywords);
        let target = match proj_id {
            Some(p) => resolve_anchor_amt(store, p).await.ok().flatten(),
            None => None,
        };
        let target_container_id = match target {
            Some(id) => id,
            // No real project anchor (or the project has no AMT yet) —
            // route to the shared global anchor rather than silently
            // dropping a real finding.
            // Each distinct finding gets its OWN target container under the
            // Global Findings AMT (starvation fix) — falling back to the
            // shared global container itself only if creating one fails.
            None => {
                let global = resolve_or_create_global_amt(store).await?;
                match resolve_or_create_finding_target(store, global, finding.route, &finding.detail).await {
                    Ok(id) => id,
                    Err(e) => {
                        tracing::warn!(error = %e, "per-finding target creation failed — using the shared Global Findings AMT");
                        global
                    }
                }
            }
        };

        let appended = amt_candidates::append(
            target_container_id,
            proj_id,
            finding.route,
            Some(&finding.detail),
        );
        if appended {
            tracing::info!(
                actor = actor.kind(),
                route = finding.route,
                container_id = target_container_id,
                "ripple actor: real finding queued as an AMT re-expansion candidate"
            );
            // META RIPPLE: a real finding (security / mcp / task-failed / staleness / coordination) is exactly
            // what the meta loops exist to react to — wake them via the ripple, not a timer.
            crate::orchestrator::ripple_class::emit_finding(finding.route);
            notify_wake();
        } else {
            // Never silent: an actor's finding that did not queue says why.
            // (amt_candidates::append logs the exact key at debug.) A finding
            // lands here only when the IDENTICAL finding — same container,
            // route and detail — is already queued and unhandled.
            tracing::info!(
                actor = actor.kind(),
                route = finding.route,
                container_id = target_container_id,
                detail = %finding.detail.chars().take(120).collect::<String>(),
                "ripple actor: finding NOT queued — an identical finding is already queued and unhandled"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::sync::Mutex;

    fn test_event(container_type: &str, container_id: u64, scope_keywords: Vec<String>) -> GraphEvent {
        GraphEvent {
            event: "created",
            container_id,
            parent_id: 8,
            container_type: container_type.to_string(),
            source: "test".into(),
            scope_keywords,
            timestamp: 0,
            trace_id: None,
            span_id: None,
        }
    }

    fn coordination_container(
        keywords: Vec<&str>,
        name: &str,
        object_store_path: Option<&str>,
    ) -> serde_json::Value {
        serde_json::json!({
            "local_state": {
                "metadata": { "container_type": "CoordinationEvent", "name": name },
                "context": { "keywords": keywords },
                "storage": { "object_store_path": object_store_path },
            }
        })
    }

    // ── SecurityFindingActor ────────────────────────────────────────────

    #[test]
    fn security_finding_actor_matches_real_failed_security_call() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("actors_test_sec_ok_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("shared_context")).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", dir.to_string_lossy().to_string());
        std::fs::write(
            dir.join("shared_context/detail.json"),
            serde_json::json!({"kind": "tool_call", "detail": {"tool": "firewall_status", "success": false, "error": "requires elevated privileges"}}).to_string(),
        )
        .unwrap();

        let container = coordination_container(
            vec!["tool_call"],
            "MCP tool call: firewall_status",
            Some("shared_context/detail.json"),
        );
        let evt = test_event("CoordinationEvent", 1, vec!["scope:global".into()]);
        let actor = SecurityFindingActor;
        assert!(actor.interested_in(&evt));
        // 2026-11-30: an UPDATE of an old tool-call event (keyword rollup, scope backfill) is not a new failure — no finding from it
        let mut touched = evt.clone();
        touched.event = "updated";
        assert!(!actor.interested_in(&touched));
        let finding = actor
            .evaluate(&evt, &container)
            .expect("must match a real failed security tool call");
        assert_eq!(finding.route, "SecurityFinding");
        assert!(finding.detail.contains("firewall_status"));
    }

    #[test]
    fn security_finding_actor_does_not_match_success() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("actors_test_sec_fail_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("shared_context")).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", dir.to_string_lossy().to_string());
        std::fs::write(
            dir.join("shared_context/detail2.json"),
            serde_json::json!({"kind": "tool_call", "detail": {"tool": "firewall_status", "success": true}}).to_string(),
        )
        .unwrap();
        let container = coordination_container(
            vec!["tool_call"],
            "MCP tool call: firewall_status",
            Some("shared_context/detail2.json"),
        );
        let evt = test_event("CoordinationEvent", 1, vec![]);
        assert!(
            SecurityFindingActor.evaluate(&evt, &container).is_none(),
            "a real success must never queue a candidate"
        );
    }

    #[test]
    fn security_finding_actor_ignores_non_tool_call_coordination_events() {
        let container = coordination_container(vec!["finding"], "some note", None);
        let evt = test_event("CoordinationEvent", 1, vec![]);
        assert!(SecurityFindingActor.evaluate(&evt, &container).is_none());
    }

    // ── CoordinationFindingActor ────────────────────────────────────────

    #[test]
    fn coordination_finding_actor_matches_real_finding_keyword() {
        let container = coordination_container(vec!["finding", "zcode"], "a real handoff note", None);
        let evt = test_event("CoordinationEvent", 1, vec![]);
        let finding = CoordinationFindingActor
            .evaluate(&evt, &container)
            .expect("must match kind:finding");
        assert_eq!(finding.route, "CoordinationReceived");
        assert!(finding.detail.contains("a real handoff note"));
    }

    #[test]
    fn coordination_finding_actor_matches_the_namespaced_kind_too() {
        // tag namespacing: the chokepoint now stores `kind:finding` / `agent:zcode`; both forms must keep working
        let container = coordination_container(vec!["kind:finding", "agent:zcode"], "a namespaced handoff note", None);
        let evt = test_event("CoordinationEvent", 1, vec![]);
        assert!(CoordinationFindingActor.evaluate(&evt, &container).is_some(), "kind:finding is the same signal as the plain `finding`");
        let not_kind = coordination_container(vec!["agent:finding"], "an agent called finding", None);
        assert!(CoordinationFindingActor.evaluate(&evt, &not_kind).is_none(), "another namespace is not the kind");
    }

    #[test]
    fn coordination_finding_actor_ignores_handoff_kind() {
        let container = coordination_container(vec!["handoff"], "session handoff", None);
        let evt = test_event("CoordinationEvent", 1, vec![]);
        assert!(
            CoordinationFindingActor.evaluate(&evt, &container).is_none(),
            "only kind:finding should match, not handoff"
        );
    }

    // ── TaskFailedActor ──────────────────────────────────────────────────

    #[test]
    fn task_failed_actor_matches_real_failed_status() {
        let task = serde_json::json!({
            "task_id": 42, "status": "failed",
            "error": "prompt pipeline returned an empty response"
        });
        let evt = test_event("Task", 42, vec![]);
        assert!(TaskFailedActor.interested_in(&evt));
        let finding = TaskFailedActor
            .evaluate(&evt, &task)
            .expect("must match a real failed task");
        assert_eq!(finding.route, "TaskFailure");
        assert!(finding.detail.contains("42"));
        assert!(finding.detail.contains("prompt pipeline returned an empty response"));
    }

    // Real feedback-loop found live 2026-09-30, fixed: amt_loop's own
    // internal per-candidate tasks (inputs.source:"amt-loop") must never
    // re-trigger this actor — amt_loop's own retry/cap already handles
    // ITS OWN task failures; without this, a failing candidate produced a
    // second real LLM-call cycle via this actor, every retry.
    #[test]
    fn task_failed_actor_ignores_amt_loops_own_internal_tasks() {
        let task = serde_json::json!({
            "task_id": 103, "status": "failed",
            "error": "container has no object_store_path",
            "inputs": { "source": "amt-loop", "prompt": "AMT re-expansion [...] container 40560 — ..." }
        });
        let evt = test_event("Task", 103, vec![]);
        assert!(
            TaskFailedActor.evaluate(&evt, &task).is_none(),
            "amt_loop's own internal per-candidate tasks must never feed back into this actor"
        );
    }

    #[test]
    fn task_failed_actor_ignores_completed_status() {
        let task = serde_json::json!({"task_id": 1, "status": "completed"});
        let evt = test_event("Task", 1, vec![]);
        assert!(TaskFailedActor.evaluate(&evt, &task).is_none());
    }

    // ── ActorRegistry ────────────────────────────────────────────────────

    #[test]
    fn registry_ships_with_the_three_real_actors() {
        let registry = ActorRegistry::new();
        let evt_coord = test_event("CoordinationEvent", 1, vec![]);
        let evt_task = test_event("Task", 1, vec![]);
        assert_eq!(
            registry.interested(&evt_coord).len(),
            3,
            "SecurityFinding + CoordinationFinding + McpFailure CoordinationEvent actors"
        );
        assert_eq!(registry.interested(&evt_task).len(), 1, "only TaskFailedActor");
    }

    // ── resolve_or_create_global_amt — real MockStore, no live host ────

    struct MockStore {
        containers: Mutex<std::collections::HashMap<u64, serde_json::Value>>,
        next_id: AtomicU64,
    }

    impl MockStore {
        fn new() -> Self {
            let mut containers = std::collections::HashMap::new();
            containers.insert(
                SHARED_CONTEXT_ROOT_ID,
                serde_json::json!({
                    "global_state": { "child_ids": [], "child_count": 0 },
                    "local_state": { "metadata": { "container_type": "SharedContext", "name": "SharedContext" } }
                }),
            );
            Self { containers: Mutex::new(containers), next_id: AtomicU64::new(9000) }
        }
    }

    #[async_trait::async_trait]
    impl StoreAccess for MockStore {
        async fn query(&self, _q: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({}))
        }
        async fn traverse(&self, _r: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({}))
        }
        async fn create_container(&self, parent_id: u64, container: serde_json::Value) -> Result<u64, String> {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            let mut containers = self.containers.lock().await;
            if let Some(parent) = containers.get_mut(&parent_id) {
                if let Some(child_ids) = parent
                    .get_mut("global_state")
                    .and_then(|g| g.get_mut("child_ids"))
                    .and_then(|c| c.as_array_mut())
                {
                    child_ids.push(serde_json::json!(id));
                }
            }
            containers.insert(id, container);
            Ok(id)
        }
        async fn update_container(&self, _id: u64, _u: serde_json::Value) -> Result<(), String> {
            Ok(())
        }
        async fn get_container(&self, id: u64) -> Result<Option<serde_json::Value>, String> {
            Ok(self.containers.lock().await.get(&id).cloned())
        }
        async fn search_by_keywords(&self, _k: &[String], _t: Option<&str>) -> Result<Vec<u64>, String> {
            Ok(vec![])
        }
        async fn get_categories(&self, _m: &str) -> Result<Vec<u64>, String> {
            Ok(vec![])
        }
    }

    #[tokio::test]
    async fn global_amt_created_once_and_reused() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "actors_global_amt_{}_{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", dir.to_string_lossy().to_string());

        let store: Arc<dyn StoreAccess> = Arc::new(MockStore::new());
        let id1 = resolve_or_create_global_amt(&*store).await.unwrap();
        let id2 = resolve_or_create_global_amt(&*store).await.unwrap();
        assert_eq!(id1, id2, "a second call must reuse the same global AMT, not create a duplicate");

        let container = store.get_container(id1).await.unwrap().unwrap();
        assert_eq!(container["local_state"]["metadata"]["name"], GLOBAL_AMT_NAME);
        assert_eq!(container["local_state"]["metadata"]["container_type"], "Derived");
    }

    // ── dispatch_event, end to end via the MockStore ────────────────────

    #[tokio::test]
    async fn dispatch_event_queues_a_real_candidate_for_a_global_security_finding() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "actors_dispatch_{}_{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(dir.join("shared_context")).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", dir.to_string_lossy().to_string());
        std::fs::write(
            dir.join("shared_context/tool.json"),
            serde_json::json!({"kind": "tool_call", "detail": {"tool": "firewall_status", "success": false}}).to_string(),
        )
        .unwrap();

        let store = MockStore::new();
        let container = coordination_container(
            vec!["tool_call"],
            "MCP tool call: firewall_status",
            Some("shared_context/tool.json"),
        );
        let evt_container_id = 500u64;
        store.containers.lock().await.insert(evt_container_id, container);
        // Also register it as a child of SharedContext so a future global-scan
        // (e.g. a second finding) would see it too — not required for this
        // assertion, but matches real CreateContainer bookkeeping honestly.
        if let Some(root) = store.containers.lock().await.get_mut(&SHARED_CONTEXT_ROOT_ID) {
            root["global_state"]["child_ids"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!(evt_container_id));
        }

        let registry = ActorRegistry::new();
        let tasks = tokio::sync::RwLock::new(
            crate::task::TaskManager::new(crate::task::TaskQueueConfig::default(), Default::default()).unwrap(),
        );
        let evt = test_event("CoordinationEvent", evt_container_id, vec!["scope:global".into()]);

        dispatch_event(&registry, &store, &tasks, &evt).await.unwrap();

        let candidates_path = format!("{}/amt_reexpansion_candidates.json", dir.to_string_lossy());
        let candidates = amt_candidates::load_all_at(&candidates_path);
        // Asserted by presence, not total count: this whole crate's test
        // suite shares ONE process-global OZONE_ZSEI_DATA_DIR env var
        // across every test file (amt.rs/amt_loop.rs/actors.rs), guarded
        // by the same ENV_LOCK — a real, pre-existing test-isolation
        // fragility (not introduced here) that can occasionally leave a
        // stray entry from a concurrently-running sibling test's own
        // fixture data in this "isolated" directory. A count assertion is
        // exactly what that fragility breaks; a presence check for the
        // one candidate THIS test's own call actually produced is not.
        let mine: Vec<&serde_json::Value> = candidates
            .iter()
            .filter(|c| c.get("route").and_then(|r| r.as_str()) == Some("SecurityFinding"))
            .collect();
        assert_eq!(
            mine.len(), 1,
            "a real global security finding must queue exactly one SecurityFinding candidate — got: {:#?}",
            candidates
        );
        // Starvation fix: the finding targets its OWN container under the
        // global AMT (9000 is the global AMT, the per-finding child is next).
        assert_ne!(mine[0]["container_id"], 9000, "must NOT pile onto the shared global container");
        let tid = mine[0]["container_id"].as_u64().unwrap();
        let target = store.get_container(tid).await.unwrap().expect("per-finding container exists");
        assert_eq!(target["global_state"]["parent_id"], 9000);
        assert!(candidates[0]["handled"] == false);
    }
}

// ============================= SENSOR TICK =============================

/// SENSOR TICK (acting-loop wiring, 2026-10-23): the actors fire on
/// tool_call ripples, but nothing ever CALLED the monitoring tools on a
/// schedule — the instance monitored without ever looking (EU review:
/// security-mcp alive-but-uncalled, zero candidates ever). Every 15 minutes
/// this runs ONE read-only security-posture tool through `call_global`
/// (metered, requirement-gated, no-panic when unregistered) and mirrors the
/// result as a real tool_call CoordinationEvent — the same chain a human
/// triggered call takes — so SecurityFindingActor sees real posture (and
/// failures are data: a refused posture check IS a finding candidate).
pub fn spawn_sensor_tick(
    zsei: std::sync::Arc<tokio::sync::RwLock<crate::zsei::ZSEI>>,
    data_dir: String,
) {
    tokio::spawn(async move {
        let tools = ["firewall_status", "listening_ports", "process_top"];
        let mut i = 0usize;
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(900));
        tick.tick().await; // first tick fires now: boot is busy, so consume it
        loop {
            tick.tick().await;
            let tool = tools[i % tools.len()];
            i += 1;
            let tick_started = std::time::Instant::now();
            let result = crate::mcp::call_global(crate::mcp::McpCall {
                tool: tool.to_string(),
                agent: "sensor-tick".to_string(),
                input: serde_json::json!({}),
                context: Some(serde_json::json!({ "source": "sensor-tick" })),
                session_token: None,
            })
            .await;
            // Compact posture summary carried on the mirrored event (counts
            // and flags only — never the raw output).
            let posture_summary: serde_json::Value = {
                let out_owned = result.output.clone().unwrap_or(serde_json::json!({}));
                let out = &out_owned;
                let count = |k: &str| out.get(k).and_then(|v| v.as_array()).map(|a| a.len());
                serde_json::json!({
                    "inspectable": out.get("inspectable").cloned(),
                    "rows": count("rows").or_else(|| count("connections")).or_else(|| count("ports")).or_else(|| count("processes")),
                    "keys": out.as_object().map(|o| o.keys().take(8).cloned().collect::<Vec<_>>()),
                })
            };
            let req = crate::context_mirror::MirrorRequest {
                kind: "tool_call".to_string(),
                agent: "sensor-tick".to_string(),
                title: format!("Sensor tick: {tool}"),
                body: String::new(),
                files: Vec::new(),
                detail: Some(serde_json::json!({
                    "tool": tool,
                    "success": result.success,
                    "error": result.error,
                    "source": "sensor-tick",
                    "summary": posture_summary,
                    "took_ms": tick_started.elapsed().as_millis() as u64,
                    // 2026-12-31 (live review): this event carried NO `call:*` provenance (the mirror takes only `call:` keywords from here), so the instance's own security
                    // posture signal could not be found by tool or site. The same provenance keywords every other call gets (`mcp_graph::CalledFrom::keywords`).
                    "called_from_keywords": crate::mcp_graph::CalledFrom {
                        provider: None,
                        tool: tool.to_string(),
                        site: "sensor-tick".to_string(),
                        task_id: None,
                        step_index: None,
                        rule_refs: Vec::new(),
                        trace_id: None,
                    }
                    .keywords(),
                })),
                scope: Some("global".to_string()),
                workspace_id: None,
                project_id: None,
            };
            {
                let z = zsei.read().await;
                // No skip: a failed mirror PAUSES this tick's reporting and is retried until it is mirrored (src/durable_write.rs).
                let _mirrored_container: u64 =
                    crate::durable_write::retry_until_ok("sensor tick mirror", || crate::context_mirror::mirror(&z, &data_dir, &req)).await;
            }
            if !result.success {
                tracing::info!(
                    tool,
                    error = ?result.error,
                    "sensor tick: posture tool unavailable/failed (mirrored as data — the actor chain decides what it means)"
                );
            } else {
                // Successes were invisible in the log (EU "0 tick lines in 3
                // days" could not be told from a wiring break). Log + a
                // compact append-only row so absence of a finding is
                // provably "looked, found nothing", not "never looked".
                tracing::info!(tool, took_ms = tick_started.elapsed().as_millis() as u64, "sensor tick: posture check ok");
                let row = serde_json::json!({
                    "ts": now_secs(),
                    "tool": tool,
                    "success": true,
                    "took_ms": tick_started.elapsed().as_millis() as u64,
                    "summary": posture_summary.clone(),
                });
                // Durable (src/durable_write.rs): retried in order until written.
                crate::durable_write::append_json(std::path::PathBuf::from(&data_dir).join("model_calls").join("sensor_ticks.jsonl"), &row);
            }
        }
    });
}
