//! Methodology Store — registers methodologies as ZSEI containers
//!
//! On startup, every entry in methodologies/index.json becomes a first-class
//! ZSEI Container under /Methodologies/ (METHODOLOGY_ROOT_ID).
//! This enables full structural + semantic + contextual traversal.

use crate::types::container::{
    methodology_container_id, Container, ContainerType, Context, GlobalState, IntegrityData,
    LocalState, Metadata, Modality, StoragePointers, TraversalHints, METHODOLOGY_ROOT_ID,
};
use crate::types::index::MethodologyIndex;
use crate::types::{OzoneError, OzoneResult};
use crate::zsei::ZSEI;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct MethodologyStore {
    zsei: Arc<RwLock<ZSEI>>,
    index_path: PathBuf,
}

impl MethodologyStore {
    pub fn new(zsei: Arc<RwLock<ZSEI>>, index_path: PathBuf) -> Self {
        Self { zsei, index_path }
    }

    /// Adopt every bundled methodology file the index does not list (2026-12-13: 15 of 59 shipped files were never registered, and an
    /// install that had already completed bootstrap never received new ones). Missing files are copied beside the index and appended
    /// with the next free id. Additive only: listed entries and existing files are never changed. Returns how many were added.
    pub fn adopt_bundled(&self, bundled_dir: &std::path::Path) -> OzoneResult<usize> {
        adopt_bundled_files(bundled_dir, std::path::Path::new(&self.index_path))
    }

