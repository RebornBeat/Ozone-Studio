//! GRAPH ON LINK — the full graph creation process runs by itself when a file is linked, changes, or the workspace loads (operator 2026-11-11:
//! "rerun through me the full graph creation process on file link itself and when a file is linked and folder and etc"; "every modality should have
//! something like a call graph working with entrypoints").
//!
//! WHAT IT RUNS: exactly what `/orchestrate` runs for an attached file (`orchestrator/mod.rs` STEP 0, `graphs.rs::process_modality`):
//!   modality detection (`ModalityType::from_path`, the one shared extension table) → the shared reader (`file_reader.rs`: whole text for text-shaped
//!   modalities, the typed by-path input for the rest, a recorded reason when a file needs parameters it does not state) → the modality pipeline's `Analyze` of the WHOLE file
//!   (never cut, never refused for size) → the same pipeline's `CreateGraph` (`link_to_existing: true` where the action has it — text / code / math; the durable per-file ModalityGraph
//!   container, linked at creation, keywords/validation through the ordinary write path) → the graph's ENTRIES (`graph_fanout::digest_graph`: explicit
//!   `analysis.entry_points` for code, otherwise the roots — nodes with no inbound structural edge — for every other modality).
//!   There is no prompt, so the walk's prompt-relative file-role classification does not apply; what applies is recorded (see REPORT).
//!
//! TRIGGERS (all land in ONE queue, processed one at a time):
//!   * a `FileReference` container is CREATED (file link; a folder link creates one per direct child file, so a folder is covered file by file);
//!   * a `FileReference` is UPDATED (the file beacon rippled a real mtime/size change — `file_beacon.rs`);
//!   * WORKSPACE LOAD: one sweep at boot over every registered `FileReference` (a file edited while the host was down; a link made before this
//!     actor existed). The sweep is the same code path as the events.
//!
//! IDEMPOTENT BY CONTENT: the file is hashed (blake3, streamed — no size ceiling) and the result is recorded in `graph_on_link_ledger.json`
//! (data dir). The same content is never processed twice; a changed file is a NEW task (`rerun_of` the previous one) — a completed task is final.
//!
//! WORK-ORDER SEMANTICS: each (file, content) is a `wo_graph` task in the existing task system (`task/mod.rs create_work_task`); its checklist is
//!   `classify` (modality + pipeline identified) · `analyze` (the pipeline analysed the file) · `graph` (the ModalityGraph container was created) ·
//!   `entries` (the graph's entries were read back). Each item is ticked ONLY by the real event that completes it; the task completes exactly when
//!   all four are done (`TaskManager::settle`). A failed step leaves the task OPEN with the error recorded in the ledger and logged; the next trigger for
//!   the same content resumes from the failed step (failure pauses and resumes; nothing is dropped, nothing is fabricated).
//!
//! GUARDS: a host-memory floor only (`OZONE_MIN_AVAIL_MB`, default 1536 — the same silent-death guard the task executor uses): below it the worker
//!   WAITS, it never drops a job. No cap on files, queue length or file size. Runs at `CallPriority::Loop`, labelled origin `graph-on-link`.
//! PRIVACY: reads `FileReference` containers and the files they point at; announces nothing (no marketplace/peer publication, nothing from ui-ingest
//!   or McpEntity); the ledger and tasks stay in the local data dir.
//! SWITCH: `OZONE_GRAPH_ON_LINK` — ON unless set to `off`, `0` or `false` (a host opts out in its own config).
//!
//! LINK ↔ WALK ALIGNMENT (operator 2026-11-11: file link ALWAYS runs first and captures the non-semantic / structural graph; the walk adds the intelligence
//! on top; both know the other's state — docs/evidence/graph-link-walk-alignment/REPORT.md). The ledger row of a file is the one state both read:
//!   `hash` (the content), `graph_id`, `structural_done` (the pipeline's native graph exists), `created_by` (`link` | `walk`), `task_id` (the wo_graph task),
//!   `semantic_layers` (append-only: what the walk later added, e.g. its prompt-relative file role — it never replaces or edits the structural graph).
//! Both paths take the SAME per-path async lock (`claim`) before they look at the ledger, so there is never a parallel second graph for one content:
//!   * the worker runs first (normal case): the walk finds `graph_id` for the current content hash and REUSES it;
//!   * the worker is mid-run: the walk AWAITS the lock (it never fails open and never builds a second graph), then reuses;
//!   * nothing exists yet (queue not reached / switch off / earlier failure): the walk builds the graph through its own pipeline calls and records it in the
//!     ledger (`record_created`); the worker later finds `graph_id` for that hash, skips analyze/create and completes the remaining checklist items;
//!   * the file changed since: the hash differs, so nothing is reused — a NEW graph and a NEW wo_graph task (`rerun_of` the previous one, completed is final).

use super::{PipelineExecutor, StoreAccess};
use crate::task::TaskManager;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::RwLock;

const FILE_NAME_PREFIX: &str = "File: ";
const LEDGER_FILE: &str = "graph_on_link_ledger.json";
const TASK_KIND: &str = "wo_graph";

/// ON unless explicitly switched off (operator ruling 2026-11-11: every switch defaults ON).
pub fn enabled() -> bool {
    !matches!(
        std::env::var("OZONE_GRAPH_ON_LINK").ok().map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off") | Some("0") | Some("false")
    )
}

fn data_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ── ledger ────────────────────────────────────────────────────────────────────────────────────────────

fn ledger_path() -> std::path::PathBuf {
    data_dir().join(LEDGER_FILE)
}

