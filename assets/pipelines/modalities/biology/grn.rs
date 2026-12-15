//! NATIVE REGULATORY-NETWORK READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — the native replacement for the edge reading
//! and feed-forward-loop enumeration of `tools/craft-mcp/studies/grn.py` used by the graph tool's `grn_graph.py` (kept as
//! grn_graph_legacy.py). Input: a directed edge list, one `source target [value]` per line (whitespace / comma / semicolon; `#` comments).
//! Fixes over the legacy (which lost or invented data):
//!   * AUTOREGULATION (`a a`) was silently dropped; it is kept (`autoregulation: true` on the gene, and the edge);
//!   * a third column that is not a number became sign +1 (INVENTED); now: a number keeps its VALUE (`weight`) and its sign; the words
//!     activation / activates / activator / + and repression / represses / repressor / inhibition / inhibits / - give the sign; anything else
//!     is kept as `label` with sign UNKNOWN (null) — never guessed;
//!   * a REPEATED edge overwrote the earlier one; every record is kept (`records`), and a pair with conflicting signs is reported;
//!   * a network whose edges all share one sign kept no sign at all; the sign is always reported when known.
//! Feed-forward loops: X->Y, Y->Z, X->Z with no reverse edge among the three and three distinct genes (the legacy's induced definition, a
//! RULE). Coherent = sign(X->Z) == sign(X->Y) * sign(Y->Z), only when all three signs are known. Every instance, no cap.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn sign_of(tok: &str) -> (Option<i8>, Option<f64>, Option<String>) {
    if let Ok(v) = tok.parse::<f64>() { return (Some(if v >= 0.0 { 1 } else { -1 }), Some(v), None); }
    let t = tok.to_lowercase();
    match t.as_str() {
        "+" | "activation" | "activates" | "activator" | "activating" | "positive" => (Some(1), None, Some(tok.to_string())),
        "-" | "repression" | "represses" | "repressor" | "repressing" | "inhibition" | "inhibits" | "inhibitor" | "negative" => (Some(-1), None, Some(tok.to_string())),
        _ => (None, None, Some(tok.to_string())),
    }
}

pub fn read_grn(path: &str) -> Result<Value, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut recs: Vec<(String, String, Option<i8>, Option<f64>, Option<String>, usize)> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    for (ln, line) in txt.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        let p: Vec<&str> = l.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()).collect();
        if p.len() < 2 { skipped.push(json!({"line": ln + 1, "text": l, "reason": "fewer than two fields"})); continue; }
        let (s, w, lab) = if p.len() >= 3 { sign_of(p[2]) } else { (None, None, None) };
        recs.push((p[0].to_string(), p[1].to_string(), s, w, lab, ln + 1));
    }
    if recs.is_empty() { return Err("no edges found".into()); }
    // unique directed pairs, every record kept
    let mut idx: HashMap<(String, String), usize> = HashMap::new();
    let mut pairs: Vec<(String, String, Vec<usize>)> = Vec::new();
    for (k, r) in recs.iter().enumerate() {
        let key = (r.0.clone(), r.1.clone());
        match idx.get(&key) { Some(&i) => pairs[i].2.push(k), None => { idx.insert(key, pairs.len()); pairs.push((r.0.clone(), r.1.clone(), vec![k])); } }
    }
    let pair_sign = |rs: &Vec<usize>| -> (Option<i8>, bool) {
        let known: BTreeSet<i8> = rs.iter().filter_map(|&k| recs[k].2).collect();
        match known.len() { 0 => (None, false), 1 => (known.iter().next().copied(), false), _ => (None, true) }
    };
    let mut genes: BTreeSet<String> = BTreeSet::new();
    for (a, b, _) in &pairs { genes.insert(a.clone()); genes.insert(b.clone()); }
    let mut out: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut inn: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut sign: HashMap<(&str, &str), Option<i8>> = HashMap::new();
    let mut auto: BTreeSet<&str> = BTreeSet::new();
    for (a, b, rs) in &pairs {
        if a == b { auto.insert(a.as_str()); continue; }   // kept as autoregulation; not part of the FFL search (needs 3 distinct genes)
        out.entry(a.as_str()).or_default().insert(b.as_str()); inn.entry(b.as_str()).or_default().insert(a.as_str());
        sign.insert((a.as_str(), b.as_str()), pair_sign(rs).0);
    }
    let has = |x: &str, y: &str| out.get(x).map_or(false, |s| s.contains(y));
    let mut ffl = Vec::new();
    for (x, ys) in &out {
        for y in ys {
            if has(y, x) { continue; }
            if let Some(zs) = out.get(y) { for z in zs {
                if z == x || z == y || !ys.contains(z) || has(z, x) || has(z, y) { continue; }
                let (sxy, syz, sxz) = (sign[&(*x, *y)], sign[&(*y, *z)], sign[&(*x, *z)]);
                let coherent = match (sxy, syz, sxz) { (Some(a), Some(b), Some(c)) => Some(c == a * b), _ => None };
                ffl.push(json!({"x": x, "y": y, "z": z, "coherent": coherent}));
            } }
        }
    }
    Ok(json!({
        "genes": genes.iter().map(|g| { let od = out.get(g.as_str()).map_or(0, |s| s.len()); let id = inn.get(g.as_str()).map_or(0, |s| s.len());
            json!({"name": g, "out_degree": od, "in_degree": id, "source_only": od > 0 && id == 0, "target_only": od == 0 && id > 0, "autoregulation": auto.contains(g.as_str())}) }).collect::<Vec<_>>(),
        "edges": pairs.iter().map(|(a, b, rs)| { let (s, conflict) = pair_sign(rs);
            json!({"source": a, "target": b, "sign": s, "sign_conflict": conflict, "autoregulation": a == b,
                "records": rs.iter().map(|&k| json!({"line": recs[k].5, "sign": recs[k].2, "weight": recs[k].3, "label": recs[k].4})).collect::<Vec<_>>()}) }).collect::<Vec<_>>(),
        "feed_forward_loops": ffl,
        "skipped_lines": skipped,
        "rules": "FFL = induced X->Y, Y->Z, X->Z, no reverse edges, 3 distinct genes; coherent only when all three signs are known; sign words listed in grn.rs, anything else kept as label with unknown sign"
    }))
}

/// Each source gene of a read network with its distinct targets (both sorted by name), from `read_grn`'s `edges` rows.
pub fn regulators(network: &Value) -> Vec<(String, Vec<String>)> {
    let mut by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in network["edges"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if let (Some(a), Some(b)) = (e["source"].as_str(), e["target"].as_str()) { by.entry(a.to_string()).or_default().insert(b.to_string()); }
    }
    by.into_iter().map(|(g, t)| (g, t.into_iter().collect())).collect()
}

#[cfg(test)]
mod regulator_tests {
    #[test]
    fn sources_with_their_distinct_targets() {
        let v = serde_json::json!({ "edges": [ { "source": "b", "target": "y" }, { "source": "a", "target": "a" }, { "source": "b", "target": "x" } ] });
        assert_eq!(super::regulators(&v), vec![("a".to_string(), vec!["a".to_string()]), ("b".to_string(), vec!["x".to_string(), "y".to_string()])]);
    }
}
