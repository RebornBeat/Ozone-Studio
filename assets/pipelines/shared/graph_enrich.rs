//! The judged pass of a two-pass graph (2026-12-18, master prompt 0.13 B; extended to every judged pipeline by the operator's decision of that day).
//!
//! WHY: a vote is asked again until a model answers, so a `CreateGraph` that votes waits when no model is reachable — inside file processing or a walk's stage 4b.
//! A crate that judges parts of its graph now builds it in two passes. `CreateGraph` without the judge builds the STRUCTURAL graph, commits it and returns
//! (no model call), and keeps what the judged pass needs beside the graph: the creation's own input. The host queues the pass
//! (`src/orchestrator/graph_enrichment.rs`) and asks the crate for `EnrichGraph`.
//!
//! HOW: the crate runs its own graph build again with the judge ON and commits nothing on the way, then hands the rebuilt graph to `finish`. The build runs under
//! the CREATION'S OWN provisional id (`build_id`: the creation keeps the id it minted, the judged pass builds under it), so the node ids and the paths it makes
//! are the creation's own; its intermediate saves go to that id's file, never to the stored one, which is named by the container's id. `finish` reads the stored
//! graph as it is at that moment, merges the rebuilt one into it and writes it back under the same graph id; the container keeps its id and gets the keywords
//! of the merged graph. The result is what one judged creation would have stored, PLUS whatever another action added to the stored graph in the meantime
//! (a cross-modal link, an entry concept, a hook's edge): those are kept, never overwritten.
//!
//! THE STRUCTURAL PASS STATES OF ITSELF (each crate, in its own forms): state `Created`, history `Created → Created`, and `STRUCTURAL_NOTE` as its version note.
//! Where a node's PRIMARY label is a judged one (a type, a class the source did not state), that node says `PENDING_LABEL` where the label will stand; a
//! supplementary judged label (one that goes beside what the source states) is covered by the graph's note. The judged pass's merge then takes the rebuilt
//! graph's state and keeps both passes' history lines and notes.
//!
//! A CRATE THAT STORES ITS FILE UNDER ITS BUILD'S OWN ID (3D, 2026-12-19): there the id the host knows the graph by IS the id the creation built under, and the
//! build's own saves rewrite that file. Built under a fresh id, every path would differ and the pass would be refused; built under the creation's id with its saves
//! unshielded, it would write over the stored graph before the merge read it. So its judged pass builds under the graph's id (`set_build_id` after `read_pending`),
//! its own `save_graph` writes elsewhere while `replaying()`, and it merges through `finish_stored`: the container it updates is the one the stored graph names
//! (`zsei_container_id`, which is not the id the host knows the graph by), by the crate's own keyword rule.
//!
//! THE MERGE (`merge_into_stored`, on the two graphs as JSON):
//! - every node of the rebuilt graph is paired with ONE node of the stored graph, or is new. It is paired by its id when the two line up (same node type and same
//!   materialized path), else by its identity (same type and same path under another id). A node without a path can only be paired by its id.
//! - a paired node: every field the rebuilt node states is written into the stored node (a judged fill: a type, a label, a length); fields only the stored node
//!   has stay, and a stored hotness greater than the rebuilt one's stays (observed use is never written down).
//! - a rebuilt node whose id the stored graph has, without lining up, is a SHIFT when that id was there at the creation (`node_ids_at_creation`, read back from
//!   the file the persist wrote) or when the creation kept no ids: NOTHING is written, the pass is reported and the stored graph is as it was. When the stored
//!   node at that id came after the creation (a cross-modal link, an entry concept), the rebuilt node is new: it is added beside it with a free id.
//! - a new node (a judged node) is added, with a free id when its own is taken. A node the creation stored that the stored graph no longer has was removed
//!   since: it is not brought back.
//! - an edge's ends follow the pairing (a rebuilt node may have been lined up with, or given, another id). An edge is matched by its two ends and its type,
//!   never by its id (a judged edge shifts the ids of the edges after it). A rebuilt edge the stored graph lacks is added with a free id; one both have gets
//!   the rebuilt edge's fields and keeps its own id. An edge with an end on a node the stored graph no longer has is not added.
//! - an edge whose TYPE a judgement settles (2026-12-19, found in biology and proteomics): a build draws an interaction whose type the source did not state with
//!   its fallback edge type, and the judged fill makes the same edge a typed one. The structural pass marks that edge (`properties[EDGE_TYPE_PENDING]` = the
//!   judgement's site); the judged pass marks the edge it typed (`properties[EDGE_TYPE_JUDGED]` = the same site), so the stored graph says the type was judged,
//!   not stated. In the merge a stored edge that waits is left by the match by key (it is not taken by a rebuilt edge that waits for nothing) and is then
//!   paired with the rebuilt edge of the same two ends whose judgement names the same site: it takes that edge's type and fields under its own id. A waiting
//!   edge matched by its key (the judged pass got no type) stops waiting. A waiting edge that no judged edge settles keeps its marker and is counted; a typed
//!   rebuilt edge that names no judgement is added, never taken as the settled one.
//! - whatever only the stored graph has is kept. A node or edge the judged build does NOT make (a placeholder the judged graph would not contain) is kept too.
//! - every other field of the graph: a list is the union of both, `updated_at` the later, anything else takes the rebuilt graph's value (its final state is
//!   the one a single judged creation reaches).
//!
//! WHY THE IDS LINE UP — checked crate by crate in the code of each build, not assumed (2026-12-19): every node id comes from the build's own counter; a judged
//! site only fills fields of nodes the structural build also makes, or makes a node of its own under a shadow id (`SHADOW_BASE`): the node is numbered after every
//! structural node at the end of the build, so it cannot shift them, and HOOK 2 is shown it as before; nodes are made in the order of the analysis lists (no map
//! iteration order in the build); and no node's type or path, no edge's type, and no count of them is chosen by a judged value — where a judged value chooses an
//! edge's type, that edge is marked (`EDGE_TYPE_PENDING`) and the merge settles it. The pairing rules above hold even where a build does not: a shift of a node
//! the creation stored is refused, never guessed.
//!
//! NOT REPEATED on the judged pass: no container is created, and the live node events are not posted (`replaying()`). No vote is timed out here.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static REPLAYING: AtomicBool = AtomicBool::new(false);
static RAW_INPUT: Mutex<Option<String>> = Mutex::new(None);
/// The id the creation's build minted (kept with the creation, so its judged pass builds under it).
static MINTED_ID: Mutex<Option<u64>> = Mutex::new(None);
/// The id the judged pass builds under: the creation's own, handed over by `read_pending` (`set_build_id`).
static BUILD_ID: Mutex<Option<u64>> = Mutex::new(None);
/// The nodes the stored graph had when its creation was persisted, by id (`read_pending` hands them over from the kept record; `finish` gives them to the merge).
static CREATION_IDS: Mutex<Option<Vec<u64>>> = Mutex::new(None);

/// The nodes the creation's stored graph had (their ids), for the merge of its judged pass. None: not kept.
pub fn set_creation_ids(ids: Option<Vec<u64>>) {
    if let Ok(mut slot) = CREATION_IDS.lock() {
        *slot = ids;
    }
}

fn creation_ids() -> Vec<u64> {
    CREATION_IDS.lock().ok().and_then(|c| c.clone()).unwrap_or_default()
}

pub fn set_replaying(on: bool) {
    REPLAYING.store(on, Ordering::SeqCst);
}

/// Whether this process is rebuilding a stored graph with the judge on. The live node events are not posted then: the host saw those nodes when they were created.
pub fn replaying() -> bool {
    REPLAYING.load(Ordering::SeqCst)
}

