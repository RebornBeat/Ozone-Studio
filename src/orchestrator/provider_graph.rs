//! PROVIDER IDENTITY IN THE GRAPH (operator 2026-11-16: "not all MCPs have -mcp … we should be container id … not name … review and expand
//! zero-shot call sites and graph relationships on traversal of registries").
//!
//! The defect class: a methodology rule says `requires: provider "browser"` in the words a model chose; the registry knows the server as
//! `browser-mcp`; the match was a string comparison, so a registered, running tool was reported MISSING (found live by the Ley 172-13 walk).
//! Patching the spelling (`-mcp`) is the same bug again. The fix is identity, in three parts:
//!
//!   1. A registered PROVIDER (the MCP server process behind one or more tools) has a stable id (`mcp_supervisor::provider_for_endpoint`) and
//!      ONE graph container (`McpProvider`), recorded in `provider_graph.json` (provider id → container id).
//!   2. A requirement TEXT is resolved to a provider id by [`resolve_provider_id`]: an exact provider id, else an exact registered tool name
//!      (→ the provider behind it), else a RESOLUTION the system recorded — a zero-shot call picks from the ENUMERATED registry (it can only
//!      return an id that exists), strength-N yes/no votes confirm it, and the answer is stored here with who/when/why so it is asked once,
//!      is auditable and can be removed. No spelling heuristics, no fuzzy matching.
//!   3. A methodology whose rule requires a provider is linked to that provider's container (`DependsOn`, reverse `ReferencedBy`) by the
//!      deterministic meta-loop pass [`wire_provider_edges_once`] — a requirement is an EDGE to an id, so span-out and gap detection follow
//!      relationships, and a requirement with no edge is a real, recorded gap.
//!
//! NOTHING here is announced to peers (a provider is a local registry fact), nothing is deleted, edges are only added.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::tool_binding::{providers_of, RegistryRow};
use super::StoreAccess;

fn data_dir() -> String {
    std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())
}

