//! MODEL-OUTPUT REVIEW CAPTURE (2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14). Doctrine: garbled / multi-candidate model output is CAUGHT FOR
//! REVIEW, never dropped; no silent `{}` / `[]` on an empty or unreadable response. The modality crates extracted the JSON part of a model reply
//! with `extract_json_array` / `extract_json_object`, which returned "[]" / "{}" when no bracket pair was found — and the callers then parsed with
//! `unwrap_or_default()`, so an unreadable reply became an EMPTY result with no trace. This keeps the callers' shape (they still receive the
//! fallback) but every reply that has no bracket pair, or whose bracketed text is NOT valid JSON, is appended — whole, uncut — to
//! `<capture data dir>/model_calls/llm_unparsed_review.jsonl` with the crate, the expected kind and the reason, where the review / refinement loop reads it.
//! Call failures (`llm_zero_shot` returning Err) are recorded the same way through `record_call_failure`.
use std::io::Write;

/// Same directory + env as shared/capture.rs (`<capture data dir>/model_calls/`), so the host's capture routes and the review loop read it beside
/// `pipeline_zero_shot_calls.jsonl` (host route: GET /capture/unparsed-replies).
fn review_path() -> std::path::PathBuf {
    let dir = std::env::var("OZONE_CAPTURE_DATA_DIR").or_else(|_| std::env::var("OZONE_ZSEI_DATA_DIR")).unwrap_or_else(|_| "zsei_data".to_string());
    std::path::Path::new(&dir).join("model_calls").join("llm_unparsed_review.jsonl")
}

fn append(mut rec: serde_json::Value) {
    // trace spine (same as capture.rs): joins the row to the run that caused it
    if let Ok(t) = std::env::var("OZONE_TRACE_ID") { if !t.is_empty() { rec["trace_id"] = serde_json::json!(t); } }
    if let Ok(t) = std::env::var("OZONE_PARENT_SPAN") { if !t.is_empty() { rec["parent_span"] = serde_json::json!(t); } }
    let p = review_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    match std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        Ok(mut f) => { let _ = writeln!(f, "{}", rec); let _ = f.sync_data(); }
        Err(e) => eprintln!("[llm_review] could not record an unreadable model reply to {}: {e}", p.display()),
    }
}

fn now_ms() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) }

/// The bracketed JSON part of `raw` (`open` .. last `close`), or `empty` when there is none. Unreadable replies are recorded for review.
pub fn extract_reviewed(raw: &str, open: char, close: char, empty: &str, crate_name: &str) -> String {
    let kind = if open == '[' { "array" } else { "object" };
    match (raw.find(open), raw.rfind(close)) {
        (Some(s), Some(e)) if e >= s => {
            let part = &raw[s..=e];
            if let Err(err) = serde_json::from_str::<serde_json::Value>(part) {
                append(serde_json::json!({"ts_ms": now_ms(), "crate": crate_name, "expected": kind, "reason": format!("bracketed text is not valid JSON: {err}"), "raw": raw}));
            }
            part.to_string()
        }
        _ => {
            append(serde_json::json!({"ts_ms": now_ms(), "crate": crate_name, "expected": kind, "reason": format!("no {open}…{close} pair in the reply"), "raw": raw}));
            empty.to_string()
        }
    }
}

/// A model CALL that failed (no reply at all) — recorded so the empty result the caller returns is traceable.
pub fn record_call_failure(crate_name: &str, prompt_head: &str, error: &str) {
    append(serde_json::json!({"ts_ms": now_ms(), "crate": crate_name, "expected": "reply", "reason": format!("model call failed: {error}"), "prompt_head": prompt_head.chars().take(400).collect::<String>()}));
}