/// The id a graph build runs under (2026-12-19). A creation mints its own (`generated`) and this keeps it for its judged pass; the judged pass builds under the
/// creation's id, so every node id and every path it makes are the creation's own: a path that names the graph (`…/Graph_<id>/…`) is the same in both passes and the
/// stored graph's nodes line up with the rebuilt ones by id. The build's own saves under that id still never touch the stored file, which is named by the container's id.
pub fn build_id(generated: u64) -> u64 {
    if let Some(id) = BUILD_ID.lock().ok().and_then(|b| *b) {
        return id;
    }
    if let Ok(mut minted) = MINTED_ID.lock() {
        *minted = Some(generated);
    }
    generated
}

/// The id the judged pass builds under (the creation's own). None: the build mints its own.
pub fn set_build_id(id: Option<u64>) {
    if let Ok(mut slot) = BUILD_ID.lock() {
        *slot = id;
    }
}

/// What a node says where a model label belongs while its graph has had only the structural pass (never "the model call failed": no call was made).
pub const PENDING_LABEL: &str = "not judged yet (the judged pass of this graph has not run)";

/// The version note of a graph that has had only its structural pass. Worded as history, so it stays true once the judged pass has run: the judged pass adds its own
/// note beside it (the merge keeps both).
pub const STRUCTURAL_NOTE: &str = "Structural pass: no judgement was asked in this pass; the judged pass of this graph was queued";

/// The first id of a node a judged site makes inside its build under a SHADOW id (2026-12-19). The node is part of what HOOK 2 is shown, as it was when such nodes
/// were numbered inside the build; at the end of the build it is numbered after every structural node, and every edge end that named its shadow id follows it. So a
/// judged node never shifts the id of a node the structural build makes, and the judged pass lines its nodes up with the stored graph by id.
pub const SHADOW_BASE: u64 = 1 << 40;

/// The property a STRUCTURAL edge carries when its type is the build's fallback for a type the source did not state (2026-12-19); its value names the judgement
/// that settles it (the judged fill's site). The merge gives such a stored edge the rebuilt edge's type and fields, so the fallback does not stay beside the
/// typed one (`EDGE_TYPE_JUDGED` on the rebuilt edge names the same judgement).
pub const EDGE_TYPE_PENDING: &str = "edge_type_pending";

/// The property the JUDGED pass puts on an edge whose type it judged (not stated by the source): the judgement's site, the value the structural pass put in
/// `EDGE_TYPE_PENDING`. The stored graph then says of this edge that its type was judged.
pub const EDGE_TYPE_JUDGED: &str = "edge_type_judged";

pub fn data_dir() -> String {
    std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `main` hands over the input it was given, so the creation's own action can be kept for its judged pass exactly as it arrived.
pub fn remember_input(raw: &str) {
    if let Ok(mut slot) = RAW_INPUT.lock() {
        if !raw.trim().is_empty() {
            *slot = Some(raw.to_string());
        }
    }
}

/// The `CreateGraph` action this process was entered with, as JSON. It is found wrapped (`{"action": {…}}`), inside the host's envelope
/// (`{"data": {"action": {…}}}`) or bare. None when the input was not a creation, or was not handed over.
pub fn creation_input() -> Option<Value> {
    let raw = RAW_INPUT.lock().ok().and_then(|s| s.clone())?;
    let mut v: Value = serde_json::from_str(&raw).ok()?;
    if v.get("data").map(|d| d.is_object()).unwrap_or(false) {
        v = v["data"].clone();
    }
    if v.get("action").map(|a| a.is_object()).unwrap_or(false) {
        v = v["action"].clone();
    }
    (v.get("type").and_then(Value::as_str) == Some("CreateGraph")).then_some(v)
}

/// Where the judged pass of graph `graph_id` finds what it needs: `<data>/graphs/<file prefix>_pending_<graph id>.json`.
pub fn pending_path(file_prefix: &str, graph_id: u64) -> PathBuf {
    Path::new(&data_dir()).join("graphs").join(format!("{file_prefix}_pending_{graph_id}.json"))
}

/// The file a graph is stored in: `<data>/graphs/<file prefix>_<graph id>.json` (the name each crate's own save and load use).
pub fn graph_path(file_prefix: &str, graph_id: u64) -> PathBuf {
    Path::new(&data_dir()).join("graphs").join(format!("{file_prefix}_{graph_id}.json"))
}

fn write_whole(path: &Path, text: String) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // the temporary name carries this process's id: two processes never write the same temporary file
    let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A structural creation succeeded: keep what its judged pass needs beside the graph — the creation's input as it arrived, and the id the build ran under. A graph
/// whose input is already kept is left as it is. The message of a failure to keep it, or None.
pub fn keep_pending(file_prefix: &str, graph_id: u64, input: &Value) -> Option<String> {
    let path = pending_path(file_prefix, graph_id);
    if path.exists() {
        return None;
    }
    // the id the build minted (`build_id`). One equal to the graph's own id names the stored file itself, so it is not kept: the judged pass then mints its own
    let built_as = MINTED_ID.lock().ok().and_then(|m| *m).filter(|b| *b != graph_id);
    // the nodes the stored graph had when this creation was persisted, read back from the file the persist just wrote. In the merge of the judged pass a rebuilt
    // node whose id one of THESE has, without lining up, is a shift; an id that is not among them came later, and the rebuilt node goes beside it
    let node_ids_at_creation: Vec<u64> = std::fs::read_to_string(graph_path(file_prefix, graph_id))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|g| g.get("nodes").and_then(Value::as_array).map(|ns| ns.iter().filter_map(node_id).collect::<Vec<u64>>()))
        .unwrap_or_default();
    let body = json!({ "modality_file_prefix": file_prefix, "graph_id": graph_id, "kept_at_unix": now_secs(), "built_as": built_as, "node_ids_at_creation": node_ids_at_creation, "input": input });
    write_whole(&path, body.to_string()).err().map(|e| format!("the judged pass of graph {graph_id} cannot be queued ({e})"))
}

/// What a structural creation kept for graph `graph_id`. The error says why nothing is waiting, and a kept input that cannot be read is left where it is. The id the
/// creation built under, when it kept one, becomes the id this process builds under (`build_id`).
pub fn read_pending(file_prefix: &str, graph_id: u64) -> Result<Value, String> {
    let path = pending_path(file_prefix, graph_id);
    let kept: Value = match std::fs::read_to_string(&path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("the kept creation of graph {graph_id} ({}) does not read back: {e}; it is left where it is", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("nothing is waiting for graph {graph_id}: its creation ran with the judge, or its judged pass already ran"))
        }
        Err(e) => return Err(format!("the kept creation of graph {graph_id} cannot be read ({}): {e}", path.display())),
    };
    set_build_id(kept.get("built_as").and_then(Value::as_u64).filter(|b| *b != graph_id));
    set_creation_ids(kept.get("node_ids_at_creation").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()));
    Ok(kept)
}

/// The judged pass ran: the kept input leaves. A file that is already gone is not an error.
pub fn drop_pending(file_prefix: &str, graph_id: u64) -> Result<(), String> {
    let path = pending_path(file_prefix, graph_id);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("the kept creation of graph {graph_id} could not be removed ({}): {e}", path.display())),
    }
}

