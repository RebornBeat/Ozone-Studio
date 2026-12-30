//! The semantic hook's write (2026-12-30, C2): confirmed edges appended to a STORED graph file, as JSON.
//!
//! The seven crates whose `TriggerSemanticHook` answered "not built" (image, audio, video, math, chemistry, dna, EEG) keep their graph in a sidecar file
//! `graphs/<modality>_<id>.json`. The hook proposes and votes for edges over the whole graph (minutes), so its write must not be a typed round trip of a copy read before the votes:
//! a judged pass or an update that wrote the file meanwhile would be lost, and a typed struct drops every key it does not name. This reads the file AGAIN at the moment of the
//! write, appends only what it does not hold (the same two ends and the same edge type), numbers each new edge after the largest edge id, refreshes `metadata.edge_count`, sets
//! `metadata.semantic_enriched` when asked, and replaces the file through a temporary name in the same directory (the rename is atomic). Every other key of the file is kept as it is.

use serde_json::{json, Map, Value};
use std::path::Path;

/// One edge to add. `edge_type` is the value the crate's edge enum serializes to (a string for a unit variant), so it compares equal to the edges the file already holds.
pub struct NewEdge {
    pub from: u64,
    pub to: u64,
    pub edge_type: Value,
    pub properties: Map<String, Value>,
}

fn read_stored(path: &Path) -> Result<Value, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("the stored graph cannot be read ({}): {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("the stored graph does not parse ({}): {e}", path.display()))
}

/// Replaces `path` with `stored` through a temporary file of the same directory. A write that fails leaves the stored graph as it was.
fn write_stored(path: &Path, stored: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(stored).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.tmp-hook-{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| format!("the stored graph could not be written ({}): {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("the stored graph could not be replaced ({}): {e}", path.display())
    })
}

fn node_ids(stored: &Value) -> std::collections::HashSet<u64> {
    stored["nodes"].as_array().map(|a| a.iter().filter_map(|n| n["node_id"].as_u64()).collect()).unwrap_or_default()
}

/// Appends `new_edges` to the stored graph at `path` and returns how many were added. An edge whose ends are not both nodes of the file, a self-loop, and an edge the file already
/// holds are skipped (not an error): a repeat adds nothing twice. `mark_enriched` sets `metadata.semantic_enriched`, also when nothing was added (the hook ran).
/// An unreadable or unparseable file is an error and is left as it is.
pub fn append_edges(path: &Path, new_edges: Vec<NewEdge>, mark_enriched: bool) -> Result<usize, String> {
    let mut stored = read_stored(path)?;
    let nodes = node_ids(&stored);
    if !stored["edges"].is_array() {
        stored["edges"] = json!([]);
    }
    let mut added = 0usize;
    {
        let edges = stored["edges"].as_array_mut().ok_or_else(|| "the stored graph's edges are not a list".to_string())?;
        let mut next = edges.iter().filter_map(|e| e["edge_id"].as_u64()).max().unwrap_or(0) + 1;
        for e in new_edges {
            if e.from == e.to || !nodes.contains(&e.from) || !nodes.contains(&e.to) {
                continue;
            }
            let held = edges.iter().any(|x| x["from_node"].as_u64() == Some(e.from) && x["to_node"].as_u64() == Some(e.to) && x["edge_type"] == e.edge_type);
            if held {
                continue;
            }
            edges.push(json!({ "edge_id": next, "from_node": e.from, "to_node": e.to, "edge_type": e.edge_type, "weight": 1.0, "properties": Value::Object(e.properties) }));
            next += 1;
            added += 1;
        }
    }
    let count = stored["edges"].as_array().map(|a| a.len()).unwrap_or(0);
    if let Some(meta) = stored.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.insert("edge_count".to_string(), json!(count));
        if mark_enriched {
            meta.insert("semantic_enriched".to_string(), json!(true));
        }
    }
    write_stored(path, &stored)?;
    Ok(added)
}

