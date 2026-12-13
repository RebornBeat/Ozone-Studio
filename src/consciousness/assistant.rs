//! Personal Assistant — the consciousness's operator-facing voice
//! (docs/PERSONAL_ASSISTANT_GUIDE.md §4).
//!
//! Identity (operator directive, 2026-09-30): not a flat tool, not an MCP —
//! an internal pipeline, part of consciousness: "monitoring all and
//! responding in a global or per-project format upon review as it comes
//! through the monitor." Every other loop watches something inward (amt_loop
//! watches graph-vs-AMT alignment, review watches capture-store failures,
//! meta_loop watches methodology, actors watch ripple matches) — this loop
//! watches the ORDER and speaks outward: overdue, stalled, paused-too-long,
//! meetings coming due, check-ups firing, slippage cascades.
//!
//! Budget discipline (the guide's stress gate, directive #43): the pass
//! itself is a FREE local filter over the task store — the seven trigger
//! classes are all computable from real fields (kind/due_at/remind_at/
//! progress/steps), zero model cost. Only when something actually fires does
//! the loop make ONE batched pipeline-9 call to compose the prose digest
//! (N findings, one call — never one call per finding). An idle system costs
//! zero LLM calls from this loop; a maximally noisy day stays within one
//! call per pass. On LLM failure the raw findings persist anyway — loud
//! degradation, never fabricated polish.
//!
//! TRIGGER (EVENT-DRIVEN since 2026-11-04 — supersedes the old 1800 s interval clamp): the loop wakes on a META RIPPLE
//! (`orchestrator/ripple_class.rs`; `notify_wake()` is called from the single task-ripple site `src/task/mod.rs
//! emit_task_ripple` and by the meta ripple dispatcher), with a minimum gap between paid passes (default 5 min), a startup
//! catch-up, a 6 h liveness heartbeat, and — because "due soon / overdue" has no write to ripple on — a sleep until the
//! NEXT REAL DEADLINE (`due_at`/`remind_at`) in the order. `assistant_interval_ms` is retained in config but is no longer a
//! schedule. Change detection still skips an unchanged findings set (no paid call).
//!
//! Output: ONE "assistant-check-up" insight container per firing pass via
//! the SAME `persist_insight` path the review pass uses (content via
//! object_store_path — reachable through GetContainerContent), plus the
//! derived `/assistant/feed` read route (grpc) computed on read by the SAME
//! `compute_findings` fn — one canonical implementation, no second store.

use crate::config::{AvailableModel, ModelFallbackConfig};
use crate::orchestrator::run_spans::{self, PassStats};
use crate::orchestrator::{ModelConfigOverride, PipelineExecutor, StoreAccess};
use crate::task::TaskData;
use std::sync::Arc;

#[path = "response_record.rs"]
pub mod response_record;

const PROMPT_PIPELINE_ID: u64 = 9;

/// Real safety floor — 1800s (30 min) matches amt_loop/meta_loop/i_loop's
/// proven interval exactly. Never below, whatever config says.
#[allow(dead_code)]
const MIN_INTERVAL_SECS: u64 = 1800;

/// Wake signal — poked by emit_task_ripple so real task events wake the
/// pass instantly; the interval is the fallback (amt_loop's convention).
static ASSISTANT_WAKE: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();

#[allow(dead_code)]
fn wake() -> &'static tokio::sync::Notify {
    ASSISTANT_WAKE.get_or_init(tokio::sync::Notify::new)
}

/// Wake the assistant check-up loop immediately — called from
/// emit_task_ripple (the one real task-lifecycle ripple site).
pub fn notify_wake() {
    crate::orchestrator::ripple_class::assistant_gate().wake();
}

const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;
/// A meeting whose remind/due is inside this horizon is speakable now.
const MEETING_WINDOW: u64 = 2 * HOUR;
/// Live work whose LAST real step activity is older than this is stalled.
const STALL_AFTER: u64 = DAY;
/// Paused work older than this is worth a check-up nudge.
const PAUSED_TOO_LONG: u64 = 3 * DAY;
/// Overdue beyond this is urgent (a full day past due, not minutes).
const OVERDUE_URGENT: u64 = DAY;
/// This many overdue items in one project is a cascade, not a coincidence.
const CASCADE_MIN: usize = 3;

/// One speakable finding. Every field traces to a real source — the
/// no-fabricated-anything doctrine applies to prose, not just numbers.
#[derive(Debug, Clone)]
pub struct AssistantFinding {
    /// overdue | due-soon | meeting-soon | check-up-due | stalled |
    /// paused-too-long | slippage-cascade
    pub class: &'static str,
    /// 3 = act now, 2 = today, 1 = worth knowing.
    pub severity: u8,
    pub title: String,
    pub detail: String,
    pub task_id: u64,
    pub project_id: Option<u64>,
    pub workspace_id: Option<u64>,
    pub due_at: Option<u64>,
}

impl AssistantFinding {
    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "class": self.class,
            "severity": self.severity,
            "title": self.title,
            "detail": self.detail,
            "task_id": self.task_id,
            "project_id": self.project_id,
            "workspace_id": self.workspace_id,
            "due_at": self.due_at,
        })
    }
}

fn is_active(status: &str) -> bool {
    matches!(status, "running" | "queued" | "interrupted" | "paused")
}

/// The task's last REAL activity timestamp: the newest step start/complete,
/// falling back to started_at, falling back to created_at. No guesses.
fn last_activity(t: &TaskData) -> u64 {
    let step_ts = t
        .steps
        .iter()
        .filter_map(|s| s.started_at.or(s.completed_at))
        .max();
    step_ts.or(t.started_at).unwrap_or(t.created_at)
}

fn item_name(t: &TaskData) -> String {
    let inputs = t.inputs.as_ref();
    inputs
        .and_then(|i| i.get("name"))
        .and_then(|v| v.as_str())
        .map(String::from)
        .or_else(|| {
            inputs
                .and_then(|i| i.get("prompt"))
                .and_then(|v| v.as_str())
                // Whole prompt: the cut here silently shortened what the
                // digest model reads about the task. No fixed size cap.
                .map(String::from)
        })
        .unwrap_or_else(|| format!("Task {}", t.task_id))
}

