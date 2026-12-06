//! GRAPH DERIVATION — measured relations derived from a persisted modality graph by DATA-DRIVEN RULES (2026-12-01).
//!
//! WHY: 177 declared relationship types were never emitted. The ones the extracted data can HOLD (a time overlap, an interval overlap, an equal
//! field, a harmonic ratio, a nearest neighbour) are not judgements and not worth a model call: they are measurements over fields the graph's
//! nodes already carry. Writing each one into twenty modality builders would be twenty copies of the same code; instead the rules live in
//! `assets/graph_derivation_rules.json` (one row per relationship type: modality, edge, from node type, to node type, condition, whether the
//! edge is only a NOMINATION) and this one engine applies them to `<data>/graphs/<modality>_<id>.json`.
//!
//! GUARANTEES: additive and idempotent (an existing (from, to, type) is never duplicated; no node or edge is changed or removed); every derived
//! edge carries `derivation` (rule id, the measured values, `nominated`) so it is never mistaken for a judged relation; a node field is read
//! from the node or from its `properties` map; a rule whose fields are absent derives nothing (never invented); the graph file is replaced
//! durably. Edges copy an existing edge of the same graph as a template so the modality's own loader still reads the file.

use serde_json::{json, Value};
use std::collections::HashSet;

fn field<'a>(n: &'a Value, f: &str) -> Option<&'a Value> {
    n.get(f).filter(|v| !v.is_null()).or_else(|| n.get("properties").and_then(|p| p.get(f)).filter(|v| !v.is_null()))
}
fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}
/// `["start", "dur" | "end", kind]` → (lo, hi)
fn interval(n: &Value, spec: &Value) -> Option<(f64, f64)> {
    let a = spec.as_array()?;
    let lo = num(field(n, a.first()?.as_str()?)?)?;
    let b = num(field(n, a.get(1)?.as_str()?)?)?;
    let hi = if a.get(2).and_then(|k| k.as_str()) == Some("dur") { lo + b } else { b };
    Some((lo.min(hi), lo.max(hi)))
}

/// Does the condition hold for (a → b)? `Some(measured)` when it does.
fn holds(c: &Value, a: &Value, b: &Value) -> Option<Value> {
    match c.get("kind")?.as_str()? {
        "interval_overlap" => {
            let (a0, a1) = interval(a, c.get("from")?)?;
            let (b0, b1) = interval(b, c.get("to")?)?;
            let (lo, hi) = (a0.max(b0), a1.min(b1));
            if hi >= lo && !(hi == lo && c.get("strict").and_then(|s| s.as_bool()).unwrap_or(false)) { Some(json!({ "overlap_lo": lo, "overlap_hi": hi, "overlap_len": hi - lo })) } else { None }
        }
        "same_field" => {
            let f = c.get("field")?.as_str()?;
            let (x, y) = (field(a, f)?, field(b, f)?);
            if x == y { Some(json!({ "field": f, "value": x })) } else { None }
        }
        "harmonic" => {
            let f = c.get("field")?.as_str()?;
            let (x, y) = (num(field(a, f)?)?, num(field(b, f)?)?);
            if x <= 0.0 || y <= 0.0 || x >= y { return None; } // `a` is the fundamental, `b` the higher partial
            let ratio = y / x;
            let tol = c.get("tol").and_then(|t| t.as_f64()).unwrap_or(0.03);
            let max_n = c.get("max_ratio").and_then(|t| t.as_f64()).unwrap_or(8.0);
            let n = ratio.round();
            if n >= 2.0 && n <= max_n && (ratio - n).abs() / n <= tol { Some(json!({ "harmonic_number": n, "ratio": ratio })) } else { None }
        }
        "greater" => {
            let f = c.get("field")?.as_str()?;
            let (x, y) = (num(field(a, f)?)?, num(field(b, f)?)?);
            if x > y { Some(json!({ "field": f, "from": x, "to": y })) } else { None }
        }
        "all" => {
            let mut m = serde_json::Map::new();
            for sub in c.get("conds")?.as_array()? {
                match holds(sub, a, b) {
                    Some(Value::Object(o)) => m.extend(o),
                    Some(_) => {}
                    None => return None,
                }
            }
            Some(Value::Object(m))
        }
        _ => None,
    }
}

fn vec3(n: &Value, f: &str) -> Option<Vec<f64>> {
    let arr = field(n, f)?.as_array()?;
    let v: Vec<f64> = arr.iter().filter_map(num).collect();
    if v.len() == arr.len() && !v.is_empty() { Some(v) } else { None }
}

