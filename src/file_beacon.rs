//! Real file-change → live-graph ripple. Full design:
//! docs/guides/file-beacon-design.md.
//!
//! Non-intrusive: nothing is ever written next to the user's real file, no
//! wrapping archive (explicitly not MetaStrata's `.stratum` model — see
//! the design doc for that comparison). The beacon's cache lives entirely
//! in this process's own memory, rebuilt fresh at every boot; the user's
//! file is only ever `stat`'d, never opened for writing or renamed.
//!
//! Real gap this closes: a `FileReference` container
//! (`assets/pipelines/general/file_link/main.rs`) is created once at
//! registration and never touched again — an external edit to the real
//! file is invisible to the live graph until someone re-registers it. This
//! polls every real `FileReference` container's referenced path on a real
//! interval and fires one real `UpdateContainer` when its mtime/size
//! genuinely changed since the last poll.
//!
//! Enumeration: no "list all containers of type X" query exists.
//! `SearchContainersByKeywords` needs real, non-empty, signal-bearing
//! keywords or `KeywordScan` returns nothing (confirmed directly against
//! `src/zsei/search.rs`); `ZSEIQuery::GetFileReferences` had no handler
//! when this was written (it has one since 2026-11-26: a project's
//! FileReference children, in query.rs); the per-project walk below is kept. Walks the real, working
//! path instead: `GetUserWorkspaces` → `GetProjects` → each project's real
//! `child_ids`, filtering for `ContainerType::FileReference`. Known,
//! stated-plainly limitation: only the two real user ids this project has
//! ever found live data under (0 and 1) are walked — there is no "list all
//! users" query to discover others yet.
//!
//! A `FileReference` container carries no structured mtime/size field at
//! all today (confirmed directly against `link_reference_to_graph` —
//! `object_store_path` is null, only `metadata.name` holds anything real,
//! as the `"File: {path}"` convention F2's own finding documented). The
//! real path is parsed out of that name; the change-detection cache is
//! this module's own, not read from the container.

use crate::orchestrator::StoreAccess;
use crate::types::container::{Container, ContainerType};
use crate::types::zsei::{ContainerUpdate, ZSEIQuery, ZSEIQueryResult};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Starting point per the design doc — not a considered-final value.
/// Needs live tuning against real usage once running, not a guess left
/// untuned forever (methodology-38 doctrine).
const POLL_INTERVAL_SECS: u64 = 45;

/// The only real user ids this project has ever found live data under
/// (R1/R5's own repeated finding) — no "list all users" query exists to
/// discover others. Stated plainly as a real limitation, not silently
/// assumed complete.
const KNOWN_USER_IDS: &[u64] = &[0, 1];

/// The real naming convention every linking pipeline writes (confirmed:
/// `assets/pipelines/general/file_link/main.rs`, matching F2's own
/// citation for `FileReferenceViewer.tsx`) — the only place a
/// `FileReference` container's real path lives today.
const FILE_NAME_PREFIX: &str = "File: ";

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileState {
    modified: u64,
    size: u64,
}

/// Boot-spawned, same convention as `amt_loop`'s two existing spawns in
/// `src/lib.rs`.
pub fn spawn(store: Arc<dyn StoreAccess>) {
    tokio::spawn(async move {
        let mut cache: HashMap<u64, FileState> = HashMap::new();
        let mut watch_cache: HashMap<String, FileState> = HashMap::new();
        let mut interval = tokio::time::interval(Duration::from_secs(POLL_INTERVAL_SECS));
        loop {
            interval.tick().await;
            poll_once(&*store, &mut cache).await;
            // Resources that are not linked file containers (checklists, step/evidence docs, status files): history-only, see `poll_watch`.
            let c = std::mem::take(&mut watch_cache);
            watch_cache = tokio::task::spawn_blocking(move || poll_watch(c)).await.unwrap_or_default();
        }
    });
}

