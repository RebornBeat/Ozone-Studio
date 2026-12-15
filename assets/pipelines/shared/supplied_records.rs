//! SUPPLIED RECORDS (2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14). A graph builder draws the analysis lists it understands; for the lists it does not, every supplied item
//! becomes ONE node of type `SuppliedRecord`, holding the item WHOLE, linked from the graph's root by `Contains`. Nothing is interpreted, derived, ranked or cut: these
//! nodes carry data, not meaning — a typed node / edge for a list replaces its entry in that builder's list when it is written.
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

/// field name -> the crate's own node type for that list (set by `typed` before drawing). A field not named here stays a `SuppliedRecord`. Process-wide on purpose: a pipeline
/// is a one-shot process, and an async task can change threads between declaring and drawing (a thread-local would then silently be empty).
static KINDS: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// Declare which of a crate's analysis lists have a node type of their own (2026-12-15: 14 modalities declared a node type for a list they never built a node for). `draw`
/// then makes each item of such a list a node of THAT type (same whole-item content, same link from the root) instead of an untyped `SuppliedRecord`. Call once per graph build,
/// before `draw`; the names are the last segment of the list's path (`epochs`, not `session.0.epochs`) and the type is the exact variant name in the crate's node-type enum.
pub fn typed(fields_to_types: &[(&str, &str)]) {
    if let Ok(mut k) = KINDS.lock() { *k = fields_to_types.iter().map(|(f, t)| (f.to_string(), t.to_string())).collect(); }
}

fn kind_of(field: &str) -> Option<String> {
    let last = field.rsplit('.').next().unwrap_or(field);
    KINDS.lock().ok().and_then(|k| k.iter().find(|(f, _)| f == last).map(|(_, t)| t.clone()))
}

