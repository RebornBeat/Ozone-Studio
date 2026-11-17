//! CHAT → CONSCIOUSNESS (operator 2026-11-17: "when we prompt in the meta chat or a project chat it should feed the meta feed with the tasks and all …
//! it all feeds in, so the consciousness should reply or fire automatically as well").
//!
//! Until now a chat turn was classified `LoopInternal` and never woke or informed the meta loops: the I-Loop saw tasks, findings and AMT candidates but
//! not what the operator had just asked. Every persisted chat turn (global/meta chat, workspace chat, project chat) now appends one record here and
//! raises a meta ripple; the I-Loop reads the UNHANDLED records as signals beside the others, reflects (its reflection is a CONSCIOUSNESS_RESPONSE,
//! tagged with the chat scopes that fed it, voiced by the voice loop), and marks them handled only after a reflection was persisted.
//!
//! The record carries the FULL prompt (never cut); the response text stays in the chat store (`chat/<scope>/…`), this is the signal, not a copy.

use std::io::Write;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("consciousness")
}
fn path() -> PathBuf {
    dir().join("chat_signals.jsonl")
}
fn cursor_path() -> PathBuf {
    dir().join("chat_signal_cursor.json")
}
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `proj:N` | `ws:N` | `scope:global` — the scope markers the rest of the system already uses.
pub fn scope_marker(project_id: Option<u64>, workspace_id: Option<u64>) -> String {
    match (project_id, workspace_id) {
        (Some(p), _) => format!("proj:{p}"),
        (None, Some(w)) => format!("ws:{w}"),
        _ => "scope:global".to_string(),
    }
}

/// Append one chat-turn signal and raise the meta ripple. Loud but non-fatal (a failed signal never delays the user's answer).
pub fn append(project_id: Option<u64>, workspace_id: Option<u64>, task_id: Option<u64>, prompt: &str, success: bool, needs_clarification: bool, error: Option<&str>) {
    let _ = std::fs::create_dir_all(dir());
    let row = serde_json::json!({
        "at": now_secs(),
        "scope": scope_marker(project_id, workspace_id),
        "task_id": task_id,
        "prompt": prompt,
        "outcome": if needs_clarification { "needs-clarification" } else if success { "answered" } else { "failed" },
        "error": error,
    });
    match std::fs::OpenOptions::new().create(true).append(true).open(path()) {
        Ok(mut f) => {
            if let Err(e) = writeln!(f, "{row}") {
                tracing::warn!(error = %e, "chat signal: could not append");
                return;
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "chat signal: could not open the signal file");
            return;
        }
    }
    crate::orchestrator::ripple_class::emit_finding("ChatTurn");
}

fn rows() -> Vec<serde_json::Value> {
    std::fs::read_to_string(path()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn cursor() -> usize {
    std::fs::read_to_string(cursor_path()).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// Unhandled chat signals as (stable key for change detection, text for the reflection, scope), oldest first.
pub fn unhandled() -> Vec<(String, String, String)> {
    let all = rows();
    let c = cursor().min(all.len());
    all.into_iter().skip(c).map(|r| render(&r, false)).collect()
}

/// The most recent already-handled chat signals (history for the reflection), newest first.
pub fn recent_handled(n: usize) -> Vec<(String, String)> {
    let all = rows();
    let c = cursor().min(all.len());
    all.into_iter().take(c).rev().take(n).map(|r| { let (k, t, _) = render(&r, true); (k, t) }).collect()
}

/// Number of records currently on file — taken BEFORE a reflection so exactly those records are marked handled after it.
pub fn count() -> usize {
    rows().len()
}

/// Mark the first `upto` records handled (called only after a reflection was persisted).
pub fn mark_handled(upto: usize) {
    let _ = std::fs::create_dir_all(dir());
    let cur = cursor();
    if upto > cur {
        let _ = std::fs::write(cursor_path(), upto.to_string());
    }
}

fn render(r: &serde_json::Value, handled: bool) -> (String, String, String) {
    let at = r["at"].as_i64().unwrap_or(0);
    let scope = r["scope"].as_str().unwrap_or("scope:global").to_string();
    let chat = if scope == "scope:global" { "meta chat".to_string() } else { format!("{} chat", scope.replace(':', " ")) };
    let key = format!("({at}) chat:{scope}:{}", r["task_id"]);
    let tag = if handled { r["outcome"].as_str().unwrap_or("handled").to_string() } else { "chat turn".to_string() };
    let text = format!(
        "[{tag}] ({}) the operator prompted in the {chat}: {} — outcome {}{}",
        crate::orchestrator::run_spans::when(at),
        r["prompt"].as_str().unwrap_or(""),
        r["outcome"].as_str().unwrap_or("?"),
        r["error"].as_str().map(|e| format!(" ({e})")).unwrap_or_default()
    );
    (key, text, scope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_follow_the_markers_the_system_uses() {
        assert_eq!(scope_marker(Some(12), Some(3)), "proj:12");
        assert_eq!(scope_marker(None, Some(3)), "ws:3");
        assert_eq!(scope_marker(None, None), "scope:global");
    }

    #[test]
    fn signals_are_unhandled_until_a_reflection_marks_them() {
        let d = std::env::temp_dir().join(format!("chat-signal-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &d);
        append(None, None, Some(7), "hello meta", true, false, None);
        append(Some(5), None, Some(8), "build the thing", false, false, Some("boom"));
        let u = unhandled();
        assert_eq!(u.len(), 2);
        assert!(u[0].1.contains("meta chat") && u[0].1.contains("hello meta"));
        assert!(u[1].1.contains("proj 5 chat") && u[1].1.contains("failed") && u[1].1.contains("boom"));
        assert_eq!(u[1].2, "proj:5");
        let n = count();
        mark_handled(n);
        assert!(unhandled().is_empty());
        assert_eq!(recent_handled(5).len(), 2);
    }
}