fn load_ledger() -> serde_json::Map<String, Value> {
    std::fs::read_to_string(ledger_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn save_ledger(rows: &serde_json::Map<String, Value>) {
    let path = ledger_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // durable_write::replace = write-then-rename, retried in order until applied (no-skip sweep 2026-11-12; a failed write used to be swallowed)
    if let Ok(text) = serde_json::to_string_pretty(&Value::Object(rows.clone())) {
        crate::durable_write::replace(&path, text.into_bytes());
    }
}

/// One lock around every read-modify-write of the ledger file (the worker and the walk both write it).
static LEDGER_LOCK: Mutex<()> = Mutex::new(());

fn put_row(container_id: u64, row: Value) {
    put_row_key(&container_id.to_string(), row);
}

/// Write one ledger row. For the SAME content the keys the walk owns (`semantic_layers`, `previous_task_id`), the specialist-reader rows (`specialists`) and who created the graph (`created_by`) are
/// carried over from the old row, so a worker update never erases what the walk recorded (and the other way round).
fn put_row_key(key: &str, mut row: Value) {
    let _g = LEDGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rows = load_ledger();
    let old = rows.get(key).cloned().unwrap_or(Value::Null);
    let same = old["hash"].as_str().is_some() && old["hash"] == row["hash"];
    if let Some(r) = row.as_object_mut() {
        let created_by = if same { old["created_by"].as_str().unwrap_or("link").to_string() } else { "link".to_string() };
        r.entry("created_by".to_string()).or_insert(json!(created_by));
        if same {
            for k in ["semantic_layers", "previous_task_id", "specialists"] {
                if let Some(v) = old.get(k) {
                    r.entry(k.to_string()).or_insert(v.clone());
                }
            }
        }
    }
    rows.insert(key.to_string(), row);
    save_ledger(&rows);
}

// ── graph requests from tools (2026-11-30, operator ruling: ONE graph per file — the modality pipeline's Analyze → CreateGraph, layered by
//    the walks; the graph tool must not build a second one) ─────────────────────────────────────────────────────────────────────────────

static REQUESTS: OnceLock<(Arc<dyn StoreAccess>, tokio::sync::mpsc::UnboundedSender<Job>)> = OnceLock::new();

/// The host graph of a LINKED file. The file must already be linked (FileLink / `ozone_link`): linking stays an explicit act. Its graph-on-link
/// job is queued (idempotent: same content = the existing graph) and its ledger row is returned once the job reached a terminal state, or after
/// `wait_s` with `"pending": true` (never a guessed result). An unlinked path is an error naming the fix.
pub async fn graph_for_path(path: &str, wait_s: u64) -> Result<Value, String> {
    let (store, tx) = REQUESTS.get().ok_or("graph-on-link is not running (OZONE_GRAPH_ON_LINK is off, or the host is still starting)")?;
    let real = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?.to_string_lossy().to_string();
    let refs = crate::file_beacon::discover_file_references(&**store).await;
    let cid = refs.iter().find(|(_, p)| std::fs::canonicalize(p).map(|c| c.to_string_lossy() == real.as_str()).unwrap_or(false) || *p == real).map(|(c, _)| *c)
        .ok_or_else(|| format!("{real} is not linked: link it first (FileLink / ozone_link) — the host then builds its graph; a tool never builds a second one"))?;
    let job = job_for(&**store, cid, "graph-request").await.ok_or_else(|| format!("FileReference {cid} has no readable path"))?;
    tx.send(job).map_err(|_| "the graph-on-link worker has stopped".to_string())?;
    let terminal = ["complete", "awaiting_extractor", "malformed", "file_missing", "failed_read", "failed_analyze", "failed_create_graph", "failed_extract"];
    let deadline = std::time::Instant::now() + Duration::from_secs(wait_s);
    loop {
        let row = load_ledger().get(&cid.to_string()).cloned().unwrap_or(Value::Null);
        let st = row["status"].as_str().unwrap_or("");
        if terminal.contains(&st) { return Ok(json!({"container_id": cid, "path": real, "row": row})); }
        if std::time::Instant::now() >= deadline { return Ok(json!({"container_id": cid, "path": real, "row": row, "pending": true})); }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

// ── link ↔ walk: the shared claim ─────────────────────────────────────────────────────────────────────

static PATH_LOCKS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();

/// The async lock of one file path (held across the whole structural-graph job by whoever builds it; never held across the std ledger lock).
fn path_lock(path: &str) -> Arc<tokio::sync::Mutex<()>> {
    let m = PATH_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    g.entry(path.to_string()).or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))).clone()
}

/// Which ledger row belongs to this (path, content) and its current value. Rows are keyed by the FileReference container id; the walk may not know it,
/// so a row for the same path is found by scanning, and with no row at all the walk's row is keyed `path:<path>` — the worker adopts it (same content)
/// into the container-id row the first time it claims the path.
fn resolve_row(path: &str, hash: &str, container_id: Option<u64>) -> (String, Value) {
    let _g = LEDGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rows = load_ledger();
    let alias = format!("path:{path}");
    let key = match container_id {
        Some(c) => c.to_string(),
        None => rows
            .iter()
            .filter(|(_, v)| v["path"].as_str() == Some(path))
            .max_by_key(|(_, v)| (v["hash"].as_str() == Some(hash), v["at"].as_u64().unwrap_or(0)))
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| alias.clone()),
    };
    let mut prev = rows.get(&key).cloned().unwrap_or(Value::Null);
    if container_id.is_some() && prev["hash"].as_str() != Some(hash) {
        if let Some(mut a) = rows.get(&alias).cloned() {
            if a["hash"].as_str() == Some(hash) {
                // the walk built this content's graph before the link row existed: the container-id row adopts it
                if a.get("previous_task_id").map(|v| v.is_null()).unwrap_or(true) {
                    if let Some(t) = prev["task_id"].as_u64() {
                        a["previous_task_id"] = json!(t);
                    }
                }
                rows.remove(&alias);
                rows.insert(key.clone(), a.clone());
                save_ledger(&rows);
                prev = a;
            }
        }
    }
    (key, prev)
}

/// The holder of a file path's lock plus what the ledger said when it was taken. Dropping it releases the path.
pub(crate) struct Claim {
    _guard: tokio::sync::OwnedMutexGuard<()>,
    key: String,
    path: String,
    hash: String,
    prev: Value,
    existing: Option<u64>,
}

impl Claim {
    /// The graph already built for THIS content (by the link worker or an earlier walk), when its container still exists.
    pub(crate) fn existing_graph(&self) -> Option<u64> {
        self.existing
    }
    /// The ledger row as it was when the claim was taken.
    pub(crate) fn prev(&self) -> &Value {
        &self.prev
    }
    /// The specialist rows recorded for THIS content (a row of an older content says nothing about this one).
    pub(crate) fn done_specialists(&self) -> Value {
        if self.prev["hash"].as_str() == Some(self.hash.as_str()) { self.prev["specialists"].clone() } else { Value::Null }
    }

    /// True when there is no ledger row yet, or the row is for this very content (so rows written onto it describe this content).
    pub(crate) fn row_is_for_this_content(&self) -> bool {
        self.prev.is_null() || self.prev["hash"].as_str() == Some(self.hash.as_str())
    }

    /// Add the specialist-reader rows to this file's ledger row (so the link worker does not build them again).
    pub(crate) fn record_specialists(&self, rows: Value) {
        let mut row = load_ledger().get(&self.key).cloned().unwrap_or_else(|| json!({"path": self.path, "hash": self.hash}));
        row["specialists"] = rows;
        put_row_key(&self.key, row);
    }

