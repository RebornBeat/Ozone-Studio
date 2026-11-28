//! H1/H2 — NODE-LEVEL GRAPH QUERY over modality graph files, with an in-memory INDEX (written 2026-11-25; EDITED, not yet compiled or tested).
//! WHY: the host searches and traverses CONTAINERS (keywords, semantic, `Traverse`), and `graph_fanout::digest_graph` summarises one graph file for an LLM within a token budget — but nothing could ask a graph FILE a precise question ("every `Phone` named AA inside a
//! `Word`, grouped by the speaker's sex, with the mean `duration_ms`"). Training and testing scanned the JSON files linearly in scripts. This module is the complete ANALYTIC reader (the other reader is the budgeted LLM digest; they read the same graph; neither samples silently).
//! QUERY (JSON): {graph_ids:[..], select:"Phone", where:[{field,op,value}], steps:[{edge,dir:"out"|"in",type?,where?}], group_by:["name","step0.name"], aggregate:[{op:"count"|"sum"|"mean"|"min"|"max"|"hist"|"quantile", field?, bins?, lo?, hi?, q?}], rows?:true, row_limit?}
//!   fields: `name` `node_type` `label` `content` `node_id` are node members, anything else is `properties.<field>`; in steps/group_by/aggregate a field may be prefixed `stepN.` to read the node matched by step N (default = the selected node).
//!   ops: eq ne lt le gt ge in contains exists. NOTHING is capped: counts and aggregates cover every match; `row_limit` only limits how many raw ROWS are returned (default 0 = none), `hist` needs lo/hi (fixed bins, exactly mergeable); `quantile` without lo/hi keeps exact values.
//! INDEX: built lazily per graph file (`<data_dir>/graphs/<modality>_<id>.json`): node positions by id, node ids by type, out/in adjacency by (node, edge type). Cached with an mtime check (a rewritten file is re-read) and a byte budget (`OZONE_GRAPH_INDEX_MB`, default 1024) with least-recently-used eviction; the graph being queried is never evicted mid-query.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

fn graphs_dir() -> PathBuf { PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("graphs") }

pub struct Graph {
    pub id: u64,
    pub nodes: Vec<Value>,
    idx: HashMap<u64, usize>,
    by_type: HashMap<String, Vec<usize>>,
    out: HashMap<(u64, String), Vec<u64>>,
    inc: HashMap<(u64, String), Vec<u64>>,
    pub edges: usize,
    pub mtime: SystemTime,
    pub bytes: usize,
}

struct Cache { map: HashMap<u64, Arc<Graph>>, order: Vec<u64>, bytes: usize }
fn cache() -> &'static Mutex<Cache> { static C: OnceLock<Mutex<Cache>> = OnceLock::new(); C.get_or_init(|| Mutex::new(Cache { map: HashMap::new(), order: Vec::new(), bytes: 0 })) }
fn budget_bytes() -> usize { std::env::var("OZONE_GRAPH_INDEX_MB").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024) * 1024 * 1024 }

fn find_file(id: u64) -> Result<PathBuf, String> {
    let suffix = format!("_{id}.json");
    for e in std::fs::read_dir(graphs_dir()).map_err(|e| format!("graphs dir: {e}"))?.flatten() {
        if e.file_name().to_string_lossy().ends_with(&suffix) { return Ok(e.path()); }
    }
    Err(format!("graph {id} has no graph file (<data_dir>/graphs/*_{id}.json)"))
}