/// Called by a crate after its structural `CreateGraph` returned. When the creation did not run the judge and succeeded, its input is kept beside the graph.
/// What it could not do is said here (and returned), never dropped: a creation that was not entered through `main` has no input to keep.
pub fn after_creation(file_prefix: &str, success: bool, graph_id: Option<u64>, judge: bool) -> Option<String> {
    if judge || !success {
        return None;
    }
    let Some(graph_id) = graph_id else {
        eprintln!("graph_enrich ({file_prefix}): the graph was created without an id, so its judged pass cannot be queued; it stays owed");
        return Some(format!("{file_prefix}: the graph was created without an id, so its judged pass cannot be queued"));
    };
    let Some(input) = creation_input() else {
        eprintln!("graph_enrich ({file_prefix}): graph {graph_id} was built without the judge and its input was not handed over (the creation did not enter through main), so its judged pass is not queued");
        return Some(format!("{file_prefix}: the judged pass of graph {graph_id} is not queued: the creation's input was not handed over"));
    };
    if let Some(e) = keep_pending(file_prefix, graph_id, &input) {
        eprintln!("graph_enrich ({e}); the judged pass stays owed");
        return Some(e);
    }
    None
}

fn node_id(v: &Value) -> Option<u64> {
    v.get("node_id").or_else(|| v.get("id")).and_then(Value::as_u64)
}

/// Writes a node's id under the key the node uses for it (`node_id`, else `id`).
fn set_node_id(n: &mut Value, id: u64) {
    if let Some(o) = n.as_object_mut() {
        if o.contains_key("node_id") || !o.contains_key("id") {
            o.insert("node_id".to_string(), json!(id));
        } else {
            o.insert("id".to_string(), json!(id));
        }
    }
}

fn edge_id_of(v: &Value) -> Option<u64> {
    v.get("edge_id").or_else(|| v.get("id")).and_then(Value::as_u64)
}

/// An edge's identity: its two ends and its type (the three field-name pairs the graph schemas use).
fn edge_key(e: &Value) -> String {
    let end = |names: &[&str]| names.iter().find_map(|n| e.get(*n)).cloned().unwrap_or(Value::Null);
    serde_json::to_string(&(end(&["from_node", "from", "source"]), end(&["to_node", "to", "target"]), e.get("edge_type").or_else(|| e.get("type")).cloned().unwrap_or(Value::Null)))
        .unwrap_or_default()
}

/// An edge's two ends, under the field-name pairs the graph schemas use.
fn edge_ends(e: &Value) -> (Value, Value) {
    let end = |names: &[&str]| names.iter().find_map(|n| e.get(*n)).cloned().unwrap_or(Value::Null);
    (end(&["from_node", "from", "source"]), end(&["to_node", "to", "target"]))
}

/// Whether an edge's type waits for a judgement (`properties[EDGE_TYPE_PENDING]`).
fn type_waits(e: &Value) -> bool {
    e.get("properties").and_then(|p| p.get(EDGE_TYPE_PENDING)).map_or(false, |v| !v.is_null())
}

/// The judgement that gave an edge its type (`properties[EDGE_TYPE_JUDGED]`), when the edge states one.
fn type_judged_by(e: &Value) -> Option<String> {
    e.get("properties").and_then(|p| p.get(EDGE_TYPE_JUDGED)).and_then(Value::as_str).map(String::from)
}

/// Writes every field `from` states into `into`; fields only `into` has stay. False when either is not an object.
fn overlay(into: &mut Value, from: &Value) -> bool {
    match (into.as_object_mut(), from.as_object()) {
        (Some(a), Some(b)) => {
            for (k, v) in b {
                a.insert(k.clone(), v.clone());
            }
            true
        }
        _ => false,
    }
}

/// Every keyword of a graph's nodes, sorted, each once.
pub fn keywords_of(graph: &Value) -> Vec<String> {
    let mut k: Vec<String> = graph
        .get("nodes")
        .and_then(Value::as_array)
        .map(|ns| {
            ns.iter()
                .filter_map(|n| n.get("keywords"))
                .filter_map(Value::as_array)
                .flat_map(|a| a.iter().filter_map(Value::as_str).map(String::from))
                .collect()
        })
        .unwrap_or_default();
    k.sort();
    k.dedup();
    k
}

