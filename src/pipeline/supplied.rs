//! SUPPLIED ANALYSES KEPT BESIDE THEIR GRAPHS (2026-12-03; EDITED, not compiled, not tested). A modality `CreateGraph` draws the parts of its `analysis` that its builder reads;
//! some declared lists are read by no builder, so what a caller or reader supplied there would be gone. The WHOLE supplied analysis is therefore written, unchanged, to
//! `<data dir>/supplied_analyses/<pipeline>_<graph id>.json` (not under `graphs/`, so nothing reads it as a graph). Nothing is derived from it here.
use serde_json::Value;
use std::collections::HashMap;

/// The analysis a modality `CreateGraph` call carries (`action.analysis` / `action.analysis_result`, or the same keys on a bare action).
pub fn of_create_graph<D: serde::Serialize>(pipeline_id: u64, data: &D) -> Option<Value> {
    if !(100..=140).contains(&pipeline_id) { return None; }
    // the input map holds the host's own value type: read it as plain JSON
    let data = serde_json::to_value(data).ok()?;
    let action = data.get("action").cloned().or_else(|| data.get("type").map(|_| data.clone()))?;
    if action.get("type").and_then(|t| t.as_str()) != Some("CreateGraph") { return None; }
    action.get("analysis").or_else(|| action.get("analysis_result")).filter(|a| !a.is_null()).cloned()
}

/// The graph a CreateGraph output names (`graph_id`, or `result.graph_id`). `None` = it names no graph.
pub fn graph_id_of(output: &HashMap<String, Value>) -> Option<u64> {
    output.get("graph_id").or_else(|| output.get("result").and_then(|r| r.get("graph_id"))).and_then(|g| g.as_u64())
}

/// Keep it for the graph the call created. `None` = the output names no graph, so there is nothing to put it beside.
pub fn keep(data_dir: &std::path::Path, pipeline_id: u64, output: &HashMap<String, Value>, analysis: &Value) -> Option<Result<String, String>> {
    let graph_id = graph_id_of(output)?;
    let dir = data_dir.join("supplied_analyses");
    let path = dir.join(format!("{pipeline_id}_{graph_id}.json"));
    let written = std::fs::create_dir_all(&dir)
        .map_err(|e| e.to_string())
        .and_then(|_| serde_json::to_vec(analysis).map_err(|e| e.to_string()))
        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()));
    Some(written.map(|_| path.to_string_lossy().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_modality_create_graph_is_kept_and_only_when_a_graph_exists() {
        let data = json!({ "action": { "type": "CreateGraph", "analysis": { "unread_list": [1] } } });
        let analysis = of_create_graph(109, &data).unwrap();
        assert!(of_create_graph(9, &data).is_none());
        assert!(of_create_graph(109, &json!({ "action": { "type": "Analyze" } })).is_none());
        let dir = std::env::temp_dir().join(format!("ozone_supplied_{}", std::process::id()));
        assert!(keep(&dir, 109, &HashMap::new(), &analysis).is_none());
        let output: HashMap<String, Value> = [("result".to_string(), json!({ "graph_id": 7 }))].into_iter().collect();
        let path = keep(&dir, 109, &output, &analysis).unwrap().unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(), analysis);
        let _ = std::fs::remove_dir_all(dir);
    }
}