/// Load (or reuse) the indexed graph for a container id.
pub fn load(id: u64) -> Result<Arc<Graph>, String> {
    let path = find_file(id)?;
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    {
        let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(g) = c.map.get(&id).cloned() {
            if g.mtime == mtime { c.order.retain(|x| *x != id); c.order.push(id); return Ok(g); }
        }
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let bytes = text.len();
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    drop(text);
    let nodes: Vec<Value> = v.get("nodes").and_then(|n| n.as_array()).cloned().ok_or("graph file has no `nodes`")?;
    let mut idx = HashMap::with_capacity(nodes.len()); let mut by_type: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(nid) = n.get("node_id").and_then(|x| x.as_u64()) { idx.insert(nid, i); }
        by_type.entry(n.get("node_type").and_then(|x| x.as_str()).unwrap_or("").to_string()).or_default().push(i);
    }
    let (mut out, mut inc): (HashMap<(u64, String), Vec<u64>>, HashMap<(u64, String), Vec<u64>>) = (HashMap::new(), HashMap::new());
    let mut edges = 0usize;
    if let Some(es) = v.get("edges").and_then(|e| e.as_array()) {
        for e in es {
            let (Some(a), Some(b)) = (e.get("from_node").and_then(|x| x.as_u64()), e.get("to_node").and_then(|x| x.as_u64())) else { continue };
            let t = e.get("edge_type").and_then(|x| x.as_str()).unwrap_or("").to_string();
            out.entry((a, t.clone())).or_default().push(b); inc.entry((b, t)).or_default().push(a); edges += 1;
        }
    }
    let g = Arc::new(Graph { id, nodes, idx, by_type, out, inc, edges, mtime, bytes: bytes * 3 });
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = c.map.insert(id, g.clone()) { c.bytes = c.bytes.saturating_sub(old.bytes); }
    c.order.retain(|x| *x != id); c.order.push(id); c.bytes += g.bytes;
    let budget = budget_bytes();
    while c.bytes > budget && c.order.len() > 1 {
        let victim = c.order.remove(0);
        if victim == id { c.order.push(victim); break; }
        if let Some(old) = c.map.remove(&victim) { c.bytes = c.bytes.saturating_sub(old.bytes); }
    }
    Ok(g)
}

/// `/graph/index`: build the indexes and report what they contain (counts by node type, edges, estimated bytes).
pub fn index_stats(ids: &[u64]) -> Result<Value, String> {
    let mut out = Vec::new();
    for id in ids {
        let g = load(*id)?;
        out.push(json!({ "graph_id": id, "nodes": g.nodes.len(), "edges": g.edges, "by_type": g.by_type.iter().map(|(k, v)| (k.clone(), v.len())).collect::<HashMap<_, _>>(), "estimated_bytes": g.bytes }));
    }
    let c = cache().lock().unwrap_or_else(|e| e.into_inner());
    Ok(json!({ "graphs": out, "cache": { "graphs": c.map.len(), "estimated_bytes": c.bytes, "budget_bytes": budget_bytes() } }))
}

// ---- query ---------------------------------------------------------------------------------------------------------------------------------------------------------------
#[derive(Clone, Debug)]
struct Pred { field: String, op: String, value: Value }
#[derive(Clone, Debug)]
struct Step { edge: String, dir_in: bool, node_type: Option<String>, preds: Vec<Pred> }
#[derive(Clone, Debug)]
struct AggSpec { op: String, field: Option<String>, bins: usize, lo: Option<f64>, hi: Option<f64>, q: f64 }