/// The rebuilt graph, merged into the stored one (the rules are in the module doc). `at_creation`: the ids of the nodes the stored graph had when its creation
/// was persisted (empty when the creation kept none: an id is then never read as "came later"). The stored graph is changed only when nothing shifted. The
/// report counts what was added and filled, what was left out because it was removed since the creation, and which edges were not added.
pub fn merge_into_stored(stored: &mut Value, rebuilt: &Value, at_creation: &[u64]) -> Result<Value, String> {
    let (Some(s), Some(r)) = (stored.as_object_mut(), rebuilt.as_object()) else {
        return Err("the stored graph and the rebuilt graph must both be objects".into());
    };
    let s_nodes: Vec<Value> = s.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let r_nodes: Vec<Value> = r.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let s_edges: Vec<Value> = s.get("edges").and_then(Value::as_array).cloned().unwrap_or_default();
    let r_edges: Vec<Value> = r.get("edges").and_then(Value::as_array).cloned().unwrap_or_default();
    for key in ["nodes", "edges"] {
        if !s.get(key).map(Value::is_array).unwrap_or(false) {
            s.insert(key.to_string(), Value::Array(Vec::new()));
        }
    }

    // 0. every rebuilt node is paired with ONE stored node, or is new. It is paired by its id when the two line up (same type and same path), else by its
    //    identity (same type and same path under another id). A node without a path can only be paired by its id. A rebuilt node whose id the stored graph
    //    has, without lining up, is a SHIFT when that id was there at the creation (`node_ids_at_creation`) or when the creation kept no ids: nothing is
    //    written. When the stored node at that id came after the creation (a cross-modal link, an entry concept), the rebuilt node is new and goes beside
    //    it. A node of the creation that the stored graph no longer has was removed since, and is not brought back.
    let Some(st) = s.get_mut("nodes").and_then(Value::as_array_mut) else {
        return Err("the stored graph's nodes are not a list".into());
    };
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut fresh: Vec<usize> = Vec::new();
    let mut paired: Vec<usize> = Vec::new();
    let mut nodes_removed_since = 0usize;
    for (ri, rn) in r_nodes.iter().enumerate() {
        let Some(rid) = node_id(rn) else {
            fresh.push(ri);
            continue;
        };
        let null = Value::Null;
        let path = rn.get("materialized_path").unwrap_or(&null);
        let has_path = !path.is_null();
        let free = |p: usize| !paired.contains(&p);
        let same_type = |sn: &Value| sn.get("node_type").unwrap_or(&Value::Null) == rn.get("node_type").unwrap_or(&Value::Null);
        let same_path = |sn: &Value| sn.get("materialized_path").unwrap_or(&Value::Null) == path;
        let by_id = st.iter().position(|sn| node_id(sn) == Some(rid));
        let by_identity = if has_path { st.iter().position(|sn| same_type(sn) && same_path(sn)) } else { None };
        let pair = match (by_id, by_identity) {
            (Some(p), _) if free(p) && same_type(&st[p]) && same_path(&st[p]) => Some(p),
            (_, Some(q)) if free(q) => Some(q),
            (Some(p), None) if !has_path && free(p) && same_type(&st[p]) => Some(p),
            (Some(p), None) => {
                if at_creation.contains(&rid) || at_creation.is_empty() {
                    return Err(format!(
                        "node {rid} of the graph built with the judge does not line up with node {rid} of the stored graph (type {:?} at {:?} against type {:?} at {:?}): the node ids shifted, so nothing was written and the stored graph is as it was",
                        rn.get("node_type"), rn.get("materialized_path"), st[p].get("node_type"), st[p].get("materialized_path")
                    ));
                }
                None
            }
            (None, None) if at_creation.contains(&rid) => {
                nodes_removed_since += 1;
                continue;
            }
            _ => None,
        };
        match pair {
            Some(p) => {
                paired.push(p);
                pairs.push((ri, p));
            }
            None => fresh.push(ri),
        }
    }

    // 1. fills: every field the rebuilt node states goes into its stored node
    let mut nodes_updated = 0usize;
    for (ri, si) in &pairs {
        let rn = &r_nodes[*ri];
        let sn = &mut st[*si];
        // observed use is never written back down: a stored hotness that is greater than the rebuilt one's stays (the rebuilt node starts from
        // what the build computes; the stored one may have been used since its creation)
        let stored_hotness = sn.get("hotness_score").and_then(Value::as_f64);
        let rebuilt_hotness = rn.get("hotness_score").and_then(Value::as_f64);
        if overlay(sn, rn) {
            nodes_updated += 1;
        }
        if let (Some(used_since), Some(built)) = (stored_hotness, rebuilt_hotness) {
            if used_since > built {
                sn["hotness_score"] = json!(used_since);
            }
        }
    }

    // 2. new nodes: added, with a free id when theirs is taken. `id_map` carries every rebuilt id that now names another id
    let mut nodes_added = 0usize;
    let mut id_map: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
    for (ri, si) in &pairs {
        if let (Some(built), Some(kept)) = (node_id(&r_nodes[*ri]), node_id(&st[*si])) {
            if built != kept {
                id_map.insert(built, kept);
            }
        }
    }
    let mut used: Vec<u64> = st.iter().filter_map(node_id).collect();
    for ri in &fresh {
        let mut n = r_nodes[*ri].clone();
        let old = node_id(&n);
        let mut id = old.unwrap_or(0);
        while used.contains(&id) {
            id += 1;
        }
        used.push(id);
        set_node_id(&mut n, id);
        if let Some(old) = old {
            if old != id {
                id_map.insert(old, id);
            }
        }
        st.push(n);
        nodes_added += 1;
    }
    let stored_node_ids: Vec<u64> = st.iter().filter_map(node_id).collect();

    // 3. edges: their ends follow the pairing (a rebuilt node may have been lined up with, or given, another id). An edge with an end on a node the stored
    //    graph no longer has is not added. A stored edge keeps its own id.
    let mut edges_added = 0usize;
    let mut edges_updated = 0usize;
    let mut edges_retyped = 0usize;
    let mut edges_type_left_pending = 0usize;
    let mut edges_not_added = 0usize;
    if let Some(list) = s.get_mut("edges").and_then(Value::as_array_mut) {
        const ENDS: [&str; 6] = ["from_node", "from", "source", "to_node", "to", "target"];
        // 3a. the rebuilt edges, their ends mapped
        let mut rebuilt: Vec<Value> = Vec::new();
        for re in &r_edges {
            let mut re = re.clone();
            if let Some(o) = re.as_object_mut() {
                for name in ENDS {
                    if let Some(v) = o.get(name).cloned() {
                        let mapped = v.as_u64().and_then(|id| id_map.get(&id).copied()).map(Value::from).unwrap_or_else(|| v.clone());
                        o.insert(name.to_string(), mapped);
                    }
                }
            }
            if ENDS.iter().any(|name| re.get(*name).and_then(Value::as_u64).map_or(false, |id| !stored_node_ids.contains(&id))) {
                edges_not_added += 1;
                continue;
            }
            rebuilt.push(re);
        }
        let stored_ids: Vec<Option<u64>> = list.iter().map(edge_id_of).collect();
        let rebuilt_ids: Vec<Option<u64>> = rebuilt.iter().map(edge_id_of).collect();
        let mut taken = vec![false; list.len()];
        let mut placed = vec![false; rebuilt.len()];
        // 3b. an edge both graphs have (the same two ends and the same type) takes the rebuilt edge's fields and keeps its own id. A stored edge whose type
        //     waits for a judgement is taken here only when no stored edge that waits for nothing has that key: it is left for 3c. Among the stored edges
        //     with the key, one with the rebuilt edge's own id comes first.
        for (ri, re) in rebuilt.iter().enumerate() {
            let key = edge_key(re);
            let with_key: Vec<usize> = (0..list.len()).filter(|&si| !taken[si] && edge_key(&list[si]) == key).collect();
            let own_id = rebuilt_ids[ri];
            let same_id = |si: &usize| own_id.is_some() && stored_ids[*si] == own_id;
            let pick = with_key.iter().copied().filter(|si| !type_waits(&list[*si])).find(|si| same_id(si))
                .or_else(|| with_key.iter().copied().find(|si| !type_waits(&list[*si])))
                .or_else(|| with_key.iter().copied().find(|si| same_id(si)))
                .or_else(|| with_key.first().copied());
            let Some(si) = pick else { continue };
            taken[si] = true;
            placed[ri] = true;
            let own_id = stored_ids[si];
            let mut fields = rebuilt[ri].clone();
            if let Some(o) = fields.as_object_mut() {
                o.remove("edge_id");
                o.remove("id");
            }
            if overlay(&mut list[si], &fields) {
                edges_updated += 1;
            }
            // a stored edge that waited no longer waits: this is the edge as the build made it with the judge on
            if let Some(Value::Object(p)) = list[si].get_mut("properties") {
                p.remove(EDGE_TYPE_PENDING);
            }
            // the rebuilt edge's other id fields never replace the stored edge's own id
            if let (Some(id), true) = (own_id, list[si].get("edge_id").is_some()) {
                list[si]["edge_id"] = json!(id);
            }
        }
        // 3c. a stored edge whose type waits for a judgement takes the rebuilt edge of the same two ends whose type names the same judgement: its type and
        //     its fields, under its own id. One that no such rebuilt edge settles keeps its marker and is counted; a typed rebuilt edge that names no
        //     judgement is left for 3d (it is added, never taken as the settled one).
        for si in 0..list.len() {
            if taken[si] || !type_waits(&list[si]) {
                continue;
            }
            let waiting_for: Option<String> = list[si]["properties"][EDGE_TYPE_PENDING].as_str().map(String::from);
            let ends = edge_ends(&list[si]);
            let settles = |ri: usize| {
                !placed[ri] && edge_ends(&rebuilt[ri]) == ends
                    && type_judged_by(&rebuilt[ri]).map_or(false, |site| waiting_for.as_deref().map_or(true, |w| site == w))
            };
            let candidates: Vec<usize> = (0..rebuilt.len()).filter(|&ri| settles(ri)).collect();
            let own = stored_ids[si];
            let pick = candidates.iter().copied().find(|&ri| own.is_some() && rebuilt_ids[ri] == own).or_else(|| candidates.first().copied());
            let Some(ri) = pick else {
                edges_type_left_pending += 1;
                continue;
            };
            taken[si] = true;
            placed[ri] = true;
            let mut fields = rebuilt[ri].clone();
            if let Some(o) = fields.as_object_mut() {
                o.remove("edge_id");
                o.remove("id");
            }
            let se = &mut list[si];
            // the fallback type goes, under whichever key the stored edge names it
            if let Some(o) = se.as_object_mut() {
                o.remove("edge_type");
                o.remove("type");
            }
            overlay(se, &fields);
            if let (Some(id), true) = (own, se.get("edge_id").is_some()) {
                se["edge_id"] = json!(id);
            }
            edges_retyped += 1;
        }
        // 3d. every rebuilt edge left is new: added with a free id
        let mut used: Vec<u64> = list.iter().filter_map(edge_id_of).collect();
        for (ri, re) in rebuilt.iter().enumerate() {
            if placed[ri] {
                continue;
            }
            let mut e = re.clone();
            let mut id = edge_id_of(&e).unwrap_or(0);
            while used.contains(&id) {
                id += 1;
            }
            used.push(id);
            if let Some(o) = e.as_object_mut() {
                o.insert("edge_id".to_string(), json!(id));
            }
            list.push(e);
            edges_added += 1;
        }
    }

    // 4. every other field of the graph
    for (k, rv) in r {
        if k == "nodes" || k == "edges" {
            continue;
        }
        match s.get_mut(k) {
            Some(Value::Array(sa)) => {
                if let Value::Array(ra) = rv {
                    for item in ra {
                        if !sa.contains(item) {
                            sa.push(item.clone());
                        }
                    }
                }
            }
            Some(sv) if k == "updated_at" => {
                let later = match (rv.as_str(), sv.as_str()) {
                    (Some(a), Some(b)) => a > b,
                    _ => true,
                };
                if later {
                    *sv = rv.clone();
                }
            }
            Some(sv) => *sv = rv.clone(),
            None => {
                s.insert(k.clone(), rv.clone());
            }
        }
    }

    Ok(json!({
        "stored_nodes_before": s_nodes.len(), "stored_edges_before": s_edges.len(),
        "rebuilt_nodes": r_nodes.len(), "rebuilt_edges": r_edges.len(),
        "nodes_added": nodes_added, "nodes_filled": nodes_updated, "nodes_removed_since": nodes_removed_since,
        "edges_added": edges_added, "edges_filled": edges_updated, "edges_retyped": edges_retyped, "edges_type_left_pending": edges_type_left_pending, "edges_not_added": edges_not_added,
    }))
}