    /// The walk built the structural graph itself: record it so the link worker (and every later walk) sees it. Same content → same row; a changed file
    /// keeps the old task as `previous_task_id` so the worker's new task is `rerun_of` it.
    pub(crate) fn record_created(&self, graph_id: u64, modality: &str, pipeline_id: u64, project_id: u64) {
        let mut row = json!({
            "path": self.path, "project_id": project_id, "hash": self.hash, "modality": modality, "pipeline_id": pipeline_id,
            "status": "graph_created", "trigger": "walk", "created_by": "walk", "graph_id": graph_id, "structural_done": true, "at": now_secs(),
            "note": "graph built by the walk before the link worker reached this file — the link task completes the remaining items",
        });
        let same = self.prev["hash"].as_str() == Some(self.hash.as_str());
        if let Some(r) = row.as_object_mut() {
            if same {
                if let Some(t) = self.prev.get("task_id").filter(|v| !v.is_null()) {
                    r.insert("task_id".to_string(), t.clone());
                }
            } else if let Some(t) = self.prev["task_id"].as_u64() {
                r.insert("previous_task_id".to_string(), json!(t));
            }
        }
        put_row_key(&self.key, row);
    }
}

/// Take the path's lock (AWAITING a worker or walk already building this file — never failing open, never building a second graph), then read the
/// ledger. `container_id` is the FileReference id when the caller knows it (the worker); the walk passes `None`.
pub(crate) async fn claim(store: &dyn StoreAccess, path: &str, hash: &str, container_id: Option<u64>) -> Claim {
    let guard = path_lock(path).lock_owned().await;
    let (key, prev) = resolve_row(path, hash, container_id);
    let built = matches!(prev["status"].as_str(), Some("graph_created") | Some("complete"));
    let existing = match prev["graph_id"].as_u64() {
        Some(g) if built && prev["hash"].as_str() == Some(hash) && matches!(store.get_container(g).await, Ok(Some(_))) => Some(g),
        _ => None,
    };
    Claim { _guard: guard, key, path: path.to_string(), hash: hash.to_string(), prev, existing }
}

/// The walk's entry: hash the file as it is now and take its claim. `None` when the file cannot be hashed (missing / unreadable): the walk then proceeds
/// exactly as before and records nothing.
pub(crate) async fn claim_for_file(store: &dyn StoreAccess, path: &str) -> Option<Claim> {
    let p = path.to_string();
    let hash = tokio::task::spawn_blocking(move || hash_file(&p)).await.ok()?.ok()?;
    Some(claim(store, path, &hash, None).await)
}

/// The walk's intelligence about a file's graph (its prompt-relative role, …): appended to the row's `semantic_layers`, never touching the structural
/// fields. The row is found by graph id. Append-only (each walk adds its own entry).
pub(crate) fn record_semantic_layer(graph_id: u64, kind: &str, detail: Value) {
    let _g = LEDGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rows = load_ledger();
    let mut hit = false;
    for (_, v) in rows.iter_mut() {
        if v["graph_id"].as_u64() != Some(graph_id) {
            continue;
        }
        if let Some(o) = v.as_object_mut() {
            let layers = o.entry("semantic_layers".to_string()).or_insert_with(|| json!([]));
            if let Some(a) = layers.as_array_mut() {
                a.push(json!({"kind": kind, "by": "walk", "at": now_secs(), "detail": detail.clone()}));
                hit = true;
            }
        }
    }
    if hit {
        save_ledger(&rows);
    }
}

