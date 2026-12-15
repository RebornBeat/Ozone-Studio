//! Reading OTHER modalities' persisted graphs as JSON (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14). Only what those graphs state is taken:
//!   * CAD: only constraints whose type IS a kinematic coupling (gear, screw, rack-and-pinion mates) become joints. A mate / concentric / coincident constraint does not by
//!     itself say which joint two parts form, so it is listed, not converted.
//!   * 3D: an armature's bones become links (with their stated length) joined along the stated bone hierarchy; joint type, axis and limits are not stated by an armature.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn nodes_by_id(graph: &Value) -> BTreeMap<u64, &Value> {
    graph["nodes"].as_array().map(|a| a.iter().filter_map(|n| n["node_id"].as_u64().map(|i| (i, n))).collect()).unwrap_or_default()
}
fn edges(graph: &Value) -> Vec<(u64, u64, &str)> {
    graph["edges"].as_array().map(|a| a.iter().filter_map(|e| Some((e["from_node"].as_u64()?, e["to_node"].as_u64()?, e["edge_type"].as_str()?))).collect()).unwrap_or_default()
}
/// `name: 2.0` inside the debug form of a constraint type keyword
fn field(keyword: &str, name: &str) -> Option<f64> {
    let rest = &keyword[keyword.find(name)? + name.len()..];
    let rest = rest.trim_start_matches(':').trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e')).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Coupling { Gear(f64), Screw(f64), RackPinion(f64) }

#[derive(Debug, Clone, PartialEq)]
pub struct CadJoint { pub constraint_node: u64, pub a: u64, pub b: u64, pub coupling: Coupling }

#[derive(Debug, Default)]
pub struct CadMechanism { pub parts: BTreeMap<u64, String>, pub joints: Vec<CadJoint>, pub not_converted: Vec<String> }

/// `wanted` = constraint node ids to take (empty = every constraint).
pub fn cad_mechanism(graph: &Value, wanted: &[u64]) -> CadMechanism {
    let nodes = nodes_by_id(graph);
    let all = edges(graph);
    let mut out = CadMechanism::default();
    for (&id, n) in &nodes {
        if n["node_type"].as_str() != Some("AssemblyConstraintNode") { continue; }
        if !wanted.is_empty() && !wanted.contains(&id) { continue; }
        let kind = n["keywords"].as_array().and_then(|k| k.get(1)).and_then(|k| k.as_str()).unwrap_or("");
        let coupling = if kind.starts_with("gearmate") { field(kind, "ratio").map(Coupling::Gear) }
            else if kind.starts_with("screwmate") { field(kind, "pitch_mm_per_rev").map(Coupling::Screw) }
            else if kind.starts_with("rackpinion") { field(kind, "pitch_mm").map(Coupling::RackPinion) }
            else { None };
        let Some(coupling) = coupling else { out.not_converted.push(format!("constraint node {id} ({kind}): does not state a joint")); continue };
        let mut components: BTreeSet<u64> = BTreeSet::new();
        for &(from, to, t) in &all {
            if t == "ConstrainsComponent" && from == id { components.insert(to); }
            if t == "ConstrainedBy" && to == id { components.insert(from); }
        }
        let c: Vec<u64> = components.into_iter().filter(|c| nodes.contains_key(c)).collect();
        if c.len() != 2 { out.not_converted.push(format!("constraint node {id} ({kind}): it names {} components, two are needed", c.len())); continue; }
        for &p in &c { out.parts.insert(p, nodes[&p]["content"].as_str().unwrap_or("").to_string()); }
        out.joints.push(CadJoint { constraint_node: id, a: c[0], b: c[1], coupling });
    }
    for w in wanted { if !nodes.contains_key(w) { out.not_converted.push(format!("node {w} is not in the graph")); } }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bone { pub node: u64, pub name: String, pub length_m: Option<f64> }

/// The bones an armature node Contains and the (parent, child) pairs among them.
pub fn armature(graph: &Value, armature_node: u64) -> Result<(Vec<Bone>, Vec<(u64, u64)>), String> {
    let nodes = nodes_by_id(graph);
    let all = edges(graph);
    match nodes.get(&armature_node) {
        Some(n) if n["node_type"].as_str() == Some("Armature") => {}
        Some(n) => return Err(format!("node {armature_node} is a {}, not an Armature", n["node_type"].as_str().unwrap_or("?"))),
        None => return Err(format!("node {armature_node} is not in the 3D graph")),
    }
    let mut bones = Vec::new();
    let mut ids = BTreeSet::new();
    for &(from, to, t) in &all {
        if from != armature_node || t != "Contains" { continue; }
        let Some(n) = nodes.get(&to).filter(|n| n["node_type"].as_str() == Some("Bone")) else { continue };
        if !ids.insert(to) { continue; }
        // the 3D builder writes `Bone: <name> len=<metres>m …`
        let content = n["content"].as_str().unwrap_or("");
        let rest = content.strip_prefix("Bone: ").unwrap_or(content);
        let (name, tail) = match rest.rfind(" len=") { Some(i) => (rest[..i].to_string(), &rest[i + 5..]), None => (rest.to_string(), "") };
        let length_m = tail.split('m').next().and_then(|s| s.parse::<f64>().ok());
        bones.push(Bone { node: to, name, length_m });
    }
    if bones.is_empty() { return Err(format!("armature node {armature_node} contains no bone")); }
    let pairs = all.iter().filter(|&&(from, to, t)| t == "ParentOf" && ids.contains(&from) && ids.contains(&to)).map(|&(from, to, _)| (from, to)).collect();
    Ok((bones, pairs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_coupling_constraints_become_joints() {
        let g = json!({ "nodes": [
            { "node_id": 1, "node_type": "PartNode", "content": "Part A" }, { "node_id": 2, "node_type": "PartNode", "content": "Part B" },
            { "node_id": 3, "node_type": "AssemblyConstraintNode", "keywords": ["constraint", "gearmate { ratio: 2.5 }"] },
            { "node_id": 4, "node_type": "AssemblyConstraintNode", "keywords": ["constraint", "concentric"] } ],
          "edges": [ { "from_node": 3, "to_node": 1, "edge_type": "ConstrainsComponent" }, { "from_node": 2, "to_node": 3, "edge_type": "ConstrainedBy" } ] });
        let m = cad_mechanism(&g, &[]);
        assert_eq!(m.joints, vec![CadJoint { constraint_node: 3, a: 1, b: 2, coupling: Coupling::Gear(2.5) }]);
        assert_eq!(m.not_converted.len(), 1);
        assert_eq!(m.parts.len(), 2);
    }

    #[test]
    fn bones_and_their_hierarchy() {
        let g = json!({ "nodes": [ { "node_id": 1, "node_type": "Armature" },
            { "node_id": 2, "node_type": "Bone", "content": "Bone: upper arm len=0.300m deform=true connect=false" },
            { "node_id": 3, "node_type": "Bone", "content": "Bone: fore len=0.250m deform=true connect=true" } ],
          "edges": [ { "from_node": 1, "to_node": 2, "edge_type": "Contains" }, { "from_node": 1, "to_node": 3, "edge_type": "Contains" }, { "from_node": 2, "to_node": 3, "edge_type": "ParentOf" } ] });
        let (b, p) = armature(&g, 1).unwrap();
        assert_eq!(b[0], Bone { node: 2, name: "upper arm".into(), length_m: Some(0.3) });
        assert_eq!(p, vec![(2, 3)]);
        assert!(armature(&g, 2).is_err());
    }
}
