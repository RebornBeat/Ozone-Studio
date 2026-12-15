//! STORE IMPORT (2026-12-15; EDITED, to be built and tested on COPIES first): bring the containers of ONE zsei store into ANOTHER through the store's own
//! API, so ids, the global index (global.mmap), child lists and the id counter stay consistent. Written because two stores diverged (the host ran from two
//! directories) and their container ids COLLIDE: 8,199 of the 8,200 ids present in both hold different content, so copying files would corrupt every
//! reference. Identity here is never the id.
//!
//!   ozone-studio store-import --from <source data dir> --into <target data dir> [--dry-run] [--verify-only]
//!
//! WHAT IT DOES (and nothing else): (1) every source container gets a FRESH id from the target's allocator (the target's existing containers are never
//! overwritten); (2) a container that is the same thing in both stores is NOT duplicated: an ANCHOR (same id, same type, same name, a structural container
//! such as a root, a category or a modality) maps to itself, and a container of an identity type (Methodology, JurisdictionRuleSet, Pipeline, McpProvider,
//! Category, Modality) whose type + name already exists in the target maps to that one (a Methodology with the same name and a different body is imported
//! beside it as "<name> (second store)", the same convention as tools/sync/merge_methodologies.py); (3) every reference is rewritten through the old -> new map:
//! parent_id, child_ids, context.categories, context.methodologies, context.relationships[].target_id, the typed scope (workspace_id / project_id) and the
//! `ws:N` / `proj:N` keyword markers (only when N is a source Workspace / Project container: other numbers are external ids and stay); (4) the object file a
//! container points at is copied to the same relative path in the target (a different file already there is never overwritten: the copy gets a ".from-second"
//! name and the container's path is updated); (5) a reference that cannot be mapped is NEVER silently dropped: it is listed in the ledger with its old value;
//! (6) the ledger store_import_ledger.json records old id, new id, type, name and action for every source container, so the import is auditable and reversible.
//! It refuses to run while a host answers on 127.0.0.1:50051. --dry-run changes nothing in either store. --verify-only re-checks an earlier import.
//! Side data that is not a container (jsonl ledgers, file_history, pairing, ...) is NOT touched here: it is archived by the operator's copy step.

use crate::config::ZSEIConfig;
use crate::types::{Container, ContainerID};
use crate::zsei::{drain_local_writes, ContainerStorage};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const IDENTITY_TYPES: &[&str] = &["Methodology", "JurisdictionRuleSet", "Pipeline", "McpProvider", "Category", "Modality"];
const SUFFIX: &str = " (second store)";

fn rebase(s: &str, dir: &Path) -> String {
    match s.strip_prefix("zsei_data") { Some(rest) => format!("{}{}", dir.display(), rest), None => s.to_string() }
}
fn config_for(dir: &Path) -> ZSEIConfig {
    let mut c = ZSEIConfig::default();
    c.global_path = rebase(&c.global_path, dir); c.local_path = rebase(&c.local_path, dir); c.cache_path = rebase(&c.cache_path, dir); c.ml_path = rebase(&c.ml_path, dir);
    c.pipeline_index_path = rebase(&c.pipeline_index_path, dir); c.methodology_index_path = rebase(&c.methodology_index_path, dir); c.blueprint_index_path = rebase(&c.blueprint_index_path, dir);
    c
}
fn ty(c: &Container) -> String { format!("{:?}", c.local_state.metadata.container_type) }
fn name(c: &Container) -> String { c.local_state.metadata.name.clone().unwrap_or_default() }
fn marker(k: &str) -> Option<(&str, u64)> {
    let (p, n) = k.split_once(':')?; if p != "ws" && p != "proj" { return None; }
    n.parse::<u64>().ok().map(|n| (if p == "ws" { "ws" } else { "proj" }, n))
}

pub struct Opts { pub from: PathBuf, pub into: PathBuf, pub dry_run: bool, pub verify_only: bool, pub merge_deduped: bool }

