//! A PERSON'S OWN JURISDICTIONS (operator 2026-12-31). The instance has one region; the people who use it may be under another law as well (a Dominican resident on an instance
//! hosted in the EU). A person who states it gets a `User` container on the graph, named by a hash of their device key (user ids are given anew at every boot, the key is not),
//! with `jurisdiction:<code>` topics, the same tags a project or a target carries. Their walks and calls are then judged under the instance's laws AND theirs: a person's
//! jurisdictions only ADD laws, they never lift one. A person who states nothing is under the instance's laws, as before.

use super::super::StoreAccess;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// user id of this boot -> the person's key keyword.
fn keys() -> &'static Mutex<HashMap<u64, String>> {
    static K: OnceLock<Mutex<HashMap<u64, String>>> = OnceLock::new();
    K.get_or_init(Default::default)
}

/// key keyword -> their container (None = looked up, none exists).
fn containers() -> &'static Mutex<HashMap<String, Option<u64>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<u64>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Called when a user record is made for a device key (auth).
pub fn note_user(user_id: u64, public_key: &[u8]) {
    let key = format!("user_key:{}", &blake3::hash(public_key).to_hex()[..24]);
    keys().lock().unwrap_or_else(|p| p.into_inner()).insert(user_id, key);
}

fn key_of(user_id: u64) -> Option<String> {
    keys().lock().unwrap_or_else(|p| p.into_inner()).get(&user_id).cloned()
}

/// The person's container, when they have one. A store that cannot answer is asked again next time.
pub(crate) async fn container_of(store: &dyn StoreAccess, user_id: u64) -> Option<u64> {
    let key = key_of(user_id)?;
    if let Some(known) = containers().lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return *known;
    }
    let found = store.search_by_keywords(&[key.clone()], Some("User")).await.ok()?.into_iter().min();
    containers().lock().unwrap_or_else(|p| p.into_inner()).insert(key, found);
    found
}

/// The jurisdictions a person stated.
pub(crate) async fn stated(store: &dyn StoreAccess, user_id: u64) -> Vec<String> {
    let Some(id) = container_of(store, user_id).await else { return Vec::new() };
    let topics: Vec<String> = store.get_container(id).await.ok().flatten().and_then(|c| serde_json::from_value(c.pointer("/local_state/context/topics")?.clone()).ok()).unwrap_or_default();
    super::jurisdiction_tags_from_topics(&topics)
}

/// State them (replaces what was stated; an empty list = only the instance's). Returns the codes kept: a text that is no scope code is refused, not dropped.
pub(crate) async fn state(store: &dyn StoreAccess, user_id: u64, codes: &[String]) -> Result<Vec<String>, String> {
    let key = key_of(user_id).ok_or("this session belongs to no known person")?;
    let topics: Vec<String> = codes.iter().map(|c| format!("jurisdiction:{}", c.trim().to_lowercase())).collect();
    let kept = super::jurisdiction_tags_from_topics(&topics);
    if let Some(bad) = codes.iter().find(|c| !kept.contains(&c.trim().to_lowercase())) {
        return Err(format!("'{bad}' is not a jurisdiction code (examples: do, us-ca, eu)"));
    }
    if let Some(id) = container_of(store, user_id).await {
        let mut context = store.get_container(id).await?.and_then(|c| c.pointer("/local_state/context").cloned()).ok_or("the person's container cannot be read")?;
        context["topics"] = json!(topics);
        store.update_container(id, json!({ "metadata": null, "context": context, "storage": null, "hints": null })).await?;
        return Ok(kept);
    }
    let now = chrono::Utc::now().timestamp().max(0);
    let container: Value = json!({
        "global_state": {"container_id": 0, "child_count": 0, "version": 1, "parent_id": 0, "child_ids": []},
        "local_state": {
            "metadata": {
                "container_type": "User", "modality": "Unknown", "created_at": now, "updated_at": now, "provenance": "jurisdiction-people", "permissions": 0, "owner_id": 0,
                "name": "Person", "materialized_path": format!("/Users/{}", key.trim_start_matches("user_key:"))
            },
            "context": {"categories": [], "methodologies": [], "keywords": ["kind:user", key.clone()], "topics": topics, "relationships": [], "learned_associations": [], "embedding": null},
            "storage": {"db_shard_id": null, "vector_index_ref": null, "object_store_path": null, "compression_type": "None"},
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": vec![0u8; 32], "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
        }
    });
    let id = store.create_container(0, container).await?;
    containers().lock().unwrap_or_else(|p| p.into_inner()).insert(key, Some(id));
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Store(Mutex<Vec<Value>>);
    #[async_trait::async_trait]
    impl StoreAccess for Store {
        async fn query(&self, _q: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn traverse(&self, _r: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn create_container(&self, _p: u64, c: Value) -> Result<u64, String> {
            let _: crate::types::container::Container = serde_json::from_value(c.clone()).map_err(|e| e.to_string())?;
            let mut all = self.0.lock().unwrap();
            all.push(c);
            Ok(all.len() as u64)
        }
        async fn update_container(&self, id: u64, u: Value) -> Result<(), String> {
            self.0.lock().unwrap()[id as usize - 1]["local_state"]["context"] = u["context"].clone();
            Ok(())
        }
        async fn get_container(&self, id: u64) -> Result<Option<Value>, String> { Ok(self.0.lock().unwrap().get((id as usize).wrapping_sub(1)).cloned()) }
        async fn search_by_keywords(&self, k: &[String], _t: Option<&str>) -> Result<Vec<u64>, String> {
            Ok(self.0.lock().unwrap().iter().enumerate().filter(|(_, c)| c.to_string().contains(&k[0])).map(|(i, _)| i as u64 + 1).collect())
        }
        async fn get_categories(&self, _m: &str) -> Result<Vec<u64>, String> { Ok(vec![]) }
    }

    #[tokio::test]
    async fn a_person_keeps_their_jurisdictions_over_a_restart() {
        let store = Store::default();
        let key = format!("people-test-{}", std::process::id());
        note_user(900_001, key.as_bytes());
        assert!(stated(&store, 900_001).await.is_empty(), "nothing stated = only the instance's laws");
        assert_eq!(state(&store, 900_001, &["DO".to_string(), "us-ny".to_string()]).await.unwrap(), vec!["do".to_string(), "us-ny".to_string()]);
        assert!(state(&store, 900_001, &["my home".to_string()]).await.is_err());
        note_user(900_002, key.as_bytes()); // the same key gets another id at the next boot
        assert_eq!(stated(&store, 900_002).await.len(), 2);
        state(&store, 900_002, &["do".to_string()]).await.unwrap();
        assert_eq!(stated(&store, 900_001).await, vec!["do".to_string()]);
        assert_eq!(store.0.lock().unwrap().len(), 1, "one person, one node");
        assert!(state(&store, 900_003, &["do".to_string()]).await.is_err());
    }
}
