//! SHARED ZSEI CLIENT for general pipelines (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). The same host call every general pipeline already makes
//! (`POST {OZONE_HOST}/zsei/query`, trace/origin headers), plus readers for the container fields the library pipeline needs (reordering, its other user, was removed 2026-11-26). Values are READ
//! as stored (hotness is trusted as stored, never recomputed); a field a container does not carry is None, never a default.
#![allow(dead_code)]
use serde_json::Value;

pub fn ozone_host() -> String { std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string()) }

pub async fn zsei_query(query: Value) -> Result<Value, String> {
    let resp = reqwest::Client::new().post(format!("{}/zsei/query", ozone_host()))
        .header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default())
        .json(&serde_json::json!({"query": query, "session_token": ""})).send().await.map_err(|e| format!("zsei query request failed: {e}"))?;
    let body: Value = resp.json().await.map_err(|e| format!("zsei query response parse failed: {e}"))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) { return Err(body.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string()); }
    Ok(body.get("result").cloned().unwrap_or(Value::Null))
}

/// A container as JSON (unwraps the `Container` result variant).
pub async fn get_container(id: u64) -> Result<Value, String> {
    let r = zsei_query(serde_json::json!({"GetContainer": {"container_id": id}})).await?;
    Ok(r.get("Container").cloned().unwrap_or(r))
}
/// Container ids from a `Containers` result (or a bare array).
pub fn ids_of(r: &Value) -> Vec<u64> { r.get("Containers").or(Some(r)).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }

pub fn name(c: &Value) -> Option<String> { c.pointer("/local_state/metadata/name").and_then(|v| v.as_str()).map(String::from) }
pub fn container_type(c: &Value) -> Option<String> { c.pointer("/local_state/metadata/container_type").and_then(|v| v.as_str()).map(String::from) }
pub fn keywords(c: &Value) -> Vec<String> { c.pointer("/local_state/context/keywords").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() }
pub fn categories(c: &Value) -> Vec<u64> { c.pointer("/local_state/context/categories").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }
pub fn children(c: &Value) -> Vec<u64> { c.pointer("/global_state/child_ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }
pub fn parent(c: &Value) -> Option<u64> { c.pointer("/global_state/parent_id").and_then(|v| v.as_u64()) }
pub fn access_frequency(c: &Value) -> Option<u64> { c.pointer("/local_state/hints/access_frequency").and_then(|v| v.as_u64()) }
pub fn hotness(c: &Value) -> Option<f64> { c.pointer("/local_state/hints/hotness_score").and_then(|v| v.as_f64()) }
pub fn last_accessed(c: &Value) -> Option<u64> { c.pointer("/local_state/hints/last_accessed").and_then(|v| v.as_u64()) }
pub fn embedding(c: &Value) -> Option<Vec<f32>> { c.pointer("/local_state/context/embedding").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect()).filter(|v: &Vec<f32>| !v.is_empty()) }
pub fn modality(c: &Value) -> Option<String> { c.pointer("/local_state/metadata/modality").and_then(|v| v.as_str()).map(String::from) }

/// The container's stored content (object_store_path file), parsed JSON when JSON.
pub async fn content_json(id: u64) -> Option<Value> {
    let r = zsei_query(serde_json::json!({"GetContainerContent": {"container_id": id}})).await.ok()?;
    r.get("Content").and_then(|c| c.get("json")).cloned().filter(|v| !v.is_null())
}
