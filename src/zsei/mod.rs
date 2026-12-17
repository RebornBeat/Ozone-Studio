//! ZSEI - Zero-Shot Embedded Indexer
//! 
//! The knowledge fabric that everything runs through.
//! Based on Section 6 of the specification.
//!
//! # Architecture
//!
//! ZSEI stores containers with:
//! - GlobalState: mmap-friendly ID lists (parent/child relationships)
//! - LocalState: metadata, context, storage pointers, traversal hints
//!
//! # Key Principles
//!
//! - Structure before intelligence
//! - Compression before learning
//! - Traversal before generation
//! - Context not copies (link files, store semantic meaning)
//! - Zero-shot discovery (no task-specific training)

mod storage;
mod traversal;
mod query;
pub mod search;

pub use storage::*;
pub use traversal::*;
pub use query::*;

use crate::config::ZSEIConfig;
use crate::types::{ContainerID, OzoneError, OzoneResult};
use crate::types::container::Container;
use crate::types::zsei::{ZSEIQuery, ZSEIQueryResult, TraversalRequest, TraversalResult};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Main ZSEI instance
pub struct ZSEI {
    /// Configuration
    config: ZSEIConfig,

    /// Container storage (mmap-backed) - wrapped in RwLock for interior mutability
    storage: Arc<RwLock<ContainerStorage>>,

    /// In-memory cache for hot containers
    cache: Arc<RwLock<HashMap<ContainerID, Container>>>,

    /// Traversal engine
    traversal: TraversalEngine,

    /// Query processor
    query_processor: Arc<RwLock<QueryProcessor>>,

    /// Integrity monitor (T-I4 call site) — when wired, every container
    /// mutation first snapshots the PRE-WRITE content into the monitor's
    /// blake3-verified rollback layer. None in tests that don't need it.
    integrity: Option<Arc<tokio::sync::RwLock<crate::integrity::IntegrityMonitor>>>,
}

impl ZSEI {
    /// Create a new ZSEI instance
    pub fn new(config: &ZSEIConfig) -> OzoneResult<Self> {
        tracing::info!("Initializing ZSEI");
        
        // Initialize storage
        let storage = ContainerStorage::new(config)?;
        
        // Initialize traversal engine
        let traversal = TraversalEngine::new(config)?;
        
        // Initialize query processor
        let query_processor = QueryProcessor::new();
        
        Ok(Self {
            config: config.clone(),
            storage: Arc::new(RwLock::new(storage)),
            cache: Arc::new(RwLock::new(HashMap::new())),
            traversal,
            query_processor: Arc::new(RwLock::new(query_processor)),
            integrity: None,
        })
    }

    /// Wire the integrity monitor (T-I4) — called once at boot after both
    /// ZSEI and the monitor exist. Idempotent.
    pub fn set_integrity(
        &mut self,
        integrity: Arc<tokio::sync::RwLock<crate::integrity::IntegrityMonitor>>,
    ) {
        self.integrity = Some(integrity);
    }

    /// Snapshot a container's CURRENT content into the integrity monitor's
    /// rollback layer before a mutation overwrites it. No skip (operator
    /// 2026-11-11): a failed load or snapshot is RETRIED until it succeeds
    /// (`durable_write::retry_until_ok`), so the mutation PAUSES at this point
    /// — visibly — instead of overwriting content that has no rollback copy.
    async fn pre_write_snapshot(&self, container_id: ContainerID) {
        let Some(integrity) = self.integrity.as_ref() else {
            return;
        };
        // OPTION A (operator 2026-11-11): a container whose `load` FAILS (e.g. unparseable local-state JSON) cannot be retried into
        // health — so its RAW bytes are the rollback copy and the mutation (an Update or the Delete that removes it) proceeds with a real
        // restore point. A failure to even READ the raw bytes (an I/O error) is the transient case: that pauses and retries.
        let loaded = self.storage.read().await.load(container_id);
        let old = match loaded {
            Ok(v) => v,
            Err(load_err) => {
                tracing::error!(container_id, error = %load_err, "pre-write snapshot: the container does not load — snapshotting its RAW bytes so the mutation can proceed with a restore point");
                crate::graph_events::emit("rollback_raw_snapshot", container_id, 0, format!("load failed: {load_err}"), "zsei", vec![]);
                let raw = crate::durable_write::retry_until_ok("pre-write snapshot: raw read", || async {
                    self.storage.read().await.raw_local_bytes(container_id)
                })
                .await;
                match raw {
                    Some(bytes) => {
                        crate::durable_write::retry_until_ok("pre-write snapshot: create (raw)", || async {
                            integrity.read().await.create_snapshot(container_id, &bytes).await
                        })
                        .await;
                    }
                    None => {
                        tracing::error!(container_id, "pre-write snapshot: no local-state file to snapshot (global record only) — nothing to lose; the mutation proceeds");
                    }
                }
                return;
            }
        };
        let Some(old) = old else {
            return; // the container does not exist yet: nothing to snapshot
        };
        match serde_json::to_vec(&old) {
            Ok(bytes) => {
                crate::durable_write::retry_until_ok("pre-write snapshot: create", || async {
                    integrity.read().await.create_snapshot(container_id, &bytes).await
                })
                .await;
            }
            Err(e) => {
                // A container that cannot be serialized is a code defect no retry fixes: loud, and the mutation is not blocked on it.
                tracing::error!(container_id, error = %e, "pre-write snapshot serialize failed");
            }
        }
    }
    
