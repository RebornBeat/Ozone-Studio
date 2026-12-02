//! AUTOMATIC judged code relations (operator 2026-12-01: "sure, run it automatically"). Whenever a code graph is created for a project (the code pipeline's `CreateGraph`
//! crossing the executor seam), the project's `SimilarTo` relations are re-judged by the code pipeline's `JudgeProjectRelations` action, in the background.
//!
//! No time constant decides "settled": one run per project at a time; a graph created WHILE a run is in flight marks the project dirty and the run is repeated once it ends
//! (so the last run always sees every graph). Re-runs are cheap in model calls: the pipeline carries over every verdict whose pair of source fingerprints is unchanged, so only
//! new / changed pairs are judged. Only `SimilarTo` runs automatically (`k` = 1: each function's nearest neighbour, ties kept); `AlternativeTo` / `RelatesTo` / `Refactors` and
//! a wider `k` are explicit actions (POST /pipeline/execute). Switch: `OZONE_CODE_RELATIONS_AUTO=0`. The result lands in the project's semantic sidecar
//! (`graphs/code_semantic_<project>.json`, GET /capture/code-relations); failures are logged and the next graph creation retries — nothing is dropped.

use crate::pipeline::PipelineRegistry;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::RwLock;

/// project id → (a run is in flight, a graph arrived during it)
static STATE: Mutex<Option<HashMap<u64, (bool, bool)>>> = Mutex::new(None);

pub fn note_code_graph(registry: Arc<RwLock<PipelineRegistry>>, project_id: u64) {
    if project_id == 0 || std::env::var("OZONE_CODE_RELATIONS_AUTO").map(|v| v == "0").unwrap_or(false) {
        return;
    }
    {
        let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let e = g.get_or_insert_with(HashMap::new).entry(project_id).or_insert((false, false));
        if e.0 {
            e.1 = true; // a run is in flight: repeat once it ends
            return;
        }
        *e = (true, false);
    }
    tokio::spawn(async move {
        let exec = super::adapters::RegistryExecutorAdapter { registry };
        loop {
            let input = serde_json::json!({ "action": { "type": "JudgeProjectRelations", "project_id": project_id, "relation": "SimilarTo", "k": 1 } });
            match super::PipelineExecutor::execute(&exec, 101, input).await {
                Ok(v) => tracing::info!(project_id, result = %v.get("relation_judgements").map(|r| r.to_string()).unwrap_or_default(), "[code-relations] SimilarTo judged"),
                Err(e) => tracing::warn!(project_id, error = %e, "[code-relations] SimilarTo run failed (the next code graph creation retries)"),
            }
            let again = {
                let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
                let e = g.get_or_insert_with(HashMap::new).entry(project_id).or_insert((true, false));
                if e.1 { e.1 = false; true } else { e.0 = false; false }
            };
            if !again { break; }
        }
    });
}


// ── REFACTORS from the version history (2026-12-01) ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
// The diff is the history store's (`src/history`, git-mcp): no diff code in the pipeline. When a code graph is created for a file that has at least two recorded versions, the
// newest two are diffed; every REPLACEMENT in that diff — a run of removed lines directly followed by a run of added lines — is a (before, after) pair, and the pairs go to the
// code pipeline's `JudgeRefactors` (strength-N yes/no each; a (file, from, to) is never judged twice). Switch: `OZONE_CODE_REFACTORS_AUTO=0`.

/// (removed block, added block) pairs from the hunks of `history::diff::diff_versions`.
pub fn replacement_pairs(diff: &serde_json::Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for h in diff.get("hunks").and_then(|h| h.as_array()).cloned().unwrap_or_default() {
        let (mut removed, mut added): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let flush = |removed: &mut Vec<String>, added: &mut Vec<String>, out: &mut Vec<(String, String)>| {
            if !removed.is_empty() && !added.is_empty() { out.push((removed.join("\n"), added.join("\n"))); }
            removed.clear();
            added.clear();
        };
        for l in h.get("lines").and_then(|l| l.as_array()).cloned().unwrap_or_default() {
            let Some(l) = l.as_str() else { continue };
            let (sign, text) = l.split_at(l.chars().next().map(|c| c.len_utf8()).unwrap_or(0));
            match sign {
                "-" => { if !added.is_empty() { flush(&mut removed, &mut added, &mut out); } removed.push(text.to_string()); }
                "+" => added.push(text.to_string()),
                _ => flush(&mut removed, &mut added, &mut out),
            }
        }
        flush(&mut removed, &mut added, &mut out);
    }
    out
}

pub fn note_code_file(registry: Arc<RwLock<PipelineRegistry>>, project_id: u64, file_path: String) {
    if project_id == 0 || file_path.is_empty() || std::env::var("OZONE_CODE_REFACTORS_AUTO").map(|v| v == "0").unwrap_or(false) {
        return;
    }
    tokio::spawn(async move {
        let hist = crate::history::shared();
        let Some(id) = hist.id_for_path(&file_path) else { return };
        let Ok(rows) = hist.list("file", &id) else { return };
        let live: Vec<&crate::history::VersionRow> = rows.iter().filter(|r| !r.erased).collect();
        if live.len() < 2 { return; }
        let (from, to) = (live[live.len() - 2], live[live.len() - 1]);
        let (Ok(a), Ok(b)) = (hist.read_version("file", &id, from.v), hist.read_version("file", &id, to.v)) else { return };
        let diff = crate::history::diff::diff_versions(&a, &b, &from.chunks, &to.chunks);
        let pairs = replacement_pairs(&diff);
        if pairs.is_empty() { return; }
        // one Refactors writer at a time (the sidecar file is read-modify-write): an async mutex held across the pipeline call
        static REFACTORS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _guard = REFACTORS_LOCK.lock().await;
        let exec = super::adapters::RegistryExecutorAdapter { registry };
        let input = serde_json::json!({ "action": { "type": "JudgeRefactors", "project_id": project_id, "file": file_path, "from_version": from.v, "to_version": to.v, "pairs": pairs } });
        match super::PipelineExecutor::execute(&exec, 101, input).await {
            Ok(v) => tracing::info!(project_id, file = %file_path, result = %v.get("relation_judgements").map(|r| r.to_string()).unwrap_or_default(), "[code-relations] Refactors judged"),
            Err(e) => tracing::warn!(project_id, file = %file_path, error = %e, "[code-relations] Refactors run failed"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_run_of_removed_lines_followed_by_added_lines_is_one_replacement_pair() {
        let diff = serde_json::json!({ "hunks": [ { "header": "@@", "lines": [" keep", "-old a", "-old b", "+new a", "+new b", "+new c", " keep2", "-only removed", " keep3", "+only added"] } ] });
        let p = replacement_pairs(&diff);
        assert_eq!(p, vec![("old a\nold b".to_string(), "new a\nnew b\nnew c".to_string())]);
    }
}