/// Source graphs (`shared/source_graph.rs`: a file as editable parts) are written by the modality pipelines as files under `graphs/`. Registering each as a
/// container is what lets search and span-out reach them (call-site row 139, 2026-12-17). A source graph is registered once its file has a completed graph
/// (that row gives the project and the graph to link to: same file, so the link is by definition and is not judged). Idempotent. Returns how many were added.
pub(crate) async fn register_source_graphs_once(store: &dyn StoreAccess) -> usize {
    let dir = data_dir();
    let Ok(entries) = std::fs::read_dir(dir.join("graphs")) else { return 0 };
    let memo_path = dir.join("source_graphs_registered.json");
    let mut memo: serde_json::Map<String, Value> = std::fs::read_to_string(&memo_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let rows = ledger_rows(None);
    let mut added = 0usize;
    for name in entries.filter_map(|e| e.ok()?.file_name().into_string().ok()) {
        let Some(stem) = name.strip_prefix("source_").and_then(|n| n.strip_suffix(".json")) else { continue };
        if memo.contains_key(&name) {
            continue;
        }
        let Some(doc) = std::fs::read_to_string(dir.join("graphs").join(&name)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let Some(file_path) = doc["file_path"].as_str() else { continue };
        let Some((project_id, graph_id)) = rows.iter().filter(|r| r["path"].as_str() == Some(file_path)).find_map(|r| Some((r["project_id"].as_u64()?, r["graph_id"].as_u64().filter(|g| *g != 0)?))) else { continue };
        let modality = stem.rsplit_once('_').map(|(m, _)| m).unwrap_or(stem);
        let mut keywords: Vec<String> = doc["segments"].as_array().map(|a| a.iter().filter_map(|s| s["name"].as_str()).map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
        keywords.push("source graph".to_string());
        keywords.push(modality.to_lowercase());
        keywords.sort();
        keywords.dedup();
        let container = source_graph_container(project_id, file_path, modality, &name, keywords);
        let id = match store.create_container(project_id, container).await {
            Ok(id) => id,
            Err(e) => {
                tracing::warn!(file = %name, error = %e, "source graph could not be registered; retried on the next pass");
                continue;
            }
        };
        if let Err(e) = super::cross_modal_nominate::ensure_link(store, id, graph_id, "CodeAnalysis", None).await {
            tracing::warn!(container = id, graph_id, error = %e, "source graph registered but not linked to its file's graph");
        }
        memo.insert(name, json!(id));
        let tmp = memo_path.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(&memo).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &memo_path);
        }
        added += 1;
    }
    added
}

/// The container a source graph is registered as. Full shape: every field `Container` requires is here (`metadata.modality` included).
fn source_graph_container(project_id: u64, file_path: &str, modality: &str, name: &str, keywords: Vec<String>) -> Value {
    let now = now_secs();
    json!({
            "global_state": {"container_id": 0, "parent_id": project_id, "child_ids": [], "child_count": 0, "version": 1},
            "local_state": {
                "metadata": {"container_type": "ModalityGraph", "modality": "Unknown", "created_at": now, "updated_at": now, "provenance": "source_graph", "permissions": 0, "owner_id": 0,
                    "name": format!("Source of {file_path} ({modality} parts)"), "materialized_path": null},
                "context": {"categories": [], "methodologies": [], "keywords": keywords, "topics": [modality], "relationships": [], "learned_associations": [], "embedding": null},
                "storage": {"db_shard_id": null, "vector_index_ref": null, "object_store_path": format!("graphs/{name}"), "compression_type": "None"},
                "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
                "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0], "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
                "file_context": null, "code_context": null, "text_context": null, "external_ref": null
            }
    })
}

#[cfg(test)]
mod source_graph_registration_tests {
    #[test]
    fn the_registered_container_deserializes_as_a_container() {
        let v = super::source_graph_container(7, "/x/a.rs", "code", "source_code_1.json", vec!["main".to_string()]);
        let c: Result<crate::types::container::Container, _> = serde_json::from_value(v);
        assert!(c.is_ok(), "{:?}", c.err());
    }
}

/// Read-only view for `GET /callgraph/files`: the ledger rows (optionally of one project), as stored, plus each row's task state.
pub fn ledger_rows(project_id: Option<u64>) -> Vec<Value> {
    let mut out: Vec<Value> = load_ledger()
        .into_iter()
        .map(|(k, mut v)| {
            v["file_reference_id"] = json!(k.parse::<u64>().ok());
            v
        })
        .filter(|v| project_id.map(|p| v["project_id"].as_u64() == Some(p)).unwrap_or(true))
        .collect();
    out.sort_by_key(|v| std::cmp::Reverse(v["at"].as_u64().unwrap_or(0)));
    out
}

// ── entry concept per modality ────────────────────────────────────────────────────────────────────────

/// What an ENTRY means for each modality's graph. The traversal rule is generic (`graph_fanout.rs`): explicit `analysis.entry_points` when the
/// pipeline recorded them (code today), else the ROOTS — nodes with no inbound structural edge, which for every modality pipeline is its root node
/// type (verified against each pipeline's `*NodeType` enum, see docs/evidence/graph-on-link/REPORT.md). `explicit` says which case applies.
pub fn entry_concepts() -> Value {
    let rows: &[(&str, bool, &str)] = &[
        ("code", true, "functions with no caller in the file (main, exports, handlers) — recorded by the pipeline as analysis.entry_points; the call sequence follows Calls edges"),
        ("text", false, "the document's top-level sentences / clauses (roots of the grammar structure); reading order follows the order edges"),
        ("math", false, "the root expression or proof; steps follow the derivation edges"),
        ("image", false, "the image root node; objects, regions, text and faces hang under it"),
        ("audio", false, "the audio root node; segments, speakers and transcribed words follow in time order"),
        ("video", false, "the video root node; scenes → shots → keyframes follow in time order"),
        ("chemistry", false, "the molecule / reaction roots; atoms, bonds, groups and pathways hang under them"),
        ("dna", false, "the sequence root; genes, exons, variants and motifs hang under it"),
        ("eeg", false, "the recording root; channels, epochs, events and bands hang under it"),
        ("3d", false, "the scene root; collections, objects, meshes and armatures hang under it"),
        ("sound", false, "the sound-scene root; detected events and vocalizations hang under it"),
        ("biology", false, "the biology-scene root; pathways, cells and signalling events hang under it"),
        ("proteomics", false, "the proteome root; proteins, domains and structures hang under it"),
        ("haptic", false, "the haptic-scene root; contact events and force profiles hang under it"),
        ("thermal", false, "the thermal-scene root; frames, hotspots and contours hang under it"),
        ("depth", false, "the depth-scene root; point clouds, maps, planes and meshes hang under it"),
        ("imu", false, "the IMU-scene root; sample windows, attitude estimates and trajectory segments hang under it"),
        ("geospatial", false, "the geo-scene root; locations, regions, routes and trajectories hang under it"),
        ("electromagnetic", false, "the EM-scene root; spectrum snapshots, bands and detected signals hang under it"),
        ("bci", false, "the BCI session root; signals, units and epochs hang under it"),
        ("parametric_cad", false, "the CAD document root; parts, assemblies, features and sketches follow the parametric driver chain"),
        ("kinematics", false, "the kinematic system root; chains run base → end effector"),
        ("control_systems", false, "the control-system root; plant, controller, sensor and actuator form the feedback structure"),
        ("network_topology", false, "the network-scene root; hosts, subnets, zones and services hang under it"),
        ("radar", false, "the radar-scene root; range-Doppler cells, targets and tracks hang under it"),
        ("sonar", false, "the sonar-scene root; echoes, targets and tracks hang under it"),
        ("hyperspectral", false, "the hyperspectral-scene root; signatures, endmembers and abundances hang under it"),
        ("uidocument", false, "no modality pipeline binary exists for this modality yet (a library crate) — no graph is created"),
    ];
    Value::Array(rows.iter().map(|(m, explicit, text)| json!({"modality": m, "explicit_entry_points": explicit, "entry": text})).collect())
}

// ── the job queue ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Job {
    container_id: u64,
    path: String,
    project_id: u64,
    /// the project's parent when that is a Workspace (0 = none)
    workspace_id: u64,
    reason: &'static str,
}