/// The FREE local significance filter — pure function, no I/O, no model.
/// The same fn backs both the derived `/assistant/feed` route and the
/// loop's pass, so the feed can never disagree with what the loop spoke.
pub fn compute_findings(tasks: &[TaskData], now: u64) -> Vec<AssistantFinding> {
    let mut out = Vec::new();

    // Per-item classes.
    for t in tasks {
        if !is_active(&t.status) {
            continue;
        }
        let name = item_name(t);

        // Meetings speak inside a 2h horizon; everything else at its due.
        if t.kind == "meeting" {
            let at = t.remind_at.or(t.due_at);
            if let Some(at) = at {
                if at > now && at <= now + MEETING_WINDOW {
                    out.push(AssistantFinding {
                        class: "meeting-soon",
                        severity: 3,
                        title: format!("Meeting soon: {}", name),
                        detail: format!(
                            "meeting \"{}\" (task {}) starts within {} h",
                            name,
                            t.task_id,
                            (at - now) / HOUR.max(1)
                        ),
                        task_id: t.task_id,
                        project_id: t.project_id,
                        workspace_id: t.workspace_id,
                        due_at: t.due_at,
                    });
                }
            }
        }

        if let Some(due) = t.due_at {
            if due < now {
                let urgent = now - due >= OVERDUE_URGENT;
                out.push(AssistantFinding {
                    class: "overdue",
                    severity: if urgent { 3 } else { 2 },
                    title: format!("Overdue: {}", name),
                    detail: format!(
                        "\"{}\" (task {}) was due {} h ago and is still {}",
                        name,
                        t.task_id,
                        (now - due) / HOUR.max(1),
                        t.status
                    ),
                    task_id: t.task_id,
                    project_id: t.project_id,
                    workspace_id: t.workspace_id,
                    due_at: t.due_at,
                });
            } else if due <= now + DAY && t.kind != "meeting" {
                out.push(AssistantFinding {
                    class: "due-soon",
                    severity: 2,
                    title: format!("Due within 24h: {}", name),
                    detail: format!("\"{}\" (task {}) is due within 24 h", name, t.task_id),
                    task_id: t.task_id,
                    project_id: t.project_id,
                    workspace_id: t.workspace_id,
                    due_at: t.due_at,
                });
            }
        }

        // A fired reminder on unfinished work is a check-up that came due.
        if let Some(rem) = t.remind_at {
            if rem <= now && t.kind != "meeting" {
                out.push(AssistantFinding {
                    class: "check-up-due",
                    severity: 2,
                    title: format!("Check-up due: {}", name),
                    detail: format!(
                        "\"{}\" (task {}) asked to be revisited at {} and is still {}",
                        name, t.task_id, rem, t.status
                    ),
                    task_id: t.task_id,
                    project_id: t.project_id,
                    workspace_id: t.workspace_id,
                    due_at: t.due_at,
                });
            }
        }

        // Stalled: live work whose last real step activity went quiet.
        if matches!(t.status.as_str(), "running" | "queued") {
            let quiet_for = now.saturating_sub(last_activity(t));
            if quiet_for >= STALL_AFTER {
                out.push(AssistantFinding {
                    class: "stalled",
                    severity: 1,
                    title: format!("Stalled: {}", name),
                    detail: format!(
                        "\"{}\" (task {}) is {} but no step activity for {} h (progress {:.0}%)",
                        name,
                        t.task_id,
                        t.status,
                        quiet_for / HOUR.max(1),
                        t.progress * 100.0
                    ),
                    task_id: t.task_id,
                    project_id: t.project_id,
                    workspace_id: t.workspace_id,
                    due_at: t.due_at,
                });
            }
        }

        // Paused too long.
        if t.status == "paused" {
            let quiet_for = now.saturating_sub(last_activity(t));
            if quiet_for >= PAUSED_TOO_LONG {
                out.push(AssistantFinding {
                    class: "paused-too-long",
                    severity: 1,
                    title: format!("Paused {}+ days: {}", PAUSED_TOO_LONG / DAY, name),
                    detail: format!(
                        "\"{}\" (task {}) has been paused for {} days",
                        name,
                        t.task_id,
                        quiet_for / DAY.max(1)
                    ),
                    task_id: t.task_id,
                    project_id: t.project_id,
                    workspace_id: t.workspace_id,
                    due_at: t.due_at,
                });
            }
        }
    }

    // Slippage cascade: >= CASCADE_MIN overdue items anchored to one
    // project — the plan for that project needs a look, said once, not
    // once per item (the per-item overdue findings above still list them).
    // Collect owned data first so the borrow on `out` ends before the
    // cascade findings are pushed onto it.
    let mut by_project: std::collections::HashMap<u64, Vec<(u64, Option<u64>)>> =
        std::collections::HashMap::new();
    for f in out.iter().filter(|f| f.class == "overdue") {
        if let Some(p) = f.project_id {
            by_project.entry(p).or_default().push((f.task_id, f.workspace_id));
        }
    }
    for (project_id, group) in by_project {
        if group.len() >= CASCADE_MIN {
            let ids: Vec<String> = group.iter().map(|(id, _)| format!("{}", id)).collect();
            out.push(AssistantFinding {
                class: "slippage-cascade",
                severity: 3,
                title: format!("Slippage cascade in project {}: {} overdue", project_id, group.len()),
                detail: format!(
                    "project {} has {} overdue items (tasks: {}) — the plan likely needs re-cutting",
                    project_id,
                    group.len(),
                    ids.join(", ")
                ),
                task_id: group[0].0,
                project_id: Some(project_id),
                workspace_id: group[0].1,
                due_at: None,
            });
        }
    }

    // Loudest first, then by due pressure. Stable order for the feed.
    out.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.task_id.cmp(&b.task_id)));
    out
}