#[derive(Debug, Default)]
pub struct DeriveReport {
    pub graph: String,
    pub edges_added: usize,
    pub per_rule: Vec<(String, usize)>,
    pub skipped_rules: Vec<(String, String)>,
}

/// Apply every rule for `modality` to the graph `value` (a parsed graph file); returns the new edges.
pub fn derive_value(value: &mut Value, modality: &str, rules: &Value) -> DeriveReport {
    let mut rep = DeriveReport::default();
    let nodes: Vec<Value> = value.get("nodes").and_then(|n| n.as_array()).cloned().unwrap_or_default();
    let existing: Vec<Value> = value.get("edges").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let mut have: HashSet<(u64, u64, String)> = existing
        .iter()
        .filter_map(|e| Some((e.get("from_node")?.as_u64()?, e.get("to_node")?.as_u64()?, e.get("edge_type")?.as_str()?.to_string())))
        .collect();
    let mut next_id = existing.iter().filter_map(|e| e.get("edge_id").and_then(|i| i.as_u64())).max().unwrap_or(0) + 1;
    let template = existing.first().cloned();
    let mut added: Vec<Value> = Vec::new();
    for rule in rules.get("rules").and_then(|r| r.as_array()).cloned().unwrap_or_default() {
        if rule.get("modality").and_then(|m| m.as_str()).map(|m| !m.eq_ignore_ascii_case(modality)).unwrap_or(true) { continue; }
        let id = rule.get("id").and_then(|i| i.as_str()).unwrap_or("?").to_string();
        let (Some(edge), Some(ft), Some(tt)) = (rule.get("edge").and_then(|e| e.as_str()), rule.get("from").and_then(|e| e.as_str()), rule.get("to").and_then(|e| e.as_str())) else {
            rep.skipped_rules.push((id, "rule needs edge / from / to".into()));
            continue;
        };
        let from: Vec<&Value> = nodes.iter().filter(|n| n.get("node_type").and_then(|t| t.as_str()) == Some(ft)).collect();
        let to: Vec<&Value> = nodes.iter().filter(|n| n.get("node_type").and_then(|t| t.as_str()) == Some(tt)).collect();
        if let Some(g) = rule.get("only_if_from_count").and_then(|c| c.as_u64()) {
            if from.len() as u64 != g { continue; }
        }
        // an unambiguous pairing only: with several candidates on the other side an all-pairs link would be a guess
        if let Some(g) = rule.get("only_if_to_count").and_then(|c| c.as_u64()) {
            if to.len() as u64 != g { continue; }
        }
        let reverse = rule.get("reverse").and_then(|r| r.as_bool()).unwrap_or(false);
        let nominated = rule.get("nominated").and_then(|n| n.as_bool()).unwrap_or(false);
        let mut pairs: Vec<(u64, u64, Value)> = Vec::new();
        let when = rule.get("when").cloned().unwrap_or(Value::Null);
        if when.get("kind").and_then(|k| k.as_str()) == Some("nearest") {
            let f = when.get("field").and_then(|x| x.as_str()).unwrap_or("");
            for a in &from {
                let (Some(ida), Some(pa)) = (a.get("node_id").and_then(|i| i.as_u64()), vec3(a, f)) else { continue };
                let mut best: Option<(u64, f64)> = None;
                for b in &to {
                    let (Some(idb), Some(pb)) = (b.get("node_id").and_then(|i| i.as_u64()), vec3(b, f)) else { continue };
                    if idb == ida || pb.len() != pa.len() { continue; }
                    let d = pa.iter().zip(&pb).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt();
                    if best.map(|(_, bd)| d < bd).unwrap_or(true) { best = Some((idb, d)); }
                }
                if let Some((idb, d)) = best { pairs.push((ida, idb, json!({ "distance": d, "field": f }))); }
            }
        } else if when.get("kind").and_then(|k| k.as_str()) == Some("all_pairs") {
            for a in &from { for b in &to {
                if let (Some(ia), Some(ib)) = (a.get("node_id").and_then(|i| i.as_u64()), b.get("node_id").and_then(|i| i.as_u64())) { pairs.push((ia, ib, json!({}))); }
            } }
        } else {
            for a in &from { for b in &to {
                let (Some(ia), Some(ib)) = (a.get("node_id").and_then(|i| i.as_u64()), b.get("node_id").and_then(|i| i.as_u64())) else { continue };
                if ia == ib { continue; }
                if let Some(m) = holds(&when, a, b) { pairs.push((ia, ib, m)); }
            } }
        }
        let mut n_rule = 0usize;
        for (ia, ib, measured) in pairs {
            // `reverse`: the condition is stated from the fundamental / source side, the edge reads the other way (e.g. HarmonicOf: partial → fundamental)
            let (ia, ib) = if reverse { (ib, ia) } else { (ia, ib) };
            if !have.insert((ia, ib, edge.to_string())) { continue; }
            let mut e = template.clone().unwrap_or_else(|| json!({ "weight": 1.0 }));
            if let Some(o) = e.as_object_mut() {
                o.insert("edge_id".into(), json!(next_id));
                o.insert("from_node".into(), json!(ia));
                o.insert("to_node".into(), json!(ib));
                o.insert("edge_type".into(), json!(edge));
                o.insert("weight".into(), json!(1.0));
                o.insert("derivation".into(), json!({ "rule": id, "nominated": nominated, "measured": measured, "by": "graph_derive (2026-12-01)", "note": rule.get("note").cloned().unwrap_or(Value::Null) }));
                if o.get("properties").map(|p| p.is_object()).unwrap_or(false) {
                    if let Some(p) = o.get_mut("properties").and_then(|p| p.as_object_mut()) { p.insert("derived_by".into(), json!(id)); }
                }
            }
            next_id += 1;
            n_rule += 1;
            added.push(e);
        }
        rep.per_rule.push((id, n_rule));
    }
    rep.edges_added = added.len();
    if !added.is_empty() {
        if let Some(arr) = value.get_mut("edges").and_then(|e| e.as_array_mut()) { arr.extend(added); }
        else if let Some(o) = value.as_object_mut() { o.insert("edges".into(), Value::Array(added)); }
    }
    rep
}