/// Boot spawn (lib.rs, beside the ripple actors): the event subscriber, the workspace-load sweep and the single worker.
pub fn spawn(store: Arc<dyn StoreAccess>, executor: Arc<dyn PipelineExecutor>, tasks: Arc<RwLock<TaskManager>>, lanes: crate::config::PipelineConfig) {
    // cross-modal judging and node-to-node linking have their own workers (they serve walks too, so they start whether or not link-time graph creation is on)
    super::cross_modal_nominate::spawn_worker(store.clone(), executor.clone(), data_dir());
    super::cross_modal_nodes::spawn_worker(store.clone(), executor.clone(), data_dir());
    // the judged pass of every graph built in two passes (2026-12-18, master prompt 0.13 B); its queue survives a restart
    super::graph_enrichment::spawn_worker(executor.clone(), data_dir());
    if !enabled() {
        tracing::info!("graph-on-link: OFF (OZONE_GRAPH_ON_LINK) — file links will not create graphs on their own");
        return;
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Job>();
    // 2026-11-30 (divergence fix): the queue + store are reachable by `graph_for_path`, so a TOOL asking for a file's graph gets THIS graph
    let _ = REQUESTS.set((store.clone(), tx.clone()));

    // 1. events: a file linked / a file changed
    {
        let store = store.clone();
        let tx = tx.clone();
        let mut events = crate::graph_events::GraphEventHub::global().subscribe();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(evt) => {
                        if evt.container_type != "FileReference" || !matches!(evt.event, "created" | "updated" | "linked") || evt.container_id == 0 {
                            continue;
                        }
                        if let Some(job) = job_for(&*store, evt.container_id, if evt.event == "updated" { "file-changed" } else { "file-linked" }).await {
                            let _ = tx.send(job);
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(lagged = n, "graph-on-link: missed graph events — the next boot sweep covers them");
                    }
                    Err(_) => break,
                }
            }
        });
    }

    // 2. workspace load: one sweep over every registered FileReference (the same queue, the same idempotent check)
    {
        let store = store.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            // let the store and the workspace graph come up first; a sweep that finds nothing is not an error
            tokio::time::sleep(Duration::from_secs(20)).await;
            let refs = crate::file_beacon::discover_file_references(&*store).await;
            tracing::info!(files = refs.len(), "graph-on-link: workspace-load sweep");
            for (container_id, _path) in refs {
                if let Some(job) = job_for(&*store, container_id, "workspace-load").await {
                    let _ = tx.send(job);
                }
            }
        });
    }

    // 3. one lane per (workspace, project, modality), made when its first job arrives: arrival order within a lane, one job at a time there.
    // A job holds a permit at each capped level above it (workspace, then project) and one of the graph-job limit, itself never above the
    // global pipeline ceiling; its pipeline calls pass the gate under the same levels. A long document holds only its own lane.
    tokio::spawn(async move {
        let ceiling = Arc::new(tokio::sync::Semaphore::new(lanes.graph_lanes.clamp(1, lanes.max_concurrent_pipelines.max(1)))); // graph jobs, never above the global ceiling
        let mut pools: std::collections::HashMap<String, Arc<tokio::sync::Semaphore>> = std::collections::HashMap::new();
        let mut open: std::collections::HashMap<(u64, u64, String), tokio::sync::mpsc::UnboundedSender<Job>> = std::collections::HashMap::new();
        while let Some(job) = rx.recv().await {
            let modality = crate::types::modality::ModalityType::from_path(&job.path).path_name().to_string();
            // outermost level first; a job holds a permit at every capped level above it (one order everywhere: no deadlock)
            let mut levels = Vec::new();
            for (key, cap) in lanes.levels(job.project_id, job.workspace_id) {
                levels.push(pools.entry(key).or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(cap))).clone());
            }
            levels.push(ceiling.clone());
            let lane = open.entry((job.workspace_id, job.project_id, modality)).or_insert_with(|| {
                let (lane_tx, lane_rx) = tokio::sync::mpsc::unbounded_channel::<Job>();
                spawn_lane(store.clone(), executor.clone(), tasks.clone(), lane_rx, tx.clone(), levels);
                lane_tx
            });
            let _ = lane.send(job);
        }
    });
}

fn spawn_lane(store: Arc<dyn StoreAccess>, executor: Arc<dyn PipelineExecutor>, tasks: Arc<RwLock<TaskManager>>, mut rx: tokio::sync::mpsc::UnboundedReceiver<Job>, retry_tx: tokio::sync::mpsc::UnboundedSender<Job>, levels: Vec<Arc<tokio::sync::Semaphore>>) {
    tokio::spawn(crate::pipeline::gate::with_priority(
        crate::pipeline::gate::CallPriority::Loop,
        crate::keyword_program::with_origin(crate::keyword_program::Origin::actor("graph-on-link"), async move {
            let mut attempts: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
            while let Some(job) = rx.recv().await {
                let mut held = Vec::new(); // workspace, project, graph ceiling; never closed
                for level in &levels {
                    held.push(level.acquire().await);
                }
                wait_for_memory().await;
                let lane = format!("graph:{}", job.container_id); // one task per file
                if let Err(e) = crate::pipeline::gate::in_lane(lane, job.project_id, job.workspace_id, process_job(&*store, &*executor, &tasks, &job)).await {
                    // NO SKIP (operator 2026-11-11): a job that did not finish is NOT left for "the next trigger". It is re-queued after a growing delay
                    // (5 s doubling, held at 60 s) and retried until it succeeds; the failure stays visible in the ledger row (`failed_*`) meanwhile.
                    // Re-queued from a side task so one failing file never blocks the files behind it.
                    // A HOLD IS A DECISION, NOT A FAILURE (live review 2026-12-31): an error that carries the jurisdiction hold marker means the gate is waiting for
                    // a person or a judgment (e.g. content bound for an unverified region with a card-shaped number). Retrying such a job every 60 s forever made
                    // 284 identical attempts in 17 hours (a decision row and re-done analysis each time, through two restarts). A held job is parked: it is
                    // retried when an awaiting item changes (`awaiting::await_wake`, at least 60 s after the last attempt) or, at the latest, at the awaiting
                    // backoff ceiling. It is still retried, never dropped (NO SKIP), and its attempt count does not grow.
                    let held = e.contains(super::jurisdiction::policy::AWAITING_PREFIX);
                    let n = attempts.entry(job.container_id).or_insert(0u32);
                    if !held {
                        *n = n.saturating_add(1);
                    }
                    let delay = if held {
                        Duration::from_secs(super::awaiting::BACKOFF_CEILING_SECS)
                    } else {
                        Duration::from_secs((5u64.saturating_mul(1u64 << (*n - 1).min(4))).min(60))
                    };
                    tracing::warn!(container_id = job.container_id, path = %job.path, reason = job.reason, attempt = *n, held, retry_in_s = delay.as_secs(), error = %e, "graph-on-link: job did not finish — it is retried until it does");
                    let tx = retry_tx.clone();
                    tokio::spawn(async move {
                        if held {
                            // woken by any awaiting-item change (a resolution, a new hold), but never sooner than 60 s after this attempt
                            tokio::select! {
                                _ = tokio::time::sleep(delay) => {}
                                _ = super::awaiting::await_wake().notified() => { tokio::time::sleep(Duration::from_secs(60)).await; }
                            }
                        } else {
                            tokio::time::sleep(delay).await;
                        }
                        let _ = tx.send(job);
                    });
                } else {
                    attempts.remove(&job.container_id);
                }
            }
        }),
    ));
}

async fn wait_for_memory() {
    crate::wait_for_memory_floor("graph-on-link job").await;
}

