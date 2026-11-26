//! PackageRelationshipPipeline - Pipeline #29
//! Analyze relationships between packages.

use serde::{Deserialize, Serialize};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum PackageRelInput {
    GetDependencies { package_id: u64 },
    GetDependents { package_id: u64 },
    GetRelationshipGraph { package_ids: Vec<u64> },
    FindConflicts { package_ids: Vec<u64> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageRelOutput {
    pub success: bool,
    pub dependencies: Option<Vec<u64>>,
    pub dependents: Option<Vec<u64>>,
    pub conflicts: Option<Vec<String>>,
    /// 2026-11-26: GetRelationshipGraph result (packages, projects, UsedBy edges)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<serde_json::Value>,
    pub error: Option<String>,
}

/// AUDITED 2026-11-26 (EDITED, uncompiled/untested). The previous bodies answered "no dependencies / no dependents / no conflicts" WITHOUT LOOKING. Now every
/// answer is READ from the real link store package_link writes (`$OZONE_DATA_PATH/workspaces/packages_<project_id>.json`, one PackageRefInfo per link:
/// package_ref_id, project_id, registry, name, version, zsei_container_id):
///  * GetDependents(package_ref) → every project that links the SAME registry + name (any version);
///  * FindConflicts(ids) → the same registry + name linked at DIFFERENT versions (within one project: a real conflict; across projects: a divergence, labelled);
///  * GetRelationshipGraph(ids) → Package nodes, Project nodes, UsedBy edges (with the version), every link of those packages;
///  * GetDependencies(package_ref) → a package's OWN dependencies are not in the store (they come from the registry's metadata, e.g. crates.io / npm / PyPI —
///    a DATA source to fetch through quarantine). Absent with that reason, never an empty list presented as "none".
#[derive(Debug, Clone, Deserialize)]
struct PackageRef { package_ref_id: u64, project_id: u64, registry: String, name: String, version: String }
fn all_refs() -> Result<Vec<PackageRef>, String> {
    let dir = std::path::PathBuf::from(std::env::var("OZONE_DATA_PATH").unwrap_or_else(|_| "./data".to_string())).join("workspaces");
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(&dir) { Ok(r) => r, Err(e) => return Err(format!("{}: {e}", dir.display())) };
    for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("packages_") && n.ends_with(".json") {
        let txt = std::fs::read_to_string(e.path()).map_err(|er| format!("{n}: {er}"))?; let v: Vec<PackageRef> = serde_json::from_str(&txt).map_err(|er| format!("{n}: {er}"))?; out.extend(v); } }
    Ok(out)
}
fn none_out() -> PackageRelOutput { PackageRelOutput { success: true, dependencies: None, dependents: None, conflicts: None, graph: None, error: None } }

pub async fn execute(input: PackageRelInput) -> Result<PackageRelOutput, String> {
    let refs = all_refs()?;
    let find = |id: u64| refs.iter().find(|r| r.package_ref_id == id);
    match input {
        PackageRelInput::GetDependencies { package_id } => {
            let r = find(package_id).ok_or(format!("package link {package_id} not found in the link store"))?;
            Ok(PackageRelOutput { success: false, error: Some(format!("{}:{}@{} — a package's OWN dependencies are not in the link store; they come from the registry's metadata ({}), which must be fetched (DATA via quarantine). Nothing is claimed.", r.registry, r.name, r.version, r.registry)), ..none_out() })
        }
        PackageRelInput::GetDependents { package_id } => {
            let r = find(package_id).ok_or(format!("package link {package_id} not found in the link store"))?;
            let mut projects: Vec<u64> = refs.iter().filter(|x| x.registry == r.registry && x.name == r.name).map(|x| x.project_id).collect(); projects.sort(); projects.dedup();
            Ok(PackageRelOutput { dependents: Some(projects), ..none_out() })
        }
        PackageRelInput::FindConflicts { package_ids } => {
            let sel: Vec<&PackageRef> = package_ids.iter().filter_map(|id| find(*id)).collect();
            let mut by: std::collections::BTreeMap<(String, String), Vec<&PackageRef>> = std::collections::BTreeMap::new();
            for r in &sel { by.entry((r.registry.clone(), r.name.clone())).or_default().push(r); }
            let mut conflicts = Vec::new();
            for ((reg, name), v) in by { let mut vers: Vec<&str> = v.iter().map(|r| r.version.as_str()).collect(); vers.sort(); vers.dedup(); if vers.len() > 1 {
                let mut per: std::collections::BTreeMap<u64, Vec<&str>> = std::collections::BTreeMap::new(); for r in &v { per.entry(r.project_id).or_default().push(r.version.as_str()); }
                for (proj, pv) in &per { let mut u = pv.clone(); u.sort(); u.dedup(); if u.len() > 1 { conflicts.push(format!("CONFLICT in project {proj}: {reg}:{name} linked at versions {u:?}")); } }
                conflicts.push(format!("divergence across projects: {reg}:{name} at versions {vers:?}")); } }
            let missing: Vec<u64> = package_ids.iter().filter(|id| find(**id).is_none()).copied().collect();
            Ok(PackageRelOutput { conflicts: Some(conflicts), error: if missing.is_empty() { None } else { Some(format!("package links not found: {missing:?}")) }, success: missing.is_empty(), ..none_out() })
        }
        PackageRelInput::GetRelationshipGraph { package_ids } => {
            let sel: Vec<&PackageRef> = package_ids.iter().filter_map(|id| find(*id)).collect();
            let keys: std::collections::BTreeSet<(String, String)> = sel.iter().map(|r| (r.registry.clone(), r.name.clone())).collect();
            let links: Vec<&PackageRef> = refs.iter().filter(|r| keys.contains(&(r.registry.clone(), r.name.clone()))).collect();
            let nodes: Vec<serde_json::Value> = keys.iter().map(|(g, n)| serde_json::json!({"id": format!("pkg:{g}:{n}"), "type": "Package", "registry": g, "name": n}))
                .chain(links.iter().map(|r| r.project_id).collect::<std::collections::BTreeSet<_>>().into_iter().map(|p| serde_json::json!({"id": format!("project:{p}"), "type": "Project", "project_id": p}))).collect();
            let edges: Vec<serde_json::Value> = links.iter().map(|r| serde_json::json!({"from": format!("project:{}", r.project_id), "to": format!("pkg:{}:{}", r.registry, r.name), "type": "UsedBy", "version": r.version, "package_ref_id": r.package_ref_id})).collect();
            Ok(PackageRelOutput { graph: Some(serde_json::json!({"nodes": nodes, "edges": edges, "source": "package_link store (packages_<project>.json)"})), ..none_out() })
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    let input: PackageRelInput = serde_json::from_str(&input_json).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => { println!("{}", serde_json::json!({"success": false, "error": e})); std::process::exit(1); }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}