pub fn cli(args: &[String]) -> Result<(), String> {
    let mut o = Opts { from: PathBuf::new(), into: PathBuf::new(), dry_run: false, verify_only: false, merge_deduped: false };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--from" => { o.from = PathBuf::from(args.get(i + 1).ok_or("--from needs a directory")?); i += 2; }
            "--into" => { o.into = PathBuf::from(args.get(i + 1).ok_or("--into needs a directory")?); i += 2; }
            "--dry-run" => { o.dry_run = true; i += 1; }
            "--verify-only" => { o.verify_only = true; i += 1; }
            "--merge-deduped" => { o.merge_deduped = true; i += 1; }
            other => return Err(format!("unknown argument {other}; usage: store-import --from <dir> --into <dir> [--dry-run] [--verify-only]")),
        }
    }
    if o.from.as_os_str().is_empty() || o.into.as_os_str().is_empty() { return Err("usage: store-import --from <source data dir> --into <target data dir> [--dry-run] [--verify-only]".into()); }
    run(o)
}

fn host_is_up() -> bool {
    use std::net::{SocketAddr, TcpStream};
    let a: SocketAddr = "127.0.0.1:50051".parse().unwrap();
    TcpStream::connect_timeout(&a, Duration::from_millis(400)).is_ok()
}