pub fn rules_path() -> String {
    if let Ok(stated) = std::env::var("OZONE_GRAPH_DERIVE_RULES") { return stated; }
    let relative = "assets/graph_derivation_rules.json";
    // 2026-12-05: the host is usually started from target/release, where the relative path resolves to nothing. Fall back to the checkout it was built from
    // (the same way builtin pipelines are located); tests run from the checkout root and keep the relative path.
    if std::path::Path::new(relative).exists() { return relative.to_string(); }
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative).to_string_lossy().to_string()
}

/// Derive over one graph file (`modality` = the file-name prefix); replaces the file durably when edges were added.
pub fn derive_file(path: &str, modality: &str) -> Result<DeriveReport, String> {
    let rules: Value = serde_json::from_str(&std::fs::read_to_string(rules_path()).map_err(|e| format!("rules {}: {e}", rules_path()))?).map_err(|e| format!("rules do not parse: {e}"))?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut g: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: does not parse: {e}"))?;
    let mut rep = derive_value(&mut g, modality, &rules);
    rep.graph = path.to_string();
    if rep.edges_added > 0 {
        let out = serde_json::to_vec_pretty(&g).map_err(|e| format!("{path}: does not serialize: {e}"))?;
        crate::durable_write::replace(path, out);
    }
    Ok(rep)
}

/// Every graph file under `<data>/graphs/` (name `<modality>_<id>.json`).
pub fn derive_all(data_dir: &str) -> Vec<Result<DeriveReport, String>> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(format!("{data_dir}/graphs")) else { return out };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".json") { continue; }
        let modality = name.rsplit_once('_').map(|(m, _)| m.to_string()).unwrap_or_default();
        if modality.is_empty() { continue; }
        out.push(derive_file(&e.path().to_string_lossy(), &modality));
    }
    out
}

/// 2026-12-05: every graph file that records the graph a `CreateGraph` just created (`<modality>_<graph id>.json`), each under its OWN modality's rules — the
/// rules are chosen by the file's own name, so a same-numbered graph of another modality only ever gets the rules that belong to it.
pub fn derive_graph_id(data_dir: &str, graph_id: u64) -> Vec<Result<DeriveReport, String>> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(format!("{data_dir}/graphs")) else { return out };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((modality, _)) = name.rsplit_once('_') else { continue };
        if modality.is_empty() || !name.ends_with(format!("_{graph_id}.json").as_str()) { continue; }
        out.push(derive_file(&e.path().to_string_lossy(), modality));
    }
    out
}

