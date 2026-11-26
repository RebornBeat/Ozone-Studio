//! ReorderingPipeline - Pipeline #24
//! Optimize container ordering for faster traversal.

use serde::{Deserialize, Serialize};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/zsei_client.rs"]
mod zsei_client;   // 2026-11-26: real container reads

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum ReorderingInput {
    OptimizeSubtree { root_id: u64 },
    ReorderByUsage { container_ids: Vec<u64> },
    ReorderByRelevance { container_ids: Vec<u64>, query_embedding: Vec<f32> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReorderingOutput {
    pub success: bool,
    pub reordered_ids: Option<Vec<u64>>,
    /// 2026-11-26: the invented optimization scores (0.9 / 0.85 / 0.88) are gone — never set again (kept for wire compatibility, always None)
    pub optimization_score: Option<f32>,
    /// 2026-11-26: what the order is based on, and each container's measured key (or why it has none)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<serde_json::Value>>,
    pub error: Option<String>,
}

/// AUDITED 2026-11-26 (EDITED, uncompiled/untested): the previous bodies echoed the input with invented scores. Every order is now computed from STORED container
/// data (ZSEI): usage = hints.access_frequency, then hotness_score (trusted as stored), then last_accessed — descending; relevance = cosine between the query
/// embedding and the container's stored context.embedding (containers without an embedding, or with a different dimension, are listed after, with the reason).
/// The order is COMPUTED and returned; nothing is written back to the tree (stated in `basis`).
async fn usage_order(ids: Vec<u64>) -> (Vec<u64>, Vec<serde_json::Value>, Vec<String>) {
    let mut rows = Vec::new(); let mut missing = Vec::new();
    for id in ids { match zsei_client::get_container(id).await { Ok(c) => rows.push((id, zsei_client::access_frequency(&c), zsei_client::hotness(&c), zsei_client::last_accessed(&c))), Err(e) => missing.push(format!("{id}: {e}")) } }
    rows.sort_by(|a, b| b.1.unwrap_or(0).cmp(&a.1.unwrap_or(0)).then(b.2.unwrap_or(f64::NEG_INFINITY).partial_cmp(&a.2.unwrap_or(f64::NEG_INFINITY)).unwrap_or(std::cmp::Ordering::Equal)).then(b.3.unwrap_or(0).cmp(&a.3.unwrap_or(0))));
    let vals = rows.iter().map(|r| serde_json::json!({"id": r.0, "access_frequency": r.1, "hotness_score": r.2, "last_accessed": r.3})).collect();
    (rows.into_iter().map(|r| r.0).collect(), vals, missing)
}

pub async fn execute(input: ReorderingInput) -> Result<ReorderingOutput, String> {
    let out = |ids: Vec<u64>, basis: String, values: Vec<serde_json::Value>, missing: Vec<String>| ReorderingOutput { success: missing.is_empty(), reordered_ids: Some(ids), optimization_score: None, basis: Some(basis), values: Some(values), error: if missing.is_empty() { None } else { Some(format!("{} container(s) could not be read: {}", missing.len(), missing.join("; "))) } };
    match input {
        ReorderingInput::OptimizeSubtree { root_id } => {
            let root = zsei_client::get_container(root_id).await?;
            let (ids, vals, missing) = usage_order(zsei_client::children(&root)).await;
            Ok(out(ids, format!("children of {root_id} ordered by stored usage (access_frequency, then hotness_score, then last_accessed; descending) — computed, not written back"), vals, missing))
        }
        ReorderingInput::ReorderByUsage { container_ids } => {
            let (ids, vals, missing) = usage_order(container_ids).await;
            Ok(out(ids, "stored usage (access_frequency, then hotness_score, then last_accessed; descending) — computed, not written back".into(), vals, missing))
        }
        ReorderingInput::ReorderByRelevance { container_ids, query_embedding } => {
            let qn = query_embedding.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
            if qn == 0.0 { return Ok(ReorderingOutput { success: false, reordered_ids: None, optimization_score: None, basis: None, values: None, error: Some("the query embedding is empty or zero".into()) }); }
            let (mut scored, mut unscored, mut missing) = (Vec::new(), Vec::new(), Vec::new());
            for id in container_ids { match zsei_client::get_container(id).await {
                Ok(c) => match zsei_client::embedding(&c) { Some(e) if e.len() == query_embedding.len() => { let en = e.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt(); let dot: f64 = e.iter().zip(&query_embedding).map(|(a, b)| *a as f64 * *b as f64).sum(); scored.push((id, if en > 0.0 { dot / (en * qn) } else { 0.0 })); }
                    Some(e) => unscored.push(serde_json::json!({"id": id, "reason": format!("embedding dimension {} ≠ query {}", e.len(), query_embedding.len())})),
                    None => unscored.push(serde_json::json!({"id": id, "reason": "no stored embedding"})) },
                Err(e) => missing.push(format!("{id}: {e}")) } }
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut ids: Vec<u64> = scored.iter().map(|x| x.0).collect(); ids.extend(unscored.iter().filter_map(|u| u["id"].as_u64()));
            let mut vals: Vec<serde_json::Value> = scored.iter().map(|x| serde_json::json!({"id": x.0, "cosine": x.1})).collect(); vals.extend(unscored);
            Ok(out(ids, "cosine similarity of the stored context.embedding to the query embedding (descending); containers without a comparable embedding follow, with the reason".into(), vals, missing))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    let input: ReorderingInput = serde_json::from_str(&input_json).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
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