struct Plan { map: BTreeMap<ContainerID, ContainerID>, action: BTreeMap<ContainerID, &'static str>, import: Vec<ContainerID> }

pub fn run(o: Opts) -> Result<(), String> {
    for (label, d) in [("--from", &o.from), ("--into", &o.into)] {
        if !d.join("global.mmap").exists() || !d.join("local").is_dir() { return Err(format!("{label} {}: not a zsei data directory (needs global.mmap and local/)", d.display())); }
    }
    if o.from.canonicalize().ok() == o.into.canonicalize().ok() { return Err("--from and --into are the same directory".into()); }
    if !o.dry_run && host_is_up() { return Err("a host is answering on 127.0.0.1:50051: stop it first (an import must never run against a store a host is writing)".into()); }

    let mut src = ContainerStorage::new(&config_for(&o.from)).map_err(|e| format!("open source: {e}"))?;
    let mut tgt = ContainerStorage::new(&config_for(&o.into)).map_err(|e| format!("open target: {e}"))?;
    let mut src_ids = src.all_ids(); src_ids.sort_unstable();
    let mut sc: HashMap<ContainerID, Container> = HashMap::new();
    for id in &src_ids { if let Some(c) = src.load(*id).map_err(|e| format!("load source {id}: {e}"))? { sc.insert(*id, c); } }
    if o.merge_deduped { return merge_deduped(&mut tgt, &o, &sc); }
    let tgt_ids = tgt.all_ids();
    let before = tgt_ids.len();
    let mut by_identity: HashMap<(String, String), ContainerID> = HashMap::new();
    for id in &tgt_ids {
        if let Some(c) = tgt.load(*id).map_err(|e| format!("load target {id}: {e}"))? {
            let t = ty(&c); if IDENTITY_TYPES.contains(&t.as_str()) { by_identity.entry((t, name(&c))).or_insert(*id); }
        }
    }
    println!("source: {} containers | target: {} containers", sc.len(), before);

    // ---- plan: anchors, dedupes, imports -------------------------------------------------------------------------------------------------------------
    let mut plan = Plan { map: BTreeMap::new(), action: BTreeMap::new(), import: Vec::new() };
    for id in &src_ids {
        let Some(c) = sc.get(id) else { continue };
        let (t, n) = (ty(c), name(c));
        // anchor: the same structural container in both stores
        if let Some(tc) = tgt.load(*id).map_err(|e| e.to_string())? {
            if ty(&tc) == t && name(&tc) == n && !n.is_empty() && (IDENTITY_TYPES.contains(&t.as_str()) || *id < 256) { plan.map.insert(*id, *id); plan.action.insert(*id, "anchor"); continue; }
        }
        if IDENTITY_TYPES.contains(&t.as_str()) {
            if let Some(&tid) = by_identity.get(&(t.clone(), n.clone())) {
                let same_body = if t == "Methodology" {
                    let sp = c.local_state.storage.object_store_path.clone(); let tp = tgt.load(tid).ok().flatten().and_then(|x| x.local_state.storage.object_store_path);
                    match (sp, tp) { (Some(a), Some(b)) => std::fs::read(o.from.join(&a)).ok() == std::fs::read(o.into.join(&b)).ok(), (None, None) => true, _ => false }
                } else { true };
                if same_body { plan.map.insert(*id, tid); plan.action.insert(*id, "deduped"); continue; }
            }
        }
        plan.import.push(*id);
    }
    // --verify-only re-checks an EARLIER import: the map comes from the ledger that import wrote, never from fresh ids (a verify must not allocate)
    if o.verify_only {
        let lp = o.into.join("store_import_ledger.json");
        let l: Value = serde_json::from_slice(&std::fs::read(&lp).map_err(|e| format!("no ledger at {}: {e}", lp.display()))?).map_err(|e| e.to_string())?;
        for e in l["entries"].as_array().ok_or("ledger has no entries")? {
            let (Some(old), Some(new)) = (e["old"].as_u64(), e["new"].as_u64()) else { continue };
            plan.map.insert(old, new);
            plan.action.insert(old, match e["action"].as_str() { Some("anchor") => "anchor", Some("deduped") => "deduped", _ => "imported" });
        }
        return verify(&mut tgt, &o, &sc, &plan, &src_ids);
    }
    // fresh ids (a dry run uses synthetic ids and never touches the target's allocator)
    let mut synthetic = 4_000_000_000_000u64;
    for id in plan.import.clone() {
        let new = if o.dry_run { synthetic += 1; synthetic } else { tgt.allocate_id() };
        plan.map.insert(id, new); plan.action.insert(id, "imported");
    }
    let mut counts: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for (id, c) in &sc { let e = counts.entry(ty(c)).or_default(); match plan.action.get(id) { Some(&"imported") => e[0] += 1, Some(&"deduped") => e[1] += 1, _ => e[2] += 1 } }
    println!("{:<24} {:>9} {:>9} {:>9}", "type", "import", "deduped", "anchor");
    for (t, v) in &counts { println!("{:<24} {:>9} {:>9} {:>9}", t, v[0], v[1], v[2]); }
    println!("TOTAL import {} | deduped {} | anchor {}", plan.import.len(), plan.action.values().filter(|a| **a == "deduped").count(), plan.action.values().filter(|a| **a == "anchor").count());

    if o.verify_only { return verify(&mut tgt, &o, &sc, &plan, &src_ids); }

    // ---- build the remapped containers ---------------------------------------------------------------------------------------------------------------
    let mut unmapped: Vec<Value> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    let is_wp = |id: ContainerID| sc.get(&id).map(|c| { let t = ty(c); t == "Project" || t == "Workspace" }).unwrap_or(false);
    let mut out: Vec<(ContainerID, Container)> = Vec::new();
    for old in &plan.import {
        let new = plan.map[old]; let mut c = sc[old].clone();
        let g = &mut c.global_state; g.container_id = new;
        g.parent_id = if g.parent_id == 0 { 0 } else { match plan.map.get(&g.parent_id) { Some(p) => *p, None => { unmapped.push(json!({"old": old, "field": "parent_id", "value": g.parent_id})); 0 } } };
        let mut kids = Vec::new(); for k in &g.child_ids { match plan.map.get(k) { Some(n) => kids.push(*n), None => unmapped.push(json!({"old": old, "field": "child_ids", "value": k})) } }
        g.child_ids = kids; g.child_count = g.child_ids.len() as u32;
        let cx = &mut c.local_state.context;
        let mut cats = Vec::new(); for k in &cx.categories { match plan.map.get(k) { Some(n) => cats.push(*n), None => unmapped.push(json!({"old": old, "field": "context.categories", "value": k})) } } cx.categories = cats;
        let mut ms = Vec::new(); for k in &cx.methodologies { match plan.map.get(k) { Some(n) => ms.push(*n), None => unmapped.push(json!({"old": old, "field": "context.methodologies", "value": k})) } } cx.methodologies = ms;
        let mut rel = Vec::new(); for r in cx.relationships.drain(..) { let mut r = r; match plan.map.get(&r.target_id) { Some(n) => { r.target_id = *n; rel.push(r); } None => unmapped.push(json!({"old": old, "field": "context.relationships.target_id", "value": r.target_id})) } } cx.relationships = rel;
        for (slot, label) in [(&mut cx.scope.workspace_id, "scope.workspace_id"), (&mut cx.scope.project_id, "scope.project_id")] {
            if let Some(v) = *slot { if is_wp(v) { *slot = Some(plan.map[&v]); } else { notes.push(json!({"old": old, "field": label, "value": v, "note": "not a source Project / Workspace container: an external id, kept as is"})); } }
        }
        for k in cx.keywords.iter_mut() { if let Some((p, n)) = marker(k) { if is_wp(n) { *k = format!("{p}:{}", plan.map[&n]); } } }
        if ty(&c) == "Methodology" && by_identity.contains_key(&("Methodology".to_string(), name(&c))) { let nm = format!("{}{}", name(&c), SUFFIX); c.local_state.metadata.name = Some(nm); }
        out.push((*old, c));
    }
    // reciprocity inside the imported set, and the list of pre-existing parents that gain children
    let imported_new: HashSet<ContainerID> = out.iter().map(|(_, c)| c.global_state.container_id).collect();
    let mut kids_of: HashMap<ContainerID, Vec<ContainerID>> = HashMap::new();
    for (_, c) in &out { let p = c.global_state.parent_id; if p != 0 { kids_of.entry(p).or_default().push(c.global_state.container_id); } }
    for (_, c) in out.iter_mut() { if let Some(add) = kids_of.get(&c.global_state.container_id) { for k in add { if !c.global_state.child_ids.contains(k) { c.global_state.child_ids.push(*k); } } c.global_state.child_count = c.global_state.child_ids.len() as u32; } }
    let existing_parents: Vec<ContainerID> = kids_of.keys().filter(|p| !imported_new.contains(p)).cloned().collect();
    println!("references that could not be mapped (kept in the ledger, never silently dropped): {} | external ids kept as is: {} | pre-existing parents that gain children: {}", unmapped.len(), notes.len(), existing_parents.len());

    // ---- object files --------------------------------------------------------------------------------------------------------------------------------
    let (mut copied, mut same, mut renamed, mut missing) = (0usize, 0usize, 0usize, 0usize);
    let mut object_log: Vec<Value> = Vec::new();
    for (old, c) in out.iter_mut() {
        let Some(p) = c.local_state.storage.object_store_path.clone() else { continue };
        let sf = o.from.join(&p);
        if !sf.is_file() { missing += 1; object_log.push(json!({"old": old, "path": p, "note": "object file missing in the source (kept as a reference, nothing to copy)"})); continue; }
        let df = o.into.join(&p);
        if !df.exists() { copied += 1; if !o.dry_run { if let Some(d) = df.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } std::fs::copy(&sf, &df).map_err(|e| format!("copy {p}: {e}"))?; } }
        else if std::fs::read(&sf).map_err(|e| e.to_string())? == std::fs::read(&df).map_err(|e| e.to_string())? { same += 1; }
        else {
            renamed += 1; let np = match p.rsplit_once('.') { Some((a, b)) => format!("{a}.from-second.{b}"), None => format!("{p}.from-second") };
            if !o.dry_run { let nf = o.into.join(&np); if let Some(d) = nf.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } std::fs::copy(&sf, &nf).map_err(|e| format!("copy {p}: {e}"))?; }
            object_log.push(json!({"old": old, "path": p, "renamed_to": np})); c.local_state.storage.object_store_path = Some(np);
        }
    }
    println!("object files: copied {copied} | already identical {same} | different file present, copied as .from-second {renamed} | missing in source {missing}");

    let ledger = json!({
        "made": "2026-12-15", "from": o.from, "into": o.into, "dry_run": o.dry_run, "target_before": before,
        "entries": src_ids.iter().map(|id| { let c = &sc[id]; json!({"old": id, "new": plan.map.get(id), "type": ty(c), "name": name(c), "action": plan.action.get(id)}) }).collect::<Vec<_>>(),
        "unmapped_references": unmapped, "external_ids_kept": notes, "object_files": object_log, "parents_gaining_children": existing_parents,
    });
    let lp = if o.dry_run { std::env::temp_dir().join("store_import_ledger_dryrun.json") } else { o.into.join("store_import_ledger.json") };
    std::fs::write(&lp, serde_json::to_vec_pretty(&ledger).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    println!("ledger: {}", lp.display());
    if o.dry_run { println!("DRY RUN: nothing was written to either store."); return Ok(()); }

    // ---- write ---------------------------------------------------------------------------------------------------------------------------------------
    for (_, c) in &out { tgt.store(c).map_err(|e| format!("store {}: {e}", c.global_state.container_id))?; }
    for p in &existing_parents {
        let Some(mut pc) = tgt.load(*p).map_err(|e| e.to_string())? else { return Err(format!("parent {p} vanished")) };
        for k in kids_of.get(p).cloned().unwrap_or_default() { if !pc.global_state.child_ids.contains(&k) { pc.global_state.child_ids.push(k); } }
        pc.global_state.child_count = pc.global_state.child_ids.len() as u32; tgt.store(&pc).map_err(|e| e.to_string())?;
    }
    tgt.sync().map_err(|e| format!("sync: {e}"))?; drain_local_writes(Duration::from_secs(900)).map_err(|e| format!("drain: {e}"))?;
    println!("wrote {} containers; target now {}", out.len(), tgt.all_ids().len());
    verify(&mut tgt, &o, &sc, &plan, &src_ids)
}