fn ledger_path() -> PathBuf {
    PathBuf::from(data_dir()).join("provider_graph.json")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// One recorded resolution: the words a methodology (or plan) used for a requirement → the registered provider id it means.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resolution {
    /// The requirement text exactly as written (lower-cased only for lookup).
    pub text: String,
    pub provider_id: String,
    /// "model-vote" (zero-shot pick + strength-N confirmation) | "operator" — who decided.
    pub by: String,
    pub at: u64,
    pub reason: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Ledger {
    /// provider id → its `McpProvider` container id.
    #[serde(default)]
    containers: BTreeMap<String, u64>,
    #[serde(default)]
    resolutions: Vec<Resolution>,
}

static LEDGER_LOCK: Mutex<()> = Mutex::new(());

fn read_ledger() -> Ledger {
    std::fs::read_to_string(ledger_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_ledger(l: &Ledger) -> Result<(), String> {
    let path = ledger_path();
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(l).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// The recorded resolution for a requirement text, if any (case-insensitive on the text only).
pub fn recorded_resolution(text: &str) -> Option<Resolution> {
    let want = text.trim().to_lowercase();
    read_ledger().resolutions.into_iter().rev().find(|r| r.text.trim().to_lowercase() == want)
}

/// Record that `text` means `provider_id`. Idempotent for an identical pair; a changed answer is appended (the latest wins, the history stays).
pub fn record_resolution(text: &str, provider_id: &str, by: &str, reason: &str) -> Result<(), String> {
    let _g = LEDGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = read_ledger();
    if l.resolutions.iter().rev().find(|r| r.text.trim().eq_ignore_ascii_case(text.trim())).map(|r| r.provider_id == provider_id).unwrap_or(false) {
        return Ok(());
    }
    l.resolutions.push(Resolution { text: text.trim().to_string(), provider_id: provider_id.to_string(), by: by.to_string(), at: now_secs(), reason: reason.to_string() });
    write_ledger(&l)
}

/// The ONE resolver every name→provider lookup goes through: exact provider id, else exact registered tool name (→ the provider behind it),
/// else a recorded resolution whose provider is still registered. `None` = nothing in the registry or the ledger identifies a provider.
pub fn resolve_provider_id(text: &str, registry: &[RegistryRow]) -> Option<String> {
    let providers = providers_of(registry);
    let want = text.trim();
    if let Some(id) = providers.keys().find(|k| k.eq_ignore_ascii_case(want)) {
        return Some(id.clone());
    }
    if let Some(row) = registry.iter().find(|r| r.0.eq_ignore_ascii_case(want)) {
        return Some(crate::mcp_supervisor::provider_for_endpoint(&row.2));
    }
    recorded_resolution(want).filter(|r| providers.contains_key(&r.provider_id)).map(|r| r.provider_id)
}

/// The container id of a provider's `McpProvider` node (None until [`sync_provider_containers`] has created it).
pub fn container_of(provider_id: &str) -> Option<u64> {
    read_ledger().containers.get(provider_id).copied()
}

/// One line per provider for a prompt: the stable id first (the model SELECTS an id, it does not recall a name), then its tools.
pub fn provider_menu(registry: &[RegistryRow]) -> String {
    let providers = providers_of(registry);
    let mut lines = Vec::new();
    for (id, tools) in &providers {
        let caps: BTreeSet<String> = registry
            .iter()
            .filter(|r| crate::mcp_supervisor::provider_for_endpoint(&r.2) == *id)
            .flat_map(|r| r.1.iter().filter(|c| !c.starts_with("platform:") && !c.starts_with("lang:") && !c.starts_with("kind:")).cloned())
            .collect();
        lines.push(format!("- provider_id {id} — tools: {} — does: {}", tools.join(", "), caps.into_iter().take(8).collect::<Vec<_>>().join("; ")));
    }
    lines.join("\n")
}

/// Ensure every registered provider has its `McpProvider` container; returns provider id → container id. Existing containers are kept;
/// a ledger entry whose container no longer exists is recreated. Idempotent.
pub async fn sync_provider_containers(store: &Arc<dyn StoreAccess>, registry: &[RegistryRow]) -> BTreeMap<String, u64> {
    let providers = providers_of(registry);
    let mut ledger = read_ledger();
    let mut changed = false;
    for (id, tools) in &providers {
        let alive = match ledger.containers.get(id) {
            Some(cid) => matches!(store.get_container(*cid).await, Ok(Some(_))),
            None => false,
        };
        if alive {
            continue;
        }
        let mut keywords: Vec<String> = vec![id.clone()];
        keywords.extend(tools.iter().cloned());
        let container = json!({
            "container_type": "McpProvider",
            "metadata": {
                "name": format!("provider:{id}"),
                "description": format!("Registered MCP provider {id}; tools: {}", tools.join(", ")),
                "created_by": "provider_graph"
            },
            "context": { "keywords": keywords, "topics": ["mcp provider", "registered tool"] }
        });
        match store.create_container(0, container).await {
            Ok(cid) => {
                tracing::info!(provider = %id, container = cid, "provider graph: provider container created");
                ledger.containers.insert(id.clone(), cid);
                changed = true;
            }
            Err(e) => tracing::warn!(provider = %id, error = %e, "provider graph: could not create the provider container"),
        }
    }
    if changed {
        let _g = LEDGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // merge with a concurrent resolution write: keep their resolutions, our containers
        let mut cur = read_ledger();
        cur.containers = ledger.containers.clone();
        let _ = write_ledger(&cur);
    }
    ledger.containers
}

#[derive(Default, Debug)]
pub struct ProviderWireReport {
    pub providers: usize,
    pub containers_new: usize,
    pub requirements_resolved: usize,
    pub requirements_unresolved: usize,
    pub edges_added: usize,
}

/// Deterministic meta-loop pass: provider containers exist; every methodology rule that REQUIRES a provider and resolves to one gets a
/// `DependsOn` edge to it (and the reverse `ReferencedBy`). Additive and idempotent. Unresolved requirements are counted (they are the gaps).
pub async fn wire_provider_edges_once(store: &Arc<dyn StoreAccess>) -> ProviderWireReport {
    let mut rep = ProviderWireReport::default();
    let Some(entries) = crate::mcp::registry_entries().await else { return rep };
    let rows: Vec<RegistryRow> = entries.iter().map(|t| (t.name.clone(), t.capabilities.clone(), t.endpoint.clone())).collect();
    let before = read_ledger().containers.len();
    let containers = sync_provider_containers(store, &rows).await;
    rep.providers = containers.len();
    rep.containers_new = containers.len().saturating_sub(before);
    let Ok(ids) = store.list_ids(Some("Methodology")).await else { return rep };
    // methodology id → provider container ids it needs; provider container id → methodology ids
    let mut wanted: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    let mut reverse: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for id in ids {
        for b in super::tool_binding::gather_bindings(store, &[id]).await {
            if b.kind == "pipeline" {
                continue;
            }
            match resolve_provider_id(&b.name, &rows).and_then(|pid| containers.get(&pid).copied()) {
                Some(cid) => {
                    rep.requirements_resolved += 1;
                    wanted.entry(id).or_default().insert(cid);
                    reverse.entry(cid).or_default().insert(id);
                }
                None => rep.requirements_unresolved += 1,
            }
        }
    }
    let have = |c: &Value| -> BTreeSet<(u64, String)> {
        c.pointer("/local_state/context/relationships")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|r| Some((r.get("target_id")?.as_u64()?, r.get("relation_type")?.as_str()?.to_string()))).collect())
            .unwrap_or_default()
    };
    let edge = |t: u64, kind: &str| json!({ "target_id": t, "relation_type": kind, "discovered_via": "ToolOutput", "graph_hops": null });
    let mut jobs: Vec<(u64, Vec<Value>)> = Vec::new();
    for (from, targets) in &wanted {
        jobs.push((*from, targets.iter().map(|t| edge(*t, "DependsOn")).collect()));
    }
    for (from, targets) in &reverse {
        jobs.push((*from, targets.iter().map(|t| edge(*t, "ReferencedBy")).collect()));
    }
    for (id, edges) in jobs {
        let Ok(Some(c)) = store.get_container(id).await else { continue };
        let existing = have(&c);
        let new: Vec<Value> = edges
            .into_iter()
            .filter(|e| !existing.contains(&(e["target_id"].as_u64().unwrap_or(0), e["relation_type"].as_str().unwrap_or("").to_string())))
            .collect();
        if new.is_empty() {
            continue;
        }
        let Some(mut ctx) = c.pointer("/local_state/context").cloned() else { continue };
        let Some(rels) = ctx.get_mut("relationships").and_then(|r| r.as_array_mut()) else { continue };
        let n = new.len();
        rels.extend(new);
        if store.update_container(id, json!({ "context": ctx })).await.is_ok() {
            rep.edges_added += n;
        }
    }
    if rep.edges_added > 0 || rep.containers_new > 0 {
        tracing::info!(providers = rep.providers, new_containers = rep.containers_new, resolved = rep.requirements_resolved, unresolved = rep.requirements_unresolved, edges = rep.edges_added, "provider graph: wired");
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> Vec<RegistryRow> {
        vec![
            ("browser_open".into(), vec!["open a page".into()], "http://127.0.0.1:3280/call".into()),
            ("browser_snapshot".into(), vec!["perceive".into()], "http://127.0.0.1:3280/call".into()),
            ("mesh_analyze".into(), vec!["mesh".into()], "http://127.0.0.1:3276/call".into()),
        ]
    }

    #[test]
    fn exact_id_and_exact_tool_name_resolve_and_free_text_does_not() {
        let dir = std::env::temp_dir().join(format!("pg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &dir);
        let r = reg();
        assert_eq!(resolve_provider_id("browser-mcp", &r).as_deref(), Some("browser-mcp"));
        assert_eq!(resolve_provider_id("BROWSER_OPEN", &r).as_deref(), Some("browser-mcp")); // a tool → the provider behind it
        assert_eq!(resolve_provider_id("browser", &r), None); // free text is not an identity …
        record_resolution("browser", "browser-mcp", "model-vote", "test").unwrap();
        assert_eq!(resolve_provider_id("Browser", &r).as_deref(), Some("browser-mcp")); // … until a resolution is recorded
        record_resolution("ghost", "no-such-provider", "model-vote", "test").unwrap();
        assert_eq!(resolve_provider_id("ghost", &r), None); // a resolution to an unregistered provider does not resolve
        assert!(provider_menu(&r).contains("provider_id browser-mcp — tools: browser_open, browser_snapshot"));
    }
}