/// The container keeps its id; its keywords take the merged graph's (the container's other context is read back and sent unchanged). The read and the write are the
/// host's own (`GetContainer`, then `UpdateContainer` with the whole context), the pattern of its `AddRelationship`.
async fn refresh_keywords<F, Fut>(zsei: F, container_id: u64, keywords: &[String]) -> Result<(), String>
where
    F: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    let got = zsei(json!({ "GetContainer": { "container_id": container_id } })).await?;
    let mut context = got
        .get("Container")
        .and_then(|c| c.get("local_state"))
        .and_then(|l| l.get("context"))
        .cloned()
        .filter(|c| c.is_object())
        .ok_or_else(|| "the graph's container could not be read back, so its keywords stay as they were".to_string())?;
    let mut all: Vec<String> = context
        .get("keywords")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    for k in keywords {
        if !all.contains(k) {
            all.push(k.clone());
        }
    }
    all.sort();
    all.dedup();
    context["keywords"] = json!(all);
    zsei(json!({ "UpdateContainer": { "container_id": container_id, "updates": { "metadata": null, "context": context, "storage": null, "hints": null } } })).await?;
    Ok(())
}

fn record(file_prefix: &str, report: &Value) {
    use std::io::Write;
    let dir = Path::new(&data_dir()).join("model_calls");
    let row = json!({ "ts_unix": now_secs(), "graph_file_prefix": file_prefix, "report": report });
    let written = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(dir.join("graph_enrichment.jsonl")))
        .and_then(|mut f| writeln!(f, "{row}"));
    if let Err(e) = written {
        eprintln!("graph_enrich: the judged pass of graph {} was written but its record could not be: {e}", report["graph_id"]);
    }
}

/// The judged pass of one graph, written. `rebuilt` is the graph the crate built with the judge on, under its provisional id `built_as`. The stored graph is read
/// now, the rebuilt one is merged into it, the result is written under `graph_id` (through a temporary file), the container's keywords follow, and the
/// provisional file the build wrote is removed. A failure before the write leaves the stored graph exactly as it was. `zsei` is the crate's own store query.
pub async fn finish<F, Fut>(file_prefix: &str, graph_id: u64, built_as: u64, rebuilt: &Value, zsei: F) -> Result<Value, String>
where
    F: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    let provisional = if built_as == graph_id { None } else { Some(graph_path(file_prefix, built_as)) };
    finish_at(&graph_path(file_prefix, graph_id), graph_id, provisional, rebuilt, zsei).await
}

/// `finish` for a graph whose file is not named by the id the host knows (a crate that stores the file under the id its build minted and reports the container's id):
/// `path` is the stored file, `container_id` the id the host queued, `provisional` the file the build wrote and that can go once the pass is written (None when it wrote none).
pub async fn finish_at<F, Fut>(path: &Path, container_id: u64, provisional: Option<PathBuf>, rebuilt: &Value, zsei: F) -> Result<Value, String>
where
    F: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    finish_stored(path, container_id, provisional, rebuilt, None, zsei).await
}