async fn poll_once(store: &dyn StoreAccess, cache: &mut HashMap<u64, FileState>) {
    for (container_id, path) in discover_file_references(store).await {
        let meta = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                // MISSING FILE (2026-11-26; was a silent `continue` — "not this beacon's job"): a linked file that is GONE must not keep
                // looking current in the code / file graph (the live surgery follows the codebase through this graph). On the transition
                // present -> missing (or the first sighting after boot already missing) the beacon records a durable row in
                // `file_missing.jsonl` and ripples the container so subscribers re-read it. Nothing is deleted (the file's last versions stay
                // in history); a file that comes back is an ordinary change on the next poll.
                let gone = FileState { modified: u64::MAX, size: u64::MAX };
                if cache.insert(container_id, gone) != Some(gone) {
                    let data = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                    crate::durable_write::append_json(std::path::Path::new(&data).join("file_missing.jsonl"), &serde_json::json!({
                        "ts": chrono::Utc::now().to_rfc3339(), "container_id": container_id, "path": path, "error": e.to_string(),
                        "kind": if e.kind() == std::io::ErrorKind::NotFound { "missing" } else { "unreadable" }
                    }));
                    tracing::warn!(container_id, path = %path, error = %e, "file beacon: linked file is missing / unreadable — recorded and rippled");
                    if let Err(er) = ripple_change(store, container_id).await { tracing::warn!(container_id, error = %er, "file beacon: ripple for a missing file failed"); }
                }
                continue;
            }
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64) // millis (R2 review: whole seconds missed a same-size edit within one second)
            .unwrap_or(0);
        let state = FileState { modified, size: meta.len() };
        // HashMap::insert returns the prior value, if any — the first
        // sighting (None) establishes a baseline only, never fires a
        // spurious "changed" ripple for a file the beacon just started
        // watching this boot.
        let prev = cache.insert(container_id, state);
        let changed = matches!(prev, Some(p) if p != state);
        if prev.is_none() {
            // BASELINE (history review 2026-11-12): the first sighting of a file this boot records its CURRENT content as a version when it
            // differs from the newest recorded one, so (a) the very first change always has a "before" and (b) a change made while the host was
            // down is captured. An unchanged file is a no-op (history dedupes by hash). A failed write forgets the cache entry so the next poll
            // retries — nothing is skipped. No ripple on a baseline.
            if !record_history(&container_id.to_string(), &path, "baseline") {
                cache.remove(&container_id);
            }
        }
        if changed {
            // NATIVE HISTORY (src/history): one version row per DISTINCT content in history/versions/file/<container_id>.jsonl, content chunked
            // and de-duplicated in history/objects (no cap, no eviction). git-mcp reads/diffs/restores it. The GRAPH carries only the container
            // (ripple below). A failed write forgets the baseline so the next poll re-captures the file's then-current content.
            if !record_history(&container_id.to_string(), &path, "changed") {
                cache.remove(&container_id);
                continue;
            }
            match ripple_change(store, container_id).await {
                Ok(()) => tracing::info!(
                    container_id,
                    path = %path,
                    "file beacon: real file change detected, container rippled"
                ),
                Err(e) => tracing::warn!(container_id, error = %e, "file beacon: ripple failed"),
            }
        }
    }
}

pub(crate) async fn discover_file_references(store: &dyn StoreAccess) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for &user_id in KNOWN_USER_IDS {
        for workspace_id in query_container_ids(store, &ZSEIQuery::GetUserWorkspaces { user_id }).await {
            for project_id in query_container_ids(store, &ZSEIQuery::GetProjects { workspace_id }).await {
                let Some(project) = get_container(store, project_id).await else { continue };
                for child_id in project.global_state.child_ids {
                    let Some(child) = get_container(store, child_id).await else { continue };
                    if child.local_state.metadata.container_type != ContainerType::FileReference {
                        continue;
                    }
                    if let Some(path) = child
                        .local_state
                        .metadata
                        .name
                        .as_deref()
                        .and_then(|n| n.strip_prefix(FILE_NAME_PREFIX))
                    {
                        out.push((child_id, path.to_string()));
                    }
                }
            }
        }
    }
    out
}

async fn query_container_ids(store: &dyn StoreAccess, q: &ZSEIQuery) -> Vec<u64> {
    let Ok(req) = serde_json::to_value(q) else { return Vec::new() };
    let Ok(resp) = store.query(req).await else { return Vec::new() };
    match serde_json::from_value::<ZSEIQueryResult>(resp) {
        Ok(ZSEIQueryResult::Containers(ids)) => ids,
        _ => Vec::new(),
    }
}

async fn get_container(store: &dyn StoreAccess, container_id: u64) -> Option<Container> {
    let raw = store.get_container(container_id).await.ok()??;
    serde_json::from_value(raw).ok()
}

/// One real `UpdateContainer` for a genuinely detected change — bumps
/// `metadata.updated_at` to now (a real, existing, semantically-correct
/// field: "this container's referenced reality just changed"), read-
/// modify-write since `ContainerUpdate.metadata` replaces the whole
/// sub-struct, not a sparse patch (same contract this session's earlier
/// `ContinuedBy` reverse-edge fix in `amt.rs` already works around).
async fn ripple_change(store: &dyn StoreAccess, container_id: u64) -> Result<(), String> {
    let container = get_container(store, container_id)
        .await
        .ok_or_else(|| "container vanished before the ripple could fire".to_string())?;
    let mut metadata = container.local_state.metadata.clone();
    metadata.updated_at = now_secs();
    let updates = ContainerUpdate {
        metadata: Some(metadata),
        context: None,
        storage: None,
        hints: None,
    };
    let updates_json = serde_json::to_value(&updates).map_err(|e| e.to_string())?;
    store.update_container(container_id, updates_json).await
}