/// Stable digest of a findings set: class + severity + task id + title per
/// finding, sorted, hashed. Titles are stable across passes (the changing
/// "N h ago" numbers live in `detail`, which is deliberately NOT part of the
/// digest), so an unchanged set hashes identically pass after pass.
fn findings_digest(findings: &[AssistantFinding]) -> String {
    let mut lines: Vec<String> = findings
        .iter()
        .map(|f| format!("{}|{}|{}|{}", f.class, f.severity, f.task_id, f.title))
        .collect();
    lines.sort();
    blake3::hash(lines.join("\n").as_bytes()).to_hex().to_string()
}

fn last_digest_path() -> std::path::PathBuf {
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    std::path::PathBuf::from(dir).join("consciousness/assistant_last_digest.json")
}

fn load_last_digest() -> Option<String> {
    std::fs::read_to_string(last_digest_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("hash").and_then(|h| h.as_str()).map(String::from))
}

fn save_last_digest(hash: &str, findings: usize) {
    let path = last_digest_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let body = serde_json::json!({ "hash": hash, "findings": findings, "at": now_secs() });
    if let Ok(json) = serde_json::to_string_pretty(&body) {
        // DURABLE (no-skip sweep 2026-11-12): temp + rename inside durable_write::replace, retried in order until applied — a failed write is
        // no longer swallowed (it was `if write.is_ok() { let _ = rename }`).
        crate::durable_write::replace(&path, json.into_bytes());
    }
}

/// One assistant pass: free filter → one batched digest call → one insight
/// container. Returns what it persisted (0 or 1 container id).
// ─────────────────────────────────────────────────────────────────────────
// FOLLOW-UP TASKS (acting half): actionable findings become REAL tasks in
// the Universal Order, deduped by a stable finding key persisted beside the
// last-digest file. Pure planner + tiny ledger; no model call.
// ─────────────────────────────────────────────────────────────────────────

/// One follow-up to create.
#[derive(Debug, Clone)]
pub struct FollowupPlan {
    /// Stable key: same condition ⇒ same key across passes/restarts.
    pub key: String,
    pub prompt: String,
    pub due_at: Option<u64>,
    pub project_id: Option<u64>,
    pub workspace_id: Option<u64>,
}

/// A meeting that ended (due/remind in the past, ≤ 24h ago) counts as
/// "ended without follow-up" when no task already carries its follow-up key.
const MEETING_ENDED_HORIZON: u64 = DAY;

/// True for a task this module created itself (`create_followups` stamps `inputs.source = "assistant-followup"`).
fn is_assistant_followup(t: &TaskData) -> bool {
    t.inputs
        .as_ref()
        .and_then(|i| i.get("source"))
        .and_then(|v| v.as_str())
        == Some("assistant-followup")
}

/// Pure planner. Overdue/today alignment with the Order: "overdue" =
/// `due_at < now` on an active item, "today" = due within the next 24 h —
/// the same boundaries `compute_findings` uses, so a follow-up is never
/// planned for something the feed would not call overdue/due-soon.
pub fn plan_followups(all: &[TaskData], findings: &[AssistantFinding], now: u64) -> Vec<FollowupPlan> {
    let mut out: Vec<FollowupPlan> = Vec::new();

    // Slippage cascade → one re-plan task per project (not one per item).
    for f in findings.iter().filter(|f| f.class == "slippage-cascade") {
        if let Some(p) = f.project_id {
            out.push(FollowupPlan {
                key: format!("cascade:{}", p),
                prompt: format!("Re-plan project {}: {}", p, f.detail),
                due_at: Some(now + DAY),
                project_id: Some(p),
                workspace_id: f.workspace_id,
            });
        }
    }

    // Urgent overdue (severity 3) not already covered by a cascade.
    let cascaded: std::collections::HashSet<u64> = findings
        .iter()
        .filter(|f| f.class == "slippage-cascade")
        .filter_map(|f| f.project_id)
        .collect();
    for f in findings.iter().filter(|f| f.class == "overdue" && f.severity >= 3) {
        if f.project_id.map(|p| cascaded.contains(&p)).unwrap_or(false) {
            continue;
        }
        out.push(FollowupPlan {
            key: format!("overdue:{}", f.task_id),
            prompt: format!("Resolve overdue item: {}", f.detail),
            due_at: Some(now + DAY),
            project_id: f.project_id,
            workspace_id: f.workspace_id,
        });
    }

    // Meetings that ended without a follow-up task.
    for t in all.iter().filter(|t| t.kind == "meeting") {
        let at = match t.due_at.or(t.remind_at) {
            Some(a) => a,
            None => continue,
        };
        if at < now && now - at <= MEETING_ENDED_HORIZON {
            out.push(FollowupPlan {
                key: format!("meeting-followup:{}", t.task_id),
                prompt: format!(
                    "Follow up on meeting \"{}\" (task {}): capture decisions, actions, owners",
                    item_name(t),
                    t.task_id
                ),
                due_at: Some(now + DAY),
                project_id: t.project_id,
                workspace_id: t.workspace_id,
            });
        }
    }
    out
}

/// What one queued assistant-made follow-up resolved to (2026-12-12). The planner keeps planning; this is what ACTS on what it planned.
/// A follow-up was a queued item no one took (src/task/mod.rs: the queue processor is deliberately not started; the AMT loop avoids it by
/// executing its own tasks). Measured live: 151 queued, nested six deep, because an unacted follow-up is itself an active item with a due
/// date, so a day later it is overdue and earns its own follow-up. Acting on each follow-up ends that: a completed task is not active, so
/// it can never be overdue, and the key `overdue:<id>` in the ledger keeps one follow-up per item.
#[derive(Debug, Clone)]
pub struct FollowupResolution {
    pub followup_id: u64,
    /// superseded | item-gone | item-not-active | item-not-overdue | proposal-recorded
    pub outcome: &'static str,
    pub reason: String,
    /// Present when the follow-up hands the item to the operator: a review row in the existing S10 store (`proposals::record_pending`),
    /// kind Notification — the row IS the notification and Proceed acknowledges it (PERSONAL_ASSISTANT_GUIDE §4.3: the assistant never
    /// reorders the operator's plan; it proposes).
    pub draft: Option<crate::consciousness::proposals::ProposalDraft>,
}

