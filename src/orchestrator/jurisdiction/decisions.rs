//! THE DECISIONS OF THE JURISDICTION SPACE (operator 2026-12-31: a decision is "saved with it on the graph", kept indefinitely, and the consciousness reviews it).
//!
//! Every JUDGED jurisdiction review (call site #35) is one row of `jurisdiction_judgments.jsonl` and, from there, one `JurisdictionDecision` container under
//! `/Jurisdiction`: verdict, full reasoning, the laws cited (`JurisdictionScope` edges to their rule sets), review id, task, and who decided (the judge or the operator).
//! The judged content is a hash only. The row is written first (durable), the container is made from it by `graph_once` (the 15 s awaiting loop), so a crash or a busy store
//! loses nothing. An unjudged review is not a decision: it is an awaiting item. Nothing here is ever trimmed.

use super::super::StoreAccess;
use super::CitedLaw;
use serde_json::{json, Value};
use std::path::Path;

pub const LOG_FILE: &str = "jurisdiction_judgments.jsonl";
const CURSOR_FILE: &str = "jurisdiction_judgments_graphed.json";

/// Record one judged review.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(data_dir: &str, review_id: &str, kind: &str, action: &str, content_hash: &str, verdict: &str, reasoning: &str, cited: &[CitedLaw], by_operator: bool, task_id: Option<u64>, rules_fp: &str) {
    let at = chrono::Utc::now().timestamp_millis();
    let row = json!({
        "id": decision_id(review_id, at), "at": at, "review_id": review_id, "review_kind": kind, "action": action, "content_hash": content_hash, "verdict": verdict,
        "reasoning": reasoning, "cited": cited, "decided_by": if by_operator { "operator" } else { "judge" }, "task_id": task_id, "rules_fp": rules_fp,
    });
    crate::durable_write::append_json(Path::new(data_dir).join(LOG_FILE), &row);
}

fn decision_id(review_id: &str, at: i64) -> String {
    format!("jd-{}", &blake3::hash(format!("{review_id}|{at}").as_bytes()).to_hex()[..16])
}

/// The judged decisions since `since_ms`, oldest first.
pub(crate) fn read_since(data_dir: &str, since_ms: i64) -> Vec<Value> {
    crate::durable_write::read_jsonl::<Value>(Path::new(data_dir).join(LOG_FILE)).into_iter().filter(|r| r["at"].as_i64().unwrap_or(0) >= since_ms).collect()
}

/// The laws a decision row cites, as `scope:topic`.
pub(crate) fn cited_labels(row: &Value) -> Vec<String> {
    row["cited"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| format!("{}:{}", c["scope"].as_str().unwrap_or("?"), c["topic"].as_str().unwrap_or("?")))
        .collect()
}

/// The final jurisdiction reviews made before this log existed, once: they carry no cited laws and no task (`cited` is absent, never guessed) and keep the wording they were
/// recorded with (`Proceed` / `Decline`).
fn earlier_reviews(data_dir: &str, known: &[Value]) -> Vec<Value> {
    let have: std::collections::HashSet<&str> = known.iter().filter_map(|r| r["review_id"].as_str()).collect();
    crate::durable_write::read_jsonl::<Value>(Path::new(data_dir).join("model_calls/decision_review.jsonl"))
        .into_iter()
        .filter(|r| r["final"].as_bool() == Some(true) && matches!(r["review_kind"].as_str(), Some(k) if k.starts_with("jurisdiction") || k.starts_with("mcp-") || k.starts_with("pipeline-execute")))
        .filter_map(|r| {
            let verdict = match r["decision"].as_str()? {
                "proceed" | "allow" => "Proceed",
                "decline" | "block" => "Decline",
                _ => return None,
            };
            let review_id = r["review_id"].as_str().filter(|id| !have.contains(id))?;
            let at = chrono::DateTime::parse_from_rfc3339(r["ts"].as_str()?).ok()?.timestamp_millis();
            Some(json!({
                "id": decision_id(review_id, at), "at": at, "review_id": review_id, "review_kind": r["review_kind"], "verdict": verdict, "reasoning": r["reasoning_preview"],
                "decided_by": "judge", "imported_from": "decision_review.jsonl",
            }))
        })
        .collect()
}

