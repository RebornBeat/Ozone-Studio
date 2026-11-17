//! THE EARS — what the system has HEARD, as graph entities (docs/LEXICON_AND_EARS_ARCHITECTURE_2026-11-17.md §3).
//!
//! The audio modality's `Identify` action (a bootstrap sound-event detector run as a tool) returns presence spans per sound class. This module turns every such
//! detection into the natural-learning store:
//!   * `SoundClass` (`ContainerType::SoundClass`) — one per class the system has heard (speech, a bark, an engine, a species call …), materialised on first hearing,
//!     a HIT recorded each time it is heard (`keyword_program::record_event("sound_class_heard", …)`).
//!   * `SoundEvent` (`ContainerType::SoundEvent`) — one per detected span: audio reference + start/end + labels WITH PROVENANCE (detector / human / consciousness).
//!     It links to its class (`References`, reverse `ReferencedBy`). Labels are PRESENT or ABSENT with provenance — no confidence score is stored (doctrine).
//! These events are the training set for the system's OWN detector (trainer, held-out gated) and the substrate for human-voice learning and self-hearing.
//! LOCAL ONLY: a human voice is personal/biometric data; SoundEvents are never announced to peers and raw audio is referenced, not copied.

use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::orchestrator::StoreAccess;

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("ears")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// One detected span as the audio modality returns it.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Span {
    pub label: String,
    pub start_time: f32,
    pub end_time: f32,
    #[serde(default)]
    pub detector: String,
}

/// Parse the audio pipeline's `Identify` output (`result` = a list of spans).
pub fn spans_from_result(result: &serde_json::Value) -> Vec<Span> {
    result.as_array().map(|a| a.iter().filter_map(|v| serde_json::from_value::<Span>(v.clone()).ok()).collect()).unwrap_or_default()
}

/// The audio pipeline's `Identify` OUTPUT in either shape the executor hands back — the output map itself `{success, action, result:[spans]}`, or that map under a
/// `result` key. `Err` = the pipeline reported a failure (its own message); `Ok(vec![])` = it listened and heard no class.
pub fn spans_from_pipeline_output(out: &serde_json::Value) -> Result<Vec<Span>, String> {
    let root = match out.get("result") {
        Some(r) if r.is_object() => r,
        _ => out,
    };
    if root.get("success").and_then(|s| s.as_bool()) == Some(false) {
        return Err(root.get("error").and_then(|e| e.as_str()).unwrap_or("identify failed").to_string());
    }
    Ok(spans_from_result(root.get("result").unwrap_or(&serde_json::Value::Null)))
}

fn clean_label(l: &str) -> String {
    l.trim().to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect::<String>().trim().to_string()
}

/// Record a detection: materialise the `SoundClass` on first hearing, create one `SoundEvent` per span linked to its class, record a hit per class. Returns the
/// event container ids. `audio_ref` is the local file path (referenced, never copied); `source` says what listened (e.g. `ears:identify`, `self-hearing`).
pub async fn record_identification(store: &Arc<dyn StoreAccess>, spans: &[Span], audio_ref: &str, source: &str) -> Vec<u64> {
    let _ = std::fs::create_dir_all(dir());
    let ledger_path = dir().join("classes.json");
    let mut classes: BTreeMap<String, u64> = std::fs::read_to_string(&ledger_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut changed = false;
    let mut events = Vec::new();
    for sp in spans {
        let label = clean_label(&sp.label);
        if label.is_empty() {
            continue;
        }
        // class: found, or recreated if its container is gone, or materialised on first hearing
        let mut cid = classes.get(&label).copied();
        if let Some(id) = cid {
            if !matches!(store.get_container(id).await, Ok(Some(_))) {
                cid = None;
            }
        }
        if cid.is_none() {
            let c = json!({
                "container_type": "SoundClass",
                "metadata": { "name": format!("sound-class:{label}"), "description": format!("Sound class '{label}' — heard by the Ears"), "created_by": "ears" },
                "context": { "keywords": [label.clone(), "sound-class", "ears"], "topics": ["sound", "hearing"] },
                "storage": { "label": label, "first_heard_at": now_secs(), "first_detector": sp.detector }
            });
            if let Ok(id) = store.create_container(0, c).await {
                classes.insert(label.clone(), id);
                changed = true;
                cid = Some(id);
            }
        }
        let ev = json!({
            "container_type": "SoundEvent",
            "metadata": { "name": format!("sound:{label}@{:.2}s", sp.start_time), "description": format!("{label} {:.2}–{:.2}s in {audio_ref}", sp.start_time, sp.end_time), "created_by": "ears" },
            "context": { "keywords": [label.clone(), "sound-event", sp.detector.clone(), source.to_string()], "topics": ["sound", "hearing"] },
            "storage": { "audio_ref": audio_ref, "start_s": sp.start_time, "end_s": sp.end_time, "labels": [{ "label": label, "provenance": format!("detector:{}", sp.detector) }], "source": source, "heard_at": now_secs() }
        });
        if let Ok(eid) = store.create_container(0, ev).await {
            if let Some(c) = cid {
                // `context.relationships` is not persisted by create (found live with the voice utterances): edges are added by update
                if let Ok(Some(ec)) = store.get_container(eid).await {
                    let _ = crate::orchestrator::method_graph::add_edges(store, eid, &ec, vec![crate::orchestrator::method_graph::relation(c, "References", "ToolOutput")]).await;
                }
                if let Ok(Some(cc)) = store.get_container(c).await {
                    let _ = crate::orchestrator::method_graph::add_edges(store, c, &cc, vec![crate::orchestrator::method_graph::relation(eid, "ReferencedBy", "ToolOutput")]).await;
                }
                crate::keyword_program::record_event("sound_class_heard", c, &[label.clone()], json!({ "source": source }));
            }
            events.push(eid);
        }
    }
    if changed {
        let _ = std::fs::write(&ledger_path, serde_json::to_string_pretty(&classes).unwrap_or_default());
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_executor_output_shapes_are_read_and_failures_surface() {
        let spans = json!([{ "label": "Speech", "start_time": 0.0, "end_time": 2.0, "detector": "yamnet" }]);
        let flat = json!({ "success": true, "action": "Identify", "result": spans });
        let nested = json!({ "result": { "success": true, "action": "Identify", "result": spans } });
        assert_eq!(spans_from_pipeline_output(&flat).unwrap().len(), 1);
        assert_eq!(spans_from_pipeline_output(&nested).unwrap().len(), 1);
        let failed = json!({ "success": false, "error": "the Ears are not configured" });
        assert_eq!(spans_from_pipeline_output(&failed).unwrap_err(), "the Ears are not configured");
        assert!(spans_from_pipeline_output(&json!({ "success": true, "result": [] })).unwrap().is_empty());
    }

    #[test]
    fn spans_parse_from_the_audio_result_and_labels_are_cleaned() {
        let r = json!([{ "label": "Speech", "start_time": 0.0, "end_time": 5.77, "detector": "yamnet" }, { "bad": 1 }]);
        let s = spans_from_result(&r);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].label, "Speech");
        assert_eq!(clean_label("  Dog, bark! "), "dog bark");
        assert!(spans_from_result(&json!(null)).is_empty());
    }
}
