//! LibraryTabPipeline - Pipeline #7
//! 
//! Browse and search the library of:
//! - Methodologies (reusable approaches)
//! - Blueprints (task templates)
//! - Pipelines (executable units)
//! - Categories (organizational structure)

use serde::{Deserialize, Serialize};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/zsei_client.rs"]
mod zsei_client;   // 2026-11-26: real library reads

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum LibraryInput {
    /// Browse categories
    GetCategories { modality: Option<String>, parent_id: Option<u64> },
    /// Search methodologies
    SearchMethodologies { keywords: Vec<String>, category_id: Option<u64>, limit: Option<u32> },
    /// Get methodology details
    GetMethodology { methodology_id: u64 },
    /// Search blueprints
    SearchBlueprints { keywords: Vec<String>, input_types: Option<Vec<String>>, limit: Option<u32> },
    /// Get blueprint details
    GetBlueprint { blueprint_id: u64 },
    /// List available pipelines
    ListPipelines { builtin_only: bool },
    /// Get pipeline details
    GetPipeline { pipeline_id: u64 },
    /// Get recently used items
    GetRecent { item_type: String, limit: Option<u32> },
    /// Get favorites
    GetFavorites { item_type: Option<String> },
    /// Add to favorites
    AddFavorite { item_type: String, item_id: u64 },
    /// Remove from favorites
    RemoveFavorite { item_type: String, item_id: u64 },
}

// 2026-11-26: summary fields a container does not carry are ABSENT (Option), never placeholders ("Description", use_count 100, category 1 …)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category { pub category_id: u64, pub name: String, pub description: Option<String>, pub modality: Option<String>, pub parent_id: Option<u64>, pub child_count: u32, pub methodology_count: Option<u32> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodologySummary { pub methodology_id: u64, pub name: String, pub description: Option<String>, pub category_id: Option<u64>, pub keywords: Vec<String>, pub use_count: Option<u64> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintSummary { pub blueprint_id: u64, pub name: String, pub description: Option<String>, pub input_types: Vec<String>, pub output_type: Option<String>, pub step_count: Option<u32> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineSummary { pub pipeline_id: u64, pub name: String, pub description: Option<String>, pub is_builtin: bool, pub author: Option<String> }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryOutput {
    pub success: bool,
    pub categories: Option<Vec<Category>>,
    pub methodologies: Option<Vec<MethodologySummary>>,
    pub methodology: Option<MethodologySummary>,
    pub blueprints: Option<Vec<BlueprintSummary>>,
    pub blueprint: Option<BlueprintSummary>,
    pub pipelines: Option<Vec<PipelineSummary>>,
    pub pipeline: Option<PipelineSummary>,
    /// 2026-11-26: favorites / recent items as (item_type, item_id, …)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<serde_json::Value>>,
    pub error: Option<String>,
}