fn container_of(row: &Value, body_path: &str) -> Value {
    let g = |k: &str| row[k].as_str().unwrap_or("").to_string();
    let verdict = g("verdict");
    let secs = (row["at"].as_i64().unwrap_or(0) / 1000).max(0);
    let day = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, 0).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
    let mut keywords = vec![
        "kind:jurisdiction_decision".to_string(),
        g("id"),
        format!("verdict:{}", verdict.to_lowercase()),
        format!("review:{}", g("review_id")),
        format!("decided_by:{}", g("decided_by")),
        "scope:global".to_string(),
    ];
    keywords.extend(row["task_id"].as_u64().map(|t| format!("task:{t}")));
    for l in cited_labels(row) {
        let k = format!("law:{l}");
        if !keywords.contains(&k) {
            keywords.push(k);
        }
    }
    json!({
        "global_state": {"container_id": 0, "child_count": 0, "version": 1, "parent_id": crate::types::container::JURISDICTION_ROOT_ID, "child_ids": []},
        "local_state": {
            "metadata": {
                "container_type": "JurisdictionDecision", "modality": "Unknown", "created_at": secs, "updated_at": secs, "provenance": "jurisdiction-review", "permissions": 0,
                "owner_id": 0, "name": format!("Decision {day}: {verdict} ({})", g("review_kind")), "materialized_path": format!("/Jurisdiction/Decisions/{day}/{}", g("id"))
            },
            "context": {
                "categories": [], "methodologies": [], "keywords": keywords, "topics": ["jurisdiction-decision"], "relationships": [], "learned_associations": [], "embedding": null
            },
            "storage": {"db_shard_id": null, "vector_index_ref": null, "object_store_path": body_path, "compression_type": "None"},
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": vec![0u8; 32], "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
        }
    })
}