    /// Query ZSEI — THE graph write choke point. Every successful mutation
    /// (create/update/delete/link) publishes a scoped GraphEvent to the
    /// living-graph ripple (src/graph_events.rs): websockets, monitor, and
    /// per-interest hooks all see graph changes as they happen.
    pub async fn query(&self, query: ZSEIQuery) -> OzoneResult<ZSEIQueryResult> {
        // Capture write provenance BEFORE the query consumes its payload.
        let ripple = Self::ripple_info(&query);
        // UPDATE-ID FIX prerequisite: update/delete results don't carry a
        // ContainerID, so the emit below fell back to id 0 and downstream
        // subscribers fetched the WRONG payload (found live 2026-10-02:
        // actors logged container_id=0 → matched=false forever). The query
        // knows its target — grab it before `query` is consumed.
        let query_target_id = match &query {
            ZSEIQuery::UpdateContainer { container_id, .. } => Some(*container_id),
            ZSEIQuery::AddRelationship { container_id, .. } => Some(*container_id),
            ZSEIQuery::DeleteContainer { container_id } => Some(*container_id),
            ZSEIQuery::MoveContainer { container_id, .. } => Some(*container_id),
            _ => None,
        };
        // MoveContainer rewrites THREE containers (the moved one, its old parent's and its new parent's child lists); all three are evicted
        // from the hot cache after the write (the generic path below only knows one id). The old parent is read before the move.
        let move_ids: Option<Vec<ContainerID>> = if let ZSEIQuery::MoveContainer { container_id, new_parent_id } = &query {
            let old = self.get_container(*container_id).await.ok().flatten().map(|c| c.global_state.parent_id);
            Some([*container_id, *new_parent_id].into_iter().chain(old).collect())
        } else { None };
        // T-I4: feed the container about to be mutated into the integrity
        // monitor's blake3-verified rollback layer, so every update/delete
        // has a real pre-write snapshot the periodic check can verify.
        match &query {
            ZSEIQuery::UpdateContainer { container_id, .. }
            | ZSEIQuery::AddRelationship { container_id, .. }
            | ZSEIQuery::DeleteContainer { container_id }
            | ZSEIQuery::MoveContainer { container_id, .. } => {
                self.pre_write_snapshot(*container_id).await;
            }
            _ => {}
        }
        // B18 fix: Delete's real type/keywords must be captured BEFORE the
        // delete runs — the container won't exist to look up afterward.
        // ripple_info() can only hand back ContainerType::default()/empty
        // keywords for Delete (it has no container to read, only an id),
        // which made every delete ripple invisible to any scope-filtered
        // (non-global) subscriber in graph_events::visible_to.
        let pre_delete_real = if let ZSEIQuery::DeleteContainer { container_id } = &query {
            self.get_container(*container_id).await.ok().flatten()
        } else {
            None
        };
        // Traversal and content reads take their own short guards (see
        // traverse and container_content): neither holds the storage guard
        // across a whole traversal or a disk read.
        let result = if matches!(query, ZSEIQuery::Traverse(_)) {
            let ZSEIQuery::Traverse(request) = query else {
                unreachable!("matched Traverse above");
            };
            ZSEIQueryResult::TraversalResult(self.traverse(request).await?)
        } else if matches!(query, ZSEIQuery::GetContainerContent { .. }) {
            let ZSEIQuery::GetContainerContent { container_id } = query else {
                unreachable!("matched GetContainerContent above");
            };
            self.container_content(container_id).await?
        } else if crate::zsei::query::QueryProcessor::is_read_query(&query) {
            // READ PATH (the largest structural contention source, fixed):
            // read queries previously took the WRITE guards for their whole
            // duration — every read serialized behind one write lock and
            // blocked ALL writers (query()-across-await was the main
            // Stage-4b/5 freeze cycle). Reads now share read guards;
            // writers are never blocked by them.
            let qp = self.query_processor.read().await;
            let storage = self.storage.read().await;
            qp.process_read(&storage, &self.traversal, query).await?
        } else {
            let mut qp = self.query_processor.write().await;
            let mut storage = self.storage.write().await;
            qp.process(&mut storage, &self.traversal, query).await?
        };
        if let Some(ids) = move_ids {
            let mut cache = self.cache.write().await;
            for i in ids { cache.remove(&i); }
        }
        if let Some((event, parent_id, mut container_type, mut scope_keywords)) = ripple {
            let container_id = match &result {
                ZSEIQueryResult::ContainerID(id) => Some(*id),
                _ => None,
            };
            // CACHE COHERENCY: process() writes through storage directly and
            // bypasses the hot cache — invalidate the affected ids so the
            // next read sees the new state (found live: claim dedupe read a
            // stale root child list through the cache).
            if let Some(id) = container_id {
                self.cache.write().await.remove(&id);
            }
            if parent_id != 0 {
                self.cache.write().await.remove(&parent_id);
            }
            // B18 fix: same bug as Delete, but the opposite timing — Update
            // must be looked up AFTER process() so it reflects the real
            // post-update state, and it can only be a fresh storage read
            // (not the pre-write snapshot) because the update already
            // changed it. The cache invalidation above just ran for this
            // same id, so this get_container() reads real storage, not a
            // stale cache entry.
            if event == "deleted" {
                if let Some(c) = &pre_delete_real {
                    container_type = c.local_state.metadata.container_type.display_name().to_string();
                    scope_keywords = c.local_state.context.keywords.clone();
                }
            } else if event == "updated" || event == "moved" {
                if let Ok(Some(c)) = self.get_container(parent_id).await {
                    container_type = c.local_state.metadata.container_type.display_name().to_string();
                    scope_keywords = c.local_state.context.keywords.clone();
                }
            }
            // UPDATE-ID FIX: recover the target when the result is silent
            // (see the query_target_id capture above for the full story).
            let container_id = container_id.or(query_target_id);
            if let Some(id) = container_id {
                crate::graph_events::emit(event, id, parent_id, container_type, "zsei", scope_keywords);
            } else if event != "created" {
                // Non-allocating mutations (update/delete/link) carry their
                // target id in the ripple info; success = it rippled.
                crate::graph_events::emit(event, 0, parent_id, container_type, "zsei", scope_keywords);
            }
        }
        Ok(result)
    }

