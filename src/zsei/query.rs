//! Query processor for ZSEI
//!
//! Handles all query types from the ZSEIQuery enum (§6.7)

use crate::types::{ContainerID, OzoneError, OzoneResult, Blake3Hash};
use crate::types::zsei::{ZSEIQuery, ZSEIQueryResult, TaskSignature, IntegrityCheckResult, IntegrityIssue};
use crate::types::container::{ContainerType, Container, VersionRecord};
use super::storage::ContainerStorage;
use super::traversal::TraversalEngine;
use std::collections::HashMap;
use std::sync::Arc;

/// Compute Blake3 hash of data
fn compute_blake3_hash(data: &[u8]) -> Blake3Hash {
    let hash = blake3::hash(data);
    *hash.as_bytes()
}

/// Where a container's content file is read from: an absolute path as given; a relative one under the DATA dir, and — only when nothing is there
/// — as given relative to the app root. Bootstrap-seeded methodologies keep their body under the app root (live EU 2026-11-10: 48 of 98), so a
/// data-dir-only read made their content unreadable through the store. (READ path only; a write never falls back to the app root.)
fn resolve_body_path(data_dir: &str, object_store_path: &str) -> String {
    if std::path::Path::new(object_store_path).is_absolute() {
        return object_store_path.to_string();
    }
    let in_data = format!("{}/{}", data_dir, object_store_path);
    if !std::path::Path::new(&in_data).exists() && std::path::Path::new(object_store_path).exists() {
        return object_store_path.to_string();
    }
    in_data
}

/// Query processor
pub struct QueryProcessor {
    /// Version history cache (container_id -> versions)
    version_history: HashMap<ContainerID, Vec<ContainerVersion>>,
    /// K-ALGORITHM: selectable search strategies (scan default, exact, ...).
    pub search_registry: Arc<super::search::SearchRegistry>,
}

#[derive(Debug, Clone)]
pub struct ContainerVersion {
    pub version: u32,
    pub timestamp: u64,
    pub changes: String,
    pub snapshot: Option<Container>,
}

impl QueryProcessor {
    /// Create new query processor
    pub fn new() -> Self {
        Self {
            version_history: HashMap::new(),
            search_registry: Arc::new(super::search::SearchRegistry::new()),
        }
    }
    