/// Pure: decide what each queued assistant-made follow-up resolves to, from the real task records and the clock alone (no model call).
pub fn resolve_followups(all: &[TaskData], now: u64) -> Vec<FollowupResolution> {
    use crate::consciousness::proposals::{ProposalDraft, ProposalKind};
    let mut out = Vec::new();
    for t in all.iter().filter(|t| t.status == "queued" && is_assistant_followup(t)) {
        let key = t.inputs.as_ref().and_then(|i| i.get("finding_key")).and_then(|v| v.as_str()).unwrap_or("");
        let prompt = t.inputs.as_ref().and_then(|i| i.get("prompt")).and_then(|v| v.as_str()).unwrap_or("");
        let handoff = |class: &str, task_id: u64, rationale: String| ProposalDraft {
            kind: ProposalKind::Notification,
            class: class.to_string(),
            tool: "none".to_string(),
            input: serde_json::json!({ "followup_task_id": t.task_id, "finding_key": key }),
            rationale,
            task_id,
        };
        let res = if let Some(id) = key.strip_prefix("overdue:").and_then(|n| n.parse::<u64>().ok()) {
            match all.iter().find(|n| n.task_id == id) {
                None => ("item-gone", format!("the item it names (task {id}) no longer exists"), None),
                Some(n) if is_assistant_followup(n) => (
                    "superseded",
                    format!("the item it names (task {id}) is itself an assistant follow-up; that follow-up is resolved on its own record, which closes the chain"),
                    None,
                ),
                Some(n) if !is_active(&n.status) => ("item-not-active", format!("the item it names (task {id}) is {}", n.status), None),
                Some(n) if n.due_at.map_or(true, |d| d >= now) => ("item-not-overdue", format!("the item it names (task {id}) is no longer overdue"), None),
                Some(n) => {
                    let hours = now.saturating_sub(n.due_at.unwrap_or(now)) / 3600;
                    let name = n.inputs.as_ref().and_then(|i| i.get("name").or_else(|| i.get("prompt"))).and_then(|v| v.as_str()).unwrap_or("(unnamed)");
                    (
                        "proposal-recorded",
                        format!("task {id} is {hours} h overdue; handed to the operator as a review row (close, reschedule or keep)"),
                        Some(handoff("overdue", id, format!("overdue item {id} \"{}\" is {hours} h past due and still {} — close it, reschedule it or keep it? (follow-up task {})", name.chars().take(120).collect::<String>(), n.status, t.task_id))),
                    )
                }
            }
        } else {
            // cascade:<project> and meeting-followup:<task> and anything else this planner makes: the follow-up IS the notification
            let anchor = key.rsplit(':').next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(t.task_id);
            ("proposal-recorded", "handed to the operator as a review row".to_string(), Some(handoff(key.split(':').next().unwrap_or("followup"), anchor, format!("{} (follow-up task {})", prompt.chars().take(200).collect::<String>(), t.task_id))))
        };
        out.push(FollowupResolution { followup_id: t.task_id, outcome: res.0, reason: res.1, draft: res.2 });
    }
    out
}

/// Apply the resolutions: record each hand-off as a review row, then complete the follow-up with what it resolved to (its record keeps the
/// outcome and the reason). Nothing is deleted. A follow-up whose row could not be written stays queued and is retried next pass.
async fn apply_followup_resolutions(
    tasks: &Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
    resolutions: Vec<FollowupResolution>,
    notes: &mut Vec<String>,
) -> usize {
    let mut done = 0usize;
    for r in resolutions {
        if let Some(d) = r.draft.clone() {
            let before = notes.len();
            crate::consciousness::proposals::record_pending(vec![d], notes);
            if notes[before..].iter().any(|n| n.contains("NOT recorded")) {
                continue; // the hand-off was not written: leave the follow-up queued, retry next pass
            }
        }
        let outputs = serde_json::json!({ "resolved_by": "assistant", "outcome": r.outcome, "reason": r.reason });
        let res = tasks.write().await.complete_task(r.followup_id, Some(outputs), 0).await;
        match res {
            Ok(()) => {
                done += 1;
                tracing::info!(task_id = r.followup_id, outcome = r.outcome, "assistant: follow-up resolved");
            }
            Err(e) => notes.push(format!("follow-up {} not completed: {}", r.followup_id, e)),
        }
    }
    done
}

fn followup_ledger_path() -> std::path::PathBuf {
    last_digest_path().with_file_name("assistant_followups.json")
}