fn field_of<'a>(n: &'a Value, f: &str) -> Option<&'a Value> {
    match f { "name" | "node_type" | "label" | "content" | "node_id" => n.get(f), _ => n.get("properties").and_then(|p| p.get(f)) }
}
fn cmp_num(a: &Value, b: &Value) -> Option<std::cmp::Ordering> { a.as_f64()?.partial_cmp(&b.as_f64()?) }
impl Pred {
    fn test(&self, n: &Value) -> bool {
        let v = field_of(n, &self.field);
        match self.op.as_str() {
            "exists" => v.is_some() == self.value.as_bool().unwrap_or(true),
            _ => { let Some(v) = v else { return false };
                match self.op.as_str() {
                    "eq" => v == &self.value || cmp_num(v, &self.value) == Some(std::cmp::Ordering::Equal), "ne" => !(v == &self.value || cmp_num(v, &self.value) == Some(std::cmp::Ordering::Equal)),
                    "lt" => cmp_num(v, &self.value) == Some(std::cmp::Ordering::Less), "le" => matches!(cmp_num(v, &self.value), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)),
                    "gt" => cmp_num(v, &self.value) == Some(std::cmp::Ordering::Greater), "ge" => matches!(cmp_num(v, &self.value), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)),
                    "in" => self.value.as_array().map_or(false, |a| a.iter().any(|x| x == v)),
                    "contains" => match (v.as_str(), self.value.as_str()) { (Some(s), Some(t)) => s.contains(t), _ => v.as_array().map_or(false, |a| a.iter().any(|x| x == &self.value)) },
                    _ => false } }
        }
    }
}
fn parse_preds(v: Option<&Value>) -> Result<Vec<Pred>, String> {
    v.and_then(|x| x.as_array()).map(|a| a.iter().map(|p| Ok(Pred { field: p.get("field").and_then(|x| x.as_str()).ok_or("predicate needs `field`")?.to_string(), op: p.get("op").and_then(|x| x.as_str()).unwrap_or("eq").to_string(), value: p.get("value").cloned().unwrap_or(Value::Null) })).collect::<Result<Vec<_>, String>>()).unwrap_or(Ok(vec![]))
}
/// resolve "stepN.field" / "field" against a binding (indexes into g.nodes; binding[0] = selected node, binding[k+1] = step k)
fn bound<'a>(g: &'a Graph, binding: &[usize], f: &str) -> Option<&'a Value> {
    if let Some(rest) = f.strip_prefix("step") { if let Some((n, fld)) = rest.split_once('.') { if let Ok(k) = n.parse::<usize>() { return binding.get(k + 1).and_then(|ix| field_of(&g.nodes[*ix], fld)); } } }
    field_of(&g.nodes[binding[0]], f)
}
enum AggState { Count(u64), Sum(f64), Mean(f64, u64), Min(f64), Max(f64), Hist { lo: f64, hi: f64, bins: Vec<u64>, under: u64, over: u64 }, Quant { vals: Vec<f64>, q: f64, lo: Option<f64> } }
fn new_state(a: &AggSpec) -> Result<AggState, String> {
    Ok(match a.op.as_str() {
        "count" => AggState::Count(0), "sum" => AggState::Sum(0.0), "mean" => AggState::Mean(0.0, 0), "min" => AggState::Min(f64::INFINITY), "max" => AggState::Max(f64::NEG_INFINITY),
        "hist" => { let (lo, hi) = (a.lo.ok_or("hist needs lo and hi")?, a.hi.ok_or("hist needs lo and hi")?); AggState::Hist { lo, hi, bins: vec![0; a.bins.max(1)], under: 0, over: 0 } }
        "quantile" => AggState::Quant { vals: Vec::new(), q: a.q, lo: a.lo }, o => return Err(format!("unknown aggregate '{o}'")) })
}
fn feed(s: &mut AggState, x: Option<f64>) {
    match s {
        AggState::Count(n) => *n += 1,
        AggState::Sum(t) => if let Some(x) = x { *t += x }, AggState::Mean(t, n) => if let Some(x) = x { *t += x; *n += 1 },
        AggState::Min(m) => if let Some(x) = x { if x < *m { *m = x } }, AggState::Max(m) => if let Some(x) = x { if x > *m { *m = x } },
        AggState::Hist { lo, hi, bins, under, over } => if let Some(x) = x { if x < *lo { *under += 1 } else if x >= *hi { *over += 1 } else { let k = (((x - *lo) / (*hi - *lo)) * bins.len() as f64) as usize; let last = bins.len() - 1; bins[k.min(last)] += 1 } },
        AggState::Quant { vals, .. } => if let Some(x) = x { vals.push(x) },
    }
}
fn finish(s: AggState) -> Value {
    match s {
        AggState::Count(n) => json!(n), AggState::Sum(t) => json!(t), AggState::Mean(t, n) => if n > 0 { json!(t / n as f64) } else { Value::Null },
        AggState::Min(m) => if m.is_finite() { json!(m) } else { Value::Null }, AggState::Max(m) => if m.is_finite() { json!(m) } else { Value::Null },
        AggState::Hist { lo, hi, bins, under, over } => json!({ "lo": lo, "hi": hi, "bins": bins, "under": under, "over": over }),
        AggState::Quant { mut vals, q, .. } => { if vals.is_empty() { Value::Null } else { vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); json!(vals[(((vals.len() - 1) as f64) * q.clamp(0.0, 1.0)) as usize]) } }
    }
}
fn walk(g: &Graph, steps: &[Step], binding: &mut Vec<usize>, emit: &mut dyn FnMut(&[usize])) {
    let k = binding.len() - 1;
    if k == steps.len() { emit(binding); return; }
    let s = &steps[k]; let cur = &g.nodes[*binding.last().unwrap()];
    let Some(id) = cur.get("node_id").and_then(|x| x.as_u64()) else { return };
    let map = if s.dir_in { &g.inc } else { &g.out };
    if let Some(next) = map.get(&(id, s.edge.clone())) {
        for nid in next {
            let Some(&ix) = g.idx.get(nid) else { continue };
            let n = &g.nodes[ix];
            if let Some(t) = &s.node_type { if n.get("node_type").and_then(|x| x.as_str()) != Some(t.as_str()) { continue; } }
            if !s.preds.iter().all(|p| p.test(n)) { continue; }
            binding.push(ix); walk(g, steps, binding, emit); binding.pop();
        }
    }
}