/// A job for one FileReference container: its real path (the `File: <path>` naming every linking pipeline writes) and its project.
async fn job_for(store: &dyn StoreAccess, container_id: u64, reason: &'static str) -> Option<Job> {
    let c = store.get_container(container_id).await.ok()??;
    let path = c["local_state"]["metadata"]["name"].as_str()?.strip_prefix(FILE_NAME_PREFIX)?.to_string();
    // the project is the parent container when that parent is a Project (a no-project ad-hoc link has project 0, like the walk)
    let parent_id = c["global_state"]["parent_id"].as_u64().unwrap_or(0);
    let mut project_id = 0;
    let mut workspace_id = 0;
    if parent_id != 0 {
        if let Ok(Some(p)) = store.get_container(parent_id).await {
            if p["local_state"]["metadata"]["container_type"].as_str() == Some("Project") {
                project_id = parent_id;
                let above = p["global_state"]["parent_id"].as_u64().unwrap_or(0);
                if let Ok(Some(w)) = store.get_container(above).await {
                    if w["local_state"]["metadata"]["container_type"].as_str() == Some("Workspace") {
                        workspace_id = above;
                    }
                }
            }
        }
    }
    Some(Job { container_id, path, project_id, workspace_id, reason })
}

// ── hashing ───────────────────────────────────────────────────────────────────────────────────────────

/// blake3 of the whole file, streamed (no size ceiling, no whole-file buffer).
fn hash_file(path: &str) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize().as_bytes()))
}

// ── payloads (the same shapes the walk sends; see graphs.rs::process_modality / mod.rs STEP 0) ────────

use super::graphs::file_reader::{self, Prepared};

// ── one job ───────────────────────────────────────────────────────────────────────────────────────────

fn ledger_row(job: &Job, hash: &str, modality: &str, pipeline_id: u64, status: &str, extra: Value) -> Value {
    let mut row = json!({
        "path": job.path, "project_id": job.project_id, "hash": hash, "modality": modality, "pipeline_id": pipeline_id,
        "status": status, "trigger": job.reason, "at": now_secs(),
        "structural_done": matches!(status, "graph_created" | "complete"),
    });
    if let (Some(r), Some(e)) = (row.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            r.insert(k.clone(), v.clone());
        }
    }
    row
}

/// Tick one checklist item with a SHORT-LIVED read guard on the outer task-manager lock. (R2 review: `process_job` held one guard across the whole pipeline
/// `Analyze` / `CreateGraph` await — minutes for a large file — so a pending writer of that lock (assistant / AMT loop) queued behind it and, the lock being
/// fair, every later `read()` (task routes, walks) queued behind the writer.)
async fn tick(tasks: &Arc<RwLock<TaskManager>>, task_id: u64, key: &str, evidence: &str) {
    tasks.read().await.complete_item(task_id, key, evidence, "graph-on-link").await;
}