    /// Extract (event, parent, type, scope_keywords) from a write query —
    /// called pre-execution because CreateContainer moves its container.
    /// For UpdateContainer/DeleteContainer the type/keywords here are only
    /// a fallback (used if the real container lookup in query() fails) —
    /// query() overwrites them with the real container's values, since a
    /// bare id has no type/keywords to give without reading storage.
    ///
    /// LinkFile/LinkURL/LinkPackage's arms below are currently DEAD CODE:
    /// query.rs's QueryProcessor::process() has no match arm for any of
    /// the three, so they always fall into its catch-all
    /// `Err("Unsupported query type")`. query()'s `?` on process() then
    /// returns before this function's result is ever used for them. Real
    /// file/url/package linking happens through the separate
    /// file_link/url_link/package_link pipelines calling
    /// CreateContainer/UpdateContainer directly, not through these
    /// ZSEIQuery variants. Left as-is (harmless, unreachable) rather than
    /// implemented, since making them live is a query.rs design decision
    /// (what should LinkFile actually do?) outside this fix's scope.
    fn ripple_info(query: &ZSEIQuery) -> Option<(&'static str, u64, String, Vec<String>)> {
        use crate::types::container::ContainerType;
        Some(match query {
            ZSEIQuery::CreateContainer { parent_id, container } => (
                "created",
                *parent_id,
                container.local_state.metadata.container_type.display_name().to_string(),
                container.local_state.context.keywords.clone(),
            ),
            ZSEIQuery::UpdateContainer { container_id, .. } | ZSEIQuery::AddRelationship { container_id, .. } => {
                ("updated", *container_id, ContainerType::default().display_name().to_string(), Vec::new())
            }
            ZSEIQuery::MoveContainer { container_id, .. } => {
                ("moved", *container_id, ContainerType::default().display_name().to_string(), Vec::new())
            }
            ZSEIQuery::DeleteContainer { container_id } => (
                "deleted", *container_id, ContainerType::default().display_name().to_string(), Vec::new(),
            ),
            // Dead code — see doc comment above.
            ZSEIQuery::LinkFile { project_id, .. } => (
                "linked", *project_id, "FileRef".to_string(), Vec::new(),
            ),
            ZSEIQuery::LinkURL { project_id, .. } => (
                "linked", *project_id, "UrlRef".to_string(), Vec::new(),
            ),
            ZSEIQuery::LinkPackage { project_id, .. } => (
                "linked", *project_id, "PackageRef".to_string(), Vec::new(),
            ),
            _ => return None,
        })
    }
    