/// AUDITED 2026-11-26 (EDITED, uncompiled/untested). EVERY previous arm returned canned data ("Programming" / "Test-Driven Development" / "Code Review" /
/// methodology named "Methodology" with use_count 100 / AuthPipeline + PromptPipeline) or a success that did nothing. Now each reads the real store:
/// categories + methodologies + blueprints from ZSEI (METHODOLOGY_ROOT 2, BLUEPRINT_ROOT 3), pipelines from the host registry (/pipeline/registry, and
/// /pipelines/remote when not builtin-only), recent items from the stored `last_accessed` hint, favorites from `$OZONE_DATA_PATH/library/favorites.json`.
/// A caller-given `limit` is the caller's page size.
async fn meth_summary(id: u64) -> Result<MethodologySummary, String> {
    let c = zsei_client::get_container(id).await?; let content = zsei_client::content_json(id).await;
    Ok(MethodologySummary { methodology_id: id, name: zsei_client::name(&c).unwrap_or_default(), description: content.as_ref().and_then(|j| j["description"].as_str().map(String::from)),
        category_id: zsei_client::categories(&c).first().copied(), keywords: zsei_client::keywords(&c), use_count: zsei_client::access_frequency(&c) })
}
async fn bp_summary(id: u64) -> Result<BlueprintSummary, String> {
    let c = zsei_client::get_container(id).await?; let j = zsei_client::content_json(id).await;
    let strs = |k: &str| j.as_ref().and_then(|j| j[k].as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    Ok(BlueprintSummary { blueprint_id: id, name: zsei_client::name(&c).unwrap_or_default(), description: j.as_ref().and_then(|j| j["description"].as_str().map(String::from)),
        input_types: strs("input_types"), output_type: j.as_ref().and_then(|j| j["output_type"].as_str().map(String::from)), step_count: j.as_ref().and_then(|j| j["steps"].as_array()).map(|a| a.len() as u32) })
}
async fn registry() -> Result<Vec<serde_json::Value>, String> {
    let r: serde_json::Value = reqwest::Client::new().post(format!("{}/pipeline/registry", zsei_client::ozone_host())).json(&serde_json::json!({})).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    Ok(r["registry"].as_array().cloned().unwrap_or_default())
}
async fn remote_pipelines() -> Vec<serde_json::Value> {
    match reqwest::Client::new().get(format!("{}/pipelines/remote", zsei_client::ozone_host())).send().await { Ok(r) => r.json::<serde_json::Value>().await.ok().and_then(|v| v["pipelines"].as_array().cloned().or_else(|| v.as_array().cloned())).unwrap_or_default(), Err(_) => vec![] }
}
fn pipe_summary(p: &serde_json::Value, builtin: bool) -> Option<PipelineSummary> { Some(PipelineSummary { pipeline_id: p["pipeline_id"].as_u64()?, name: p["name"].as_str()?.to_string(), description: p["description"].as_str().map(String::from), is_builtin: builtin, author: p["author"].as_str().map(String::from) }) }
fn fav_path() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("OZONE_DATA_PATH").unwrap_or_else(|_| "./data".to_string())).join("library").join("favorites.json") }
fn favs() -> Vec<serde_json::Value> { std::fs::read_to_string(fav_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn save_favs(v: &[serde_json::Value]) -> Result<(), String> { let p = fav_path(); std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?; let t = p.with_extension("json.tmp"); std::fs::write(&t, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; std::fs::rename(&t, &p).map_err(|e| e.to_string()) }
fn root_for(item_type: &str) -> Option<u64> { match item_type.to_lowercase().as_str() { "methodology" | "methodologies" => Some(2), "blueprint" | "blueprints" => Some(3), "pipeline" | "pipelines" => Some(4), _ => None } }

pub async fn execute(input: LibraryInput) -> Result<LibraryOutput, String> {
    let ok = || LibraryOutput { success: true, ..Default::default() };
    match input {
        LibraryInput::GetCategories { modality, parent_id } => {
            let ids = match (&modality, parent_id) {
                (Some(m), p) => zsei_client::ids_of(&zsei_client::zsei_query(serde_json::json!({"GetCategories": {"modality": m, "parent_category": p}})).await?),
                (None, Some(p)) => zsei_client::children(&zsei_client::get_container(p).await?),
                (None, None) => zsei_client::children(&zsei_client::get_container(2).await?),   // the methodology root's direct categories
            };
            let mut cats = Vec::new();
            for id in ids { let c = zsei_client::get_container(id).await?; if modality.is_none() && parent_id.is_none() && zsei_client::container_type(&c).as_deref() != Some("Category") { continue; }
                let mc = zsei_client::zsei_query(serde_json::json!({"GetMethodologies": {"category_ids": [id]}})).await.ok().map(|r| zsei_client::ids_of(&r).len() as u32);
                cats.push(Category { category_id: id, name: zsei_client::name(&c).unwrap_or_default(), description: zsei_client::content_json(id).await.and_then(|j| j["description"].as_str().map(String::from)), modality: zsei_client::modality(&c), parent_id: zsei_client::parent(&c), child_count: zsei_client::children(&c).len() as u32, methodology_count: mc }); }
            Ok(LibraryOutput { categories: Some(cats), ..ok() })
        }
        LibraryInput::SearchMethodologies { keywords, category_id, limit } => {
            let ids = match category_id { Some(cid) => zsei_client::ids_of(&zsei_client::zsei_query(serde_json::json!({"GetMethodologies": {"category_ids": [cid]}})).await?), None => zsei_client::ids_of(&zsei_client::zsei_query(serde_json::json!({"GetMethodologiesByKeywords": {"keywords": keywords}})).await?) };
            let mut v = Vec::new(); for id in ids { let m = meth_summary(id).await?; if category_id.is_some() && !keywords.is_empty() && !m.keywords.iter().any(|k| keywords.iter().any(|q| q.eq_ignore_ascii_case(k))) { continue; } v.push(m); }
            if let Some(l) = limit { v.truncate(l as usize); }
            Ok(LibraryOutput { methodologies: Some(v), ..ok() })
        }
        LibraryInput::GetMethodology { methodology_id } => Ok(LibraryOutput { methodology: Some(meth_summary(methodology_id).await?), ..ok() }),
        LibraryInput::SearchBlueprints { keywords, input_types, limit } => {
            let ids = zsei_client::ids_of(&zsei_client::zsei_query(serde_json::json!({"SearchBlueprintsByKeywords": {"keywords": keywords}})).await?);
            let mut v = Vec::new(); for id in ids { let b = bp_summary(id).await?; if let Some(t) = &input_types { if !t.iter().any(|x| b.input_types.iter().any(|y| y.eq_ignore_ascii_case(x))) { continue; } } v.push(b); }
            if let Some(l) = limit { v.truncate(l as usize); }
            Ok(LibraryOutput { blueprints: Some(v), ..ok() })
        }
        LibraryInput::GetBlueprint { blueprint_id } => Ok(LibraryOutput { blueprint: Some(bp_summary(blueprint_id).await?), ..ok() }),
        LibraryInput::ListPipelines { builtin_only } => {
            let mut v: Vec<PipelineSummary> = registry().await?.iter().filter_map(|p| pipe_summary(p, true)).collect();
            if !builtin_only { v.extend(remote_pipelines().await.iter().filter_map(|p| pipe_summary(p, false))); }
            Ok(LibraryOutput { pipelines: Some(v), ..ok() })
        }
        LibraryInput::GetPipeline { pipeline_id } => {
            let reg = registry().await?;
            match reg.iter().filter_map(|p| pipe_summary(p, true)).chain(remote_pipelines().await.iter().filter_map(|p| pipe_summary(p, false))).find(|p| p.pipeline_id == pipeline_id) {
                Some(p) => Ok(LibraryOutput { pipeline: Some(p), ..ok() }), None => Ok(LibraryOutput { success: false, error: Some(format!("pipeline {pipeline_id} is not in the registry")), ..Default::default() }) }
        }
        LibraryInput::GetRecent { item_type, limit } => {
            let Some(root) = root_for(&item_type) else { return Ok(LibraryOutput { success: false, error: Some(format!("unknown item type '{item_type}' (methodology / blueprint / pipeline)")), ..Default::default() }) };
            let mut rows = Vec::new(); for id in zsei_client::children(&zsei_client::get_container(root).await?) { if let Ok(c) = zsei_client::get_container(id).await { if let Some(t) = zsei_client::last_accessed(&c).filter(|t| *t > 0) { rows.push((t, id, zsei_client::name(&c))); } } }
            rows.sort_by(|a, b| b.0.cmp(&a.0)); if let Some(l) = limit { rows.truncate(l as usize); }
            Ok(LibraryOutput { items: Some(rows.into_iter().map(|(t, id, n)| serde_json::json!({"item_type": item_type, "item_id": id, "name": n, "last_accessed": t})).collect()), ..ok() })
        }
        LibraryInput::GetFavorites { item_type } => Ok(LibraryOutput { items: Some(favs().into_iter().filter(|f| item_type.as_deref().map_or(true, |t| f["item_type"] == t)).collect()), ..ok() }),
        LibraryInput::AddFavorite { item_type, item_id } => { let mut v = favs(); if !v.iter().any(|f| f["item_type"] == item_type.as_str() && f["item_id"] == item_id) { v.push(serde_json::json!({"item_type": item_type, "item_id": item_id, "added_at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)})); save_favs(&v)?; } Ok(LibraryOutput { items: Some(v), ..ok() }) }
        LibraryInput::RemoveFavorite { item_type, item_id } => { let mut v = favs(); let n = v.len(); v.retain(|f| !(f["item_type"] == item_type.as_str() && f["item_id"] == item_id)); if v.len() == n { return Ok(LibraryOutput { success: false, error: Some("not a favorite".into()), ..Default::default() }); } save_favs(&v)?; Ok(LibraryOutput { items: Some(v), ..ok() }) }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    let input: LibraryInput = serde_json::from_value(ozone_unwrap_envelope(&input_json)).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => { println!("{}", serde_json::json!({"success": false, "error": e})); std::process::exit(1); }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}


/// The host executor hands every pipeline a `{data, context}` ENVELOPE (`PipelineInput`); the action lives in `data`. Parsing the envelope
/// as the action enum fails with "missing field `action`" (live: the Stage 12 relationship update). Accepts the envelope or a flat input;
/// only a top-level object holding BOTH an object `data` and a `context` is treated as an envelope. (2026-11-08 envelope audit.)
#[allow(dead_code)]
fn ozone_unwrap_envelope(raw: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_str(raw).unwrap_or_else(|e| {
        eprintln!("Parse error: {}", e);
        std::process::exit(1);
    });
    let is_envelope = v.get("context").is_some() && v.get("data").map(|d| d.is_object()).unwrap_or(false);
    if is_envelope {
        v.get("data").cloned().unwrap_or(v)
    } else {
        v
    }
}