/// Put every decision row that is not on the graph yet there. Resumes at the saved line; a failure stops the pass and the same row is tried on the next one. Returns the
/// rows that became containers now (the consciousness reviews them).
pub(crate) async fn graph_once(store: &dyn StoreAccess, data_dir: &str) -> Vec<Value> {
    let cursor_path = Path::new(data_dir).join(CURSOR_FILE);
    let done = crate::durable_write::read_to_string(&cursor_path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["graphed"].as_u64());
    let mut rows = crate::durable_write::read_jsonl::<Value>(Path::new(data_dir).join(LOG_FILE));
    let Some(done) = done else {
        // the first pass on this instance: the earlier reviews join the log, and the next pass starts at its top
        for r in earlier_reviews(data_dir, &rows) {
            crate::durable_write::append_json(Path::new(data_dir).join(LOG_FILE), &r);
        }
        crate::durable_write::replace(&cursor_path, json!({ "graphed": 0 }).to_string().into_bytes());
        return Vec::new();
    };
    let mut made: Vec<Value> = Vec::new();
    for (n, row) in rows.drain(..).enumerate().skip(done as usize) {
        let id = row["id"].as_str().unwrap_or("").to_string();
        // the row a crash left between its container and the cursor is found by its own id
        let exists = match store.search_by_keywords(&[id.clone()], Some("JurisdictionDecision")).await {
            Ok(found) => !found.is_empty(),
            Err(_) => return made,
        };
        if !exists && !id.is_empty() {
            let rel = format!("jurisdiction/decisions/{id}.json");
            crate::durable_write::replace(Path::new(data_dir).join(&rel), serde_json::to_vec_pretty(&row).unwrap_or_default());
            let scopes: Vec<String> = row["cited"].as_array().into_iter().flatten().filter_map(|c| c["scope"].as_str().map(String::from)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let mut container = container_of(&row, &rel);
            let edges: Vec<Value> = super::rule_set_ids_for_scopes(store, &scopes)
                .await
                .into_iter()
                .map(|t| json!({ "target_id": t, "relation_type": "JurisdictionScope", "discovered_via": "Manual", "graph_hops": null, "verification": null }))
                .collect();
            container["local_state"]["context"]["relationships"] = Value::Array(edges);
            if let Err(e) = store.create_container(crate::types::container::JURISDICTION_ROOT_ID, container).await {
                tracing::warn!(decision = %id, error = %e, "jurisdiction decision not graphed yet (retried)");
                return made;
            }
            made.push(row);
        }
        crate::durable_write::replace(&cursor_path, json!({ "graphed": n + 1 }).to_string().into_bytes());
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Store(Mutex<Vec<Value>>);
    #[async_trait::async_trait]
    impl StoreAccess for Store {
        async fn query(&self, _q: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn traverse(&self, _r: Value) -> Result<Value, String> { Err("unused".into()) }
        async fn create_container(&self, _p: u64, c: Value) -> Result<u64, String> {
            // the real store refuses JSON that is not a Container
            let _: crate::types::container::Container = serde_json::from_value(c.clone()).map_err(|e| e.to_string())?;
            let mut all = self.0.lock().unwrap();
            all.push(c);
            Ok(all.len() as u64)
        }
        async fn update_container(&self, _id: u64, _u: Value) -> Result<(), String> { Ok(()) }
        async fn get_container(&self, _id: u64) -> Result<Option<Value>, String> { Ok(None) }
        async fn search_by_keywords(&self, k: &[String], t: Option<&str>) -> Result<Vec<u64>, String> {
            if t == Some("JurisdictionRuleSet") {
                return Ok(vec![77]);
            }
            let all = self.0.lock().unwrap();
            Ok(all.iter().enumerate().filter(|(_, c)| c.pointer("/local_state/context/keywords").and_then(|x| x.as_array()).map_or(false, |a| a.iter().any(|x| x.as_str() == Some(k[0].as_str())))).map(|(i, _)| i as u64 + 1).collect())
        }
        async fn get_categories(&self, _m: &str) -> Result<Vec<u64>, String> { Ok(vec![]) }
    }

    #[tokio::test]
    async fn a_judged_review_becomes_one_node_with_its_law_and_earlier_reviews_join_once() {
        let dir = std::env::temp_dir().join(format!("oz-jd-{}-{}", std::process::id(), chrono::Utc::now().timestamp_micros()));
        std::fs::create_dir_all(dir.join("model_calls")).unwrap();
        let d = dir.to_string_lossy().to_string();
        std::fs::write(
            dir.join("model_calls/decision_review.jsonl"),
            concat!(
                r#"{"ts":"2026-11-20T10:00:00+00:00","decision":"decline","final":true,"review_kind":"mcp-call","review_id":"old","reasoning_preview":"because"}"#, "\n",
                r#"{"ts":"2026-11-20T10:00:00+00:00","decision":"review_pending","final":true,"review_kind":"mcp-call","review_id":"open"}"#, "\n",
                r#"{"ts":"2026-11-20T10:00:00+00:00","decision":"proceed","final":true,"review_kind":"assistant-proposal","review_id":"other"}"#, "\n"
            ),
        )
        .unwrap();
        let store = Store::default();
        let law = CitedLaw { scope: "national:do".into(), topic: "personal data".into(), source: "Ley 172-13".into(), verdict: "Block".into() };
        record(&d, "r1", "jurisdiction-plan", "a plan", "hash", "Block", "the full reasoning", &[law], false, Some(9), "fp");
        assert_eq!(graph_once(&store, &d).await.len(), 0, "the first pass only brings the earlier reviews in");
        assert_eq!(graph_once(&store, &d).await.len(), 2, "the new decision and the earlier final one; not the open review, not another kind");
        assert_eq!(graph_once(&store, &d).await.len(), 0, "each decision is one node");
        let all = store.0.lock().unwrap();
        let new = all.iter().find(|c| c.to_string().contains("task:9")).unwrap();
        assert_eq!(new.pointer("/local_state/context/relationships/0/target_id"), Some(&json!(77)));
        assert!(new.to_string().contains("verdict:block") && new.to_string().contains("law:national:do:personal data"));
        let body = std::fs::read_to_string(dir.join(new.pointer("/local_state/storage/object_store_path").unwrap().as_str().unwrap())).unwrap();
        assert!(body.contains("the full reasoning"));
        assert_eq!(read_since(&d, 0).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