/// WATCH ROOTS (history integration, 2026-11-12): evidence/checklist/step/status files are resources too, but they are usually not linked
/// file containers, so the container walk above never sees them. `OZONE_HISTORY_WATCH` (":"-separated files or directories; default: those of
/// `docs`, `CHECKLIST.md`, `AGENTS.md`, `.ozone-context` that exist relative to the working directory) is polled on the same interval and every
/// text-like file (`OZONE_HISTORY_WATCH_EXT`, default md,txt,json,jsonl,toml,yaml,yml,rs,ts,tsx,js,mjs,cjs,py,sh,html,css) is recorded into the
/// history store (scope `file`, id `p<24 hex of blake3(path)>`) on first sight (baseline) and on every change. History-only: no container is
/// created and no ripple fires, so this never changes walk behaviour. Unreadable/missing roots are skipped (they are not linked content).
fn watch_roots() -> Vec<std::path::PathBuf> {
    match std::env::var("OZONE_HISTORY_WATCH") {
        Ok(v) => v.split(':').filter(|s| !s.trim().is_empty()).map(std::path::PathBuf::from).collect(),
        // DEFAULT ROOTS now include Ozone-Studio's OWN SOURCE (operator 2026-11-15: "is Ozone-Studio already tracking its own workspace?" — it
        // tracked docs/evidence/checklists only; src, pipelines, tools and ui were versioned by git alone, so the surgery's code edits had no
        // restorable history inside Ozone). Build/vendored/hidden trees stay skipped by `collect_watched` (node_modules, target, dot-dirs).
        Err(_) => [
            "docs", "CHECKLIST.md", "AGENTS.md", ".ozone-context", "src", "assets", "tools", "ui/src", "tests", "shared", "proto", "scripts",
            "Cargo.toml", "config.example.toml", "README.md",
        ]
        .iter()
        .map(std::path::PathBuf::from)
        .filter(|p| p.exists())
        .collect(),
    }
}

fn watch_exts() -> Vec<String> {
    std::env::var("OZONE_HISTORY_WATCH_EXT")
        .unwrap_or_else(|_| "md,txt,json,jsonl,toml,yaml,yml,rs,ts,tsx,js,mjs,cjs,py,sh,html,css".to_string())
        .split(',')
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn collect_watched(root: &std::path::Path, exts: &[String], out: &mut Vec<std::path::PathBuf>) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            let Ok(rd) = std::fs::read_dir(&p) else { continue };
            for e in rd.filter_map(|e| e.ok()) {
                let name = e.file_name().to_string_lossy().to_string();
                // build output / vendored trees are not resources; hidden dirs are skipped except the shared-context state dir
                if name == "node_modules" || name == "target" || (name.starts_with('.') && name != ".ozone-context") {
                    continue;
                }
                stack.push(e.path());
            }
        } else if meta.is_file() {
            let ext_ok = p.extension().and_then(|x| x.to_str()).map(|x| exts.contains(&x.to_ascii_lowercase())).unwrap_or(false);
            // a file named explicitly as a root is always watched, whatever its extension
            if ext_ok || p == root {
                out.push(p);
            }
        }
    }
}

fn poll_watch(mut cache: HashMap<String, FileState>) -> HashMap<String, FileState> {
    let exts = watch_exts();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for root in watch_roots() {
        collect_watched(&root, &exts, &mut files);
    }
    let history = crate::history::shared();
    for path in files {
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        let state = FileState { modified, size: meta.len() };
        let key = path.to_string_lossy().to_string();
        let prev = cache.insert(key.clone(), state);
        if prev == Some(state) {
            continue;
        }
        let abs = std::fs::canonicalize(&path).unwrap_or(path.clone()).to_string_lossy().to_string();
        let id = format!("p{}", &blake3::hash(abs.as_bytes()).to_hex()[..24]);
        let reason = if prev.is_none() { "baseline" } else { "changed" };
        let ok = match std::fs::read(&path) {
            Ok(bytes) => match history.record("file", &id, &bytes, reason, Some(&abs)) {
                Ok(_) => true,
                Err(e) => {
                    tracing::error!(path = %abs, error = %e, "history watch: write failed — will retry");
                    false
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(e) => {
                tracing::error!(path = %abs, error = %e, "history watch: cannot read — will retry");
                false
            }
        };
        if !ok {
            cache.remove(&key); // forget it: the next poll treats it as first sight and retries
        }
    }
    cache
}

/// Record the file's content AT THIS MOMENT as a history version (src/history: chunked, de-duplicated, hash-verified on read). Returns false
/// when the write failed (caller retries on its next poll). A file that vanished between the stat and the read is not an error — the beacon
/// only reports files that still exist.
fn record_history(container_id: &str, path: &str, reason: &str) -> bool {
    let content = match std::fs::read(path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(e) => {
            tracing::error!(container_id, path, error = %e, "file beacon: cannot read file for history — will retry");
            return false;
        }
    };
    match crate::history::shared().record("file", container_id, &content, reason, Some(path)) {
        Ok(_) => true,
        Err(e) => {
            tracing::error!(container_id, path, error = %e, "file beacon: history write failed — will retry");
            false
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