    /// Process a ZSEI query
    pub async fn process(
        &mut self,
        storage: &mut ContainerStorage,
        traversal: &TraversalEngine,
        query: ZSEIQuery,
    ) -> OzoneResult<ZSEIQueryResult> {
        match query {
            ZSEIQuery::GetUserWorkspaces { user_id } => {
                let ids = self.find_user_workspaces(storage, user_id)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }
            
            ZSEIQuery::GetProjects { workspace_id } => {
                let ids = storage.get_children(workspace_id)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }
            
            ZSEIQuery::GetProjectContext { project_id } => {
                if let Some(container) = storage.load(project_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Project {} not found", project_id)))
                }
            }

            // Declared since the spec but never handled (calls fell into "Unsupported query type"); ozone-mcp's READ_QUERIES exposes all three.
            // Implemented 2026-11-26 when pipeline 3 (ZSEIQuery crate, whose arms for these returned an empty success) was removed.
            ZSEIQuery::GetFileReferences { project_id } => {
                Ok(ZSEIQueryResult::Containers(Self::children_of_types(storage, project_id, &[crate::types::container::ContainerType::FileReference])?))
            }
            ZSEIQuery::GetExternalReferences { project_id } => {
                use crate::types::container::ContainerType as T;
                Ok(ZSEIQueryResult::Containers(Self::children_of_types(storage, project_id, &[T::FileReference, T::URLReference, T::PackageReference])?))
            }
            ZSEIQuery::GetWorkspaceContext { workspace_id } => {
                if let Some(container) = storage.load(workspace_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Workspace {} not found", workspace_id)))
                }
            }

            // Implemented 2026-11-26 (declared, never handled; pipeline 11 MethodologyFetch treated topics as keywords over a side index that
            // does not exist). Methodologies whose stored context.topics share a topic (case-insensitive, exact), most shared topics first.
            ZSEIQuery::GetMethodologiesByTopics { topics } => {
                let want: std::collections::HashSet<String> = topics.iter().map(|t| t.to_lowercase()).collect();
                let mut scored: Vec<(ContainerID, usize)> = Vec::new();
                for id in storage.all_ids() {
                    if let Some(c) = storage.load(id)? {
                        if c.local_state.metadata.container_type != ContainerType::Methodology { continue; }
                        let n = c.local_state.context.topics.iter().filter(|t| want.contains(&t.to_lowercase())).count();
                        if n > 0 { scored.push((id, n)); }
                    }
                }
                scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                Ok(ZSEIQueryResult::Containers(scored.into_iter().map(|(id, _)| id).collect()))
            }
            ZSEIQuery::ListContainersByType { container_type, by_use } => {
                let ct = serde_json::from_value::<ContainerType>(serde_json::Value::String(container_type.clone()))
                    .map_err(|_| crate::types::OzoneError::ZSEIError(format!("unknown container type {container_type:?}")))?;
                let mut ids = Vec::new();
                for id in storage.all_ids() {
                    if let Some(c) = storage.load(id)? { if c.local_state.metadata.container_type == ct { ids.push(id); } }
                }
                ids.sort_unstable();
                if by_use { Self::order_by_use(storage, &mut ids)?; }
                Ok(ZSEIQueryResult::Containers(ids))
            }

            // Implemented 2026-11-26 (declared since the spec, never handled; the removed Reordering pipeline's relevance ordering was this).
            ZSEIQuery::SemanticSearch { embedding, top_k, filters } => {
                Ok(ZSEIQueryResult::Containers(Self::semantic_search(storage, &embedding, top_k, &filters)?))
            }

            // Implemented 2026-11-26 (declared, never handled): exact lookups of the reference containers the link pipelines create
            // (url_link names them "URL: <url>", package_link "Package: <registry>/<name>"). Every match is returned (a URL / package linked to
            // several projects has one container per link).
            ZSEIQuery::GetURLContext { url } => {
                let want = format!("URL: {}", url.trim());
                Ok(ZSEIQueryResult::Containers(Self::by_type_and_name(storage, ContainerType::URLReference, |n| n == want)?))
            }
            ZSEIQuery::GetPackageInfo { registry, name } => {
                let reg = match &registry { crate::types::container::PackageRegistry::Custom(s) => s.to_lowercase(), other => format!("{other:?}").to_lowercase() };
                let want = format!("package: {}/{}", reg, name.trim().to_lowercase());
                Ok(ZSEIQueryResult::Containers(Self::by_type_and_name(storage, ContainerType::PackageReference, |n| n.to_lowercase() == want)?))
            }

            ZSEIQuery::GetContainer { container_id } => {
                if let Some(container) = storage.load(container_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)))
                }
            }

            ZSEIQuery::GetContainerContent { container_id } => {
                let Some(container) = storage.load(container_id)? else {
                    return Err(crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)));
                };
                let Some(object_store_path) = container.local_state.storage.object_store_path.clone() else {
                    // Honest absence — this container's content lives entirely
                    // inline in local_state, not a separate file. Not an error.
                    return Ok(ZSEIQueryResult::Content { container_id, json: None, raw: None });
                };
                // Same absolute-path-is-used-as-is / relative-path-joins-data-dir
                // convention already established this session (amt_loop.rs,
                // jurisdiction.rs, amt.rs) — a bare format! would garbage-join an
                // absolute object_store_path against the data dir.
                let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                let full_path = resolve_body_path(&data_dir, &object_store_path);
                let raw = std::fs::read_to_string(&full_path).map_err(|e| {
                    crate::types::OzoneError::StorageError(format!(
                        "GetContainerContent: failed to read {} (object_store_path={}): {}",
                        full_path, object_store_path, e
                    ))
                })?;
                match serde_json::from_str::<serde_json::Value>(&raw) {
                    Ok(json) => Ok(ZSEIQueryResult::Content { container_id, json: Some(json), raw: None }),
                    // Not JSON (or malformed) — return the real raw text honestly
                    // rather than dropping it; the caller decides what to do with
                    // a non-JSON content file instead of us silently erroring.
                    Err(_) => Ok(ZSEIQueryResult::Content { container_id, json: None, raw: Some(raw) }),
                }
            }

            ZSEIQuery::GetCategories { modality, parent_category } => {
                let ids = self.find_categories(storage, modality, parent_category)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }
            
            ZSEIQuery::GetMethodologies { category_ids } => {
                let ids = self.find_methodologies_by_categories(storage, &category_ids)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }
            
            ZSEIQuery::GetMethodologiesByKeywords { keywords } => {
                let ids = self.find_methodologies_by_keywords(storage, traversal, &keywords).await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchBlueprints { task_signature } => {
                let ids = self.search_blueprints(storage, task_signature)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchBlueprintsByKeywords { keywords } => {
                let ids = self.search_registry.run(
                    None,
                    storage,
                    &keywords,
                    Some(ContainerType::Blueprint),
                ).await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchContainersByKeywords {
                keywords,
                container_type,
                strategy,
            } => {
                // Unknown type names degrade to an unfiltered keyword search
                // rather than erroring — the caller decides whether an empty
                // result is meaningful.
                let ct = container_type.as_deref().and_then(|s| {
                    serde_json::from_value::<ContainerType>(serde_json::Value::String(
                        s.to_string(),
                    ))
                    .ok()
                });
                let ids = self
                    .search_registry
                    .run(strategy.as_deref(), storage, &keywords, ct)
                    .await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }
            
            ZSEIQuery::Traverse(request) => {
                let result = traversal.traverse(storage, request).await?;
                Ok(ZSEIQueryResult::TraversalResult(result))
            }
            
            ZSEIQuery::CreateContainer { parent_id, container } => {
                let new_id = self.create_container(storage, parent_id, container)?;
                Ok(ZSEIQueryResult::ContainerID(new_id))
            }
            
            ZSEIQuery::UpdateContainer { container_id, updates } => {
                self.update_container(storage, container_id, updates)?;
                Ok(ZSEIQueryResult::Success)
            }
            ZSEIQuery::AddRelationship { container_id, relation } => {
                let container = storage.load(container_id)?
                    .ok_or_else(|| crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)))?;
                let mut context = container.local_state.context;
                let kind = serde_json::to_value(&relation.relation_type).ok();
                let present = context.relationships.iter().any(|r| r.target_id == relation.target_id && serde_json::to_value(&r.relation_type).ok() == kind);
                if !present {
                    context.relationships.push(relation);
                    self.update_container(storage, container_id, crate::types::zsei::ContainerUpdate { metadata: None, context: Some(context), storage: None, hints: None })?;
                }
                Ok(ZSEIQueryResult::Success)
            }
            
            ZSEIQuery::DeleteContainer { container_id } => {
                self.delete_container(storage, container_id)?;
                Ok(ZSEIQueryResult::Success)
            }
            ZSEIQuery::MoveContainer { container_id, new_parent_id } => {
                self.move_container(storage, container_id, new_parent_id)?;
                Ok(ZSEIQueryResult::Success)
            }
            
            ZSEIQuery::VerifyIntegrity { container_id } => {
                let result = self.verify_integrity(storage, container_id)?;
                Ok(ZSEIQueryResult::IntegrityResult(result))
            }
            
            ZSEIQuery::GetVersionHistory { container_id } => {
                let history = self.get_version_history(container_id)?;
                Ok(ZSEIQueryResult::VersionHistory(history))
            }
            
            _ => {
                Err(OzoneError::ZSEIError("Unsupported query type".into()))
            }
        }
    }
    
    /// READ-PATH CLASSIFICATION: the variants that only ever read. None of
    /// these mutate the store or the processor (version_history is only
    /// touched by the create/update/delete helpers), so they can run under
    /// READ guards. Every other variant — writes, rollbacks, and the
    /// currently-unsupported set — keeps the write path, preserving
    /// behavior exactly.
    pub fn is_read_query(query: &ZSEIQuery) -> bool {
        matches!(
            query,
            ZSEIQuery::GetUserWorkspaces { .. }
                | ZSEIQuery::GetProjects { .. }
                | ZSEIQuery::GetProjectContext { .. }
                | ZSEIQuery::GetContainer { .. }
                | ZSEIQuery::GetContainerContent { .. }
                | ZSEIQuery::GetFileReferences { .. }
                | ZSEIQuery::GetExternalReferences { .. }
                | ZSEIQuery::GetWorkspaceContext { .. }
                | ZSEIQuery::GetMethodologiesByTopics { .. }
                | ZSEIQuery::ListContainersByType { .. }
                | ZSEIQuery::SemanticSearch { .. }
                | ZSEIQuery::GetURLContext { .. }
                | ZSEIQuery::GetPackageInfo { .. }
                | ZSEIQuery::GetCategories { .. }
                | ZSEIQuery::GetMethodologies { .. }
                | ZSEIQuery::GetMethodologiesByKeywords { .. }
                | ZSEIQuery::SearchBlueprints { .. }
                | ZSEIQuery::SearchBlueprintsByKeywords { .. }
                | ZSEIQuery::SearchContainersByKeywords { .. }
                | ZSEIQuery::Traverse(_)
                | ZSEIQuery::GetVersionHistory { .. }
                | ZSEIQuery::GetCrossModalPairs { .. }
                | ZSEIQuery::GetStats { .. }
        )
    }

    /// Resolve where a container's content file lives, under the caller's
    /// storage guard. Returns (full path, object_store_path), or None when the
    /// content is inline in local_state. Pure lookup: no disk IO.
    pub fn content_target(
        storage: &ContainerStorage,
        container_id: ContainerID,
    ) -> OzoneResult<Option<(String, String)>> {
        let Some(container) = storage.load(container_id)? else {
            return Err(crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)));
        };
        let Some(object_store_path) = container.local_state.storage.object_store_path.clone() else {
            return Ok(None);
        };
        // Same absolute-path-is-used-as-is / relative-path-joins-data-dir
        // convention already established this session (amt_loop.rs,
        // jurisdiction.rs, amt.rs).
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let full_path = resolve_body_path(&data_dir, &object_store_path);
        Ok(Some((full_path, object_store_path)))
    }

    /// Process a READ query under READ guards (see is_read_query). Same
    /// semantics as the matching arms of process() — bodies are delegated
    /// to the same helpers with a shared &ContainerStorage. Write variants
    /// must not arrive here (query() routes by is_read_query); anything
    /// else errors identically to process()'s catch-all.
    pub async fn process_read(
        &self,
        storage: &ContainerStorage,
        traversal: &TraversalEngine,
        query: ZSEIQuery,
    ) -> OzoneResult<ZSEIQueryResult> {
        match query {
            ZSEIQuery::GetUserWorkspaces { user_id } => {
                let ids = self.find_user_workspaces(storage, user_id)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::GetCrossModalPairs { src, dst } => {
                // Derived read-model: built fresh from the read guard's
                // storage each call — no cache, no invalidation, no second
                // writer (src/cross_modal_index.rs header records the
                // decision). Returned as Content JSON (container_id 0 =
                // "not about one container"; the shape is the pairs array).
                let pairs =
                    crate::cross_modal_index::build(storage, src.as_deref(), dst.as_deref());
                let json = serde_json::json!({
                    "pairs": pairs,
                    "count": pairs.len(),
                    "src": src,
                    "dst": dst,
                    "derived_from": "context.relationships (per-request rebuild — always fresh)",
                });
                Ok(ZSEIQueryResult::Content {
                    container_id: 0,
                    json: Some(json),
                    raw: None,
                })
            }

            ZSEIQuery::GetStats {} => {
                // REAL numbers: the container count is the store's index size; the depth is the longest chain of `child_ids` from the root (breadth-first over the
                // containers actually stored; a container reached twice is counted once, so a cycle cannot loop). Cached for 60 s — the walk loads every container.
                use std::sync::Mutex;
                static CACHE: Mutex<Option<(std::time::Instant, serde_json::Value)>> = Mutex::new(None);
                if let Some((at, v)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    if at.elapsed().as_secs() < 60 { return Ok(ZSEIQueryResult::Content { container_id: 0, json: Some(v.clone()), raw: None }); }
                }
                let containers = storage.all_ids().len();
                let mut seen: std::collections::HashSet<ContainerID> = std::collections::HashSet::new();
                let mut frontier: Vec<ContainerID> = vec![crate::types::container::ROOT_CONTAINER_ID];
                let (mut depth, mut reached) = (0usize, 0usize);
                while !frontier.is_empty() {
                    let mut next = Vec::new();
                    for id in frontier {
                        if !seen.insert(id) { continue; }
                        reached += 1;
                        if let Ok(kids) = storage.get_children(id) { next.extend(kids); }
                    }
                    if !next.is_empty() { depth += 1; }
                    frontier = next;
                }
                let json = serde_json::json!({ "containers": containers, "depth": depth, "reached_from_root": reached, "basis": "containers = store index size; depth = longest child_ids chain from container 0 (cached 60 s)" });
                *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), json.clone()));
                Ok(ZSEIQueryResult::Content { container_id: 0, json: Some(json), raw: None })
            }

            ZSEIQuery::GetProjects { workspace_id } => {
                let ids = storage.get_children(workspace_id)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::GetProjectContext { project_id } => {
                if let Some(container) = storage.load(project_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Project {} not found", project_id)))
                }
            }

            // Declared since the spec but never handled (calls fell into "Unsupported query type"); ozone-mcp's READ_QUERIES exposes all three.
            // Implemented 2026-11-26 when pipeline 3 (ZSEIQuery crate, whose arms for these returned an empty success) was removed.
            ZSEIQuery::GetFileReferences { project_id } => {
                Ok(ZSEIQueryResult::Containers(Self::children_of_types(storage, project_id, &[crate::types::container::ContainerType::FileReference])?))
            }
            ZSEIQuery::GetExternalReferences { project_id } => {
                use crate::types::container::ContainerType as T;
                Ok(ZSEIQueryResult::Containers(Self::children_of_types(storage, project_id, &[T::FileReference, T::URLReference, T::PackageReference])?))
            }
            ZSEIQuery::GetWorkspaceContext { workspace_id } => {
                if let Some(container) = storage.load(workspace_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Workspace {} not found", workspace_id)))
                }
            }

            // Implemented 2026-11-26 (declared, never handled; pipeline 11 MethodologyFetch treated topics as keywords over a side index that
            // does not exist). Methodologies whose stored context.topics share a topic (case-insensitive, exact), most shared topics first.
            ZSEIQuery::GetMethodologiesByTopics { topics } => {
                let want: std::collections::HashSet<String> = topics.iter().map(|t| t.to_lowercase()).collect();
                let mut scored: Vec<(ContainerID, usize)> = Vec::new();
                for id in storage.all_ids() {
                    if let Some(c) = storage.load(id)? {
                        if c.local_state.metadata.container_type != ContainerType::Methodology { continue; }
                        let n = c.local_state.context.topics.iter().filter(|t| want.contains(&t.to_lowercase())).count();
                        if n > 0 { scored.push((id, n)); }
                    }
                }
                scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                Ok(ZSEIQueryResult::Containers(scored.into_iter().map(|(id, _)| id).collect()))
            }
            ZSEIQuery::ListContainersByType { container_type, by_use } => {
                let ct = serde_json::from_value::<ContainerType>(serde_json::Value::String(container_type.clone()))
                    .map_err(|_| crate::types::OzoneError::ZSEIError(format!("unknown container type {container_type:?}")))?;
                let mut ids = Vec::new();
                for id in storage.all_ids() {
                    if let Some(c) = storage.load(id)? { if c.local_state.metadata.container_type == ct { ids.push(id); } }
                }
                ids.sort_unstable();
                if by_use { Self::order_by_use(storage, &mut ids)?; }
                Ok(ZSEIQueryResult::Containers(ids))
            }

            // Implemented 2026-11-26 (declared since the spec, never handled; the removed Reordering pipeline's relevance ordering was this).
            ZSEIQuery::SemanticSearch { embedding, top_k, filters } => {
                Ok(ZSEIQueryResult::Containers(Self::semantic_search(storage, &embedding, top_k, &filters)?))
            }

            // Implemented 2026-11-26 (declared, never handled): exact lookups of the reference containers the link pipelines create
            // (url_link names them "URL: <url>", package_link "Package: <registry>/<name>"). Every match is returned (a URL / package linked to
            // several projects has one container per link).
            ZSEIQuery::GetURLContext { url } => {
                let want = format!("URL: {}", url.trim());
                Ok(ZSEIQueryResult::Containers(Self::by_type_and_name(storage, ContainerType::URLReference, |n| n == want)?))
            }
            ZSEIQuery::GetPackageInfo { registry, name } => {
                let reg = match &registry { crate::types::container::PackageRegistry::Custom(s) => s.to_lowercase(), other => format!("{other:?}").to_lowercase() };
                let want = format!("package: {}/{}", reg, name.trim().to_lowercase());
                Ok(ZSEIQueryResult::Containers(Self::by_type_and_name(storage, ContainerType::PackageReference, |n| n.to_lowercase() == want)?))
            }

            ZSEIQuery::GetContainer { container_id } => {
                if let Some(container) = storage.load(container_id)? {
                    Ok(ZSEIQueryResult::Container(container))
                } else {
                    Err(crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)))
                }
            }

            ZSEIQuery::GetContainerContent { .. } => {
                // The disk read used to run here, under the storage guard
                // this function is handed. ZSEI::query now serves this query
                // itself (container_content), with no guard held across IO.
                // Reaching this arm means a caller bypassed query(), so fail
                // loudly rather than reintroduce the guarded read.
                Err(crate::types::OzoneError::StorageError(
                    "GetContainerContent must be served by ZSEI::query (disk read outside the storage guard)".to_string(),
                ))
            }

            ZSEIQuery::GetCategories { modality, parent_category } => {
                let ids = self.find_categories(storage, modality, parent_category)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::GetMethodologies { category_ids } => {
                let ids = self.find_methodologies_by_categories(storage, &category_ids)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::GetMethodologiesByKeywords { keywords } => {
                let ids = self.find_methodologies_by_keywords(storage, traversal, &keywords).await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchBlueprints { task_signature } => {
                let ids = self.search_blueprints(storage, task_signature)?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchBlueprintsByKeywords { keywords } => {
                let ids = self.search_registry.run(
                    None,
                    storage,
                    &keywords,
                    Some(ContainerType::Blueprint),
                ).await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::SearchContainersByKeywords {
                keywords,
                container_type,
                strategy,
            } => {
                let ct = container_type.as_deref().and_then(|s| {
                    serde_json::from_value::<ContainerType>(serde_json::Value::String(
                        s.to_string(),
                    ))
                    .ok()
                });
                let ids = self
                    .search_registry
                    .run(strategy.as_deref(), storage, &keywords, ct)
                    .await?;
                Ok(ZSEIQueryResult::Containers(ids))
            }

            ZSEIQuery::Traverse(request) => {
                let result = traversal.traverse(&*storage, request).await?;
                Ok(ZSEIQueryResult::TraversalResult(result))
            }

            ZSEIQuery::GetVersionHistory { container_id } => {
                let history = self.get_version_history(container_id)?;
                Ok(ZSEIQueryResult::VersionHistory(history))
            }

            _ => {
                Err(OzoneError::ZSEIError("Unsupported query type".into()))
            }
        }
    }

    /// Create a new container
    /// Direct children of `parent` whose stored container type is one of `types` (every child is read; a child id with no stored container is skipped;
    /// a read error is not hidden: it propagates).
    fn children_of_types(storage: &ContainerStorage, parent: ContainerID, types: &[ContainerType]) -> OzoneResult<Vec<ContainerID>> {
        let mut out = Vec::new();
        for id in storage.get_children(parent)? {
            if let Some(c) = storage.load(id)? {
                if types.contains(&c.local_state.metadata.container_type) { out.push(id); }
            }
        }
        Ok(out)
    }

    /// Re-parent `id` under `new_parent` (ported from ZSEIWrite #4 MoveContainer): both child lists and the parent pointer are rewritten through
    /// the host store, the moved container's version is bumped, and the move is refused for the root, a self-move, a missing parent, or a cycle.
    fn move_container(&mut self, storage: &mut ContainerStorage, id: ContainerID, new_parent: ContainerID) -> OzoneResult<()> {
        use crate::types::OzoneError;
        if id == 0 { return Err(OzoneError::ZSEIError("cannot move the root container".into())); }
        if id == new_parent { return Err(OzoneError::ZSEIError("cannot move a container under itself".into())); }
        let mut c = storage.load(id)?.ok_or_else(|| OzoneError::NotFound(format!("Container {} not found", id)))?;
        if new_parent != 0 && storage.load(new_parent)?.is_none() { return Err(OzoneError::NotFound(format!("New parent {} not found", new_parent))); }
        // cycle: walk up from the new parent; reaching `id` means the move would put a container under its own descendant
        let (mut cur, mut seen) = (new_parent, std::collections::HashSet::new());
        while cur != 0 && seen.insert(cur) {
            if cur == id { return Err(OzoneError::ZSEIError(format!("moving {} under {} would create a cycle", id, new_parent))); }
            cur = match storage.load(cur)? { Some(p) => p.global_state.parent_id, None => 0 };
        }
        let old = c.global_state.parent_id;
        if old == new_parent { return Ok(()); }
        if let Some(mut p) = storage.load(old)? {
            p.global_state.child_ids.retain(|&x| x != id);
            p.global_state.child_count = p.global_state.child_ids.len() as u32;
            storage.store(&p)?;
        }
        if let Some(mut p) = storage.load(new_parent)? {
            if !p.global_state.child_ids.contains(&id) { p.global_state.child_ids.push(id); }
            p.global_state.child_count = p.global_state.child_ids.len() as u32;
            storage.store(&p)?;
        }
        c.global_state.parent_id = new_parent;
        c.global_state.version += 1;
        c.local_state.metadata.updated_at = now();
        storage.store(&c)
    }

    /// SemanticSearch: cosine similarity between `query` and every stored container embedding of the SAME dimension, best first;
    /// `top_k` is the caller's limit (0 = every match). Filters apply exactly; an unsupported field or operator is an ERROR (never
    /// silently ignored). Containers without an embedding are not candidates; those with a different dimension are counted and logged.
    fn semantic_search(storage: &ContainerStorage, query: &[f32], top_k: u32, filters: &[crate::types::zsei::Filter]) -> OzoneResult<Vec<ContainerID>> {
        use crate::types::zsei::Operator;
        use crate::types::Value as V;
        use crate::types::OzoneError;
        if query.is_empty() { return Err(OzoneError::ZSEIError("SemanticSearch: empty query embedding".into())); }
        let qn = query.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>().sqrt();
        if qn == 0.0 { return Err(OzoneError::ZSEIError("SemanticSearch: zero query embedding".into())); }
        let as_str = |v: &V| -> Option<String> { match v { V::String(s) => Some(s.clone()), _ => None } };
        let pass = |c: &Container| -> OzoneResult<bool> {
            for f in filters {
                let ok = match (f.field.as_str(), &f.operator) {
                    ("container_type", Operator::Equals) => as_str(&f.value).map_or(false, |t| format!("{:?}", c.local_state.metadata.container_type) == t),
                    ("container_type", Operator::NotEquals) => as_str(&f.value).map_or(true, |t| format!("{:?}", c.local_state.metadata.container_type) != t),
                    ("container_type", Operator::In) => match &f.value { V::Array(a) => a.iter().filter_map(as_str).any(|t| format!("{:?}", c.local_state.metadata.container_type) == t), _ => false },
                    ("modality", Operator::Equals) => as_str(&f.value).map_or(false, |t| format!("{:?}", c.local_state.metadata.modality) == t),
                    (_, Operator::HasKeyword) => as_str(&f.value).map_or(false, |k| c.local_state.context.keywords.iter().any(|x| x.eq_ignore_ascii_case(&k))),
                    (_, Operator::HasTopic) => as_str(&f.value).map_or(false, |k| c.local_state.context.topics.iter().any(|x| x.eq_ignore_ascii_case(&k))),
                    ("project_id", Operator::Equals) => matches!(&f.value, V::Int(i) if c.local_state.context.scope.project_id == Some(*i as u64)),
                    ("workspace_id", Operator::Equals) => matches!(&f.value, V::Int(i) if c.local_state.context.scope.workspace_id == Some(*i as u64)),
                    (field, op) => return Err(OzoneError::ZSEIError(format!("SemanticSearch: unsupported filter {field} {op:?} (supported: container_type Equals/NotEquals/In, modality Equals, HasKeyword, HasTopic, project_id/workspace_id Equals)"))),
                };
                if !ok { return Ok(false); }
            }
            Ok(true)
        };
        let (mut scored, mut dim_mismatch): (Vec<(ContainerID, f64)>, usize) = (Vec::new(), 0);
        for id in storage.all_ids() {
            let Some(c) = storage.load(id)? else { continue };
            let Some(e) = c.local_state.context.embedding.as_ref() else { continue };
            if e.len() != query.len() { dim_mismatch += 1; continue; }
            if !pass(&c)? { continue; }
            let en = e.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>().sqrt();
            if en == 0.0 { continue; }
            let dot: f64 = e.iter().zip(query).map(|(a, b)| (*a as f64) * (*b as f64)).sum();
            scored.push((id, dot / (en * qn)));
        }
        if dim_mismatch > 0 { tracing::info!(dim_mismatch, query_dim = query.len(), "SemanticSearch: containers with a different embedding dimension were not compared"); }
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
        let n = if top_k == 0 { scored.len() } else { (top_k as usize).min(scored.len()) };
        Ok(scored.into_iter().take(n).map(|(id, _)| id).collect())
    }

    /// Every container of `ty` whose metadata name satisfies `pred` (every container is read; ids ascending).
    fn by_type_and_name(storage: &ContainerStorage, ty: ContainerType, pred: impl Fn(&str) -> bool) -> OzoneResult<Vec<ContainerID>> {
        let mut out = Vec::new();
        for id in storage.all_ids() {
            if let Some(c) = storage.load(id)? {
                if c.local_state.metadata.container_type == ty && c.local_state.metadata.name.as_deref().map_or(false, |n| pred(n)) { out.push(id); }
            }
        }
        out.sort_unstable();
        Ok(out)
    }

    fn create_container(
        &mut self,
        storage: &mut ContainerStorage,
        parent_id: ContainerID,
        mut container: Container,
    ) -> OzoneResult<ContainerID> {
        // Allocate new ID
        let new_id = storage.allocate_id();
        container.global_state.container_id = new_id;
        container.global_state.parent_id = parent_id;
        container.global_state.version = 1;
        // typed scope: from the marker keywords when the writer set them; otherwise — for CONTENT containers — from the ORIGIN of the
        // work (the project / workspace the request or pipeline ran for). Found live: graphs a pipeline created "in a project" were parented to
        // a project id that is not a graph container, so the ancestry walk saw them as unscoped and a project-scoped span-out leaked a
        // sibling project's graphs; the origin carries the scope the host actually ran the work for. Global-knowledge types (methodologies,
        // blueprints, tools, jurisdiction rules, categories, roots …) stay global whatever their origin — their origin is recorded on the
        // `created` event, not baked into their scope.
        if container.local_state.context.scope.is_empty() {
            container.local_state.context.scope =
                crate::types::container::ContainerScope::from_markers(&container.local_state.context.keywords);
        }
        if container.local_state.context.scope.is_empty() {
            let ty = format!("{:?}", container.local_state.metadata.container_type);
            let global_knowledge = matches!(
                ty.as_str(),
                "Methodology" | "Blueprint" | "Pipeline" | "McpEntity" | "McpProvider" | "VoiceProfile" | "Lexeme" | "SoundClass" | "JurisdictionRuleSet" | "Category" | "Modality" | "Project" | "Workspace"
            ) || ty.ends_with("Root");
            if !global_knowledge {
                if let Some(o) = crate::keyword_program::current_origin() {
                    if o.project_id.is_some() || o.workspace_id.is_some() {
                        container.local_state.context.scope = crate::types::container::ContainerScope {
                            workspace_id: o.workspace_id,
                            project_id: o.project_id,
                            global: false,
                        };
                    }
                }
            }
        }

        // KEYWORD VALIDATION GATE (write time): shape rules + pending registration for every writer, host or pipeline
        let gate_type = format!("{:?}", container.local_state.metadata.container_type);
        // TAG NAMESPACING first (bookkeeping tags become `kind:` / `agent:` / `span:` / `tool:` / `node:` markers), then the shape/validation gate
        crate::keyword_program::namespace_bookkeeping_tags(&gate_type, &mut container.local_state.context);
        crate::keyword_program::gate_keywords_on_write(&gate_type, &mut container.local_state.context);

        // Store the container
        storage.store(&container)?;
        // KEYWORD PROGRAM: every creation (host writer or pipeline) leaves a `created` event with its origin — the first hit
        crate::keyword_program::record_created(new_id, &container);
        
        // Update parent's child list
        if let Some(mut parent) = storage.load(parent_id)? {
            parent.global_state.child_ids.push(new_id);
            parent.global_state.child_count = parent.global_state.child_ids.len() as u32;
            storage.store(&parent)?;
        }
        
        // Initialize version history
        self.version_history.insert(new_id, vec![ContainerVersion {
            version: 1,
            timestamp: now(),
            changes: "Initial creation".to_string(),
            snapshot: Some(container),
        }]);
        
        Ok(new_id)
    }
    
    /// Update an existing container
    fn update_container(
        &mut self,
        storage: &mut ContainerStorage,
        container_id: ContainerID,
        updates: crate::types::zsei::ContainerUpdate,
    ) -> OzoneResult<()> {
        let mut container = storage.load(container_id)?
            .ok_or_else(|| crate::types::OzoneError::NotFound(format!("Container {} not found", container_id)))?;
        let keywords_before = container.local_state.context.keywords.clone();
        
        // Apply updates based on what's provided
        if let Some(metadata) = updates.metadata {
            container.local_state.metadata = metadata;
        }
        if let Some(mut context) = updates.context {
            // A writer that rebuilt the context without the keyword program's counters must not wipe them: carry the stored
            // `keyword_meta` over when the update brings none. (A writer that DOES send it — settlement, rollup — is taken as is.)
            if context.keyword_meta.is_empty() {
                context.keyword_meta = container.local_state.context.keyword_meta.clone();
            }
            container.local_state.context = context;
        }
        if container.local_state.context.scope.is_empty() {
            container.local_state.context.scope =
                crate::types::container::ContainerScope::from_markers(&container.local_state.context.keywords);
        }
        if let Some(storage_ptrs) = updates.storage {
            container.local_state.storage = storage_ptrs;
        }
        if let Some(hints) = updates.hints {
            container.local_state.hints = hints;
        }
        
        // KEYWORD VALIDATION GATE (write time): shape rules + pending registration for every writer, host or pipeline
        let gate_type = format!("{:?}", container.local_state.metadata.container_type);
        // TAG NAMESPACING first (bookkeeping tags become `kind:` / `agent:` / `span:` / `tool:` / `node:` markers), then the shape/validation gate
        crate::keyword_program::namespace_bookkeeping_tags(&gate_type, &mut container.local_state.context);
        crate::keyword_program::gate_keywords_on_write(&gate_type, &mut container.local_state.context);

        // KEYWORD PROGRAM: the keyword lifecycle — what an update added to / removed from the container's keywords
        crate::keyword_program::record_keywords_changed(container_id, &keywords_before, &container.local_state.context.keywords);

        // Increment version and update timestamp
        container.global_state.version += 1;
        container.local_state.metadata.updated_at = now();
        
        // Store updated container
        storage.store(&container)?;
        
        // Record version history
        let history = self.version_history.entry(container_id).or_insert_with(Vec::new);
        history.push(ContainerVersion {
            version: container.global_state.version,
            timestamp: now(),
            changes: "Container updated".to_string(),
            snapshot: Some(container),
        });
        
        Ok(())
    }
    
    /// Delete a container
    fn delete_container(
        &mut self,
        storage: &mut ContainerStorage,
        container_id: ContainerID,
    ) -> OzoneResult<()> {
        // Load container to get parent
        let container = storage.load(container_id)?
            .ok_or_else(|| OzoneError::NotFound(format!("Container {} not found", container_id)))?;
        
        // Remove from parent's child list
        if let Some(mut parent) = storage.load(container.global_state.parent_id)? {
            parent.global_state.child_ids.retain(|&id| id != container_id);
            parent.global_state.child_count = parent.global_state.child_ids.len() as u32;
            storage.store(&parent)?;
        }
        
        // Recursively delete children
        for child_id in container.global_state.child_ids {
            let _ = self.delete_container(storage, child_id);
        }
        
        // Delete the container
        storage.delete(container_id)?;
        
        // Remove version history
        self.version_history.remove(&container_id);
        
        Ok(())
    }
    
    /// Get version history for a container
    fn get_version_history(&self, container_id: ContainerID) -> OzoneResult<Vec<VersionRecord>> {
        let history = self.version_history.get(&container_id)
            .map(|h| h.iter().map(|v| {
                // Compute Blake3 hash of the snapshot if available
                let content_hash = if let Some(ref snapshot) = v.snapshot {
                    // Hash the serialized container data
                    let data = serde_json::to_string(&snapshot.local_state)
                        .unwrap_or_default();
                    compute_blake3_hash(data.as_bytes())
                } else {
                    // Hash the changes string as fallback
                    compute_blake3_hash(v.changes.as_bytes())
                };
                
                VersionRecord {
                    version: v.version as u64,
                    timestamp: v.timestamp,
                    content_hash,
                    change_type: crate::types::container::ChangeType::Update,
                    rollback_available: v.snapshot.is_some(),
                }
            }).collect())
            .unwrap_or_default();
        Ok(history)
    }
    
    /// Find user workspaces
    fn find_user_workspaces(
        &self,
        storage: &ContainerStorage,
        user_id: u64,
    ) -> OzoneResult<Vec<ContainerID>> {
        let mut results = Vec::new();
        
        for id in storage.all_ids() {
            if let Some(container) = storage.load(id)? {
                if container.local_state.metadata.container_type == ContainerType::Workspace
                    && container.local_state.metadata.owner_id == user_id
                {
                    results.push(id);
                }
            }
        }
        
        Ok(results)
    }
    
    /// Find categories
    fn find_categories(
        &self,
        storage: &ContainerStorage,
        modality: crate::types::container::Modality,
        parent_category: Option<ContainerID>,
    ) -> OzoneResult<Vec<ContainerID>> {
        let mut results = Vec::new();
        
        for id in storage.all_ids() {
            if let Some(container) = storage.load(id)? {
                if container.local_state.metadata.container_type == ContainerType::Category
                    && container.local_state.metadata.modality == modality
                {
                    if let Some(parent) = parent_category {
                        if container.global_state.parent_id == parent {
                            results.push(id);
                        }
                    } else {
                        results.push(id);
                    }
                }
            }
        }
        
        Ok(results)
    }
    
    /// Find methodologies by categories
    fn find_methodologies_by_categories(
        &self,
        storage: &ContainerStorage,
        category_ids: &[ContainerID],
    ) -> OzoneResult<Vec<ContainerID>> {
        let mut results = Vec::new();
        
        for id in storage.all_ids() {
            if let Some(container) = storage.load(id)? {
                if container.local_state.metadata.container_type == ContainerType::Methodology {
                    for cat_id in category_ids {
                        if container.local_state.context.categories.contains(cat_id) {
                            results.push(id);
                            break;
                        }
                    }
                }
            }
        }
        
        Ok(results)
    }
    
    /// Find methodologies by keywords
    /// Confirmed live: matching on any single keyword overlap (no relevance
    /// bar at all) let broadly-keyworded methodologies ("Clean Code
    /// Principles", "Security Awareness" — generic enough to share a word
    /// with almost any code-related request) match constantly, driving a
    /// real AMT to 38 branches for a trivial 3-file project (each matched
    /// methodology drives its own branch-discovery pass in
    /// build_amt_layer_by_layer). The fix is a real relevance bar here, not
    /// a count cap on the caller side — every methodology that clears the
    /// bar is genuinely relevant and should be taken into account, however
    /// many that turns out to be; capping an already-correct result would
    /// silently drop applicable methodologies for a project touching many
    /// real concerns. Scored the same way search_blueprints (below) already
    /// does: count overlapping keywords, require more than incidental
    /// overlap (>1 shared keyword, OR the container's ENTIRE keyword set is
    /// a single specific term the query also asked for — a single very
    /// specific match is real signal; a single generic one like "code" is
    /// not, hence requiring >1 rather than trusting any lone match).
    ///
    /// SEED→HOP EXPANSION (2026-10-17 — closes O2's known scope gap):
    /// `amt.rs`'s `enrich_with_zsei_knowledge` got a bounded single-hop
    /// structural expansion on 2026-10-13 (direct keyword matches seed one
    /// graph hop to reach zero-keyword-overlap neighbors); this direct
    /// query path never did. The fit here is actually cleaner than
    /// `amt.rs`'s own version: `ContainerStorage` implements `NodeSource`
    /// directly, so `TraversalEngine::traverse` is a native in-process call
    /// — no JSON/async-bridge indirection needed. Direct matches are
    /// returned first (unchanged scoring/order); each is then used as a hop
    /// seed, one bounded structural traversal (depth 1, ≤6 results/seed),
    /// filtered to Methodology containers and deduplicated against the
    /// direct set, appended after (lower-confidence than a real keyword
    /// match, same ordering convention as amt.rs's hop neighbors).
    async fn find_methodologies_by_keywords(
        &self,
        storage: &ContainerStorage,
        traversal: &TraversalEngine,
        keywords: &[String],
    ) -> OzoneResult<Vec<ContainerID>> {
        let mut scored: Vec<(ContainerID, usize)> = Vec::new();

        for id in storage.all_ids() {
            if let Some(container) = storage.load(id)? {
                if container.local_state.metadata.container_type == ContainerType::Methodology {
                    let overlap = keywords
                        .iter()
                        .filter(|kw| container.local_state.context.keywords.contains(kw))
                        .count();
                    let container_is_specific = container.local_state.context.keywords.len() <= 2;
                    if overlap > 1 || (overlap == 1 && container_is_specific) {
                        scored.push((id, overlap));
                    }
                }
            }
        }

        scored.sort_by(|a, b| b.1.cmp(&a.1));
        let direct: Vec<ContainerID> = scored.into_iter().map(|(id, _)| id).collect();

        let mut seen: std::collections::HashSet<ContainerID> = direct.iter().copied().collect();
        let mut hop_ids: Vec<ContainerID> = Vec::new();
        let mut neighbors_injected = 0usize;
        // EVERY directly matched methodology seeds a hop (no-cap doctrine, audit #29: was the first 12 seeds / 12 injected neighbours)
        for seed_id in direct.iter() {
            let request = crate::types::zsei::TraversalRequest {
                start_container: *seed_id,
                mode: crate::types::zsei::TraversalMode::Structural,
                max_depth: 1,
                include_external_refs: false,
                // 2026-12-03: EVERY neighbour of a seed (the default of 100 results was still cutting here)
                max_results: u32::MAX,
                ..Default::default()
            };
            let Ok(result) = traversal.traverse(storage, request).await else {
                continue;
            };
            for nid in result.containers {
                if !seen.insert(nid) {
                    continue;
                }
                let Ok(Some(container)) = storage.load(nid) else {
                    continue;
                };
                if container.local_state.metadata.container_type != ContainerType::Methodology {
                    continue;
                }
                hop_ids.push(nid);
                neighbors_injected += 1;
            }
        }
        if neighbors_injected > 0 {
            tracing::info!(
                direct = direct.len(),
                neighbors_injected,
                "find_methodologies_by_keywords: seed→hop expansion surfaced zero-keyword methodologies"
            );
        }

        let returned: Vec<ContainerID> = direct.into_iter().chain(hop_ids).collect();
        // KEYWORD PROGRAM (2026-11-08): the typed methodology query is Stage 3's heart, but it routed around the search
        // registry — so its events never reached the hit log and the trainer never saw them. Logged with its own honest
        // strategy id ("typed-methodology"), terms as received.
        crate::keyword_program::record_search(keywords, "typed-methodology", &returned);
        Ok(returned)
    }
    
    /// Search blueprints by task signature with proper matching
    fn search_blueprints(
        &self,
        storage: &ContainerStorage,
        task_signature: TaskSignature,
    ) -> OzoneResult<Vec<ContainerID>> {
        let mut results: Vec<(ContainerID, f32)> = Vec::new();
        
        for id in storage.all_ids() {
            if let Some(container) = storage.load(id)? {
                if container.local_state.metadata.container_type == ContainerType::Blueprint {
                    // Calculate match score based on TaskSignature fields
                    let mut score = 0.0f32;
                    let mut factors = 0;
                    
                    // Output type, exact: the typed keyword (or the plain one a single-output blueprint was registered with)
                    let wanted = task_signature.output_type.to_lowercase();
                    if !wanted.is_empty() && container.local_state.context.keywords.iter()
                        .map(|kw| kw.to_lowercase())
                        .any(|kw| kw == wanted || kw.strip_prefix("output:") == Some(wanted.as_str())) {
                        score += 1.0;
                        factors += 1;
                    }
                    
                    // Input types, exact against the declared input types (topics). Was a substring of any keyword: "text" matched "context".
                    let input_match = task_signature.input_types.iter()
                        .filter(|input| {
                            container.local_state.context.topics.iter()
                                .any(|t| t.eq_ignore_ascii_case(input))
                        })
                        .count();
                    if !task_signature.input_types.is_empty() {
                        score += input_match as f32 / task_signature.input_types.len() as f32;
                        factors += 1;
                    }
                    
                    // Match constraints against container metadata
                    let constraint_match = task_signature.constraints.iter()
                        .filter(|c| {
                            container.local_state.context.topics.iter()
                                .any(|t| t.to_lowercase().contains(&c.to_lowercase()))
                        })
                        .count();
                    if !task_signature.constraints.is_empty() {
                        score += constraint_match as f32 / task_signature.constraints.len() as f32;
                        factors += 1;
                    }
                    
                    let final_score = if factors > 0 { score / factors as f32 } else { 0.0 };
                    
                    // every blueprint that matches anything, best first (was cut at 0.3)
                    if final_score > 0.0 {
                        results.push((id, final_score));
                    }
                }
            }
        }
        
        // Sort by score descending
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results.into_iter().map(|(id, _)| id).collect())
    }
    
    /// Highest stored hotness first, ties by id (the ids are already sorted).
    fn order_by_use(storage: &ContainerStorage, ids: &mut Vec<ContainerID>) -> OzoneResult<()> {
        let mut ranked = Vec::with_capacity(ids.len());
        for &id in ids.iter() {
            ranked.push((storage.load(id)?.map(|c| c.local_state.hints.hotness_score).unwrap_or(0.0), id));
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        *ids = ranked.into_iter().map(|r| r.1).collect();
        Ok(())
    }

    /// Verify container integrity
    fn verify_integrity(
        &self,
        storage: &ContainerStorage,
        container_id: ContainerID,
    ) -> OzoneResult<IntegrityCheckResult> {
        let mut issues: Vec<IntegrityIssue> = Vec::new();
        
        // Load container
        let container = match storage.load(container_id)? {
            Some(c) => c,
            None => {
                return Ok(IntegrityCheckResult {
                    container_id,
                    passed: false,
                    issues: vec![IntegrityIssue {
                        issue_type: crate::types::zsei::IntegrityIssueType::ReconstructionFailure,
                        description: "Container not found".to_string(),
                        severity: crate::types::Severity::Critical,
                        auto_repairable: false,
                    }],
                    checked_at: now(),
                });
            }
        };
        
        // Check parent exists
        if container.global_state.parent_id != 0 { // 0 is root
            if storage.load(container.global_state.parent_id)?.is_none() {
                issues.push(IntegrityIssue {
                    issue_type: crate::types::zsei::IntegrityIssueType::OrphanedReference,
                    description: format!("Parent container {} not found", container.global_state.parent_id),
                    severity: crate::types::Severity::High,
                    auto_repairable: false,
                });
            }
        }
        
        // Check child count matches
        if container.global_state.child_count as usize != container.global_state.child_ids.len() {
            issues.push(IntegrityIssue {
                issue_type: crate::types::zsei::IntegrityIssueType::VersionMismatch,
                description: format!("Child count mismatch: {} vs {}", 
                    container.global_state.child_count, container.global_state.child_ids.len()),
                severity: crate::types::Severity::Medium,
                auto_repairable: true,
            });
        }
        
        // Check all children exist
        for child_id in &container.global_state.child_ids {
            if storage.load(*child_id)?.is_none() {
                issues.push(IntegrityIssue {
                    issue_type: crate::types::zsei::IntegrityIssueType::RelationshipBroken,
                    description: format!("Child container {} not found", child_id),
                    severity: crate::types::Severity::High,
                    auto_repairable: false,
                });
            }
        }
        
        // Check version is valid
        if container.global_state.version == 0 {
            issues.push(IntegrityIssue {
                issue_type: crate::types::zsei::IntegrityIssueType::VersionMismatch,
                description: "Invalid version: 0".to_string(),
                severity: crate::types::Severity::Low,
                auto_repairable: true,
            });
        }
        
        // Content file: present, and well formed when it is JSON. No stored content hash exists to compare (no writer records one).
        if let Some(rel) = container.local_state.storage.object_store_path.as_deref() {
            let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
            let path = resolve_body_path(&data_dir, rel);
            let fault = match std::fs::read(&path) {
                Err(e) => Some(format!("content file {rel} cannot be read: {e}")),
                Ok(bytes) if path.ends_with(".json") => serde_json::from_slice::<serde_json::Value>(&bytes).err().map(|e| format!("content file {rel} is not valid JSON: {e}")),
                Ok(_) => None,
            };
            if let Some(description) = fault {
                issues.push(IntegrityIssue {
                    issue_type: crate::types::zsei::IntegrityIssueType::ReconstructionFailure,
                    description,
                    severity: crate::types::Severity::Critical,
                    auto_repairable: false,
                });
            }
        }

        Ok(IntegrityCheckResult {
            container_id,
            passed: issues.is_empty(),
            issues,
            checked_at: now(),
        })
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

impl Default for QueryProcessor {
    fn default() -> Self {
        Self::new()
    }
}