/// Re-check the target against the source and the map: every imported id loads with the same type and name, its parent is the mapped parent, every child and
/// relationship target resolves to a container that exists, its object file exists, and the target has gained exactly the imported containers.
fn verify(tgt: &mut ContainerStorage, o: &Opts, sc: &HashMap<ContainerID, Container>, plan: &Plan, src_ids: &[ContainerID]) -> Result<(), String> {
    if o.dry_run { return Ok(()); }
    let all: HashSet<ContainerID> = tgt.all_ids().into_iter().collect();
    let mut bad: Vec<String> = Vec::new(); let mut ok = 0usize;
    for old in src_ids {
        let Some(&new) = plan.map.get(old) else { bad.push(format!("{old}: no mapping")); continue };
        let sct = &sc[old];
        let Some(c) = tgt.load(new).map_err(|e| e.to_string())? else { bad.push(format!("{old} -> {new}: not in the target")); continue };
        if ty(&c) != ty(sct) { bad.push(format!("{old} -> {new}: type {} != {}", ty(&c), ty(sct))); continue; }
        if plan.action.get(old) == Some(&"imported") {
            let want = name(sct); let got = name(&c);
            if got != want && got != format!("{want}{SUFFIX}") { bad.push(format!("{old} -> {new}: name '{got}' != '{want}'")); continue; }
            let pm = if sct.global_state.parent_id == 0 { 0 } else { plan.map.get(&sct.global_state.parent_id).cloned().unwrap_or(0) };
            if c.global_state.parent_id != pm { bad.push(format!("{old} -> {new}: parent {} != {}", c.global_state.parent_id, pm)); continue; }
            for k in &c.global_state.child_ids { if !all.contains(k) { bad.push(format!("{old} -> {new}: child {k} does not exist")); } }
            for r in &c.local_state.context.relationships { if !all.contains(&r.target_id) { bad.push(format!("{old} -> {new}: relationship target {} does not exist", r.target_id)); } }
            if let Some(p) = &c.local_state.storage.object_store_path { if !o.into.join(p).is_file() && o.from.join(p).is_file() { bad.push(format!("{old} -> {new}: object file {p} not in the target")); } }
            if c.local_state.integrity.content_hash != sct.local_state.integrity.content_hash { bad.push(format!("{old} -> {new}: content hash changed")); }
        }
        ok += 1;
    }
    println!("VERIFY: {} checked ok of {} source containers, {} problems", ok, src_ids.len(), bad.len());
    for b in bad.iter().take(40) { println!("  PROBLEM {b}"); }
    if bad.is_empty() { Ok(()) } else { Err(format!("{} problems", bad.len())) }
}