/// (path, item) for every non-empty item of the named fields, wherever in the analysis they sit (a molecule's `rings` is nested in `molecules`): each element of a list, or the
/// one value of an optional field. The path says where it was (`molecules.0.rings`).
pub fn records<A: Serialize>(analysis: &A, fields: &[&str]) -> Vec<(String, Value)> {
    fn walk(value: &Value, path: &str, fields: &[&str], out: &mut Vec<(String, Value)>) {
        let join = |key: &str| if path.is_empty() { key.to_string() } else { format!("{path}.{key}") };
        match value {
            Value::Object(map) => {
                for (key, v) in map {
                    let at = join(key);
                    if !fields.contains(&key.as_str()) {
                        walk(v, &at, fields, out);
                        continue;
                    }
                    match v {
                        // a list of plain numbers, or of number pairs, is ONE value (a curve, a histogram): one record holds it whole; a list of objects / texts is one record per item
                        Value::Array(items) if !items.is_empty() && items.iter().all(|i| i.is_number() || i.as_array().map_or(false, |p| !p.is_empty() && p.iter().all(|x| x.is_number()))) => out.push((at, v.clone())),
                        Value::Array(items) => out.extend(items.iter().map(|i| (at.clone(), i.clone()))),
                        Value::Object(o) if !o.is_empty() => out.push((at, v.clone())),
                        Value::String(s) if !s.is_empty() => out.push((at, v.clone())),
                        Value::Number(_) | Value::Bool(_) => out.push((at, v.clone())),
                        _ => {}
                    }
                }
            }
            Value::Array(items) => for (i, v) in items.iter().enumerate() { walk(v, &join(&i.to_string()), fields, out); },
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&serde_json::to_value(analysis).unwrap_or(Value::Null), "", fields, &mut out);
    out
}

/// Bring a region graph (`{nodes: [{key, kind, label, parent, attributes}]}`, parents by key) into a modality graph as nodes of
/// `node_type`, each under its parent region, the top ones under the root; the content carries label, kind and attributes.
pub fn draw_regions<N, E>(nodes: &mut Vec<N>, edges: &mut Vec<E>, root: u64, graph: &Value, node_type: &str) -> Result<usize, String>
where
    N: Serialize + DeserializeOwned,
    E: Serialize + DeserializeOwned,
{
    let Some(regions) = graph.get("nodes").and_then(|n| n.as_array()).filter(|r| !r.is_empty()) else { return Ok(0) };
    let records: Vec<(String, Value)> = regions.iter().map(|r| ("region".to_string(), r.clone())).collect();
    let (first_node, first_edge) = (nodes.len(), edges.len());
    draw(nodes, edges, Some(root), &records)?;
    let value = |v: Result<Value, serde_json::Error>| v.map_err(|e| e.to_string());
    let mut ids = std::collections::HashMap::new();
    for (node, region) in nodes[first_node..].iter().zip(regions) {
        let id = value(serde_json::to_value(node))?.get("node_id").and_then(|i| i.as_u64()).ok_or("region node without id")?;
        ids.insert(region["key"].as_str().unwrap_or_default().to_string(), id);
    }
    for (node, region) in nodes[first_node..].iter_mut().zip(regions) {
        let mut v = value(serde_json::to_value(&*node))?;
        v["node_type"] = json!(node_type);
        v["content"] = json!(format!("{} [{}] {}", region["label"].as_str().unwrap_or("region"), region["kind"].as_str().unwrap_or(""), region["attributes"]));
        *node = serde_json::from_value(v).map_err(|e| format!("region node: {e}"))?;
    }
    for (edge, region) in edges[first_edge..].iter_mut().zip(regions) {
        let Some(parent) = region["parent"].as_str().and_then(|k| ids.get(k)) else { continue };
        let mut v = value(serde_json::to_value(&*edge))?;
        for key in ["from_node", "from_node_id", "source_node", "source", "from"] { if v.get(key).is_some() { v[key] = json!(parent); } }
        *edge = serde_json::from_value(v).map_err(|e| format!("region edge: {e}"))?;
    }
    Ok(records.len())
}

/// A node of this graph's own node type, made from an existing node's shape: the record is its content, nothing of the template's own description is carried over.
fn node_like(template: &Value, node_id: u64, field: &str, index: usize, text: &str, kind: &str) -> Value {
    let mut node = template.clone();
    if let Some(map) = node.as_object_mut() {
        for (key, value) in map.iter_mut() {
            match key.as_str() {
                "node_id" | "id" => *value = json!(node_id),
                "node_type" => *value = json!(kind),
                "content" | "label" | "name" => *value = json!(text),
                "materialized_path" => {
                    if let Some(path) = value.as_str() { *value = json!(format!("{path}/supplied/{field}/{index}")); }
                }
                "provisional" | "provisional_status" | "version" | "state" => {}
                _ => match value {
                    Value::Array(a) => a.clear(),
                    Value::Object(o) if key == "properties" || key == "metadata" => o.clear(),
                    _ => {}
                },
            }
        }
        if let Some(Value::Object(props)) = map.get_mut("properties") { props.insert("supplied_field".into(), json!(field)); }
        if let Some(keywords) = map.get_mut("keywords").and_then(|k| k.as_array_mut()) { keywords.push(json!(field)); }
    }
    node
}

fn edge_like(template: &Value, edge_id: u64, from: u64, to: u64) -> Value {
    let mut edge = template.clone();
    if let Some(map) = edge.as_object_mut() {
        for (key, value) in map.iter_mut() {
            match key.as_str() {
                "edge_id" | "id" => *value = json!(edge_id),
                "edge_type" => *value = json!("Contains"),
                "from_node" | "from_node_id" | "source_node" | "source" | "from" => *value = json!(from),
                "to_node" | "to_node_id" | "target_node" | "target" | "to" => *value = json!(to),
                "properties" | "metadata" => { if let Value::Object(o) = value { o.clear(); } }
                _ => { if let Value::Array(a) = value { a.clear(); } }
            }
        }
    }
    edge
}

/// Append one node and one `Contains` edge per record. `root` = the graph's root node id; `None` = its first node. Returns how many were drawn; `Err` names what could not be
/// (the graph is left as it was for that record) — the host still keeps the whole supplied analysis beside the graph.
pub fn draw<N, E>(nodes: &mut Vec<N>, edges: &mut Vec<E>, root: Option<u64>, records: &[(String, Value)]) -> Result<usize, String>
where
    N: Serialize + DeserializeOwned,
    E: Serialize + DeserializeOwned,
{
    if records.is_empty() { return Ok(0); }
    let as_json = |v: Result<Value, serde_json::Error>| v.map_err(|e| e.to_string());
    let values: Vec<Value> = nodes.iter().map(|n| as_json(serde_json::to_value(n))).collect::<Result<_, _>>()?;
    let id_of = |v: &Value| v.get("node_id").or_else(|| v.get("id")).and_then(|i| i.as_u64());
    let template = values.iter().find(|v| root.is_none() || id_of(v) == root).ok_or("the graph has no root node")?.clone();
    let root_id = id_of(&template).ok_or("the root node has no id")?;
    let mut next_node = values.iter().filter_map(id_of).max().unwrap_or(root_id) + 1;
    let edge_values: Vec<Value> = edges.iter().map(|e| as_json(serde_json::to_value(e))).collect::<Result<_, _>>()?;
    let mut next_edge = edge_values.iter().filter_map(|v| v.get("edge_id").or_else(|| v.get("id")).and_then(|i| i.as_u64())).max().map_or(1, |m| m + 1);
    let edge_template = edge_values.into_iter().next().unwrap_or_else(|| json!({ "edge_id": 0, "from_node": 0, "to_node": 0, "edge_type": "Contains", "weight": 1.0, "provenance": "DerivedFromPrompt", "version": 1, "version_notes": [], "properties": {}, "created_by_step": null }));
    let mut seen: std::collections::HashMap<&str, usize> = Default::default();
    let mut drawn = 0;
    for (field, item) in records {
        let index = seen.entry(field.as_str()).or_insert(0);
        let kind = kind_of(field);
        let text = match &kind { Some(k) => format!("{k}: {item}"), None => format!("{field}: {item}") };
        let node: N = serde_json::from_value(node_like(&template, next_node, field, *index, &text, kind.as_deref().unwrap_or("SuppliedRecord"))).map_err(|e| format!("{field}: the record node could not be made: {e}"))?;
        let edge: E = serde_json::from_value(edge_like(&edge_template, next_edge, root_id, next_node)).map_err(|e| format!("{field}: the record edge could not be made: {e}"))?;
        nodes.push(node);
        edges.push(edge);
        *index += 1;
        next_node += 1;
        next_edge += 1;
        drawn += 1;
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize, Clone)]
    struct N { node_id: u64, node_type: String, content: String, keywords: Vec<String> }
    #[derive(serde::Serialize, serde::Deserialize)]
    struct E { edge_id: u64, from_node: u64, to_node: u64, edge_type: String, weight: f32, provenance: String, version: u32 }
    #[derive(serde::Serialize)]
    struct A { unread: Vec<serde_json::Value>, absent: Option<u32> }

    #[test]
    fn every_supplied_item_becomes_a_node_under_the_root() {
        let found = records(&A { unread: vec![serde_json::json!({"k": 5}), serde_json::json!({"k": 6})], absent: None }, &["unread", "absent", "no_such_field"]);
        assert_eq!(found.len(), 2);
        let nested = records(&serde_json::json!({ "molecules": [{ "rings": [{"size": 6}] }] }), &["rings"]);
        assert_eq!(nested, vec![("molecules.0.rings".to_string(), serde_json::json!({"size": 6}))]);
        let mut nodes = vec![N { node_id: 10, node_type: "Root".into(), content: "root".into(), keywords: vec!["root".into()] }];
        let mut edges: Vec<E> = Vec::new();
        assert_eq!(draw(&mut nodes, &mut edges, Some(10), &found), Ok(2));
        assert_eq!((nodes[2].node_id, nodes[2].node_type.as_str(), nodes[2].keywords.clone()), (12, "SuppliedRecord", vec!["unread".to_string()]));
        assert!(nodes[2].content.starts_with("unread: ") && nodes[2].content.contains('6'));
        assert_eq!((edges[1].from_node, edges[1].to_node, edges[1].edge_type.as_str()), (10, 12, "Contains"));
        assert_eq!(draw(&mut nodes, &mut edges, None, &[]), Ok(0));
    }

    #[test]
    fn a_declared_list_becomes_nodes_of_its_own_type() {
        typed(&[("epochs", "Epoch")]);
        let found = records(&serde_json::json!({ "session": [{ "epochs": [{"start": 0.0}, {"start": 1.0}] }], "other": [{"x": 1}] }), &["epochs", "other"]);
        let mut nodes = vec![N { node_id: 1, node_type: "Root".into(), content: "root".into(), keywords: vec![] }];
        let mut edges: Vec<E> = Vec::new();
        assert_eq!(draw(&mut nodes, &mut edges, Some(1), &found), Ok(3));
        let mut kinds: Vec<&str> = nodes.iter().map(|n| n.node_type.as_str()).collect(); kinds.sort();
        assert_eq!(kinds, vec!["Epoch", "Epoch", "Root", "SuppliedRecord"]);
        typed(&[]);
    }

    #[test]
    fn a_list_of_plain_numbers_is_one_record() {
        let found = records(&serde_json::json!({ "curve": [1.5, 2.5, 3.5], "bins": [] }), &["curve", "bins"]);
        assert_eq!(found, vec![("curve".to_string(), serde_json::json!([1.5, 2.5, 3.5]))]);
        let pairs = records(&serde_json::json!({ "energy": [[0.0, 1.0], [0.5, 2.0]] }), &["energy"]);
        assert_eq!(pairs.len(), 1);
    }
}