/// `finish_at` for a crate whose stored graph is not the common case (2026-12-19, for 3D): the container whose keywords follow is the one the stored graph names
/// (`zsei_container_id`), else `container_id`; and `keywords` is the crate's own rule for them (None: every keyword of every node, `keywords_of`).
pub async fn finish_stored<F, Fut>(path: &Path, container_id: u64, provisional: Option<PathBuf>, rebuilt: &Value, keywords: Option<fn(&Value) -> Vec<String>>, zsei: F) -> Result<Value, String>
where
    F: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    let graph_id = container_id;
    let text = std::fs::read_to_string(path).map_err(|e| format!("the stored graph {graph_id} cannot be read ({}): {e}; the judged pass is NOT written", path.display()))?;
    let mut stored: Value = serde_json::from_str(&text).map_err(|e| format!("the stored graph {graph_id} ({}) does not match the graph schema: {e}; the judged pass is NOT written", path.display()))?;
    let container = stored.get("zsei_container_id").and_then(Value::as_u64).unwrap_or(container_id);
    let mut rebuilt = rebuilt.clone();
    if let Some(o) = rebuilt.as_object_mut() {
        o.insert("graph_id".to_string(), json!(graph_id));
    }
    let mut report = merge_into_stored(&mut stored, &rebuilt, &creation_ids())?;
    write_whole(path, serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?)?;
    if let Some(provisional) = provisional {
        let _ = std::fs::remove_file(provisional);
    }
    let keywords = match keywords { Some(rule) => rule(&stored), None => keywords_of(&stored) };
    match refresh_keywords(zsei, container, &keywords).await {
        Ok(()) => report["container_keywords"] = json!(true),
        Err(e) => {
            eprintln!("graph_enrich ({graph_id}): the graph was written; {e}");
            report["container_keywords"] = json!(false);
            report["container_keywords_note"] = json!(e);
        }
    }
    report["graph_id"] = json!(graph_id);
    if container != container_id {
        report["container_id"] = json!(container);
    }
    record(&path.display().to_string(), &report);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kept input, the build id and the data directory are process-wide: the tests that touch them take turns.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn node(id: u64, kind: &str, content: &str) -> Value {
        json!({ "node_id": id, "node_type": kind, "content": content, "materialized_path": format!("/Graph_9/{kind}/{id}"), "keywords": ["k".into()] })
    }
    fn edge(id: u64, from: u64, to: u64, kind: &str) -> Value {
        json!({ "edge_id": id, "from_node": from, "to_node": to, "edge_type": kind, "weight": 1.0 })
    }
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oz-graph-enrich-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &dir);
        dir
    }

    #[test]
    fn a_judged_node_and_a_judged_edge_are_added_and_what_others_added_stays() {
        // the stored graph: two structural nodes, plus a node and an edge a cross-modal link added after creation
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b"), node(900, "CrossModalLink", "to graph 4")], "edges": [edge(1, 1, 2, "Contains"), edge(50, 1, 900, "LinksTo")], "state": "Created", "updated_at": "2026-12-18T10:00:00Z" });
        // the judged build: the same two nodes, a judged relation edge between them (its id lands on one the stored graph uses), and a judged node
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b"), node(3, "JudgedConcept", "c")], "edges": [edge(50, 1, 2, "ScanCoverage"), edge(51, 1, 2, "Contains")], "state": "Finalized", "updated_at": "2026-12-18T10:05:00Z" });
        let report = merge_into_stored(&mut stored, &rebuilt, &[]).unwrap();
        let ids: Vec<u64> = stored["nodes"].as_array().unwrap().iter().map(|n| n["node_id"].as_u64().unwrap()).collect();
        assert_eq!(ids, vec![1, 2, 900, 3], "the other action's node stays, the judged node is added");
        let edges = stored["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 3, "{edges}");
        assert_eq!(edges[0], edge(1, 1, 2, "Contains"), "a stored edge keeps its own id and is not duplicated");
        assert_eq!(edges[1], edge(50, 1, 900, "LinksTo"), "the other action's edge stays");
        let judged = &edges[2];
        assert_eq!((judged["from_node"].as_u64(), judged["to_node"].as_u64(), judged["edge_type"].as_str()), (Some(1), Some(2), Some("ScanCoverage")));
        assert_ne!(judged["edge_id"].as_u64(), Some(50), "the judged edge does not take the id another edge uses");
        assert_eq!((report["nodes_added"].as_u64(), report["edges_added"].as_u64()), (Some(1), Some(1)));
        assert_eq!(stored["state"], "Finalized", "the final state of a judged creation");
        assert_eq!(stored["updated_at"], "2026-12-18T10:05:00Z", "the later time");
        assert_eq!(stored["graph_id"], 9, "the stored graph keeps its id");
    }

    #[test]
    fn a_judged_fill_reaches_the_stored_node_and_its_own_fields_stay() {
        let mut stored = json!({ "graph_id": 9, "nodes": [json!({ "node_id": 4, "node_type": "Plane", "content": "plane of Unknown type", "materialized_path": "/Graph_9/Plane/4", "added_by_a_hook": true })], "edges": [] });
        let rebuilt = json!({ "graph_id": 77, "nodes": [json!({ "node_id": 4, "node_type": "Plane", "content": "plane of Wall type", "materialized_path": "/Graph_9/Plane/4", "keywords": ["wall"] })], "edges": [] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[]).unwrap();
        assert_eq!(stored["nodes"][0]["content"], "plane of Wall type");
        assert_eq!(stored["nodes"][0]["keywords"], json!(["wall"]));
        assert_eq!(stored["nodes"][0]["added_by_a_hook"], true, "a field only the stored node had stays");
        assert_eq!(report["nodes_filled"], 1);
    }

    #[test]
    fn when_the_node_ids_do_not_line_up_nothing_is_written() {
        let original = json!({ "graph_id": 9, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b")], "edges": [edge(1, 1, 2, "Contains")] });
        let mut stored = original.clone();
        // the judged build inserted a node in the middle: its node 2 is what the stored graph calls node 1's neighbour
        let shifted = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "JudgedConcept", "inserted"), node(3, "Cluster", "b")], "edges": [] });
        let err = merge_into_stored(&mut stored, &shifted, &[]).unwrap_err();
        assert!(err.contains("does not line up"), "{err}");
        assert_eq!(stored, original, "the stored graph is exactly as it was");
    }

    #[test]
    fn lists_are_united_and_a_field_only_the_rebuilt_graph_has_is_taken() {
        let mut stored = json!({ "graph_id": 9, "nodes": [], "edges": [], "zero_shot_rejected": ["x"], "notes": ["kept"] });
        let rebuilt = json!({ "graph_id": 77, "nodes": [], "edges": [], "zero_shot_rejected": ["x", "y"], "judged_records": ["r"] });
        merge_into_stored(&mut stored, &rebuilt, &[]).unwrap();
        assert_eq!(stored["zero_shot_rejected"], json!(["x", "y"]), "each item once");
        assert_eq!(stored["notes"], json!(["kept"]), "a list only the stored graph has stays");
        assert_eq!(stored["judged_records"], json!(["r"]));
    }

    #[test]
    fn the_creation_input_is_found_wrapped_in_an_envelope_or_bare() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        remember_input(r#"{"data": {"action": {"type": "CreateGraph", "project_id": 3}}}"#);
        assert_eq!(creation_input().unwrap()["project_id"], 3);
        remember_input(r#"{"action": {"type": "Analyze", "text": "x"}}"#);
        assert!(creation_input().is_none());
        remember_input(r#"{"type": "CreateGraph", "analysis": {"a": 1}, "judge": false}"#);
        assert_eq!(creation_input().unwrap()["judge"], false);
        remember_input("not json");
        assert!(creation_input().is_none());
    }

    #[test]
    fn a_kept_creation_is_read_back_and_dropped_and_nothing_is_kept_for_a_judged_or_failed_creation() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("pending");
        assert!(after_creation("depth", true, Some(5), true).is_none(), "a judged creation owes nothing");
        assert!(after_creation("depth", false, Some(5), false).is_none(), "a failed creation owes nothing");
        assert!(keep_pending("depth", 5, &json!({ "type": "CreateGraph", "project_id": 3 })).is_none());
        let kept = read_pending("depth", 5).unwrap();
        assert_eq!(kept["input"]["project_id"], 3);
        assert_eq!(kept["graph_id"], 5);
        assert!(read_pending("depth", 6).unwrap_err().contains("nothing is waiting"));
        drop_pending("depth", 5).unwrap();
        drop_pending("depth", 5).unwrap();
        assert!(!pending_path("depth", 5).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finish_writes_the_merged_graph_under_the_same_id_and_removes_the_provisional_file() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("finish");
        let stored_path = graph_path("depth", 5);
        std::fs::create_dir_all(stored_path.parent().unwrap()).unwrap();
        std::fs::write(&stored_path, json!({ "graph_id": 5, "nodes": [node(1, "ScanPos", "a")], "edges": [], "updated_at": "1" }).to_string()).unwrap();
        let provisional = graph_path("depth", 77);
        std::fs::write(&provisional, "{}").unwrap();
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b")], "edges": [edge(1, 1, 2, "Contains")], "updated_at": "2" });
        let zsei = |q: Value| async move {
            if q.get("GetContainer").is_some() {
                Ok(json!({ "Container": { "local_state": { "context": { "keywords": ["depth"], "topics": ["depth"] } } } }))
            } else {
                Ok(json!({ "Success": true }))
            }
        };
        let report = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(finish("depth", 5, 77, &rebuilt, zsei)).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&stored_path).unwrap()).unwrap();
        assert_eq!(written["graph_id"], 5);
        assert_eq!(written["nodes"].as_array().unwrap().len(), 2);
        assert_eq!(written["edges"].as_array().unwrap().len(), 1);
        assert!(!provisional.exists(), "the build's provisional file is removed");
        assert_eq!(report["nodes_added"], 1);
        assert_eq!(report["container_keywords"], true);
        assert_eq!(keywords_of(&written), vec!["k".to_string()]);
        let rows = std::fs::read_to_string(dir.join("model_calls").join("graph_enrichment.jsonl")).unwrap();
        assert!(rows.contains("\"graph_id\":5"), "{rows}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finish_stored_follows_the_container_the_stored_graph_names_and_the_crate_s_own_keyword_rule() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("finish-stored");
        let stored_path = graph_path("3d_graph", 9);
        std::fs::create_dir_all(stored_path.parent().unwrap()).unwrap();
        // a stored file of the kind 3D writes: its own container id beside the graph, which is not the id the host knows the graph by
        std::fs::write(&stored_path, json!({ "graph_id": 9, "zsei_container_id": 4101, "registered_project_id": 3, "nodes": [
            json!({ "node_id": 1, "node_type": "Object", "materialized_path": "/Graph_9/Object/1", "content": "chair", "keywords": ["object", "chair"] }),
            json!({ "node_id": 2, "node_type": "Mesh", "materialized_path": "/Graph_9/Mesh/1", "content": "cube", "keywords": ["mesh", "cube"] })
        ], "edges": [] }).to_string()).unwrap();
        let rebuilt = json!({ "graph_id": 9, "nodes": [json!({ "node_id": 1, "node_type": "Object", "materialized_path": "/Graph_9/Object/1", "content": "chair (a seat)", "keywords": ["object", "chair"] })], "edges": [] });
        type Seen = (String, u64, Option<Vec<String>>);
        let asked: std::sync::Arc<std::sync::Mutex<Vec<Seen>>> = Default::default();
        let seen = asked.clone();
        let zsei = move |q: Value| {
            let seen = seen.clone();
            async move {
                if let Some(c) = q.get("GetContainer").and_then(|g| g.get("container_id")).and_then(Value::as_u64) {
                    seen.lock().unwrap_or_else(|e| e.into_inner()).push(("get".into(), c, None));
                    Ok(json!({ "Container": { "local_state": { "context": { "keywords": ["object"], "topics": ["3d"] } } } }))
                } else if let Some(u) = q.get("UpdateContainer") {
                    let keywords = u["updates"]["context"]["keywords"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect());
                    seen.lock().unwrap_or_else(|e| e.into_inner()).push(("update".into(), u["container_id"].as_u64().unwrap_or(0), keywords));
                    Ok(json!({ "Success": true }))
                } else {
                    Ok(json!({ "Success": true }))
                }
            }
        };
        // the crate's own rule (persist_zsei): the first keyword of each Object node
        let first_of_objects = |g: &Value| g["nodes"].as_array().unwrap().iter().filter(|n| n["node_type"] == "Object").filter_map(|n| n["keywords"][0].as_str().map(String::from)).collect::<Vec<String>>();
        let report = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(finish_stored(&stored_path, 9, None, &rebuilt, Some(first_of_objects), zsei)).unwrap();
        let seen = asked.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(seen[0], ("get".into(), 4101, None), "the container the stored graph names, not the id the host knows the graph by");
        assert_eq!(seen[1], ("update".into(), 4101, Some(vec!["object".to_string()])), "by the crate's own rule: no mesh keyword is added");
        assert_eq!(report["container_id"], 4101);
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&stored_path).unwrap()).unwrap();
        assert_eq!(written["zsei_container_id"], 4101, "the keys only the stored file had stay");
        assert_eq!(written["registered_project_id"], 3);
        assert_eq!(written["nodes"][0]["content"], "chair (a seat)", "the fill reached the stored node");
        assert_eq!(written["nodes"].as_array().unwrap().len(), 2, "a node the rebuild does not make is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_judged_pass_builds_under_the_creation_s_own_id() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("build-id");
        set_build_id(None);
        assert_eq!(build_id(77), 77, "a creation builds under the id it minted");
        assert!(keep_pending("depth", 5, &json!({ "type": "CreateGraph", "project_id": 3 })).is_none());
        let kept = read_pending("depth", 5).unwrap();
        assert_eq!(kept["built_as"], 77, "the creation's build id is kept with its input");
        assert_eq!(build_id(999), 77, "the judged pass builds under the creation's id, whatever it mints");
        set_build_id(None);
        assert_eq!(build_id(999), 999, "a build that was handed no id mints its own");
        // an id equal to the graph's own names the stored file itself: it is not kept and not handed over
        assert_eq!(build_id(6), 6);
        let _ = keep_pending("depth", 6, &json!({ "type": "CreateGraph", "project_id": 3 }));
        let kept = read_pending("depth", 6).unwrap();
        assert!(kept["built_as"].is_null(), "{kept}");
        assert_eq!(build_id(1000), 1000, "the judged pass of that graph mints its own id");
        set_build_id(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_that_names_the_graph_lines_up_only_under_the_creation_s_own_id() {
        let class = |path: &str| json!({ "node_id": 2, "node_type": "Class", "content": "Class A", "materialized_path": path });
        let mut stored = json!({ "graph_id": 9, "nodes": [class("/Modalities/X/Project_1/Graph_7734/Class/A")], "edges": [] });
        let under_the_creation_s_id = json!({ "graph_id": 9, "nodes": [json!({ "node_id": 2, "node_type": "Class", "content": "Class A (judged)", "materialized_path": "/Modalities/X/Project_1/Graph_7734/Class/A" })], "edges": [] });
        merge_into_stored(&mut stored, &under_the_creation_s_id, &[]).unwrap();
        assert_eq!(stored["nodes"][0]["content"], "Class A (judged)");
        let mut stored = json!({ "graph_id": 9, "nodes": [class("/Modalities/X/Project_1/Graph_7734/Class/A")], "edges": [] });
        let under_a_new_id = json!({ "graph_id": 9, "nodes": [json!({ "node_id": 2, "node_type": "Class", "content": "Class A (judged)", "materialized_path": "/Modalities/X/Project_1/Graph_9911/Class/A" })], "edges": [] });
        let err = merge_into_stored(&mut stored, &under_a_new_id, &[]).unwrap_err();
        assert!(err.contains("does not line up"), "{err}");
        assert_eq!(stored["nodes"][0]["content"], "Class A", "nothing was written");
    }

    #[test]
    fn a_stored_hotness_is_never_written_back_down() {
        let plane = |hotness: f64, judged: bool| json!({ "node_id": 4, "node_type": "Plane", "content": "plane", "materialized_path": "/Graph_9/Plane/4", "hotness_score": hotness, "keywords": if judged { vec!["wall".to_string()] } else { vec![] } });
        let mut stored = json!({ "graph_id": 9, "nodes": [plane(0.8, false)], "edges": [] });
        merge_into_stored(&mut stored, &json!({ "graph_id": 77, "nodes": [plane(0.0, true)], "edges": [] }), &[]).unwrap();
        assert_eq!(stored["nodes"][0]["hotness_score"], 0.8, "observed use stays");
        assert_eq!(stored["nodes"][0]["keywords"], json!(["wall"]), "and the judged fill is written");
        let mut stored = json!({ "graph_id": 9, "nodes": [plane(0.2, false)], "edges": [] });
        merge_into_stored(&mut stored, &json!({ "graph_id": 77, "nodes": [plane(0.9, true)], "edges": [] }), &[]).unwrap();
        assert_eq!(stored["nodes"][0]["hotness_score"], 0.9, "the greater of the two");
    }

    #[test]
    fn a_judged_node_whose_id_a_node_added_since_has_taken_goes_beside_it() {
        // the creation stored nodes 1 and 2; a cross-modal link added node 3 since; the judged build numbers its own new node 3 as well
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b"), node(3, "CrossModalLink", "to graph 4")], "edges": [edge(1, 1, 2, "Contains")] });
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b"), node(3, "Species", "whale")], "edges": [edge(1, 1, 2, "Contains"), edge(2, 2, 3, "SpeciesSignature")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 2]).unwrap();
        let ids: Vec<u64> = stored["nodes"].as_array().unwrap().iter().map(|n| n["node_id"].as_u64().unwrap()).collect();
        assert_eq!(ids, vec![1, 2, 3, 4], "the judged node is added with a free id; the node added since stays");
        assert_eq!(stored["nodes"][2]["node_type"], "CrossModalLink", "nothing is written into the node added since");
        assert_eq!(stored["nodes"][3]["node_type"], "Species");
        let edges = stored["edges"].as_array().unwrap();
        let signature = edges.iter().find(|e| e["edge_type"] == "SpeciesSignature").unwrap();
        assert_eq!((signature["from_node"].as_u64(), signature["to_node"].as_u64()), (Some(2), Some(4)), "the edge's ends follow the new id");
        assert_eq!(report["nodes_added"], 1);
    }

    #[test]
    fn a_shifted_node_of_the_creation_is_refused_and_a_removed_one_is_not_brought_back() {
        // the creation stored nodes 1 and 2; the judged build inserted a node before its node 2
        let original = json!({ "graph_id": 9, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b")], "edges": [] });
        let mut stored = original.clone();
        let shifted = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "JudgedConcept", "inserted"), node(3, "Cluster", "b")], "edges": [] });
        let err = merge_into_stored(&mut stored, &shifted, &[1, 2]).unwrap_err();
        assert!(err.contains("does not line up"), "{err}");
        assert_eq!(stored, original, "the stored graph is exactly as it was");
        // the creation stored nodes 1 and 2; node 2 was removed since; the judged build still makes it
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "ScanPos", "a")], "edges": [] });
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "ScanPos", "a"), node(2, "Cluster", "b")], "edges": [edge(1, 1, 1, "JudgedSelf"), edge(2, 1, 2, "Contains")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 2]).unwrap();
        assert_eq!(stored["nodes"].as_array().unwrap().len(), 1, "the removed node is not brought back");
        assert_eq!(report["nodes_removed_since"], 1);
        assert_eq!(stored["edges"].as_array().unwrap().len(), 1, "only the edge whose ends both exist is added");
        assert_eq!(report["edges_not_added"], 1);
    }

    #[test]
    fn a_node_is_paired_by_its_identity_when_its_id_differs() {
        let cluster = |id: u64, content: &str| json!({ "node_id": id, "node_type": "Cluster", "materialized_path": "/Graph_9/Cluster/c1", "content": content });
        let mut stored = json!({ "graph_id": 9, "nodes": [json!({ "node_id": 1, "node_type": "ScanPos", "materialized_path": "/Graph_9/ScanPos/s1" }), cluster(7, "Cluster [not judged yet]")], "edges": [] });
        let rebuilt = json!({ "graph_id": 77, "nodes": [json!({ "node_id": 1, "node_type": "ScanPos", "materialized_path": "/Graph_9/ScanPos/s1" }), cluster(2, "Cluster [Wall]")], "edges": [edge(1, 1, 2, "ScanCoverage")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 7]).unwrap();
        let ids: Vec<u64> = stored["nodes"].as_array().unwrap().iter().map(|n| n["node_id"].as_u64().unwrap()).collect();
        assert_eq!(ids, vec![1, 7], "no node is added: the cluster is the same node");
        assert_eq!(stored["nodes"][1]["content"], "Cluster [Wall]", "the fill reaches it");
        assert_eq!(stored["edges"][0]["to_node"], 7, "the edge's end follows the pairing");
        assert_eq!((report["nodes_added"].as_u64(), report["nodes_filled"].as_u64()), (Some(0), Some(2)), "no node added; both paired nodes were gone over");
    }

    fn waiting_edge(id: u64, from: u64, to: u64, site: &str) -> Value {
        let mut e = edge(id, from, to, "InteractsWith");
        e["properties"] = json!({});
        e["properties"][EDGE_TYPE_PENDING] = json!(site);
        e
    }
    fn judged_edge(id: u64, from: u64, to: u64, kind: &str, site: &str) -> Value {
        let mut e = edge(id, from, to, kind);
        e["properties"] = json!({});
        e["properties"][EDGE_TYPE_JUDGED] = json!(site);
        e
    }

    #[test]
    fn a_structural_edge_whose_type_waits_for_a_judgement_takes_the_judged_edge_s_type() {
        // the creation: the interaction edge was drawn with the fallback type (its type was not stated); an edge another action added joins the same nodes
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p")], "edges": [waiting_edge(7, 1, 2, "ppi:type"), edge(8, 1, 2, "ValidatedWith")] });
        // the judged build: a judged edge before it moved its id, and the edge is typed now
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p")], "edges": [judged_edge(70, 1, 2, "Ubiquitinates", "ppi:type"), edge(8, 1, 2, "ValidatedWith")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 2]).unwrap();
        let edges = stored["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 2, "no edge is added: the typed edge is the waiting one");
        assert_eq!((edges[0]["edge_id"].as_u64(), edges[0]["edge_type"].as_str(), edges[0]["weight"].as_f64()), (Some(7), Some("Ubiquitinates"), Some(2.0)), "the stored edge takes the judged type and the judged edge's fields, under its own id");
        let mut settled = json!({});
        settled[EDGE_TYPE_JUDGED] = json!("ppi:type");
        assert_eq!(edges[0]["properties"], settled, "it no longer waits, and it says its type was judged");
        assert_eq!(edges[1], edge(8, 1, 2, "ValidatedWith"), "the edge another action added stays as it was");
        assert_eq!((report["edges_retyped"].as_u64(), report["edges_type_left_pending"].as_u64(), report["edges_added"].as_u64()), (Some(1), Some(0), Some(0)));
    }

    #[test]
    fn an_edge_whose_judged_pass_got_no_type_stops_waiting_and_two_that_wait_pair_by_their_own_ids() {
        // the creation: two interactions between the same two nodes, neither with a stated type
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p")], "edges": [waiting_edge(4, 1, 2, "ppi:type"), waiting_edge(5, 1, 2, "ppi:type")] });
        // the judged build: the first got a type, the second did not (no pick), so it is the same edge as before
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p")], "edges": [judged_edge(4, 1, 2, "Ubiquitinates", "ppi:type"), edge(5, 1, 2, "InteractsWith")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 2]).unwrap();
        let edges = stored["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 2, "{edges}");
        assert_eq!((edges[0]["edge_id"].as_u64(), edges[0]["edge_type"].as_str()), (Some(4), Some("Ubiquitinates")), "each waiting edge takes its own rebuilt edge: the one of its own id");
        assert_eq!((edges[1]["edge_id"].as_u64(), edges[1]["edge_type"].as_str()), (Some(5), Some("InteractsWith")));
        assert!(!type_waits(&edges[1]), "an edge the judged pass got no type for no longer waits");
        assert!(type_judged_by(&edges[1]).is_none(), "and its type is not said to be judged");
        assert_eq!((report["edges_retyped"].as_u64(), report["edges_filled"].as_u64(), report["edges_type_left_pending"].as_u64()), (Some(1), Some(1), Some(0)));
    }

    #[test]
    fn a_waiting_edge_that_no_judged_edge_settles_keeps_its_marker_and_a_typed_edge_naming_no_judgement_is_added() {
        // the creation: two interactions whose type was not stated; node 3 was removed since
        let mut stored = json!({ "graph_id": 9, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p")], "edges": [waiting_edge(4, 1, 2, "ppi:type"), waiting_edge(5, 1, 3, "ppi:type")] });
        // the judged build: an edge typed without naming its judgement, and the judged edge of the removed node's interaction
        let rebuilt = json!({ "graph_id": 77, "nodes": [node(1, "Protein", "a"), node(2, "Interaction", "p"), node(3, "Interaction", "q")], "edges": [edge(9, 1, 2, "Acetylates"), judged_edge(5, 1, 3, "Phosphorylates", "ppi:type")] });
        let report = merge_into_stored(&mut stored, &rebuilt, &[1, 2, 3]).unwrap();
        let edges = stored["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 3, "{edges}");
        assert!(type_waits(&edges[0]) && type_waits(&edges[1]), "each waiting edge that nothing settled keeps its marker");
        assert_eq!(edges[0]["edge_type"], "InteractsWith");
        assert_eq!((edges[2]["edge_id"].as_u64(), edges[2]["edge_type"].as_str()), (Some(9), Some("Acetylates")), "the typed edge that names no judgement is added, never taken as the settled one");
        assert_eq!((report["edges_type_left_pending"].as_u64(), report["edges_not_added"].as_u64(), report["edges_added"].as_u64(), report["edges_retyped"].as_u64()), (Some(2), Some(1), Some(1), Some(0)));
    }
}