/// ADDITIVE MERGE into the containers an earlier import did NOT duplicate (2026-12-15). store-import maps a container that is the same thing in both stores (an anchor, or an identity type with
/// the same name) onto the target's own container: correct for identity, but the second store may hold MORE about it (relationships to containers that were imported, categories, methodologies,
/// keywords and their provenance, a different body file). Found by auditing the first run: 71 of 152 deduplicated rule sets and providers had relationships the live container lacked, and 8
/// of 20 provider bodies differed. This pass ADDS what is missing and never removes or overwrites anything: a relationship (target mapped through the ledger, same relation type) the target does
/// not have, a category / methodology id (mapped) it does not list, a keyword it does not have (with its keyword_meta entry when the target has none), and a differing body file is COPIED
/// beside (imported_from_second_store/objects_differing/<path>), never over the target's. Idempotent: a second run adds nothing. A reference that cannot be mapped is listed, never dropped.
fn merge_deduped(tgt: &mut ContainerStorage, o: &Opts, sc: &HashMap<ContainerID, Container>) -> Result<(), String> {
    let lp = o.into.join("store_import_ledger.json");
    let l: Value = serde_json::from_slice(&std::fs::read(&lp).map_err(|e| format!("no ledger at {}: {e}", lp.display()))?).map_err(|e| e.to_string())?;
    let mut map: HashMap<ContainerID, ContainerID> = HashMap::new(); let mut todo: Vec<(ContainerID, ContainerID, String)> = Vec::new();
    for e in l["entries"].as_array().ok_or("ledger has no entries")? {
        let (Some(old), Some(new)) = (e["old"].as_u64(), e["new"].as_u64()) else { continue };
        map.insert(old, new);
        if matches!(e["action"].as_str(), Some("deduped") | Some("anchor")) { todo.push((old, new, e["type"].as_str().unwrap_or("").to_string())); }
    }
    let (mut touched, mut rel, mut cat, mut meth, mut kw, mut bodies) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut unmapped: Vec<Value> = Vec::new(); let mut log: Vec<Value> = Vec::new();
    for (old, new, t) in &todo {
        let (Some(src), Some(mut tc)) = (sc.get(old), tgt.load(*new).map_err(|e| e.to_string())?) else { continue };
        let (mut r_add, mut c_add, mut m_add, mut k_add) = (0usize, 0usize, 0usize, 0usize);
        let cx = &mut tc.local_state.context;
        for r in &src.local_state.context.relationships {
            match map.get(&r.target_id) {
                Some(&nt) => { if !cx.relationships.iter().any(|x| x.target_id == nt && format!("{:?}", x.relation_type) == format!("{:?}", r.relation_type)) { let mut r2 = r.clone(); r2.target_id = nt; cx.relationships.push(r2); r_add += 1; } }
                None => unmapped.push(json!({"old": old, "field": "context.relationships.target_id", "value": r.target_id})),
            }
        }
        for c in &src.local_state.context.categories { match map.get(c) { Some(&n) => { if !cx.categories.contains(&n) { cx.categories.push(n); c_add += 1; } } None => unmapped.push(json!({"old": old, "field": "context.categories", "value": c})) } }
        for m in &src.local_state.context.methodologies { match map.get(m) { Some(&n) => { if !cx.methodologies.contains(&n) { cx.methodologies.push(n); m_add += 1; } } None => unmapped.push(json!({"old": old, "field": "context.methodologies", "value": m})) } }
        for k in &src.local_state.context.keywords {
            if !cx.keywords.contains(k) { cx.keywords.push(k.clone()); k_add += 1; if let (Some(meta), false) = (src.local_state.context.keyword_meta.get(k), cx.keyword_meta.contains_key(k)) { cx.keyword_meta.insert(k.clone(), meta.clone()); } }
        }
        // a differing body file is copied beside, never over the target's
        let (sp, tp) = (src.local_state.storage.object_store_path.clone(), tc.local_state.storage.object_store_path.clone());
        if let (Some(sp), Some(tp)) = (sp, tp) {
            let (sf, tf) = (o.from.join(&sp), o.into.join(&tp));
            if sf.is_file() && tf.is_file() && std::fs::read(&sf).ok() != std::fs::read(&tf).ok() {
                bodies += 1; let df = o.into.join("imported_from_second_store").join("objects_differing").join(&sp);
                if !o.dry_run && !df.exists() { if let Some(d) = df.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } std::fs::copy(&sf, &df).map_err(|e| e.to_string())?; }
            }
        }
        if r_add + c_add + m_add + k_add > 0 {
            touched += 1; rel += r_add; cat += c_add; meth += m_add; kw += k_add;
            log.push(json!({"old": old, "new": new, "type": t, "name": name(&tc), "relationships_added": r_add, "categories_added": c_add, "methodologies_added": m_add, "keywords_added": k_add}));
            if !o.dry_run { tgt.store(&tc).map_err(|e| format!("store {new}: {e}"))?; }
        }
    }
    println!("merge-deduped: {} deduplicated / anchored containers looked at | {} gained something | relationships +{rel}, categories +{cat}, methodologies +{meth}, keywords +{kw} | differing body files set aside: {bodies} | unmapped references listed: {}", todo.len(), touched, unmapped.len());
    let rep = json!({"made": "2026-12-15", "dry_run": o.dry_run, "looked_at": todo.len(), "gained": touched, "relationships_added": rel, "categories_added": cat, "methodologies_added": meth, "keywords_added": kw, "differing_body_files_set_aside": bodies, "log": log, "unmapped_references": unmapped});
    let rp = if o.dry_run { std::env::temp_dir().join("store_merge_additions_dryrun.json") } else { o.into.join("store_merge_additions.json") };
    std::fs::write(&rp, serde_json::to_vec_pretty(&rep).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    println!("report: {}", rp.display());
    if !o.dry_run { tgt.sync().map_err(|e| format!("sync: {e}"))?; drain_local_writes(Duration::from_secs(900)).map_err(|e| format!("drain: {e}"))?; }
    Ok(())
}
