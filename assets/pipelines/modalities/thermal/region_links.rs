//! 2026-12-16: the RELATIONS between the grid regions. `real::compute_grid_regions` measures them on the pixel masks (4-neighbour contact with its boundary-cell count, box containment) and returns them beside the
//! region nodes; the graph used to draw the nodes and drop the relations.

use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Kind { Adjacent, BoxEncloses }

/// `ids[i]` is the graph node drawn for `graph["nodes"][i]`. A relation naming a key with no node, or of a kind not listed here, is returned in the second value.
pub fn of(graph: &Value, ids: &[u64]) -> (Vec<(u64, u64, Kind, Value)>, Vec<Value>) {
    let empty = Vec::new();
    let nodes = graph["nodes"].as_array().unwrap_or(&empty);
    let id_of = |key: &Value| -> Option<u64> { let i = nodes.iter().position(|n| n["key"].is_string() && &n["key"] == key)?; ids.get(i).copied() };
    let (mut out, mut unread) = (Vec::new(), Vec::new());
    for e in graph["edges"].as_array().unwrap_or(&empty) {
        let kind = match e["semantic"].as_str() { Some("Adjacent4") => Kind::Adjacent, Some("bbox-containment") => Kind::BoxEncloses, _ => { unread.push(e.clone()); continue; } };
        match (id_of(&e["from"]), id_of(&e["to"])) {
            (Some(a), Some(b)) => out.push((a, b, kind, e.clone())),
            _ => unread.push(e.clone()),
        }
    }
    (out, unread)
}

#[cfg(test)]
mod tests {
    use super::{of, Kind};
    use serde_json::json;
    fn graph() -> serde_json::Value {
        json!({ "nodes": [{"key": "grid"}, {"key": "region0"}, {"key": "region1"}],
                "edges": [{"from": "region0", "to": "region1", "semantic": "Adjacent4", "boundary_cells": 7}, {"from": "region0", "to": "region1", "semantic": "bbox-containment"}] })
    }
    #[test]
    fn contact_and_containment_keep_their_kind_and_their_ends() {
        let (e, unread) = of(&graph(), &[10, 11, 12]);
        assert_eq!(e.iter().map(|x| (x.0, x.1, &x.2)).collect::<Vec<_>>(), vec![(11, 12, &Kind::Adjacent), (11, 12, &Kind::BoxEncloses)]);
        assert_eq!(e[0].3["boundary_cells"], 7);
        assert!(unread.is_empty());
    }
    #[test]
    fn a_relation_to_a_region_that_was_not_drawn_is_reported() {
        let (e, unread) = of(&graph(), &[10, 11]);
        assert!(e.is_empty());
        assert_eq!(unread.len(), 2);
    }
}
