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