fn load_followup_keys() -> std::collections::HashMap<String, u64> {
    std::fs::read_to_string(followup_ledger_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_followup_keys(m: &std::collections::HashMap<String, u64>) {
    let path = followup_ledger_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(m) {
        crate::durable_write::replace(&path, json.into_bytes()); // durable, retried until applied (no-skip sweep 2026-11-12)
    }
}

/// Create the planned follow-ups not already in the ledger. Returns the
/// number created. A failed enqueue is logged and NOT recorded (retried
/// next pass); a created one is recorded immediately.
async fn create_followups(
    tasks: &Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
    plans: Vec<FollowupPlan>,
    notes: &mut Vec<String>,
) -> usize {
    let mut ledger = load_followup_keys();
    let mut created = 0usize;
    for p in plans {
        if ledger.contains_key(&p.key) {
            continue;
        }
        let mut inputs = std::collections::HashMap::new();
        inputs.insert("prompt".to_string(), serde_json::json!(p.prompt));
        inputs.insert("source".to_string(), serde_json::json!("assistant-followup"));
        inputs.insert("kind".to_string(), serde_json::json!("task"));
        inputs.insert("finding_key".to_string(), serde_json::json!(p.key));
        if let Some(d) = p.due_at {
            inputs.insert("due_at".to_string(), serde_json::json!(d));
        }
        inputs.insert(
            "external_ref".to_string(),
            serde_json::json!({ "provider": "assistant", "finding_key": p.key }),
        );
        let res = {
            let mut tm = tasks.write().await;
            tm.enqueue_task(
                None,
                inputs,
                0,
                0,
                p.workspace_id,
                p.project_id,
                crate::task::TaskPriority::Normal,
            )
            .await
        };
        match res {
            Ok(id) => {
                ledger.insert(p.key.clone(), id);
                created += 1;
                tracing::info!(task_id = id, key = %p.key, "assistant: follow-up task created");
            }
            Err(e) => {
                tracing::warn!(error = %e, key = %p.key, "assistant: follow-up enqueue failed (will retry next pass)");
                notes.push(format!("follow-up {} not created: {}", p.key, e));
            }
        }
    }
    if created > 0 {
        save_followup_keys(&ledger);
    }
    created
}

async fn run_one_check_up(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    tasks: &Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    last_fire: &mut Option<u64>,
    stats: &mut PassStats,
) -> Option<u64> {
    let now = now_secs();
    // Dedup against our own last firing — one check-up per interval max,
    // even if woken repeatedly by rapid task events.
    if let Some(last) = last_fire {
        if now.saturating_sub(*last) < MIN_INTERVAL_SECS {
            return None;
        }
    }

    let mut all = tasks.read().await.list_tasks(None, None, 10_000, 0).await;
    // ACT on what was planned before planning more (2026-12-12): queued assistant-made follow-ups are resolved first, so a follow-up never
    // sits queued, never goes overdue itself, and the planner below can keep planning without nesting.
    {
        let resolutions = resolve_followups(&all, now);
        if !resolutions.is_empty() {
            let n = apply_followup_resolutions(tasks, resolutions, &mut stats.notes).await;
            if n > 0 {
                stats.notes.push(format!("{} follow-up task(s) resolved", n));
                all = tasks.read().await.list_tasks(None, None, 10_000, 0).await;
            }
        }
    }
    let findings = compute_findings(&all, now);
    if findings.is_empty() {
        return None; // free, silent
    }
    stats.candidates_consumed = findings.len() as u64;

    // PROPOSALS (the propose half of the acting chain — the assistant works
    // ALONGSIDE the system like every other component: proposals are REVIEW
    // rows in the EXISTING S10 store, kind "assistant-proposal", listed by
    // the EXISTING /consciousness/reviews/pending route and executed through
    // the EXISTING gated call door on Proceed). Derived deterministically
    // from the SAME findings; free — no model call anywhere in this path.
    let drafts = crate::consciousness::proposals::derive_proposals(&all, &findings, now);
    if !drafts.is_empty() {
        let added = crate::consciousness::proposals::record_pending(drafts, &mut stats.notes);
        if added > 0 {
            tracing::info!(added, "assistant: new pending proposals recorded (awaiting operator resolve)");
        }
    }

    // FOLLOW-UP TASKS: actionable findings become real Order tasks, once
    // per stable finding key (ledger survives restarts). Runs BEFORE the
    // change-detection skip so a failed enqueue is retried even when the
    // paid digest is skipped.
    {
        let plans = plan_followups(&all, &findings, now);
        if !plans.is_empty() {
            let made = create_followups(tasks, plans, &mut stats.notes).await;
            if made > 0 {
                stats.notes.push(format!("{} follow-up task(s) created", made));
            }
        }
    }

    // CHANGE DETECTION: an identical findings set to the last paid digest
    // would buy the same prose again. Skip the PAID call only — the free
    // filter and the derived /assistant/feed route are untouched, so nothing
    // the operator can see is lost. Logged, never silent.
    let digest_hash = findings_digest(&findings);
    if load_last_digest().as_deref() == Some(digest_hash.as_str()) {
        tracing::info!(
            findings = findings.len(),
            "assistant: findings unchanged since the last digest — paid check-up skipped (change detection; /assistant/feed still shows them)"
        );
        stats.notes.push("findings unchanged since last digest — skipped".to_string());
        return None;
    }
    *last_fire = Some(now);

    // ── ONE batched digest call (the only LLM cost in the whole loop) ──
    // CONTEXT BUDGET (docs/CONTEXT_OBJECT_MODEL.md — window-aware, every cut
    // recorded): the prompt is three sections in the original layout, so the
    // all-fits output is byte-identical to the old format!; the findings sit
    // between the scaffolds at priority 5, so on overflow THEY trim in place
    // (header/tail are protected scaffold). Budget = half the META model's
    // registered window, floored at today's working size — never a
    // regression on small windows.
    let meta_model = crate::orchestrator::PromptOrchestrator::resolve_meta_model(
        &available_models,
        &meta_fallback,
    );
    let meta_window = meta_model.as_ref().map(|m| m.context_length).unwrap_or(8192) as usize;
    let digest_budget = (meta_window / 2).max(2_000);
    let findings_block = findings
        .iter()
        .map(|f| format!("- [{}] {}", f.class, f.title))
        .collect::<Vec<_>>()
        .join("\n");
    let (meta_window_source, meta_model_id) = match meta_model.as_ref() {
        Some(m) => (run_spans::profile_window(m.context_length).1, m.identifier.clone()),
        None => (run_spans::default_model_window().1, String::new()),
    };
    let assembled_findings = {
        let a = crate::context_budget::assemble(
            vec![
                crate::context_budget::ContextSection::new("scaffold-head", 0, format!(
                    "{}\n\nThis is the personal assistant's periodic check-up, not a response to a user request.\n\nREAL FINDINGS from the operator's task order (all machine-computed, none guessed):\n", run_spans::now_line()
                )),
                crate::context_budget::ContextSection::new("findings", 5, findings_block.clone()),
                crate::context_budget::ContextSection::new("scaffold-tail", 0, "\n\nIn 3-5 sentences, write the operator a brief, honest check-up note: what needs attention first and why, anything these findings suggest about the day, no filler, no manufactured urgency beyond what the findings themselves carry.\n\nReturn ONLY valid JSON:\n{{\"digest\": \"your 3-5 sentence check-up note\"}}".replace("{{", "{").replace("}}", "}")),
            ],
            digest_budget,
        );
        if !a.trims.is_empty() {
            tracing::warn!(
                trims = a.trims.len(),
                budget_tokens = digest_budget,
                meta_window,
                "assistant digest: findings trimmed to the meta model's window (recorded, markers emitted)"
            );
        }
        run_spans::record_view_trims(
            "assistant_check_up",
            &meta_model_id,
            meta_window,
            meta_window_source,
            350,
            &a,
        );
        a.text
    };
    let prompt = assembled_findings;

    let mut input = serde_json::json!({
        "prompt": prompt,
        "max_tokens": 350,
        "temperature": 0.3,
        "system_prompt": "Personal assistant check-up. Honest, specific, brief. Return only valid JSON."
    });
    // Free/local model for detached meta work — the same meta_fallback
    // convention amt_loop/meta_loop/i_loop use (never the user-facing chain).
    // Chain-order resolution (quality AND speed): openrouter/free first,
    // BitNet as offline backstop — was `find(is_free)` = always BitNet.
    if let Some(default_model) = meta_model.clone() {
        let _ = meta_fallback; // convention parity: same resolution order as i_loop
        let override_cfg = ModelConfigOverride {
            model_type: Some(default_model.model_type.clone()),
            model_identifier: Some(default_model.identifier.clone()),
            max_tokens: None,
            temperature: None,
            context_length: Some(default_model.context_length as u32),
            api_endpoint: default_model.api_endpoint.clone(),
            api_key_env: default_model.api_key_env.clone(),
            api_key: default_model.api_key.clone(),
            wire_protocol: default_model.wire_protocol.clone(),
            bitnet_cli_path: default_model.bitnet_cli_path.clone(),
            local_model_path: default_model.local_model_path.clone(),
        };
        if let Ok(v) = serde_json::to_value(&override_cfg) {
            input["model_override_config"] = v;
        }
    }

    stats.calls_made += 1;
    let digest_result = executor.execute(PROMPT_PIPELINE_ID, input).await;
    crate::orchestrator::PromptOrchestrator::capture_loop_model_call("assistant_check_up", &prompt, &digest_result);
    let digest_ok = digest_result.is_ok();
    if digest_ok {
        stats.successes += 1;
    } else {
        stats.failures += 1;
    }
    let digest = match digest_result {
        Ok(result) => {
            let response = result.get("response").and_then(|r| r.as_str()).unwrap_or("");
            extract_digest(response).unwrap_or_else(|| {
                format!(
                    "(digest composition returned no parseable JSON — raw findings below)\n{}",
                    findings_block
                )
            })
        }
        Err(e) => {
            // Loud degradation: the findings still speak, honestly labeled.
            tracing::warn!(error = %e, "assistant: digest call failed — persisting raw findings");
            format!(
                "(digest model call failed: {} — raw findings below)\n{}",
                e, findings_block
            )
        }
    };

    let digest_prose = digest.clone();
    let mut content = digest;
    content.push_str("\n\nFindings (machine-computed from the task order):\n");
    content.push_str(&findings_block);
    // CONSCIOUSNESS RESPONSE DIFFERENTIATION (docs/VOICE_BOX_GUIDE.md §1):
    // this is a consciousness-generated response, not an orchestrator
    // answer — the persisted record carries its emotional coloring (real
    // ConsciousnessStore state, never fabricated) and its channel so chat,
    // history, and the future voice pipeline can always tell what kind of
    // response this is and what state produced it.
    let emotion = crate::consciousness::store::get_current_emotional_state();
    content.push_str(&format!(
        "\n\n[consciousness-response: type=consciousness channel=text emotion={} valence={:.2} arousal={:.2} dominance={:.2} findings={}]",
        emotion.primary_emotion, emotion.valence, emotion.arousal, emotion.dominance, findings.len()
    ));
    let mut citations: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                "task {} [{}]{}{}",
                f.task_id,
                f.class,
                f.project_id.map(|p| format!(" proj:{}", p)).unwrap_or_default(),
                f.due_at.map(|d| format!(" due:{}", d)).unwrap_or_default()
            )
        })
        .collect();
    // Trace fields ride in the stored insight BODY (citations), never in the
    // container keywords.
    if let Some(t) = crate::trace::current_trace() {
        citations.push(format!("trace:{} span:{}", t.trace_id, t.span_id));
    }

    match crate::consciousness::review::persist_insight(
        store,
        "assistant-check-up",
        &content,
        &citations,
    )
    .await
    {
        Some(id) => {
            tracing::info!(container_id = id, findings = findings.len(), "assistant: check-up insight persisted");
            // Structured CONSCIOUSNESS_RESPONSE record (typed fields, not a
            // regex-able trailer). Failure is loud but non-fatal.
            if let Err(e) = response_record::append(&response_record::ResponseRecord {
                source: "assistant-check-up",
                channel: "text",
                content: &digest_prose,
                emotion: &emotion.primary_emotion,
                valence: emotion.valence,
                arousal: emotion.arousal,
                dominance: emotion.dominance,
                container_id: Some(id),
                findings: findings.len(),
                trace_id: crate::trace::current_trace().map(|t| t.trace_id.to_string()),
                scopes: Vec::new(),
            }) {
                tracing::warn!(error = %e, "assistant: CONSCIOUSNESS_RESPONSE record write failed");
            }
            // Remember the set this paid digest covered — only when the model
            // call itself succeeded, so a transient failure is retried.
            if digest_ok {
                save_last_digest(&digest_hash, findings.len());
            }
            Some(id)
        }
        None => None,
    }
}