    /// Get a container by ID
    pub async fn get_container(&self, id: ContainerID) -> OzoneResult<Option<Container>> {
        // Check cache first
        {
            let cache = self.cache.read().await;
            if let Some(container) = cache.get(&id) {
                return Ok(Some(container.clone()));
            }
        }
        
        // Load from storage — LOCK-SCOPE FIX (found via gdb all-threads-idle
        // backtrace + write-preferring RwLock starvation): the guard used to
        // live to the end of the fn, across the cache.write().await below,
        // widening the read hold while queued writers starved every reader.
        // Hold storage.read() for JUST the load, release, then cache.write.
        // The storage guard stays held through the cache insert. A writer that
        // invalidates the cache cannot then be overtaken by this load, so no stale
        // entry is cached. Lock order is storage -> cache, the same as store_container.
        let storage = self.storage.read().await;
        let container = storage.load(id)?;

        if let Some(ref c) = container {
            let mut cache = self.cache.write().await;
            if cache.len() < self.config.max_containers_in_memory {
                cache.insert(id, c.clone());
            }
        }
        drop(storage);
        
        Ok(container)
    }
    
    /// Restore a container's record from version `version` of its history (scope `container`) THROUGH THE NORMAL UPDATE PATH
    /// (`ZSEIQuery::UpdateContainer`), so everything an update does still happens: the pre-write snapshot of the CURRENT record (the restore is
    /// itself reversible), write-time keyword gate + keyword-program bookkeeping (`record_keywords_changed`), cache invalidation, version bump
    /// and the graph ripple event. Restored parts = metadata, context (keywords/scope), storage pointers, traversal hints — the parts
    /// `ContainerUpdate` carries. NOT restored: structure (parent/children), type-specific contexts (file/code/text/external), integrity data.
    /// A version captured from RAW bytes of an unparseable record cannot be re-applied as a container: error, bytes stay readable through
    /// `POST /history/read`. A container that no longer exists is not re-created here (error says so).
    pub async fn restore_container_version(&self, container_id: ContainerID, version: u64) -> OzoneResult<()> {
        let history = match self.integrity.as_ref() {
            Some(i) => i.read().await.history_handle(),
            None => crate::history::shared(),
        };
        let id = container_id.to_string();
        let h2 = history.clone();
        let bytes = tokio::task::spawn_blocking(move || h2.read_version("container", &id, version))
            .await
            .map_err(|e| crate::types::OzoneError::IntegrityError(format!("restore read task failed: {}", e)))?
            .map_err(|e| crate::types::OzoneError::IntegrityError(format!("restore read failed: {}", e)))?;
        let container: Container = serde_json::from_slice(&bytes)
            .map_err(|e| crate::types::OzoneError::IntegrityError(format!("version {} is not a restorable container record: {}", version, e)))?;
        if container.global_state.container_id != container_id {
            return Err(crate::types::OzoneError::IntegrityError("version holds a different container id".into()));
        }
        if self.get_container(container_id).await?.is_none() {
            return Err(crate::types::OzoneError::NotFound(format!(
                "container {container_id} no longer exists; re-creating a deleted container from history is not supported (read the version via /history/read)"
            )));
        }
        let local = container.local_state;
        let updates = crate::types::zsei::ContainerUpdate {
            metadata: Some(local.metadata),
            context: Some(local.context),
            storage: Some(local.storage),
            hints: Some(local.hints),
        };
        self.query(ZSEIQuery::UpdateContainer { container_id, updates }).await?;
        Ok(())
    }