    /// Register all methodologies from index.json as ZSEI containers.
    /// Safe to call on every startup (checks existence before creating).
    pub async fn register_all(&self) -> OzoneResult<()> {
        let content = std::fs::read_to_string(&self.index_path).map_err(|e| {
            OzoneError::StorageError(format!(
                "Failed to read methodology index at {}: {}",
                self.index_path.display(),
                e
            ))
        })?;

        let index: MethodologyIndex = serde_json::from_str(&content).map_err(|e| {
            OzoneError::StorageError(format!("Failed to parse methodology index: {}", e))
        })?;

        let mut zsei = self.zsei.write().await;

        // Ensure the methodology root container exists
        self.ensure_root(&mut zsei).await?;

        let mut registered = 0usize;
        for entry in &index.methodologies {
            let container_id = methodology_container_id(entry.methodology_id);

            // Idempotent: skip if already registered
            if zsei.get_container(container_id).await?.is_some() {
                continue;
            }

            let mut keywords = entry
                .categories
                .iter()
                .map(|c| c.to_lowercase())
                .collect::<Vec<_>>();
            keywords.push(entry.name.to_lowercase());
            // Also split name by spaces for better keyword search
            keywords.extend(entry.name.split_whitespace().map(|w| w.to_lowercase()));
            keywords.dedup();

            let container = Container {
                global_state: GlobalState {
                    container_id,
                    parent_id: METHODOLOGY_ROOT_ID,
                    child_ids: vec![],
                    child_count: 0,
                    version: 1,
                },
                local_state: LocalState {
                    metadata: Metadata {
                        container_type: ContainerType::Methodology,
                        modality: Modality::Unknown,
                        created_at: now(),
                        updated_at: now(),
                        provenance: "bootstrap".to_string(),
                        permissions: 0,
                        owner_id: 0,
                        name: Some(entry.name.clone()),
                        materialized_path: Some(format!("/Methodologies/{}", entry.name)),
                    },
                    context: Context {
                        categories: vec![],
                        methodologies: vec![],
                        keywords,
                        topics: entry.categories.clone(),
                        relationships: vec![],
                        learned_associations: vec![],
                        keyword_meta: Default::default(),
                        scope: Default::default(),
                        embedding: None,
                    },
                    storage: StoragePointers {
                        db_shard_id: None,
                        vector_index_ref: None,
                        object_store_path: Some(format!("methodologies/{}", entry.file)),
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

            zsei.store_container(container).await?;
            registered += 1;
        }

        // Update root's child list after all are registered
        if registered > 0 {
            self.update_root_children(&mut zsei, &index).await?;
        }

        tracing::info!(
            "Methodology store: {} new registrations ({} total in index)",
            registered,
            index.methodologies.len()
        );
        Ok(())
    }

    async fn ensure_root(&self, zsei: &mut ZSEI) -> OzoneResult<()> {
        // Check the container is actually the right TYPE, not just present —
        // ZSEIStorage's generic dynamic-container allocator previously had no
        // floor and could hand out this exact low id to an unrelated
        // container (confirmed live: a modality graph landed on
        // METHODOLOGY_ROOT_ID and this check's old "exists, skip" form left
        // it corrupted indefinitely, since it never fails and never re-heals
        // on subsequent boots). Now fixed at the allocator level
        // (src/zsei/storage.rs), but self-heal here too in case this ever
        // recurs from another path.
        if let Some(existing) = zsei.get_container(METHODOLOGY_ROOT_ID).await? {
            if existing.local_state.metadata.container_type == ContainerType::MethodologyRoot {
                return Ok(());
            }
            tracing::warn!(
                "METHODOLOGY_ROOT_ID ({}) holds a {:?} container instead of MethodologyRoot — repairing",
                METHODOLOGY_ROOT_ID,
                existing.local_state.metadata.container_type
            );
        }
        let root = Container {
            global_state: GlobalState {
                container_id: METHODOLOGY_ROOT_ID,
                parent_id: 0,
                child_ids: vec![],
                child_count: 0,
                version: 1,
            },
            local_state: LocalState {
                metadata: Metadata {
                    container_type: ContainerType::MethodologyRoot,
                    modality: Modality::Unknown,
                    created_at: now(),
                    updated_at: now(),
                    provenance: "bootstrap".to_string(),
                    permissions: 0,
                    owner_id: 0,
                    name: Some("Methodologies".to_string()),
                    materialized_path: Some("/Methodologies".to_string()),
                },
                context: Context {
                    keywords: vec!["methodology".to_string(), "methodologies".to_string()],
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        zsei.store_container(root).await?;
        Ok(())
    }

    async fn update_root_children(
        &self,
        zsei: &mut ZSEI,
        index: &MethodologyIndex,
    ) -> OzoneResult<()> {
        if let Some(mut root) = zsei.get_container(METHODOLOGY_ROOT_ID).await? {
            let child_ids: Vec<u64> = index
                .methodologies
                .iter()
                .map(|e| methodology_container_id(e.methodology_id))
                .collect();
            root.global_state.child_ids = child_ids.clone();
            root.global_state.child_count = child_ids.len() as u32;
            zsei.store_container(root).await?;
        }
        Ok(())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn adopt_bundled_files(bundled_dir: &std::path::Path, index_path: &std::path::Path) -> OzoneResult<usize> {
    let err = |what: String| OzoneError::StorageError(what);
    let text = std::fs::read_to_string(index_path).map_err(|e| err(format!("methodology index {}: {e}", index_path.display())))?;
    let mut index: serde_json::Value = serde_json::from_str(&text).map_err(|e| err(format!("methodology index parse: {e}")))?;
    let data_dir = index_path.parent().ok_or_else(|| err("methodology index has no folder".to_string()))?.to_path_buf();
    let list = index["methodologies"].as_array().cloned().unwrap_or_default();
    let listed: std::collections::HashSet<String> = list.iter().filter_map(|m| m["file"].as_str().map(str::to_string)).collect();
    let mut next = list.iter().filter_map(|m| m["methodology_id"].as_u64()).max().unwrap_or(0) + 1;
    let mut files: Vec<String> = match std::fs::read_dir(bundled_dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".json") && n != "index.json").collect(),
        Err(_) => return Ok(0),
    };
    files.sort();
    let mut added = Vec::new();
    for file in files.into_iter().filter(|f| !listed.contains(f)) {
        let body = match std::fs::read_to_string(bundled_dir.join(&file)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            Some(v) => v,
            None => {
                tracing::warn!("bundled methodology {file} is not readable JSON; not registered");
                continue;
            }
        };
        let name = body["name"].as_str().map(str::to_string).unwrap_or_else(|| {
            let stem = file.trim_end_matches(".json");
            let stem = stem.strip_prefix("method_").map(|r| r.trim_start_matches(|c: char| c.is_ascii_digit())).unwrap_or(stem);
            stem.trim_matches('_').replace(['_', '-'], " ")
        });
        let mut categories: Vec<String> = body["keywords"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect();
        if categories.is_empty() {
            for p in body["principles"].as_array().into_iter().flatten() {
                for a in p["applicability"].as_array().into_iter().flatten().filter_map(|a| a.as_str()) {
                    if !categories.iter().any(|c| c == a) {
                        categories.push(a.to_string());
                    }
                }
            }
        }
        let target = data_dir.join(&file);
        if !target.exists() {
            std::fs::copy(bundled_dir.join(&file), &target).map_err(|e| err(format!("copy {file}: {e}")))?;
        }
        added.push(serde_json::json!({ "methodology_id": next, "name": name, "categories": categories, "file": file }));
        next += 1;
    }
    let n = added.len();
    if n > 0 {
        let all = index["methodologies"].as_array_mut().ok_or_else(|| err("methodology index has no list".to_string()))?;
        all.extend(added);
        let count = all.len();
        index["methodology_count"] = serde_json::json!(count);
        if index.get("version").is_none() {
            index["version"] = serde_json::json!(2);
        }
        let tmp = index_path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&index).map_err(|e| err(e.to_string()))?).map_err(|e| err(e.to_string()))?;
        std::fs::rename(&tmp, index_path).map_err(|e| err(e.to_string()))?;
    }
    Ok(n)
}

#[cfg(test)]
mod adopt_tests {
    #[test]
    fn unlisted_bundled_files_are_adopted_once() {
        let root = std::env::temp_dir().join(format!("ozone-adopt-{}", std::process::id()));
        let (bundled, data) = (root.join("assets"), root.join("data"));
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(bundled.join("method_1_a.json"), r#"{"principles":[]}"#).unwrap();
        std::fs::write(bundled.join("method_9_b_c.json"), r#"{"principles":[{"applicability":["x","x"]}]}"#).unwrap();
        let index = data.join("index.json");
        std::fs::write(&index, r#"{"version":2,"last_updated":1,"methodology_count":1,"methodologies":[{"methodology_id":7,"name":"A","categories":[],"file":"method_1_a.json"}]}"#).unwrap();
        assert_eq!(super::adopt_bundled_files(&bundled, &index).unwrap(), 1);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&index).unwrap()).unwrap();
        let new = &v["methodologies"][1];
        assert_eq!((new["methodology_id"].as_u64(), new["name"].as_str()), (Some(8), Some("b c")));
        assert_eq!(new["categories"], serde_json::json!(["x"]));
        assert!(data.join("method_9_b_c.json").is_file());
        assert_eq!(super::adopt_bundled_files(&bundled, &index).unwrap(), 0, "second start adds nothing");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
