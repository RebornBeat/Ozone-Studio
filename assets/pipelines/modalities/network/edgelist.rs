//! NATIVE GENERIC GRAPH READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — the native replacement for the graph tool's
//! `net.py` (kept as net_legacy.py for comparison). Reads an edge list in any of: GML (`node [ id … label … ]`, `edge [ source … target …
//! ]`, attributes in any order, quoted strings), JSON (`{"edges": [[a, b], …]}` or `[{"source", "target"}]`), or text lines `a b` / `a,b`
//! (`#` comments; extra columns are kept as the edge's `extra` fields, never dropped).
//! Fixes over the legacy (which SILENTLY dropped data): a SELF-LOOP is kept (`self_loop: true`); a REPEATED pair is kept once with its
//! `multiplicity` (the legacy kept only the first); GML edges whose `source` / `target` are not the first keys are read; GML node labels
//! are kept. `directed` is reported from the GML header (`directed 1`), never assumed. Degrees count every edge end (a self-loop counts 2,
//! the standard convention); connected components are undirected. Nothing is capped.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

fn tokens(txt: &str) -> Vec<String> {
    let mut out = Vec::new(); let mut cur = String::new(); let mut inq = false;
    for c in txt.chars() {
        if inq { if c == '"' { inq = false; out.push(std::mem::take(&mut cur)); } else { cur.push(c); } continue; }
        match c {
            '"' => { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } inq = true; }
            '[' | ']' => { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } out.push(c.to_string()); }
            c if c.is_whitespace() => { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

/// GML: returns (edges, labels, directed)
fn gml(txt: &str) -> (Vec<(String, String, BTreeMap<String, String>)>, HashMap<String, String>, Option<bool>) {
    let t = tokens(txt); let mut edges = Vec::new(); let mut labels = HashMap::new(); let mut directed = None;
    let mut i = 0;
    while i < t.len() {
        if t[i] == "directed" && i + 1 < t.len() { directed = Some(t[i + 1] == "1"); i += 2; continue; }
        if (t[i] == "node" || t[i] == "edge") && i + 1 < t.len() && t[i + 1] == "[" {
            let kind = t[i].clone(); let mut depth = 0; let mut j = i + 1; let mut kv: BTreeMap<String, String> = BTreeMap::new();
            while j < t.len() {
                if t[j] == "[" { depth += 1; j += 1; continue; }
                if t[j] == "]" { depth -= 1; j += 1; if depth == 0 { break; } continue; }
                if depth == 1 && j + 1 < t.len() && t[j + 1] != "[" && t[j + 1] != "]" { kv.insert(t[j].clone(), t[j + 1].clone()); j += 2; } else { j += 1; }
            }
            if kind == "node" { if let Some(id) = kv.get("id") { labels.insert(id.clone(), kv.get("label").cloned().unwrap_or_else(|| id.clone())); } }
            else if let (Some(a), Some(b)) = (kv.get("source").cloned(), kv.get("target").cloned()) {
                kv.remove("source"); kv.remove("target"); edges.push((a, b, kv));
            }
            i = j; continue;
        }
        i += 1;
    }
    (edges, labels, directed)
}

pub fn read_edge_list(path: &str) -> Result<Value, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let low = path.to_lowercase();
    let mut labels: HashMap<String, String> = HashMap::new(); let mut directed: Option<bool> = None;
    let raw: Vec<(String, String, BTreeMap<String, String>)> = if low.ends_with(".gml") || txt.lines().any(|l| l.trim_start().starts_with("graph") && l.contains('[')) {
        let (e, l, d) = gml(&txt); labels = l; directed = d; e
    } else if txt.trim_start().starts_with('{') || txt.trim_start().starts_with('[') {
        let v: Value = serde_json::from_str(&txt).map_err(|e| format!("JSON edge list does not parse: {e}"))?;
        let arr = v.get("edges").cloned().unwrap_or(v);
        arr.as_array().ok_or("JSON edge list: expected an array of edges (or {\"edges\": [...]})")?.iter().filter_map(|e| {
            let s = |x: &Value| x.as_str().map(String::from).unwrap_or_else(|| x.to_string());
            if let Some(a) = e.as_array() { if a.len() >= 2 { return Some((s(&a[0]), s(&a[1]), a[2..].iter().enumerate().map(|(k, x)| (format!("col{}", k + 3), s(x))).collect())); } }
            match (e.get("source"), e.get("target")) { (Some(a), Some(b)) => Some((s(a), s(b), e.as_object().map(|o| o.iter().filter(|(k, _)| *k != "source" && *k != "target").map(|(k, x)| (k.clone(), s(x))).collect()).unwrap_or_default())), _ => None }
        }).collect()
    } else {
        txt.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| {
            let t: Vec<&str> = l.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).collect();
            if t.len() >= 2 { Some((t[0].to_string(), t[1].to_string(), t[2..].iter().enumerate().map(|(k, x)| (format!("col{}", k + 3), x.to_string())).collect())) } else { None }
        }).collect()
    };
    // unique pairs (undirected unless the file says directed), multiplicity kept
    let dir = directed.unwrap_or(false);
    let mut pairs: Vec<(String, String, usize, Vec<BTreeMap<String, String>>)> = Vec::new(); let mut idx: HashMap<(String, String), usize> = HashMap::new();
    for (a, b, extra) in raw.iter() {
        let k = if dir || a <= b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) };
        match idx.get(&k) { Some(&i) => { pairs[i].2 += 1; if !extra.is_empty() { pairs[i].3.push(extra.clone()); } }
            None => { idx.insert(k.clone(), pairs.len()); pairs.push((k.0, k.1, 1, if extra.is_empty() { vec![] } else { vec![extra.clone()] })); } }
    }
    let mut names: Vec<String> = raw.iter().flat_map(|(a, b, _)| [a.clone(), b.clone()]).collect();
    names.extend(labels.keys().cloned());   // isolated GML nodes are nodes too
    names.sort(); names.dedup();
    let pos: HashMap<&str, usize> = names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let mut deg = vec![0usize; names.len()]; let mut adj: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
    for (a, b, m, _) in &pairs { let (i, j) = (pos[a.as_str()], pos[b.as_str()]); deg[i] += m; deg[j] += m; if i != j { adj[i].push(j); adj[j].push(i); } }
    let mut comp = vec![usize::MAX; names.len()]; let mut comps: Vec<Vec<usize>> = Vec::new();
    for s in 0..names.len() {
        if comp[s] != usize::MAX { continue; }
        let c = comps.len(); comp[s] = c; let mut st = vec![s]; let mut mem = vec![s];
        while let Some(u) = st.pop() { for &w in &adj[u] { if comp[w] == usize::MAX { comp[w] = c; st.push(w); mem.push(w); } } }
        comps.push(mem);
    }
    Ok(json!({
        "nodes": names.iter().enumerate().map(|(i, n)| json!({"id": n, "label": labels.get(n).cloned().unwrap_or_else(|| n.clone()), "degree": deg[i], "component": comp[i]})).collect::<Vec<_>>(),
        "edges": pairs.iter().map(|(a, b, m, ex)| json!({"a": pos[a.as_str()], "b": pos[b.as_str()], "multiplicity": m, "self_loop": a == b, "extra": ex})).collect::<Vec<_>>(),
        "components": comps.iter().map(|m| m.len()).collect::<Vec<_>>(),
        "directed": directed, "edge_records": raw.len(),
        "notes": "self-loops and repeated pairs KEPT (multiplicity); components undirected; degree counts every edge end"
    }))
}