async fn process_job(store: &dyn StoreAccess, executor: &dyn PipelineExecutor, tasks: &Arc<RwLock<TaskManager>>, job: &Job) -> Result<(), String> {
    // 1. the content as it is NOW
    let hash_path = job.path.clone();
    let hashed = tokio::task::spawn_blocking(move || hash_file(&hash_path)).await.map_err(|e| e.to_string()).and_then(|r| r);
    let hash = match hashed {
        Ok(h) => h,
        Err(e) => {
            // A linked file that no longer EXISTS is the one thing a retry loop cannot change (an external deletion). It is visible as
            // `file_missing` (shown in /callgraph/files) and resumes by itself: the file beacon's created/updated event re-triggers the job when it
            // reappears. Any other read failure (permissions, I/O) is a real failure → Err → retried until it succeeds.
            if !std::path::Path::new(&job.path).exists() {
                let prev = load_ledger().get(&job.container_id.to_string()).cloned().unwrap_or(Value::Null);
                if prev["status"].as_str() != Some("file_missing") {
                    put_row(job.container_id, ledger_row(job, "", "", 0, "file_missing", json!({"error": e})));
                }
                return Ok(());
            }
            put_row(job.container_id, ledger_row(job, "", "", 0, "failed_read", json!({"error": e.clone()})));
            return Err(format!("{}: could not be hashed: {e}", job.path));
        }
    };
    // the path's lock: if the walk is building this file's graph right now we wait for it (and then find it in the ledger); the walk waits for us the same way
    let claim = claim(store, &job.path, &hash, Some(job.container_id)).await;
    let prev = claim.prev().clone();
    let same_content = prev["hash"].as_str() == Some(hash.as_str());
    if same_content && prev["status"].as_str() == Some("complete") {
        // this content was already processed: the graph exists. TRANSITION (2026-12-02): a file processed before the specialist readers existed (or whose specialist
        // run failed) gets its specialist graph now — the existing graph is kept as it is, only cross-referenced.
        let base = prev["graph_id"].as_u64().map(|g| (prev["modality"].as_str().unwrap_or("text").to_string(), g));
        run_specialists(executor, job, base).await;
        return Ok(());
    }

    // 2. classify → EXTRACTOR (2026-11-26, EDITED, uncompiled/untested). The linker and the extractor are two different things (operator): a linked file is never
    //    refused here. ONE routing table (`modality_ext::route`): a host modality pipeline (continue below), a graph-mcp extractor (graph_build on the graph tool,
    //    which records the graph and links it to this file's container), or no extractor yet → a visible `awaiting_extractor` row with the reason (not retried;
    //    it re-runs when the file changes or when an extractor is added). The old "not_accepted" status is retired (the rule behind it was not the operator's).
    let modality_type = crate::types::modality::ModalityType::from_path(&job.path);
    if modality_type == crate::types::modality::ModalityType::Unknown {
        match crate::types::modality::modality_ext::route(&job.path) {
            crate::types::modality::modality_ext::Route::GraphTool(m) => {
                match graph_tool_build(m, &job.path).await {
                    Ok(gid) => { put_row(job.container_id, ledger_row(job, &hash, m, 0, "complete", json!({"extractor": format!("graph-mcp:{m}"), "graph_container_id": gid}))); return Ok(()); }
                    Err(e) => { put_row(job.container_id, ledger_row(job, &hash, m, 0, "failed_extract", json!({"extractor": format!("graph-mcp:{m}"), "error": e.clone()}))); return Err(e); }
                }
            }
            crate::types::modality::modality_ext::Route::NoExtractorYet(reason) => {
                // a specialist reader reads it (`.kgml`, `.sif`, a network dump with no extension): that is its extractor, not a gap
                if !crate::types::modality::modality_ext::specialist_readers(&job.path).is_empty() {
                    let done = if same_content { prev["specialists"].clone() } else { Value::Null };
                    let rows = super::specialist_readers::run(executor, &job.path, job.project_id, None, &done).await;
                    let first = rows.iter().find_map(|r| r["graph_id"].as_u64().map(|g| (g, r["modality"].as_str().unwrap_or("").to_string(), r["pipeline_id"].as_u64().unwrap_or(0))));
                    return match first {
                        Some((gid, modality, pid)) => { put_row(job.container_id, ledger_row(job, &hash, &modality, pid, "complete", json!({"graph_id": gid, "specialists": rows}))); Ok(()) }
                        // recorded with the reader's own reason; it re-runs on the next trigger (file change / boot sweep), never in a hot loop
                        None => { put_row(job.container_id, ledger_row(job, &hash, "", 0, "failed_extract", json!({"specialists": rows}))); Ok(()) }
                    };
                }
                if !(same_content && prev["status"].as_str() == Some("awaiting_extractor")) {
                    put_row(job.container_id, ledger_row(job, &hash, "", 0, "awaiting_extractor", json!({"reason": reason})));
                    // E10 §A 42 (2026-12-01): the missing extractor is a CAPABILITY GAP in the established closure family — recorded once per
                    // format (record_capability_gaps: the CapabilityGap meta ripple, a methodology gap drafted around it, the Marketplace
                    // "wanted" row). "Is creating it needed now?" is the closure's strength-N necessity vote (`close_capability_gaps`) where a
                    // walk needs the format; a link alone never auto-creates a tool.
                    let ext = std::path::Path::new(&job.path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if !ext.is_empty() {
                        super::tool_binding::record_capability_gaps(&[super::tool_binding::GapInput {
                            kind: "extractor".to_string(),
                            name: format!("extractor for .{ext} files"),
                            source: "graph_on_link".to_string(),
                            detail: format!("{} linked; no extractor reads it: {}", job.path, reason),
                        }]);
                    }
                }
                return Ok(());
            }
            crate::types::modality::modality_ext::Route::Host(_) => {} // unreachable for Unknown (the same table), falls through honestly
        }
    }
    // 2026-11-26: well-formedness is an EXTRACTION check now (the file is linked regardless). A malformed file of a host-read type gets a visible `malformed`
    // row with the reason and is NOT retried in a loop — it re-runs when the file changes (new hash).
    if let Err(why) = crate::types::modality::modality_ext::accept(&job.path) {
        if !(same_content && prev["status"].as_str() == Some("malformed")) {
            put_row(job.container_id, ledger_row(job, &hash, modality_type.path_name(), 0, "malformed", json!({"reason": why})));
        }
        return Ok(());
    }
    let modality = modality_type.path_name().to_string();
    let pipeline_id = super::graphs::pipeline_id_for_modality(&modality);
    if pipeline_id == 0 {
        return Err(format!("{}: modality {modality} has no pipeline — the extension table and the pipeline map disagree", job.path));
    }

    // 3. read through the ONE shared reader (file_reader.rs): text-shaped modalities as the WHOLE text (never cut), the rest as the typed input their pipeline
    //    takes (it opens the file by path itself). A read failure is a real failure: recorded on the ledger row and returned, so the worker retries it.
    let prepared = match file_reader::prepare(&job.path, pipeline_id).await {
        Ok(p) => p,
        Err(e) => {
            put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "failed_read", json!({"error": e.clone()})));
            return Err(e);
        }
    };

    // 4. the work-order task for this (file, content): a changed file is a NEW task, `rerun_of` the previous one (completed is final)
    let key = format!("file:{}:{}", job.container_id, &hash[..16.min(hash.len())]);
    let title = format!("Graph creation for {} ({})", job.path, modality);
    let items: Vec<(String, String)> = [
        ("classify", "the file's modality and modality pipeline are identified"),
        ("analyze", "the modality pipeline analysed the whole file"),
        ("graph", "the ModalityGraph container was created and linked"),
        ("entries", "the graph's entries (call-graph entry points / roots) were read back"),
    ]
    .iter()
    .map(|(k, t)| (k.to_string(), t.to_string()))
    .collect();
    let task_id = {
        let tm = tasks.read().await;
        // idempotent on (parent, kind, key) for the same content; `rerun_of` only when the content changed since the last task
        // same content: no rerun — unless the walk built the graph first and left the previous content's task for us (`previous_task_id`) and no task exists yet
        let rerun_of = if same_content {
            if prev["task_id"].is_null() { prev["previous_task_id"].as_u64() } else { None }
        } else {
            prev["task_id"].as_u64()
        };
        tm.create_work_task(None, TASK_KIND, &key, &title, &items, rerun_of, None).await
    };
    let Some(task_id) = task_id else { return Err("could not create the work-order task".into()) };
    tick(tasks, task_id, "classify", &format!("modality {modality}, pipeline {pipeline_id}")).await;

    // resume point: a graph already created for THIS content (an earlier run stopped before `entries`)
    let mut graph_id = if same_content { claim.existing_graph() } else { None };

    // 5. analyze + create the graph (skipped when this content already has its graph)
    if graph_id.is_none() {
        let analyze_in = match prepared {
            Prepared::Text(text) => file_reader::text_analyze_input(pipeline_id, &text, &[modality.clone()], &job.path),
            Prepared::Action(a) => a,
        };
        let analysis = match executor.execute(pipeline_id, analyze_in).await {
            Ok(a) => a,
            Err(e) => {
                put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "failed_analyze", json!({"task_id": task_id, "error": e.clone()})));
                return Err(format!("analyze failed: {e}"));
            }
        };
        if let Some(err) = file_reader::analysis_failure(&analysis) {
            if file_reader::is_missing_capability(&err) {
                // a visible gap (the route table's awaiting-extractor meaning), never a fault retried forever
                put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "awaiting_extractor", json!({"task_id": task_id, "reason": err.clone()})));
                return Ok(());
            }
            put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "failed_analyze", json!({"task_id": task_id, "error": err.clone()})));
            return Err(format!("analyze failed: {err}"));
        }
        tick(tasks, task_id, "analyze", "pipeline Analyze returned").await;
        let created = match executor.execute(pipeline_id, file_reader::with_source_file(pipeline_id, file_reader::create_graph_input(pipeline_id, &analysis, job.project_id), &job.path)).await {
            Ok(g) => g,
            Err(e) => {
                put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "failed_create_graph", json!({"task_id": task_id, "error": e.clone()})));
                return Err(format!("CreateGraph failed: {e}"));
            }
        };
        let Some(gid) = file_reader::graph_id_of(pipeline_id, &created) else {
            let msg = "CreateGraph returned no graph_id".to_string();
            put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "failed_create_graph", json!({"task_id": task_id, "error": msg.clone()})));
            return Err(msg);
        };
        tick(tasks, task_id, "graph", &format!("ModalityGraph container {gid} created (link_to_existing)")).await;
        graph_id = Some(gid);
        put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "graph_created", json!({"task_id": task_id, "graph_id": gid})));
    } else {
        // resumed: the earlier run already ticked analyze/graph; complete_item is idempotent and keeps the original evidence
        let by = if prev["created_by"].as_str() == Some("walk") { "built by the walk's attached-file step (same pipeline calls)" } else { "created in an earlier run of this content" };
        tick(tasks, task_id, "analyze", &format!("analysed — {by}")).await;
        tick(tasks, task_id, "graph", &format!("ModalityGraph container {} {by}", graph_id.unwrap_or(0))).await;
    }
    let gid = graph_id.unwrap_or(0);

    // 6. entries: read the graph back and digest it by the modality's rule (explicit entry points for code, else the roots)
    let digest = read_digest(store, gid).await;
    match digest {
        Some(d) => {
            let ev = format!("{} nodes, {} edges; entries: {}", d.nodes, d.edges, if d.entries.is_empty() { "none found".to_string() } else { d.entries.join(", ") });
            tick(tasks, task_id, "entries", &ev).await;
            put_row(
                job.container_id,
                ledger_row(job, &hash, &modality, pipeline_id, "complete", json!({"task_id": task_id, "graph_id": gid, "nodes": d.nodes, "edges": d.edges, "entries": d.entries})),
            );
            run_specialists(executor, job, Some((modality.clone(), gid))).await;
            // a linked file's graph is offered to the cross-modal judge with the project's other graphs. Only queued here: the votes run in their own worker, not under this file's claim or lane
            super::cross_modal_nominate::request_project_pass(job.project_id);
        }
        None => {
            // the graph container exists but its graph file could not be read back yet: the task stays OPEN, honestly; the next trigger retries only this step
            put_row(job.container_id, ledger_row(job, &hash, &modality, pipeline_id, "graph_created", json!({"task_id": task_id, "graph_id": gid, "note": "graph file not readable yet — entries pending"})));
        }
    }
    Ok(())
}