/// The derive pass that follows a modality `CreateGraph` is ON unless `OZONE_GRAPH_DERIVE` is `0`, `off` or `false` (switches default on).
pub fn derive_enabled() -> bool {
    !std::env::var("OZONE_GRAPH_DERIVE").map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false")).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_graph_id_touches_only_that_graph_each_under_its_own_modality() {
        let dir = std::env::temp_dir().join(format!("ozone_derive_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("graphs")).unwrap();
        let empty = json!({ "nodes": [], "edges": [] }).to_string();
        for name in ["thermal_7.json", "radar_7.json", "thermal_8.json"] { std::fs::write(dir.join("graphs").join(name), &empty).unwrap(); }
        let touched: Vec<String> = derive_graph_id(&dir.to_string_lossy(), 7).into_iter().map(|r| r.expect("a well-formed graph file derives").graph).collect();
        assert_eq!(touched.len(), 2, "the two files numbered 7, not the one numbered 8");
        assert!(touched.iter().all(|g| g.ends_with("_7.json")));
        assert!(derive_graph_id(&dir.to_string_lossy(), 99).is_empty(), "no file, no error, nothing done");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn rules() -> Value {
        json!({ "rules": [
            { "id": "t1", "modality": "haptic", "edge": "CausesVibration", "from": "SlipEventNode", "to": "VibrationEventNode", "nominated": true,
              "when": { "kind": "interval_overlap", "from": ["timestamp_sec", "duration_sec", "dur"], "to": ["timestamp_sec", "duration_sec", "dur"] } },
            { "id": "t2", "modality": "sound", "edge": "HarmonicOf", "from": "VocalizationNode", "to": "VocalizationNode",
              "when": { "kind": "all", "conds": [ { "kind": "harmonic", "field": "peak_freq_hz" }, { "kind": "interval_overlap", "from": ["start_sec", "end_sec"], "to": ["start_sec", "end_sec"] } ] } },
            { "id": "t3", "modality": "depth", "edge": "DistanceTo", "from": "PointClusterNode", "to": "PointClusterNode", "when": { "kind": "nearest", "field": "centroid" } }
        ] })
    }

    #[test]
    fn overlap_harmonic_and_nearest_are_derived_once_and_idempotently() {
        let mut g = json!({ "nodes": [
            { "node_id": 1, "node_type": "SlipEventNode", "timestamp_sec": 1.0, "duration_sec": 0.5 },
            { "node_id": 2, "node_type": "VibrationEventNode", "timestamp_sec": 1.2, "duration_sec": 0.2 },
            { "node_id": 3, "node_type": "VibrationEventNode", "timestamp_sec": 5.0, "duration_sec": 0.2 }
        ], "edges": [ { "edge_id": 1, "from_node": 1, "to_node": 2, "edge_type": "Contains", "weight": 1.0, "properties": {} } ] });
        let r = derive_value(&mut g, "haptic", &rules());
        assert_eq!(r.edges_added, 1, "{r:?}");
        assert_eq!(g["edges"].as_array().unwrap().len(), 2);
        assert_eq!(derive_value(&mut g, "haptic", &rules()).edges_added, 0, "idempotent");

        let mut s = json!({ "nodes": [
            { "node_id": 1, "node_type": "VocalizationNode", "peak_freq_hz": 440.0, "start_sec": 0.0, "end_sec": 2.0 },
            { "node_id": 2, "node_type": "VocalizationNode", "peak_freq_hz": 880.0, "start_sec": 1.0, "end_sec": 3.0 },
            { "node_id": 3, "node_type": "VocalizationNode", "peak_freq_hz": 1000.0, "start_sec": 1.0, "end_sec": 3.0 }
        ], "edges": [] });
        let r = derive_value(&mut s, "sound", &rules());
        assert_eq!(r.edges_added, 1, "only 440 → 880 is a harmonic (1000 / 440 = 2.27)");

        let mut d = json!({ "nodes": [
            { "node_id": 1, "node_type": "PointClusterNode", "centroid": [0.0, 0.0, 0.0] },
            { "node_id": 2, "node_type": "PointClusterNode", "centroid": [1.0, 0.0, 0.0] },
            { "node_id": 3, "node_type": "PointClusterNode", "centroid": [5.0, 0.0, 0.0] }
        ], "edges": [] });
        assert_eq!(derive_value(&mut d, "depth", &rules()).edges_added, 3, "each cluster → its nearest neighbour");
    }

    #[test]
    fn missing_fields_derive_nothing() {
        let mut g = json!({ "nodes": [
            { "node_id": 1, "node_type": "SlipEventNode" },
            { "node_id": 2, "node_type": "VibrationEventNode", "timestamp_sec": 1.0, "duration_sec": 1.0 }
        ], "edges": [] });
        assert_eq!(derive_value(&mut g, "haptic", &rules()).edges_added, 0);
    }
}