/// Removes every edge of the stored graph at `path` whose from-node or to-node is not a node of the file (the hook `OnEdgeCompletion`) and returns how many were removed.
pub fn drop_dangling_edges(path: &Path) -> Result<usize, String> {
    let mut stored = read_stored(path)?;
    let nodes = node_ids(&stored);
    let mut removed = 0usize;
    if let Some(edges) = stored["edges"].as_array_mut() {
        let before = edges.len();
        edges.retain(|e| matches!((e["from_node"].as_u64(), e["to_node"].as_u64()), (Some(f), Some(t)) if nodes.contains(&f) && nodes.contains(&t)));
        removed = before - edges.len();
    }
    if removed > 0 {
        let count = stored["edges"].as_array().map(|a| a.len()).unwrap_or(0);
        if let Some(meta) = stored.get_mut("metadata").and_then(Value::as_object_mut) {
            meta.insert("edge_count".to_string(), json!(count));
        }
        write_stored(path, &stored)?;
    }
    Ok(removed)
}

#[cfg(test)]
mod stored_edges_tests {
    use super::*;

    fn stored_file(name: &str, content: Value) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ozone-stored-edges-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("graph.json");
        std::fs::write(&path, serde_json::to_string(&content).unwrap()).unwrap();
        path
    }

    fn edge(from: u64, to: u64, kind: &str) -> NewEdge {
        let mut properties = Map::new();
        properties.insert("evidence".to_string(), json!("the two nodes state it"));
        NewEdge { from, to, edge_type: json!(kind), properties }
    }

    fn graph() -> Value {
        json!({ "graph_id": 7, "nodes": [{"node_id": 1}, {"node_id": 2}, {"node_id": 3}],
                "edges": [{"edge_id": 4, "from_node": 1, "to_node": 2, "edge_type": "Contains", "weight": 1.0, "properties": {}}],
                "metadata": {"node_count": 3, "edge_count": 1, "semantic_enriched": false}, "judged_pass": {"kept": "a key a typed struct would drop"} })
    }

    #[test]
    fn a_new_edge_is_numbered_after_the_largest_and_every_other_key_is_kept() {
        let path = stored_file("append", graph());
        let added = append_edges(&path, vec![edge(2, 3, "RelatesTo")], true).unwrap();
        assert_eq!(added, 1);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["edges"].as_array().unwrap().len(), 2);
        assert_eq!(after["edges"][1]["edge_id"], 5);
        assert_eq!(after["edges"][1]["properties"]["evidence"], "the two nodes state it");
        assert_eq!(after["metadata"]["edge_count"], 2);
        assert_eq!(after["metadata"]["semantic_enriched"], true);
        assert_eq!(after["judged_pass"]["kept"], "a key a typed struct would drop");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_repeat_a_self_loop_and_an_edge_to_no_node_add_nothing() {
        let path = stored_file("skips", graph());
        assert_eq!(append_edges(&path, vec![edge(1, 2, "Contains"), edge(3, 3, "RelatesTo"), edge(1, 9, "RelatesTo"), edge(8, 2, "RelatesTo")], false).unwrap(), 0);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["edges"].as_array().unwrap().len(), 1);
        assert_eq!(after["metadata"]["semantic_enriched"], false, "not asked to mark it");
        // the same ends with another type is a different edge; a second run of the same proposal adds nothing
        assert_eq!(append_edges(&path, vec![edge(1, 2, "SimilarTo")], true).unwrap(), 1);
        assert_eq!(append_edges(&path, vec![edge(1, 2, "SimilarTo")], true).unwrap(), 0);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn marking_enriched_does_not_need_an_edge_and_an_unreadable_file_is_an_error_left_alone() {
        let path = stored_file("mark", graph());
        assert_eq!(append_edges(&path, vec![], true).unwrap(), 0);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["metadata"]["semantic_enriched"], true);
        let bad = path.with_file_name("not_json.json");
        std::fs::write(&bad, "{ not json").unwrap();
        assert!(append_edges(&bad, vec![edge(1, 2, "RelatesTo")], true).is_err());
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{ not json", "the file is left as it was");
        assert!(append_edges(&path.with_file_name("missing.json"), vec![], true).is_err());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn dangling_edges_are_dropped_and_the_count_follows() {
        let mut g = graph();
        g["edges"].as_array_mut().unwrap().push(json!({"edge_id": 5, "from_node": 3, "to_node": 99, "edge_type": "RelatesTo", "weight": 1.0, "properties": {}}));
        g["metadata"]["edge_count"] = json!(2);
        let path = stored_file("dangling", g);
        assert_eq!(drop_dangling_edges(&path).unwrap(), 1);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["edges"].as_array().unwrap().len(), 1);
        assert_eq!(after["metadata"]["edge_count"], 1);
        assert_eq!(drop_dangling_edges(&path).unwrap(), 0);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