    /// Store a container
    pub async fn store_container(&self, container: Container) -> OzoneResult<ContainerID> {
        let id = container.global_state.container_id;
        
        // Store to disk
        {
            let mut storage = self.storage.write().await;
            storage.store(&container)?;
        }
        
        // Update cache
        {
            let mut cache = self.cache.write().await;
            cache.insert(id, container);
        }
        
        Ok(id)
    }
    
    /// Traverse from a starting container
    ///
    /// Traverse from a starting container, reading the graph one hop at a
    /// time. Each storage read (container load, children, id scan) takes the
    /// storage read lock for that single call and releases it before the next
    /// hop, so a traversal never blocks writers for its whole duration. Each
    /// hop's result is self-consistent; the traversal as a whole can observe
    /// writes that land between hops. Result type, max_depth, max_results and
    /// filter semantics are unchanged.
    /// block_in_place keeps a worker serving so timers/watchdogs/loops still
    /// progress during a traversal.
    pub async fn traverse(&self, request: TraversalRequest) -> OzoneResult<TraversalResult> {
        let source = traversal::LockedStorage::new(&self.storage);
        tokio::task::block_in_place(|| {
            futures::executor::block_on(self.traversal.traverse(&source, request))
        })
    }

    /// GetContainerContent without holding the storage guard across disk IO.
    /// The path is resolved under a short read guard, the file is read on the
    /// blocking pool with no guard held, and the container is re-checked under
    /// a fresh guard afterwards: a delete or a changed object path during the
    /// read is returned as an explicit error, never as content that no longer
    /// matches the container.
    async fn container_content(&self, container_id: ContainerID) -> OzoneResult<ZSEIQueryResult> {
        let target = {
            let storage = self.storage.read().await;
            crate::zsei::query::QueryProcessor::content_target(&storage, container_id)?
        };
        let Some((full_path, object_store_path)) = target else {
            // Honest absence: content lives inline in local_state.
            return Ok(ZSEIQueryResult::Content { container_id, json: None, raw: None });
        };

        let read_path = full_path.clone();
        let read = tokio::task::spawn_blocking(move || std::fs::read_to_string(read_path))
            .await
            .map_err(|e| OzoneError::StorageError(format!("GetContainerContent: read task failed: {e}")))?;

        {
            let storage = self.storage.read().await;
            match storage.load(container_id)? {
                None => {
                    return Err(OzoneError::NotFound(format!(
                        "Container {} was deleted while its content was being read",
                        container_id
                    )));
                }
                Some(c) if c.local_state.storage.object_store_path.as_deref() != Some(object_store_path.as_str()) => {
                    return Err(OzoneError::StorageError(format!(
                        "Container {} changed its object_store_path while its content was being read; retry",
                        container_id
                    )));
                }
                Some(_) => {}
            }
        }

        let raw = read.map_err(|e| {
            OzoneError::StorageError(format!(
                "GetContainerContent: failed to read {} (object_store_path={}): {}",
                full_path, object_store_path, e
            ))
        })?;
        match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(json) => Ok(ZSEIQueryResult::Content { container_id, json: Some(json), raw: None }),
            // Not JSON: return the raw text rather than dropping it.
            Err(_) => Ok(ZSEIQueryResult::Content { container_id, json: None, raw: Some(raw) }),
        }
    }
    
    /// Get root container ID
    pub fn root_id(&self) -> ContainerID {
        0 // Root is always ID 0
    }
}