/// Run the specialist readers still missing for this file and add their rows to its ledger row (`specialists`). The base graph is never touched.
async fn run_specialists(executor: &dyn PipelineExecutor, job: &Job, base: Option<(String, u64)>) {
    if crate::types::modality::modality_ext::specialist_readers(&job.path).is_empty() {
        return;
    }
    let mut row = load_ledger().get(&job.container_id.to_string()).cloned().unwrap_or(Value::Null);
    let done = row["specialists"].clone();
    let rows = super::specialist_readers::run(executor, &job.path, job.project_id, base.as_ref().map(|(m, g)| (m.as_str(), *g)), &done).await;
    if rows.is_empty() || !row.is_object() {
        return;
    }
    row["specialists"] = Value::Array(rows);
    put_row(job.container_id, row);
}

/// The digest of a ModalityGraph container's graph FILE (`storage.object_store_path`, relative to the data dir — the same read `span_out` does).
pub(crate) async fn read_digest(store: &dyn StoreAccess, graph_container_id: u64) -> Option<super::graph_fanout::GraphDigest> {
    let c = store.get_container(graph_container_id).await.ok()??;
    let rel = c["local_state"]["storage"]["object_store_path"].as_str()?.to_string();
    let base = data_dir().to_string_lossy().to_string();
    super::span_out::read_graph_digest(&base, &rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_defaults_on() {
        // the default (unset) is ON; only an explicit off/0/false turns it off
        std::env::remove_var("OZONE_GRAPH_ON_LINK");
        assert!(enabled());
    }

    #[test]
    fn payloads_match_the_walk_shapes() {
        let a = file_reader::text_analyze_input(101, "fn main(){}", &["code".to_string()], "/x/a.rs");
        assert_eq!(a["action"]["type"], "Analyze");
        assert_eq!(a["action"]["code"], "fn main(){}");
        assert!(a["action"]["language"].is_null());
        assert_eq!(a["action"]["file_path"], "/x/a.rs");
        let m = file_reader::text_analyze_input(105, "x+1", &["math".to_string()], "/x/a.tex");
        // 2026-12-26: the math content is read as an expression and, when it holds more than one line, as a proof
        assert_eq!(m["action"]["type"], "AnalyzeContent");
        assert_eq!(m["action"]["content"], "x+1");
        let p = file_reader::text_analyze_input(105, "Theorem: x + 0 = x.\nLet x be real.\nThen x + 0 = x.", &["math".to_string()], "/x/a.tex");
        assert_eq!(p["action"]["type"], "AnalyzeContent");
        let g = file_reader::create_graph_input(100, &json!({"analysis": {"k": 1}}), 7);
        assert_eq!(g["action"]["link_to_existing"], true);
        assert_eq!(g["action"]["project_id"], 7);
    }

    #[test]
    fn graph_id_is_never_minted() {
        assert_eq!(file_reader::graph_id_of(101, &json!({"graph_id": 42})), Some(42));
        assert_eq!(file_reader::graph_id_of(105, &json!({"result": {"graph_id": 9}})), Some(9));
        assert_eq!(file_reader::graph_id_of(101, &json!({})), None);
    }

    #[test]
    fn every_modality_has_an_entry_concept() {
        let v = entry_concepts();
        assert!(v.as_array().map(|a| a.len() >= 28).unwrap_or(false));
    }
}

/// 2026-11-26 (EDITED, uncompiled/untested): extraction through the graph tool (graph-mcp `graph_build`) for formats no host pipeline reads. Called directly on the
/// tool server's loopback port with the host's internal token (the same guard every host → tool call passes); returns the recorded graph container id.
async fn graph_tool_build(modality: &str, path: &str) -> Result<u64, String> {
    let tok = crate::grpc::internal_token().ok_or("no internal token: the graph tool cannot be called")?;
    let port: u16 = std::env::var("OZONE_GRAPH_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3289);
    let body = json!({"tool": "graph_build", "input": {"modality": modality, "path": path}});
    let resp = reqwest::Client::new().post(format!("http://127.0.0.1:{port}/call")).header("x-oz-internal", tok).json(&body).send().await
        .map_err(|e| format!("graph tool (127.0.0.1:{port}) not reachable: {e} — is graph-mcp running?"))?;
    let v: Value = resp.json().await.map_err(|e| format!("graph tool answered non-JSON: {e}"))?;
    if v["success"].as_bool() != Some(true) { return Err(format!("graph tool: {}", v["error"].as_str().unwrap_or("failed"))); }
    v["recorded_container_id"].as_u64().or_else(|| v["output"]["recorded_container_id"].as_u64()).ok_or_else(|| "graph tool recorded no graph container".to_string())
}