/// Same tolerant-brace-scan idiom as i_loop's extract_reflection: find the
/// first parseable JSON object with a "digest" string anywhere in the
/// response (models decorate; the scan doesn't care).
fn extract_digest(response: &str) -> Option<String> {
    let bytes = response.as_bytes();
    let mut scan = 0usize;
    while scan < bytes.len() {
        if bytes[scan] != b'{' {
            scan += 1;
            continue;
        }
        let mut depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(scan) {
            if escaped {
                escaped = false;
                continue;
            }
            match b {
                b'\\' if in_string => escaped = true,
                b'"' => in_string = !in_string,
                b'{' if !in_string => depth += 1,
                b'}' if !in_string => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(end) = end {
            let candidate = &response[scan..=end];
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(candidate) {
                if let Some(d) = v.get("digest").and_then(|d| d.as_str()) {
                    if !d.trim().is_empty() {
                        return Some(d.trim().to_string());
                    }
                }
            }
            scan = end + 1;
        } else {
            break;
        }
    }
    None
}

/// Boot-spawned check-up loop — joins the lib.rs boot block, gated on the
/// SAME `consciousness.enabled` switch as the I-Loop (there are not two
/// self-awareness toggles).
pub async fn run_assistant_loop(
    executor: Arc<dyn PipelineExecutor>,
    store: Arc<dyn StoreAccess>,
    tasks: Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
    enabled: bool,
    configured_interval_ms: u64,
    available_models: Vec<AvailableModel>,
    meta_fallback: ModelFallbackConfig,
) {
    if !enabled {
        tracing::info!("Assistant loop disabled (ConsciousnessConfig.enabled = false) — /assistant/feed stays available as a derived read");
        return;
    }
    // EVENT-DRIVEN (2026-11-04): wakes on a META RIPPLE (a task transition rides it), with a minimum gap,
    // a startup catch-up, and — because "due soon / overdue" is a real time event with no write to ripple on —
    // a sleep until the NEXT REAL DEADLINE in the order (due_at / remind_at), capped by the long heartbeat.
    // `assistant_interval_ms` is retained for compatibility but is no longer a schedule.
    let heartbeat = crate::orchestrator::ripple_class::heartbeat_secs();
    let min_gap = crate::orchestrator::ripple_class::assistant_min_gap_secs();
    tracing::info!(
        heartbeat_secs = heartbeat,
        min_gap_secs = min_gap,
        configured_interval_ms,
        "Assistant check-up loop starting (event-driven: meta ripple + next-deadline + startup catch-up + heartbeat)"
    );
    let gate = crate::orchestrator::ripple_class::assistant_gate();
    let mut last_fire: Option<u64> = None;
    loop {
        // sleep no longer than the next real deadline (+5 s so the item is genuinely due when we look)
        let wait = match next_deadline(&tasks).await {
            Some(d) if d > now_secs() => (d - now_secs() + 5).min(heartbeat),
            _ => heartbeat,
        };
        let trigger = gate.wait_next(wait, min_gap).await;
        tracing::info!(?trigger, "assistant: woken");
        // TRACE ROOT (trace spine): one root per pass; the digest call and
        // its capture rows carry it. run_one_check_up traces its own outcomes
        // (persisted id, empty pass, digest failure).
        let ctx = crate::trace::TraceCtx::new_root("loop-pass");
        let _own_pass = crate::orchestrator::ripple_class::pass_guard(&ctx.trace_id);
        let mut stats = PassStats::default();
        let tick = run_spans::TickInfo { loop_name: "assistant", trigger: format!("{:?}", trigger), previous_pass_end_secs: gate.last_pass_end_secs() };
        let persisted = run_spans::with_tick(tick, crate::trace::with_trace(
            ctx.clone(),
            run_one_check_up(
                &executor,
                &store,
                &tasks,
                &available_models,
                &meta_fallback,
                &mut last_fire,
                &mut stats,
            ),
        ))
        .await;
        if let Some(id) = persisted {
            stats.notes.push(format!("insight container {}", id));
        }
        if stats.did_work() {
            let _ = run_spans::record_pass_span(&store, "assistant", &ctx, stats.to_json()).await;
        } else {
            tracing::debug!("assistant: idle pass — no span recorded (no findings, or unchanged since the last digest)");
        }
        gate.pass_finished();
    }
}

/// The next real deadline in the order: the soonest future `due_at` / `remind_at` among open tasks.
async fn next_deadline(tasks: &Arc<tokio::sync::RwLock<crate::task::TaskManager>>) -> Option<u64> {
    let now = now_secs();
    let all = tasks.read().await.list_tasks(None, None, 10_000, 0).await;
    all.iter()
        .filter(|t| !matches!(t.status.as_str(), "completed" | "done" | "cancelled" | "failed"))
        .flat_map(|t| [t.due_at, t.remind_at])
        .flatten()
        .filter(|d| *d > now)
        .min()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: u64, status: &str, kind: &str, due: Option<u64>, remind: Option<u64>) -> TaskData {
        TaskData {
            task_id: id,
            blueprint_id: None,
            status: status.into(),
            progress: 0.5,
            created_at: now_secs() - DAY,
            started_at: Some(now_secs() - DAY),
            completed_at: None,
            user_id: 0,
            device_id: 0,
            workspace_id: Some(1),
            project_id: Some(3),
            parent_task_id: None,
            child_count: 0,
            error: None,
            inputs: Some(serde_json::json!({"name": format!("item {}", id)})),
            outputs: None,
            steps: vec![],
            total_tokens: 0,
            gate_result: None,
            thinking_log: vec![],
            amt_summary: None,
            kind: kind.into(),
            due_at: due,
            remind_at: remind,
            recurrence: None,
            meeting_url: None,
            external_ref: None,
            checklist: vec![],
            note_body: None,
        }
    }

    #[test]
    fn overdue_fires_and_escalates() {
        let now = now_secs();
        let t = task(1, "running", "todo", Some(now - 2 * HOUR), None);
        let f = compute_findings(&[t], now);
        assert!(f.iter().any(|x| x.class == "overdue" && x.severity == 2));
        let t = task(2, "running", "todo", Some(now - 2 * DAY), None);
        let f = compute_findings(&[t], now);
        assert!(f.iter().any(|x| x.class == "overdue" && x.severity == 3));
    }

    fn followup_for(id: u64, item: u64, now: u64) -> TaskData {
        let mut f = task(id, "queued", "task", Some(now - 2 * DAY), None);
        f.project_id = None;
        f.inputs = Some(serde_json::json!({"source": "assistant-followup", "finding_key": format!("overdue:{}", item), "prompt": format!("Resolve overdue item: item {}", item)}));
        f
    }

    #[test]
    fn a_queued_followup_for_a_real_overdue_item_hands_it_to_the_operator_and_completes() {
        let now = now_secs();
        let mut item = task(1, "queued", "task", Some(now - 2 * DAY), None);
        item.project_id = None;
        let all = vec![item, followup_for(2, 1, now)];
        let r = resolve_followups(&all, now);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].followup_id, r[0].outcome), (2, "proposal-recorded"));
        let d = r[0].draft.as_ref().expect("a review row is handed to the operator");
        assert_eq!(d.task_id, 1);
        assert!(d.rationale.contains("overdue item 1"), "{}", d.rationale);
    }

    #[test]
    fn a_followup_for_a_followup_closes_the_chain() {
        // the measured nesting: Resolve overdue item: "Resolve overdue item: ..." six deep
        let now = now_secs();
        let all = vec![followup_for(2, 1, now), followup_for(3, 2, now)];
        let r = resolve_followups(&all, now);
        let outer = r.iter().find(|x| x.followup_id == 3).unwrap();
        assert_eq!(outer.outcome, "superseded");
        assert!(outer.draft.is_none());
    }

    #[test]
    fn a_followup_whose_item_is_done_or_not_overdue_is_closed_with_that_reason() {
        let now = now_secs();
        let mut done = task(1, "completed", "task", Some(now - 2 * DAY), None);
        done.project_id = None;
        let mut later = task(4, "queued", "task", Some(now + DAY), None);
        later.project_id = None;
        let all = vec![done, later, followup_for(2, 1, now), followup_for(3, 4, now), followup_for(5, 99, now)];
        let by = |id: u64| resolve_followups(&all, now).into_iter().find(|x| x.followup_id == id).unwrap().outcome;
        assert_eq!(by(2), "item-not-active");
        assert_eq!(by(3), "item-not-overdue");
        assert_eq!(by(5), "item-gone");
    }

    #[test]
    fn once_resolved_a_followup_is_never_overdue_so_no_follow_up_nests_without_any_skip() {
        // the lifecycle: the planner plans for the real item; the resolver completes the follow-up; the next pass finds nothing to plan for it
        let now = now_secs();
        let mut item = task(1, "queued", "task", Some(now - 2 * DAY), None);
        item.project_id = None;
        let mut f = followup_for(2, 1, now); // a day later it would be overdue itself
        let before = compute_findings(&[item.clone(), f.clone()], now);
        assert!(before.iter().any(|x| x.class == "overdue" && x.task_id == 2), "unresolved, the follow-up is overdue and would earn its own");
        f.status = "completed".into(); // what apply_followup_resolutions does
        let all = vec![item, f];
        let findings = compute_findings(&all, now);
        let plans = plan_followups(&all, &findings, now);
        assert!(plans.iter().any(|p| p.key == "overdue:1"), "the planner still plans for the real item");
        assert!(!plans.iter().any(|p| p.key == "overdue:2"), "nothing is planned for the resolved follow-up");
    }

    #[test]
    fn done_items_never_fire() {
        let now = now_secs();
        let t = task(3, "completed", "todo", Some(now - 5 * DAY), None);
        assert!(compute_findings(&[t], now).is_empty());
    }

    #[test]
    fn meeting_speaks_only_inside_window() {
        let now = now_secs();
        let soon = task(4, "queued", "meeting", Some(now + HOUR), Some(now + HOUR));
        let f = compute_findings(&[soon], now);
        assert!(f.iter().any(|x| x.class == "meeting-soon" && x.severity == 3));
        let far = task(5, "queued", "meeting", Some(now + 5 * HOUR), Some(now + 5 * HOUR));
        assert!(!compute_findings(&[far], now).iter().any(|x| x.class == "meeting-soon"));
    }

    #[test]
    fn check_up_due_on_fired_reminder() {
        let now = now_secs();
        let t = task(6, "running", "todo", None, Some(now - HOUR));
        let f = compute_findings(&[t], now);
        assert!(f.iter().any(|x| x.class == "check-up-due"));
    }

    #[test]
    fn stalled_needs_quiet_steps() {
        let now = now_secs();
        let mut t = task(7, "running", "code", None, None);
        t.steps = vec![crate::task::TaskStepData {
            step_index: 0,
            action: "do".into(),
            pipeline_id: 9,
            status: "completed".into(),
            started_at: Some(now - 2 * DAY),
            completed_at: Some(now - 2 * DAY),
            tokens_used: 0,
            output_summary: None,
            error: None,
            stages_completed: vec![],
            stages_pending: vec![],
            current_stage: None,
            graph_ids_read: vec![],
            graph_ids_updated: vec![],
            version: 1,
            version_notes: vec![],
            methodology_ids_applied: vec![],
            model_used: None,
            context_assembled: None,
            context_sources: vec![],
        }];
        let f = compute_findings(&[t], now);
        assert!(f.iter().any(|x| x.class == "stalled"));
    }

    #[test]
    fn cascade_needs_three_in_one_project() {
        let now = now_secs();
        let tasks: Vec<TaskData> = (10..13)
            .map(|i| task(i, "queued", "todo", Some(now - 2 * HOUR), None))
            .collect();
        let f = compute_findings(&tasks, now);
        assert!(f.iter().any(|x| x.class == "slippage-cascade" && x.severity == 3));
        // Two in one project is not a cascade.
        let two: Vec<TaskData> = (20..22)
            .map(|i| task(i, "queued", "todo", Some(now - 2 * HOUR), None))
            .collect();
        assert!(!compute_findings(&two, now).iter().any(|x| x.class == "slippage-cascade"));
    }

    #[test]
    fn paused_too_long() {
        let now = now_secs();
        // Threshold is 3 days quiet — the fixture must be older than that.
        let mut t = task(30, "paused", "todo", None, None);
        t.created_at = now - 5 * DAY;
        t.started_at = Some(now - 5 * DAY);
        let f = compute_findings(&[t], now);
        assert!(f.iter().any(|x| x.class == "paused-too-long"));
        // A fresh pause is not "too long".
        let fresh = task(31, "paused", "todo", None, None);
        assert!(!compute_findings(&[fresh], now).iter().any(|x| x.class == "paused-too-long"));
    }

    #[test]
    fn digest_extraction_tolerates_decorated_json() {
        let r = "Sure! {\"digest\": \"three things need you today.\"} hope that helps";
        assert_eq!(extract_digest(r).as_deref(), Some("three things need you today."));
        assert_eq!(extract_digest("no json here"), None);
    }
}

