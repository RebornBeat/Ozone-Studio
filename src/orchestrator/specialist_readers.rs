//! SPECIALIST READERS (2026-12-02): the native structured readers (biology KGML, DNA GFF3, proteomics interaction lists, network configuration dumps) run for a file IN
//! ADDITION to its ordinary route (modality_ext::specialist_readers decides which apply). Multi-modality cross-reference: the specialist graph and the file's existing graph are
//! linked through the ordinary `LinkToModality` handlers. Nothing is replaced: the existing graph stays exactly as it was.
//!
//! Rows (one per applicable reader): `{modality, pipeline_id, action, format, graph_id, linked}` on success, `{…, error}` on failure. A reader that already succeeded for this
//! content (a row with a `graph_id` in `done`) is not run again; a failed one is run again at the next trigger. Rows already done are carried over — none is dropped.

//! ANALYSIS-RETURNING READERS (2026-12-03): some native readers return an `analysis` instead of a graph (a packet capture, `show ip bgp` output). For those the host sends
//! that analysis to the same pipeline's `CreateGraph` (the host's ordinary payload, `file_reader::create_graph_input`), and the row records that graph. Their parameters are
//! stated below: none is a threshold.

use super::graphs::file_reader;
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
        let (action, returns_analysis) = reader_action(s.action, s.format, path, project_id);
        let mut row = json!({ "modality": s.modality, "pipeline_id": pipeline_id, "action": s.action, "format": s.format });
        match executor.execute(pipeline_id, json!({ "action": action })).await {
            Err(e) => row["error"] = json!(e),
            Ok(out) => {
                // an analysis-returning reader: its analysis becomes the graph through CreateGraph; a failure of either step is this row's error
                let out = if returns_analysis || returns_ungraphed_analysis(&out) { create_from_analysis(executor, pipeline_id, out, project_id).await } else { out };
                // dna returns the graph under `result`; the other readers at the top level
                let gid = out.get("graph_id").and_then(|g| g.as_u64()).or_else(|| out.get("result").and_then(|r| r.get("graph_id")).and_then(|g| g.as_u64()));
                if let Some(a) = out.get("analysis_notes").filter(|v| !v.is_null()) {
                    row["analysis_notes"] = a.clone(); // what an analysis-returning reader said it counted / could not read
                }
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

/// The action input of a specialist reader, and whether it returns an `analysis` (graphed by a following `CreateGraph`) rather than a graph.
fn reader_action(action: &str, format: Option<&str>, path: &str, project_id: u64) -> (Value, bool) {
    match action {
        // idle timeout 0 = one flow per address / port / protocol key (no splitting rule is applied); layer 4 = everything the reader reads (ports included)
        "AnalyzeCapture" => (json!({ "type": action, "pcap_path": path, "flow_timeout_sec": 0, "layer_depth": 4 }), true),
        // `show ip bgp` screen output; AS paths are part of what the file states, so they are kept
        "AnalyzeRoutingTopology" => (json!({ "type": action, "routing_data": { "BGP_Table": { "file_path": path, "format": "TextDump" } }, "include_as_paths": true }), true),
        _ => {
            let mut input = json!({ "type": action, "path": path, "project_id": project_id });
            if let Some(f) = format {
                input["format"] = json!(f);
            }
            (input, false)
        }
    }
}

/// A successful output that carries an `analysis` and no graph of its own (2026-12-03): nothing has graphed it yet.
pub(crate) fn returns_ungraphed_analysis(out: &Value) -> bool {
    let present = |v: Option<&Value>| v.map_or(false, |x| !x.is_null());
    out.get("success").and_then(|s| s.as_bool()) != Some(false)
        && present(out.get("analysis"))
        && !present(out.get("graph_id"))
        && !present(out.get("graph"))
        && !present(out.get("result").and_then(|r| r.get("graph_id")))
}

/// Graph the analysis a modality call returned (2026-12-03): the same `CreateGraph` route as file linking, written back onto the output as `graph_id`, or `graph_error`
/// with the reason. An output with no ungraphed analysis is returned unchanged. With no project stated, nothing is created and `graph_error` says so.
pub(crate) async fn graph_returned_analysis(executor: &dyn PipelineExecutor, pipeline_id: u64, mut out: Value, project_id: Option<u64>) -> Value {
    if !returns_ungraphed_analysis(&out) {
        return out;
    }
    let Some(project_id) = project_id else {
        out["graph_error"] = json!("no project_id is stated: the returned analysis was not graphed");
        return out;
    };
    let row = create_from_analysis(executor, pipeline_id, out.clone(), project_id).await;
    match row.get("graph_id").and_then(|g| g.as_u64()) {
        Some(graph_id) => out["graph_id"] = json!(graph_id),
        None => out["graph_error"] = row.get("error").cloned().unwrap_or_else(|| json!("CreateGraph returned no graph")),
    }
    out
}

/// Whether a blueprint step may run a modality pipeline itself (2026-12-03). Blueprint steps are written by a model, and the walk otherwise forces every step to the
/// generic model pipeline; this is the ONE exception, OFF unless the operator sets `OZONE_MODALITY_STEPS=1`: pipelines 100..=140, structured `args.action`, and never an
/// action that edits, links or hooks an existing graph (`CreateGraph` is the host's own follow-up). Paths in the arguments still pass the link guard and every gate.
/// 2026-12-30 (W1.3c): `EnrichGraph`, the judged pass of a graph, is the enrichment worker's (`graph_enrichment.rs`): it rewrites a stored graph, so a step may not run it either.
pub(crate) fn modality_step_allowed(switched_on: bool, pipeline_id: u64, args: &Value) -> bool {
    let action = args.get("action").and_then(|a| a.get("type")).and_then(|t| t.as_str());
    switched_on && (100..=140).contains(&pipeline_id) && action.map_or(false, |a| !["CreateGraph", "EnrichGraph", "UpdateGraph", "LinkToModality", "TriggerSemanticHook"].contains(&a))
}

pub(crate) fn modality_steps_on() -> bool {
    std::env::var("OZONE_MODALITY_STEPS").map(|v| v == "1").unwrap_or(false)
}

/// Send an analysis-returning reader's output to `CreateGraph`. The result has the shape the row builder reads: `graph_id` on success, `error` otherwise, plus the
/// analysis' own `processing_notes` as `analysis_notes`.
async fn create_from_analysis(executor: &dyn PipelineExecutor, pipeline_id: u64, out: Value, project_id: u64) -> Value {
    if let Some(e) = file_reader::analysis_failure(&out) {
        return json!({ "error": e });
    }
    if out.get("analysis").map_or(true, |a| a.is_null()) {
        return json!({ "error": "the reader returned no analysis" });
    }
    let notes = out["analysis"].get("processing_notes").cloned().unwrap_or(Value::Null);
    match executor.execute(pipeline_id, file_reader::create_graph_input(pipeline_id, &out, project_id)).await {
        Err(e) => json!({ "error": format!("CreateGraph: {e}"), "analysis_notes": notes }),
        Ok(created) => match file_reader::graph_id_of(pipeline_id, &created) {
            Some(gid) => json!({ "graph_id": gid, "analysis_notes": notes }),
            None => json!({ "error": created.get("error").and_then(|e| e.as_str()).unwrap_or("CreateGraph returned no graph_id"), "analysis_notes": notes }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_ungraphed_successful_analysis_is_graphed_and_modality_steps_are_narrow() {
        assert!(returns_ungraphed_analysis(&json!({ "success": true, "analysis": {} })));
        for out in [json!({ "success": false, "analysis": {} }), json!({ "analysis": null }), json!({ "analysis": {}, "graph_id": 1 }), json!({ "analysis": {}, "graph": {} }), json!({ "analysis": {}, "result": { "graph_id": 2 } })] {
            assert!(!returns_ungraphed_analysis(&out), "{out}");
        }
        let args = json!({ "action": { "type": "ExtractP300" } });
        assert!(modality_step_allowed(true, 111, &args));
        assert!(!modality_step_allowed(false, 111, &args), "off unless switched on");
        assert!(!modality_step_allowed(true, 9, &args));
        assert!(!modality_step_allowed(true, 111, &json!({ "action": { "type": "UpdateGraph" } })));
        // 2026-12-30 (W1.3c): the judged pass is the worker's, so a model-written step may not run it
        assert!(!modality_step_allowed(true, 111, &json!({ "action": { "type": "EnrichGraph", "graph_id": 1 } })));
        assert!(!modality_step_allowed(true, 111, &json!({ "query": "x" })));
    }

    #[test]
    fn analysis_readers_get_their_own_parameters_and_the_others_are_unchanged() {
        let (a, two_step) = reader_action("AnalyzeCapture", None, "/x/a.pcap", 7);
        assert!(two_step && a["pcap_path"] == "/x/a.pcap" && a["flow_timeout_sec"] == 0);
        let (b, two_step) = reader_action("AnalyzeRoutingTopology", None, "/x/bgp.txt", 7);
        assert!(two_step && b["routing_data"]["BGP_Table"]["format"] == "TextDump");
        let (c, two_step) = reader_action("ReadNetworkConfig", Some("ip_route"), "/x/r", 7);
        assert!(!two_step);
        assert_eq!(c, json!({ "type": "ReadNetworkConfig", "path": "/x/r", "project_id": 7, "format": "ip_route" }));
    }
}
