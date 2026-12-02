//! SPECIALIST READERS (2026-12-02): the native structured readers (biology KGML, DNA GFF3, proteomics interaction lists, network configuration dumps) run for a file IN
//! ADDITION to its ordinary route (modality_ext::specialist_readers decides which apply). Multi-modality cross-reference: the specialist graph and the file's existing graph are
//! linked through the ordinary `LinkToModality` handlers. Nothing is replaced: the existing graph stays exactly as it was.
//!
//! Rows (one per applicable reader): `{modality, pipeline_id, action, format, graph_id, linked}` on success, `{…, error}` on failure. A reader that already succeeded for this
//! content (a row with a `graph_id` in `done`) is not run again; a failed one is run again at the next trigger. Rows already done are carried over — none is dropped.

use super::PipelineExecutor;
use serde_json::{json, Value};

/// `base` = the file's ordinary graph (modality, graph id), when there is one. `done` = the `specialists` value recorded for this content (Null when none).
pub async fn run(executor: &dyn PipelineExecutor, path: &str, project_id: u64, base: Option<(&str, u64)>, done: &Value) -> Vec<Value> {
    let applicable = crate::types::modality::modality_ext::specialist_readers(path);
    let mut rows: Vec<Value> = Vec::new();
    for s in applicable {
        if let Some(old) = done.as_array().and_then(|a| a.iter().find(|r| r["action"] == s.action && r["format"] == json!(s.format) && r["graph_id"].is_u64())) {
            rows.push(old.clone());
            continue;
        }
        let pipeline_id = super::graphs::pipeline_id_for_modality(s.modality);
        let mut action = json!({ "type": s.action, "path": path, "project_id": project_id });
        if let Some(f) = s.format {
            action["format"] = json!(f);
        }
        let mut row = json!({ "modality": s.modality, "pipeline_id": pipeline_id, "action": s.action, "format": s.format });
        match executor.execute(pipeline_id, json!({ "action": action })).await {
            Err(e) => row["error"] = json!(e),
            Ok(out) => {
                // dna returns the graph under `result`; the other readers at the top level
                let gid = out.get("graph_id").and_then(|g| g.as_u64()).or_else(|| out.get("result").and_then(|r| r.get("graph_id")).and_then(|g| g.as_u64()));
                match gid {
                    None => row["error"] = json!(out.get("error").and_then(|e| e.as_str()).unwrap_or("the reader returned no graph_id")),
                    Some(gid) => {
                        row["graph_id"] = json!(gid);
                        if let Some(r) = out.get("query_result").filter(|v| !v.is_null()) {
                            row["report"] = r.clone(); // what the reader could not read / map
                        }
                        let mut linked = false;
                        if let Some((base_mod, base_gid)) = base {
                            // link names use the short network key the link table knows
                            let spec_mod = if s.modality == "network_topology" { "network" } else { s.modality };
                            if let Some(link) = super::graphs::link_action_for(spec_mod, gid, base_mod, base_gid, "ReferencesModality") {
                                match executor.execute(pipeline_id, link).await {
                                    Ok(l) => linked = l.get("link_result").map(|x| !x.is_null()).unwrap_or(false),
                                    Err(e) => row["link_error"] = json!(e),
                                }
                            }
                        }
                        row["linked"] = json!(linked);
                    }
                }
            }
        }
        if let Some(e) = row.get("error").and_then(|e| e.as_str()) {
            tracing::warn!(path, action = s.action, error = e, "[specialist-readers] reader failed (recorded; retried at the next trigger)");
        }
        rows.push(row);
    }
    rows
}