/// Run a query (see the module header). Heavy: callers run it on a blocking thread.
pub fn run_query(q: &Value) -> Result<Value, String> {
    let ids: Vec<u64> = q.get("graph_ids").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
    if ids.is_empty() { return Err("`graph_ids` must be a non-empty array of graph container ids".into()); }
    let select = q.get("select").and_then(|x| x.as_str()).map(String::from);
    let preds = parse_preds(q.get("where"))?;
    let steps: Vec<Step> = q.get("steps").and_then(|x| x.as_array()).map(|a| a.iter().map(|s| Ok(Step { edge: s.get("edge").and_then(|x| x.as_str()).ok_or("step needs `edge`")?.to_string(), dir_in: s.get("dir").and_then(|x| x.as_str()) == Some("in"), node_type: s.get("type").and_then(|x| x.as_str()).map(String::from), preds: parse_preds(s.get("where"))? })).collect::<Result<Vec<_>, String>>()).unwrap_or(Ok(vec![]))?;
    let group_by: Vec<String> = q.get("group_by").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let aggs: Vec<AggSpec> = q.get("aggregate").and_then(|x| x.as_array()).map(|a| a.iter().map(|s| AggSpec { op: s.get("op").and_then(|x| x.as_str()).unwrap_or("count").to_string(), field: s.get("field").and_then(|x| x.as_str()).map(String::from), bins: s.get("bins").and_then(|x| x.as_u64()).unwrap_or(20) as usize, lo: s.get("lo").and_then(|x| x.as_f64()), hi: s.get("hi").and_then(|x| x.as_f64()), q: s.get("q").and_then(|x| x.as_f64()).unwrap_or(0.5) }).collect()).unwrap_or_else(|| vec![AggSpec { op: "count".into(), field: None, bins: 0, lo: None, hi: None, q: 0.5 }]);
    let want_rows = q.get("rows").and_then(|x| x.as_bool()).unwrap_or(false); let row_limit = q.get("row_limit").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let mut groups: HashMap<String, (Vec<Value>, Vec<AggState>)> = HashMap::new(); let mut rows: Vec<Value> = Vec::new();
    let (mut scanned, mut matches) = (0u64, 0u64); let mut err: Option<String> = None;
    for id in &ids {
        let g = load(*id)?;
        let candidates: Vec<usize> = match &select { Some(t) => g.by_type.get(t).cloned().unwrap_or_default(), None => (0..g.nodes.len()).collect() };
        for ix in candidates {
            scanned += 1;
            if !preds.iter().all(|p| p.test(&g.nodes[ix])) { continue; }
            let mut binding = vec![ix];
            walk(&g, &steps, &mut binding, &mut |b: &[usize]| {
                matches += 1;
                let key_vals: Vec<Value> = group_by.iter().map(|f| bound(&g, b, f).cloned().unwrap_or(Value::Null)).collect();
                let key = serde_json::to_string(&key_vals).unwrap_or_default();
                let entry = groups.entry(key).or_insert_with(|| { let st: Vec<AggState> = aggs.iter().map(|a| new_state(a).unwrap_or(AggState::Count(0))).collect(); (key_vals.clone(), st) });
                for (a, s) in aggs.iter().zip(entry.1.iter_mut()) { feed(s, a.field.as_ref().and_then(|f| bound(&g, b, f)).and_then(|v| v.as_f64())); }
                if want_rows && rows.len() < row_limit { rows.push(json!({ "graph_id": id, "nodes": b.iter().map(|i| g.nodes[*i].clone()).collect::<Vec<_>>() })); }
            });
        }
    }
    for a in &aggs { if let Err(e) = new_state(a) { err = Some(e); } }
    if let Some(e) = err { return Err(e); }
    let out_groups: Vec<Value> = groups.into_iter().map(|(_, (k, st))| { let vals: Vec<Value> = st.into_iter().map(finish).collect(); json!({ "key": k, "aggregates": aggs.iter().zip(vals).map(|(a, v)| json!({ "op": a.op, "field": a.field, "value": v })).collect::<Vec<_>>() }) }).collect();
    Ok(json!({ "graphs": ids.len(), "nodes_scanned": scanned, "matches": matches, "group_by": group_by, "groups": out_groups, "rows": rows }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp_graph(id: u64, v: &Value) { let d = std::env::temp_dir().join(format!("ozone_gi_{}", std::process::id())); std::fs::create_dir_all(d.join("graphs")).unwrap(); std::env::set_var("OZONE_ZSEI_DATA_DIR", &d); std::fs::write(d.join("graphs").join(format!("structured_{id}.json")), serde_json::to_vec(v).unwrap()).unwrap(); }
    #[test]
    fn query_groups_aggregates_and_walks_edges_exactly() {
        // Recording 1 —Contains→ Phone 2 (AA, 100 ms), Phone 3 (AA, 140 ms), Phone 4 (IY, 80 ms); Speaker 5 —Contains→ Recording 1
        let g = json!({ "nodes": [
            {"node_id":1,"node_type":"Recording","name":"r1","properties":{"audio_path":"x.flac"}}, {"node_id":2,"node_type":"Phone","name":"AA","properties":{"duration_ms":100}},
            {"node_id":3,"node_type":"Phone","name":"AA","properties":{"duration_ms":140}}, {"node_id":4,"node_type":"Phone","name":"IY","properties":{"duration_ms":80}}, {"node_id":5,"node_type":"Speaker","name":"s1","properties":{"sex":"female"}} ],
          "edges": [ {"from_node":1,"to_node":2,"edge_type":"Contains"}, {"from_node":1,"to_node":3,"edge_type":"Contains"}, {"from_node":1,"to_node":4,"edge_type":"Contains"}, {"from_node":5,"to_node":1,"edge_type":"Contains"} ] });
        tmp_graph(990001, &g);
        let r = run_query(&json!({ "graph_ids": [990001], "select": "Phone", "steps": [{"edge":"Contains","dir":"in","type":"Recording"}, {"edge":"Contains","dir":"in","type":"Speaker"}],
            "group_by": ["name", "step1.sex"], "aggregate": [{"op":"count"}, {"op":"mean","field":"duration_ms"}, {"op":"hist","field":"duration_ms","lo":0.0,"hi":200.0,"bins":4}] })).unwrap();
        assert_eq!(r["matches"], 3); let gs = r["groups"].as_array().unwrap(); assert_eq!(gs.len(), 2);
        let aa = gs.iter().find(|x| x["key"][0] == "AA").unwrap(); assert_eq!(aa["key"][1], "female"); assert_eq!(aa["aggregates"][0]["value"], 2); assert!((aa["aggregates"][1]["value"].as_f64().unwrap() - 120.0).abs() < 1e-9);
        // 2026-11-27: 4 bins over 0..200 are 50 ms wide: 100 ms and 140 ms both fall in bin 2 [100, 150) — the old expectation [0,1,1,0] was wrong
        assert_eq!(aa["aggregates"][2]["value"]["bins"], json!([0, 0, 2, 0]));
        let r2 = run_query(&json!({ "graph_ids": [990001], "select": "Phone", "where": [{"field":"duration_ms","op":"ge","value":100}] })).unwrap(); assert_eq!(r2["matches"], 2);
    }
}
