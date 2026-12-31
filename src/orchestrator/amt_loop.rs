//! Real AMT re-expansion loop: periodically reviews AMT re-expansion
//! candidates recorded live during orchestration (see amt.rs's
//! PromptOrchestrator::record_amt_reexpansion_candidate, called from
//! build_amt whenever a freshly-persisted, project-anchored AMT still has a
//! node with no source provenance behind it — AMTNode.verified is never a
//! fabricated score, see its own doc comment) and, for a candidate not
//! already resolved, makes one real LLM call to deepen that specific branch
//! with concrete detail, then persists the updated tree.
//!
//! This is the "as a project evolves, keep revisiting and deepening
//! already-found branches, not just building the AMT once and discarding
//! it" loop, mirroring the real methodology meta-loop's exact shape
//! (meta_loop.rs) — same RefinementConfig, same executor/store contracts,
//! same log-file-based candidate tracking as record_methodology_gap uses.
//!
//! Deliberately narrow: ONE real, well-defined trigger (an unverified node
//! on a project's persisted AMT) and ONE real re-expansion action (ask the
//! model for concrete sub-detail on that specific branch, add it as a new
//! child if genuinely substantive). A full "re-run intent extraction over
//! the whole project's accumulated history" loop is a much larger,
//! separate undertaking — not built here.

use crate::config::{AvailableModel, ModelFallbackConfig};
use crate::orchestrator::run_spans::{self, PassStats};
use crate::orchestrator::{AMTNode, ModelConfigOverride, PipelineExecutor, PromptOrchestrator, StoreAccess};
use crate::task::RefinementConfig;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

const PROMPT_PIPELINE_ID: u64 = 9;

/// Wake signal for the re-expansion loop — poked by the graph-ripple sync
/// whenever a relevant graph change appends candidates, so AMTs update
/// event-driven (instantly) with the interval as fallback, not instead.
static AMT_WAKE: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();

fn wake() -> &'static tokio::sync::Notify {
    AMT_WAKE.get_or_init(tokio::sync::Notify::new)
}

/// Wake the AMT re-expansion loop immediately — the same signal
/// `spawn_graph_ripple_sync` below uses, exported so the ripple-actor
/// dispatch loop (`actors.rs`, docs/ACTING_LOOP_GUIDE.md §3) can wake it
/// too after appending a finding-based candidate, without duplicating the
/// wake mechanism.
pub fn notify_wake() {
    wake().notify_one();
}

/// Extract a `proj:<id>` scope keyword, if present. Shared by the
/// project-scoped graph-ripple sync below and the ripple-actor dispatch
/// loop (`actors.rs`) — both need the same real scoping convention
/// `context_mirror::mirror`/`task::emit_task_ripple` already produce.
pub fn extract_proj_id(scope_keywords: &[String]) -> Option<u64> {
    scope_keywords
        .iter()
        .find_map(|k| k.strip_prefix("proj:").and_then(|v| v.parse::<u64>().ok()))
}

/// Anchor -> resolved AMT container id. Resolving scans the anchor's children
/// (one `get_container` each); the ripple sync resolves on EVERY project-scoped
/// graph event, so a hit is verified with a single fetch instead of a rescan.
static ANCHOR_AMT_CACHE: OnceLock<std::sync::Mutex<HashMap<u64, u64>>> = OnceLock::new();

fn container_json_has_body(c: &serde_json::Value) -> bool {
    c.get("local_state")
        .and_then(|l| l.get("storage"))
        .and_then(|s| s.get("object_store_path"))
        .and_then(|p| p.as_str())
        .map(|p| !p.is_empty())
        .unwrap_or(false)
}

/// Resolve the AMT container anchored under `anchor` (a project or
/// equivalent container). Shared by `process_graph_event` below and the
/// ripple-actor dispatch loop's project-scoped findings (`actors.rs`). Errors
/// if `anchor` itself doesn't resolve (matches `process_graph_event`'s
/// original behavior); `Ok(None)` means the anchor is real but has no AMT
/// child yet.
///
/// Selection (root cause of the "container has no object_store_path" task
/// spam: the old rule returned the FIRST `Derived` child, but a project has
/// other `Derived` children — insights, graphs — that carry no AMT body, so
/// the loop was handed a container it could never expand and failed one task
/// per event): only children WITH a body file qualify, a real AMT container
/// (provenance `orchestrator:amt`, or `amt`/`amt-main`/`amt-fork-of:` keywords)
/// wins, the project's main AMT wins over its forks, and a body-bearing
/// `Derived` child is the last-resort fallback (the old behavior, minus the
/// body-less ones).
pub async fn resolve_anchor_amt(store: &dyn StoreAccess, anchor: u64) -> Result<Option<u64>, String> {
    let anchor_json = store
        .get_container(anchor)
        .await?
        .ok_or_else(|| format!("anchor container {} not found", anchor))?;

    let cache = ANCHOR_AMT_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let cached = cache.lock().ok().and_then(|m| m.get(&anchor).copied());
    if let Some(id) = cached {
        if let Ok(Some(c)) = store.get_container(id).await {
            if container_json_has_body(&c) {
                return Ok(Some(id));
            }
        }
    }

    let child_ids: Vec<u64> = anchor_json
        .get("global_state")
        .and_then(|g| g.get("child_ids"))
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();
    let mut strict_main: Option<u64> = None;
    let mut strict_any: Option<u64> = None;
    let mut fallback: Option<u64> = None;
    for child in child_ids {
        let Some(c) = store.get_container(child).await? else { continue };
        let ctype = c
            .get("local_state")
            .and_then(|l| l.get("metadata"))
            .and_then(|m| m.get("container_type"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        // AMT containers persist as "Derived"-typed children of the
        // anchor (see persist_amt_container's JSON contract).
        if !(ctype == "Derived" || ctype.contains("AMT")) {
            continue;
        }
        if !container_json_has_body(&c) {
            continue; // nothing to expand — never hand the loop a body-less container
        }
        let provenance = c
            .get("local_state")
            .and_then(|l| l.get("metadata"))
            .and_then(|m| m.get("provenance"))
            .and_then(|p| p.as_str())
            .unwrap_or("");
        let keywords: Vec<String> = c
            .get("local_state")
            .and_then(|l| l.get("context"))
            .and_then(|x| x.get("keywords"))
            .and_then(|k| serde_json::from_value(k.clone()).ok())
            .unwrap_or_default();
        let is_main = keywords.iter().any(|k| k == "amt-main");
        let is_amt = provenance == "orchestrator:amt"
            || is_main
            || keywords.iter().any(|k| k == "amt" || k.starts_with("amt-fork-of:"));
        if is_amt {
            if is_main && strict_main.is_none() {
                strict_main = Some(child);
                break; // the project's main AMT cannot be beaten
            }
            if strict_any.is_none() {
                strict_any = Some(child);
            }
        } else if fallback.is_none() {
            fallback = Some(child);
        }
    }
    let resolved = strict_main.or(strict_any).or(fallback);
    if let (Some(id), Ok(mut m)) = (resolved, cache.lock()) {
        m.insert(anchor, id);
    }
    Ok(resolved)
}

/// Subscribe the AMT re-expansion pipeline to the living-graph ripple
/// (src/graph_events.rs): graph writes scoped to a project (proj:<id>) or
/// touching files (file:<path>) convert into re-expansion candidates for
/// the project's AMT, and the loop wakes immediately. This is the
/// context-alignment seam — the AMT is the source of truth, and the ripple
/// is what keeps it truthful as the graph evolves.
pub fn spawn_graph_ripple_sync(store: Arc<dyn StoreAccess>, candidates_path: String) {
    let mut rx = crate::graph_events::GraphEventHub::global().subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(evt) => {
                    if let Err(e) = process_graph_event(&*store, &candidates_path, &evt).await {
                        tracing::warn!(error = %e, "AMT ripple sync: event processing failed");
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(lagged = n, "AMT ripple sync: missed graph events");
                }
                Err(_) => break,
            }
        }
    });
}

/// Convert one graph event into re-expansion work. Relevant: writes scoped
/// to a project (proj:<id>) or touching files (file:<path>). Returns the
/// AMT container id a candidate was recorded for, if any.
pub async fn process_graph_event(
    store: &dyn StoreAccess,
    candidates_path: &str,
    evt: &crate::graph_events::GraphEvent,
) -> Result<Option<u64>, String> {
    if evt.event == "deleted" {
        return Ok(None); // deletions don't deepen branches
    }
    // ECHO FILTER (2026-11-01; 317 of 491 candidates ended failed_structural
    // and the I-Loop itself diagnosed the "repetitive overlapping signals"):
    // never turn the loop's OWN writes — or writes of container types AMT
    // cannot deepen — back into re-expansion work. amt_loop emits
    // `AMTExpansion`/source "amt-expansion" after a deepen; task and
    // coordination bookkeeping and candidate-less internals are not content
    // an AMT branch can grow from.
    const NON_DEEPENABLE: [&str; 8] = [
        "ChatSession",
        "ChatTurn",
        "AMTExpansion",
        "Task",
        "CoordinationEvent",
        "McpResult",
        "McpEntity",
        "Insight",
    ];
    if evt.source == "amt-expansion"
        || evt.source == "amt-loop"
        || NON_DEEPENABLE.contains(&evt.container_type.as_str())
    {
        tracing::debug!(
            container_id = evt.container_id,
            container_type = %evt.container_type,
            source = %evt.source,
            "AMT ripple sync: event skipped (self-caused or not deepenable) — no candidate recorded"
        );
        return Ok(None);
    }
    let proj_id = extract_proj_id(&evt.scope_keywords);
    let touches_file = evt.scope_keywords.iter().any(|k| k.starts_with("file:"));
    if proj_id.is_none() && !touches_file {
        return Ok(None); // global-only coordination chatter doesn't drive AMTs
    }

    // Resolve the project's AMT container: the event's parent (or project)
    // container's children, first AMT-typed child wins.
    let anchor = proj_id.unwrap_or(evt.parent_id);
    let Some(amt_id) = resolve_anchor_amt(store, anchor).await? else {
        return Ok(None); // project has no AMT yet — nothing to re-expand
    };

    append_reexpansion_candidate(
        candidates_path,
        amt_id,
        &format!(
            "graph-ripple: {} {} (container {})",
            evt.event, evt.container_type, evt.container_id
        ),
    )?;
    wake().notify_one();
    Ok(Some(amt_id))
}

/// Append a ripple-originated candidate through the unified expansion
/// store (route: GraphRipple). Deduped there: an unhandled candidate for
/// the same AMT is not duplicated.
fn append_reexpansion_candidate(candidates_path: &str, amt_id: u64, reason: &str) -> Result<(), String> {
    let _ = crate::orchestrator::amt_candidates::append_at(
        candidates_path, amt_id, None, "GraphRipple", Some(reason));
    Ok(())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub async fn run_amt_reexpansion_loop(
    executor: Arc<dyn PipelineExecutor>,
    store: Arc<dyn StoreAccess>,
    config: RefinementConfig,
    available_models: Vec<AvailableModel>,
    meta_fallback: ModelFallbackConfig,
    tasks: Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
) {
    if !config.enabled {
        tracing::info!("AMT re-expansion loop disabled (RefinementConfig.enabled = false)");
        return;
    }

    tracing::info!(
        interval_secs = config.interval_secs,
        "AMT re-expansion loop starting"
    );

    let mut previous_pass_end: u64 = 0; // unix seconds; 0 = first pass since the host started
    loop {
        // Event-driven with interval fallback: a graph-ripple candidate
        // wakes the loop instantly; the interval guarantees periodic review
        // even when nothing rippled.
        let interval = tokio::time::sleep(std::time::Duration::from_secs(config.interval_secs));
        let mut trigger = "Interval";
        tokio::select! {
            _ = interval => {},
            _ = wake().notified() => {
                trigger = "GraphRipple";
                tracing::info!("AMT re-expansion loop: woken by graph ripple");
            }
        }

        tracing::info!("AMT re-expansion loop: starting review pass");
        // TICK (2026-11-16): the prompts of this pass say what woke it and how long since the previous pass ended (run_spans::now_line).
        let tick = crate::orchestrator::run_spans::TickInfo { loop_name: "amt_loop", trigger: trigger.to_string(), previous_pass_end_secs: previous_pass_end };
        if let Err(e) = crate::orchestrator::run_spans::with_tick(tick, review_amt_candidates_once(
            &executor,
            &store,
            &available_models,
            &meta_fallback,
            &tasks,
        ))
        .await
        {
            tracing::warn!(error = %e, "AMT re-expansion loop review pass failed");
        }
        tracing::info!("AMT re-expansion loop: review pass complete");
        previous_pass_end = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    }
}

/// The file path a `CodeStaleness` candidate names: its detail reads `code file changed — call graph / code analysis may be stale: <path> (container <id>)`
/// (`actors.rs`). None when the text does not have that shape (the candidate is then handled as before).
fn code_staleness_path(detail: &str) -> Option<String> {
    let after = detail.split("may be stale: ").nth(1)?;
    let path = after.rsplit_once(" (container ").map(|(p, _)| p).unwrap_or(after).trim();
    if path.is_empty() { None } else { Some(path.to_string()) }
}

fn candidates_log_path() -> String {
    let data_dir =
        std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    format!("{}/amt_reexpansion_candidates.json", data_dir)
}

async fn review_amt_candidates_once(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    tasks: &Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
) -> Result<(), String> {
    let mut candidates = crate::orchestrator::amt_candidates::load_all_at(&candidates_log_path());
    if candidates.is_empty() {
        return Ok(()); // nothing recorded yet — not an error
    }

    let mut any_change = false;

    // NO PER-PASS CANDIDATE BOUND (operator 2026-11-11: no fixed limits). A pass used to stop after 12 candidates and leave the rest for the next
    // tick. A burst of fresh candidates now drains in ONE pass, oldest first (store order) — the only guard is the host-memory floor, waited on
    // before each attempt (a pause, never a skip). Failure isolation below (per-container fail count, parked backoff) is a retry policy for
    // BROKEN candidates, not a traversal limit: what it defers is deferred, counted and logged, never dropped.
    let mut attempted_this_pass = 0usize;
    let mut left_for_next_pass = 0usize;
    // FAILURE ISOLATION (starvation fix, 2026-11-01): one bad container (40560
    // took 43 of 45 retry lines) must not eat the pass's slots. After
    // CONTAINER_FAILS_PER_PASS failures on the same container in one pass the
    // rest of that container's candidates wait for the next pass (counted and
    // logged — deferred, never dropped), and a candidate that has failed
    // PARK_AFTER_ATTEMPTS times is parked with an exponentially growing
    // `parked_until` so it stops being retried every pass while staying
    // queued and visible (`parked_reason`).
    const CONTAINER_FAILS_PER_PASS: u32 = 2;
    const PARK_AFTER_ATTEMPTS: u64 = 3;
    let mut fails_this_pass: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
    let mut parked_skipped = 0usize;
    let mut isolated_skipped = 0usize;
    let pass_now = now_secs();

    for candidate in candidates.iter_mut() {
        if candidate.get("handled").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let Some(container_id) = candidate.get("container_id").and_then(|v| v.as_u64()) else {
            continue;
        };
        if let Some(until) = candidate.get("parked_until").and_then(|v| v.as_u64()) {
            if until > pass_now {
                parked_skipped += 1;
                continue; // parked with backoff: still queued, still visible
            }
        }
        if fails_this_pass.get(&container_id).copied().unwrap_or(0) >= CONTAINER_FAILS_PER_PASS {
            isolated_skipped += 1;
            left_for_next_pass += 1;
            continue; // this container already failed enough this pass
        }
        // LIVE REVIEW 2026-12-31: a `CodeStaleness` candidate says "this code file changed, its analysis may be stale". When the file is GONE by the time the candidate is
        // consumed (an E2E fixture deleted after the run; a removed file) there is nothing to re-expand, yet the pass spent 2 to 10 minutes of model work per such candidate.
        // It is marked handled with the reason (recorded in the store, kept in history, never erased), and no task is made.
        if candidate.get("route").and_then(|r| r.as_str()) == Some("CodeStaleness") {
            if let Some(path) = code_staleness_path(candidate.get("source").and_then(|d| d.as_str()).unwrap_or("")) {
                // ONLY under the system temp directory (the E2E fixtures live in /tmp). A real project file that was deleted is a genuine change the AMT may need to hear
                // about, so it is NOT dropped here (an earlier version dropped any missing absolute path: too broad, narrowed 2026-12-31).
                let p = std::path::Path::new(&path);
                if p.is_absolute() && p.starts_with(std::env::temp_dir()) && !p.exists() {
                    candidate["handled"] = serde_json::Value::Bool(true);
                    candidate["resolved_by"] = serde_json::Value::String("the temporary code file no longer exists: nothing to re-expand".to_string());
                    candidate["handled_at"] = serde_json::json!(pass_now);
                    any_change = true;
                    tracing::info!(container_id, path = %path, "AMT re-expansion: the file of a CodeStaleness candidate no longer exists; candidate marked handled (reason recorded)");
                    continue;
                }
            }
        }
        crate::wait_for_memory_floor("AMT re-expansion candidate").await;
        attempted_this_pass += 1;
        let attempts_before = candidate.get("attempts").and_then(|a| a.as_u64()).unwrap_or(0);

        // §9 CANDIDATE → TASK REGISTRATION (universal native task ordering,
        // operator architecture): a consumed candidate is no longer a
        // shadow-queue entry only — it registers as a real source-tagged
        // task so the global order shows the work as live, and its outcome
        // (completed/failed) lands in the task lifecycle like every other
        // job. Discovery layer = this candidate store; execution layer =
        // the task store.
        let route_label = candidate
            .get("route")
            .and_then(|r| r.as_str())
            .unwrap_or("UnknownNode")
            .to_string();
        // Real field name is "source" (amt_candidates::append_at's actual
        // JSON shape) — "detail" was never a real field here, so this
        // always fell back to the generic text below. Found live
        // 2026-09-30 while verifying the ripple-actor findings (actors.rs)
        // actually show up anywhere real.
        let candidate_detail = candidate.get("source").and_then(|d| d.as_str());
        let task_prompt = format!(
            "AMT re-expansion [{}] container {} — {}",
            route_label,
            container_id,
            candidate_detail.unwrap_or("deepen unverified branch")
        );
        let mut inputs = std::collections::HashMap::new();
        inputs.insert("prompt".to_string(), serde_json::json!(task_prompt));
        inputs.insert("source".to_string(), serde_json::json!("amt-loop"));
        // WORK-ORDER TREE: an expansion of an AMT grows the tree — the expansion task hangs under the walk that produced that AMT (a graft),
        // so it shows under the walk in the work-order tree (the walk task's own lifecycle — `complete_task` — is unchanged and does not wait for it; docs: work_order.rs)
        if let Some(parent) = tasks.read().await.find_walk_for_amt_container(container_id).await {
            inputs.insert("parent_task_id".to_string(), serde_json::json!(parent));
        }
        let expand_task_id = {
            let mut tm = tasks.write().await;
            tm.enqueue_task(
                None,
                inputs,
                0,
                0,
                None,
                None,
                crate::task::TaskPriority::Normal,
            )
            .await
            .ok()
        };

        match try_reexpand_one(
            executor,
            store,
            container_id,
            attempts_before,
            available_models,
            meta_fallback,
            candidate_detail,
        )
        .await
        {
            Ok(true) => {
                tracing::info!(container_id, "AMT re-expansion: branch deepened");
                // E5 (2026-12-15, EDITED, not compiled): one growth frame per deepened branch. Only what is really known rides it: the AMT container,
                // the route and the candidate's own source text; no node ids (the loop deepens by container, not by a node it names), so none are sent.
                crate::orchestration_events::emit_signal(
                    "amt_growth",
                    serde_json::json!({
                        "amt_container_id": container_id,
                        "change": "deepened",
                        "source": "reexpansion_candidate",
                        "route": route_label,
                        "trigger_detail": candidate_detail,
                        "task_id": expand_task_id,
                    }),
                );
                candidate["handled"] = serde_json::json!(true);
                any_change = true;
                if let Some(tid) = &expand_task_id {
                    let _ = tasks
                        .write()
                        .await
                        .complete_task(*tid, Some(serde_json::json!({"deepened": true})), 0)
                        .await;
                }
                // MERGE-BACK V2 (main/fork islands): when a fork deepens,
                // notify the living graph so subscribers know the AMT
                // evolved. The Continues relation already links fork→main;
                // the ripple event lets downstream consumers know new
                // content exists to graft.
                let route = candidate.get("route").and_then(|r| r.as_str()).unwrap_or("UnknownNode");
                crate::graph_events::emit(
                    "updated",
                    container_id,
                    0,
                    "AMTExpansion".to_string(),
                    "amt-expansion",
                    vec![format!("route:{}", route)],
                );
            }
            Ok(false) => {
                // Container gone, node no longer unverified (resolved some
                // other way since), or the model had nothing substantive to
                // add — mark handled either way so this doesn't get retried
                // forever; a real new gap will get recorded fresh next time
                // this project's AMT is rebuilt if the branch is still thin.
                candidate["handled"] = serde_json::json!(true);
                any_change = true;
                if let Some(tid) = &expand_task_id {
                    let _ = tasks
                        .write()
                        .await
                        .complete_task(*tid, Some(serde_json::json!({"resolved_otherwise": true})), 0)
                        .await;
                }
            }
            Err(e) => {
                // Retry cap — same reasoning as the methodology meta-loop's
                // identical fix: without one, a candidate whose LLM call
                // keeps failing (empty/invalid response, a real observed
                // OpenRouter behavior for some content) retries forever,
                // burning a real API call every pass with no escalation.
                // Persisted on the candidate itself so the count survives a
                // restart.
                // PERMANENT-FAILURE CLASSIFICATION (operator: "why is it
                // failing? ensure that it doesn't" — burning 10 passes on a
                // candidate that can never succeed IS the failure mode;
                // tasks 202/205/206 were exactly this). Structural gaps
                // never heal: the container will not grow an
                // object_store_path retroactively, a content file that was
                // never written stays missing, and corrupt JSON stays
                // corrupt. Terminal on the FIRST occurrence with a loud,
                // specific outcome; only transient failures (model/LLM)
                // keep the retry budget.
                let permanent = e.contains("has no object_store_path")
                    || e.contains("No such file or directory")
                    || e.contains("EOF while parsing");
                let attempts = attempts_before + 1;
                candidate["attempts"] = serde_json::json!(attempts);
                any_change = true;
                if let Some(tid) = &expand_task_id {
                    let _ = tasks
                        .write()
                        .await
                        .fail_task(*tid, e.clone())
                        .await;
                }
                let outcome = "failed_structural";
                if permanent {
                    *fails_this_pass.entry(container_id).or_insert(0) += 1;
                    tracing::warn!(
                        container_id,
                        attempts,
                        permanent,
                        error = %e,
                        "AMT re-expansion: structural failure, nothing to retry (any other failure parks and resumes)"
                    );
                    candidate["handled"] = serde_json::json!(true);
                    candidate["outcome"] = serde_json::json!(outcome);
                } else {
                    *fails_this_pass.entry(container_id).or_insert(0) += 1;
                    if attempts >= PARK_AFTER_ATTEMPTS {
                        // exponential backoff: 30 min * 2^(attempts-3), capped at 6 h
                        let backoff = (1800u64 << (attempts - PARK_AFTER_ATTEMPTS).min(4)).min(21_600);
                        candidate["parked_until"] = serde_json::json!(pass_now + backoff);
                        candidate["parked_reason"] = serde_json::json!(format!(
                            "{} consecutive failures; last error: {}",
                            attempts,
                            e.chars().take(200).collect::<String>()
                        ));
                        tracing::warn!(container_id, attempts, backoff_secs = backoff, error = %e, "AMT re-expansion attempt failed — candidate PARKED with backoff (stays queued and visible)");
                    } else {
                        tracing::warn!(container_id, attempts, error = %e, "AMT re-expansion attempt failed — will retry next pass");
                    }
                }
            }
        }
    }

    if parked_skipped > 0 || isolated_skipped > 0 {
        tracing::info!(
            parked_skipped,
            isolated_skipped,
            "AMT re-expansion pass: candidates deferred by failure isolation (parked with backoff, or their container already failed this pass) — nothing dropped"
        );
    }
    if left_for_next_pass > 0 {
        tracing::info!(
            attempted = attempted_this_pass,
            left_for_next_pass,
            "AMT re-expansion pass: candidates left for the next pass by failure isolation only (their container already failed this pass) — nothing dropped"
        );
    }

    if any_change {
        crate::orchestrator::amt_candidates::save_all_at(&candidates_log_path(), &candidates);
    }

    Ok(())
}

/// Returns Ok(true) if a branch was genuinely deepened, Ok(false) if there
/// was nothing to do (container missing, already resolved, or the model
/// declined to add anything substantive). Returns Err (retriable, see the
/// caller's attempt cap) for a real failure — including a response that
/// was empty or not valid JSON, which previously fell through to the
/// `{"details": []}` default and got silently treated as "the model
/// deliberately said no more detail needed," permanently marking the
/// candidate handled even though nothing had actually been checked.
async fn try_reexpand_one(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    container_id: u64,
    attempts_before: u64,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    // The recorded candidate's own real detail text (amt_candidates'
    // "source" field) — e.g. a ripple actor's real finding
    // (docs/ACTING_LOOP_GUIDE.md §3, actors.rs), a graph-ripple reason, or
    // None for candidates that never carried one (UnverifiedNode/ThinTree
    // from amt.rs's own build-time recorder). Without this, WHAT specific
    // event queued the candidate was fully discarded before reaching the
    // model — every candidate deepened the same generic first-unverified-
    // node content regardless of why it was queued. Found live 2026-09-30:
    // a real SecurityFinding candidate deepened generic "event correlation
    // engine" content with no trace the deepening was ever prompted by a
    // real firewall_status failure.
    trigger_detail: Option<&str>,
) -> Result<bool, String> {
    let Some(container) = store.get_container(container_id).await? else {
        tracing::warn!(container_id, "AMT expansion: container missing (deleted since recording)");
        return Ok(false);
    };

    // RICH PROMPT CONTEXT (user directive: nothing dropped at call sites) —
    // the container carries the run's real extracted keywords/topics; the
    // deepening prompt previously ignored them entirely.
    let container_keywords: Vec<String> = container
        .get("local_state")
        .and_then(|ls| ls.get("context"))
        .and_then(|c| c.get("keywords"))
        .and_then(|k| serde_json::from_value(k.clone()).ok())
        .unwrap_or_default();
    let container_topics: Vec<String> = container
        .get("local_state")
        .and_then(|ls| ls.get("context"))
        .and_then(|c| c.get("topics"))
        .and_then(|t| serde_json::from_value(t.clone()).ok())
        .unwrap_or_default();

    let object_store_path = container
        .get("local_state")
        .and_then(|ls| ls.get("storage"))
        .and_then(|s| s.get("object_store_path"))
        .and_then(|p| p.as_str())
        .ok_or_else(|| "container has no object_store_path".to_string())?;

    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    // Absolute object_store_path is used as-is; only relative paths join
    // the data dir (a bare format! garbage-joins absolute paths — found by
    // the ripple e2e test).
    let full_path = if std::path::Path::new(&object_store_path).is_absolute() {
        object_store_path.to_string()
    } else {
        format!("{}/{}", data_dir, object_store_path)
    };
    let raw = std::fs::read_to_string(&full_path).map_err(|e| e.to_string())?;
    let mut amt: AMTNode = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    let target_node = match find_unverified_node(&amt) {
        Some(n) => n,
        // THIN-TREE doctrine: a tree whose root has NO children is
        // definitionally un-expanded — "keep revisiting and deepening
        // already-found branches" applies to it even though the root carries
        // chunk provenance and is therefore verified by the uniform rule.
        // Deepening = concrete sub-branches under the root itself (found
        // live 2026-09-20: both real-orchestrate AMTs were bare verified
        // roots, so the loop marked them handled without deepening and no
        // tree ever grew past its root).
        None if amt.children.is_empty() => &amt,
        None => {
            tracing::info!(container_id, "AMT expansion: branch already resolved since recording");
            return Ok(false); // already resolved since the candidate was recorded
        }
    };
    let target_content = target_node.content.clone();
    let target_methodology_ids = target_node.methodology_ids.clone();
    let target_relationship_ids: Vec<u64> =
        target_node.relationships.iter().map(|r| r.target_id).collect();

    // GUIDANCE — real, not fabricated: this call previously deepened every
    // branch "naked" (root_content + target_content only), never reading the
    // real methodology_ids/relationships already populated on the node
    // being deepened, even though the exact mechanism to use them
    // (load_methodology_rules_full) already exists and is correctly wired
    // into regular orchestration steps (stages.rs). Confirmed live
    // 2026-09-15 as a real, previously-uncaptured gap (task 62) — this is
    // the fix: pull real decision_rules/heuristics text for every
    // methodology this node is tagged with, and pull in related-branch
    // content via its relationships, the same two signals stages.rs already
    // uses for a real orchestration step. Silently skips ids that don't
    // resolve to real content rather than failing the whole re-expansion —
    // guidance is additive, its absence isn't an error.
    let mut guidance_parts: Vec<String> = Vec::new();
    for &method_id in &target_methodology_ids {
        if let Ok(Some(container)) = store.get_container(method_id).await {
            // Every rule and heuristic, no count cap (was the 5-rule / 3-heuristic
            // loader, which dropped the rest silently). This loop has no
            // OrchestrationState, so the window is applied where the call is
            // made: the fallback walk sizes each candidate against its own
            // window and defers the ones that cannot hold it.
            if let Some(rules) = PromptOrchestrator::load_methodology_rules_full(&container) {
                guidance_parts.push(rules);
            }
        }
    }
    let methodology_guidance = if guidance_parts.is_empty() {
        None
    } else {
        Some(guidance_parts.join("\n"))
    };

    let mut related_parts: Vec<String> = Vec::new();
    for rel_id in &target_relationship_ids {
        if let Some(related) = find_node_by_id(&amt, *rel_id) {
            if related.content != target_content {
                related_parts.push(related.content.clone());
            }
        }
    }
    let related_branches = if related_parts.is_empty() {
        None
    } else {
        Some(related_parts.join("\n- "))
    };

    let root_content = amt.content.clone();
    let guidance_block = match &methodology_guidance {
        Some(text) => format!("\n\nRELEVANT GUIDANCE (apply these when deepening — do not restate them, use them):\n{}", text),
        None => String::new(),
    };
    let related_block = match &related_branches {
        Some(text) => format!("\n\nRELATED BRANCHES ALREADY IN THIS TREE (for context — stay consistent with these, don't duplicate them):\n- {}", text),
        None => String::new(),
    };
    // SPAN-OUT (2026-11-02): ground the deepening in what is CONNECTED to this AMT and to
    // the event that queued it, along the captured relationships, within a window share of
    // the model that will answer (no fixed container/hop counts).
    let related_block = {
        let mut seeds: Vec<crate::orchestrator::span_out::SpanSeed> =
            vec![crate::orchestrator::span_out::SpanSeed::new(container_id, 1.0, "AMT being deepened")];
        if let Some(detail) = trigger_detail {
            // graph-ripple / finding details name their container: "(container 12345)".
            if let Some(pos) = detail.find("container ") {
                let digits: String = detail[pos + "container ".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(id) = digits.parse::<u64>() {
                    seeds.push(crate::orchestrator::span_out::SpanSeed::new(id, 1.0, "triggering container"));
                }
            }
        }
        let window = meta_fallback
            .order
            .iter()
            .filter_map(|id| available_models.iter().find(|m| &m.identifier == id))
            .map(|m| m.context_length as u32)
            .min()
            .unwrap_or(8192);
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let spanned = crate::orchestrator::span_out::span_out(store, &data_dir, seeds, (window / 8).max(1024)).await;
        crate::orchestrator::span_out::emit_span_out_signal("amt_reexpansion", (window / 8).max(1024), &spanned, serde_json::json!({"amt_container_id": container_id}));
        if spanned.text.trim().is_empty() {
            related_block
        } else {
            tracing::info!(container_id, items = spanned.items.len(), tokens = spanned.tokens, "AMT re-expansion: span-out context attached");
            format!(
                "{related_block}\n\nCONNECTED CONTEXT (spans out from this AMT and from the event that queued this pass, along the captured relationships — ground the details in it, do not restate it):\n{}",
                spanned.text
            )
        }
    };
    let signals_block = if container_keywords.is_empty() && container_topics.is_empty() {
        String::new()
    } else {
        format!(
            "\nSIGNALS FROM THE ORIGINAL REQUEST (ground your details in these):\n- Keywords: {}\n- Topics: {}\n",
            container_keywords.join(", "),
            container_topics.join(", ")
        )
    };
    // What specifically triggered THIS re-expansion pass (a ripple actor's
    // real finding, a graph-ripple reason, …) — see try_reexpand_one's own
    // doc comment on trigger_detail for why this matters.
    let trigger_block = match trigger_detail {
        Some(t) if !t.trim().is_empty() => format!(
            "\nWHAT TRIGGERED THIS RE-EXPANSION (prioritize a detail that directly addresses this, if one fits this branch):\n{}\n",
            t
        ),
        _ => String::new(),
    };
    let prompt = format!(
        r#"{}

You are deepening one specific branch of an existing analysis tree.

OVERALL REQUEST: {}
{}{}BRANCH TO DEEPEN (currently has no concrete supporting detail): {}{}{}

Provide 1-3 concrete, specific details, requirements, or sub-points that would genuinely
strengthen this branch — not a restatement of the branch itself, not generic filler.
If you cannot add anything genuinely specific and useful, say so.

Return ONLY valid JSON:
{{
    "details": ["specific detail 1", "specific detail 2"]
}}
If nothing substantive can be added, return: {{"details": []}}"#,
        crate::orchestrator::run_spans::now_line(), root_content, signals_block, trigger_block, target_content, guidance_block, related_block
    );

    let mut input = serde_json::json!({
        "prompt": prompt,
        "max_tokens": 400,
        "temperature": 0.3,
        "system_prompt": "Deepen one analysis branch with concrete detail. Return only valid JSON."
    });

    // Model fallback escalation on retry — same reasoning and shape as the
    // methodology meta-loop's identical fix: attempt 1 (attempts_before ==
    // 0) uses the primary/default model, attempt 2 onward escalates
    // through the real meta_fallback chain rather than repeating a primary
    // that keeps failing. CYCLES through fallback candidates rather than
    // clamping to the last one — see meta_loop.rs's matching fix for the
    // real bug this corrects (clamping got stuck retrying a single broken
    // candidate forever instead of rotating through all of them).
    let fallback_candidates: Vec<&AvailableModel> = meta_fallback
        .order
        .iter()
        .filter_map(|id| available_models.iter().find(|m| &m.identifier == id))
        .filter(|m| !meta_fallback.free_only || m.is_free)
        .collect();
    if attempts_before > 0 && !fallback_candidates.is_empty() {
        let idx = ((attempts_before - 1) as usize) % fallback_candidates.len();
        let profile = fallback_candidates[idx];
        tracing::info!(container_id, fallback_model = %profile.identifier, "AMT re-expansion: escalating to fallback model");
        let override_cfg = ModelConfigOverride {
            model_type: Some(profile.model_type.clone()),
            model_identifier: Some(profile.identifier.clone()),
            max_tokens: None,
            temperature: None,
            context_length: Some(profile.context_length as u32),
            api_endpoint: profile.api_endpoint.clone(),
            api_key_env: profile.api_key_env.clone(),
            api_key: profile.api_key.clone(),
            wire_protocol: profile.wire_protocol.clone(),
            bitnet_cli_path: profile.bitnet_cli_path.clone(),
            local_model_path: profile.local_model_path.clone(),
        };
        if let Ok(v) = serde_json::to_value(&override_cfg) {
            input["model_override_config"] = v;
        }
    }

    let result = executor.execute(PROMPT_PIPELINE_ID, input).await;
    crate::orchestrator::PromptOrchestrator::capture_loop_model_call("amt_reexpansion", &prompt, &result);
    let result = result?;
    let response = result.get("response").and_then(|r| r.as_str()).unwrap_or("");
    if response.trim().is_empty() {
        return Err("prompt pipeline returned an empty response".to_string());
    }
    // BitNet "confetti" (found live 2026-09-22 in decision_review.rs, same
    // vulnerability confirmed here): a response can contain MULTIPLE
    // conflicting JSON candidates (a leading empty `{}`, prose, real
    // content, more JSON) — the old single-candidate `extract_json_object`
    // returns the FIRST candidate that merely parses, which is often the
    // empty `{}`. That parses fine as valid JSON, so `.get("details")`
    // silently returns None -> empty Vec via `unwrap_or_default()` below —
    // no error, no retry, the model's real (possibly substantive) answer
    // later in the response is discarded and this pass looks like
    // "nothing to add" instead of a genuine extraction failure. Detect
    // confetti explicitly: if more than one non-empty candidate exists,
    // this response is unusable — fail this attempt (the caller's
    // existing cross-pass escalation via `attempts_before` already retries
    // with an escalated fallback model next pass, same mechanism as an
    // empty response above) rather than guessing which candidate is real.
    let candidates = extract_all_json_objects(response);
    if candidates.len() > 1 {
        return Err(format!(
            "response contained {} conflicting JSON candidates (confetti) — refusing to guess which is real",
            candidates.len()
        ));
    }
    // No JSON object at all is a FAILED attempt (prose refusal, truncation, noise) — it
    // was a silent "{}" that parsed fine and read as "nothing to add".
    let json_str = candidates.into_iter().next().ok_or_else(|| {
        format!(
            "response contained no JSON object ({} chars) — failed attempt, not 'nothing to add'",
            response.chars().count()
        )
    })?;
    let parsed: serde_json::Value = serde_json::from_str(json_str.trim())
        .map_err(|e| format!("draft response wasn't valid JSON: {}", e))?;

    let details: Vec<String> = parsed
        .get("details")
        .and_then(|d| d.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();

    // Placeholder rejection (user no-fabrication doctrine): BitNet parroted
    // the prompt example verbatim ("specific detail 1/2/3") and those got
    // persisted as real children. Filter them; nothing substantive left is
    // an honest "no usable answer".
    let substantive: Vec<String> = details
        .into_iter()
        .filter(|d| !is_placeholder_text(d))
        .collect();
    if substantive.is_empty() {
        tracing::info!(container_id, "AMT re-expansion: response was pure placeholder/example echo — not persisting");
        return Ok(false);
    }

    let ids_before = amt_node_ids(&amt);
    if !add_children_to_unverified(&mut amt, &target_content, &substantive) {
        tracing::warn!(container_id, target = %target_content, "AMT expansion: target branch not found (tree changed since detection)");
        return Ok(false);
    }

    // E5 (2026-12-15, EDITED, not compiled): the nodes this deepening really added, by diffing the tree's ids before/after, each with its parent and
    // depth. One `amt_growth` frame per new node, so the UI grows a twig exactly where the host grew one.
    let added_nodes = amt_added_nodes(&ids_before, &amt);
    let emit_added = |added: &[(u64, u64, u32)]| {
      for (node_id, parent_id, depth) in added.iter().copied() {
        crate::orchestration_events::emit_signal(
            "amt_growth",
            serde_json::json!({"amt_container_id": container_id, "change": "branch_added", "source": "reexpansion_candidate", "node_id": node_id, "parent_node_id": parent_id, "depth": depth}),
        );
      }
    };

    // Overwrite the content file in place — the container's own record
    // (created_at/metadata) is left untouched; content-file-backed
    // containers in this codebase are read by following object_store_path,
    // not by re-fetching the container object itself (see
    // load_methodology_rules_full, persist_amt_container).
    let updated = serde_json::to_string_pretty(&amt).map_err(|e| e.to_string())?;
    std::fs::write(&full_path, updated).map_err(|e| e.to_string())?;
    tracing::info!(container_id, path = %full_path, "AMT expansion: branch deepened and persisted");
    // emitted only after the tree is really on disk
    emit_added(&added_nodes);

    Ok(true)
}

fn find_unverified_node(node: &AMTNode) -> Option<&AMTNode> {
    if !node.verified {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_unverified_node(child) {
            return Some(found);
        }
    }
    None
}

fn find_node_by_id(node: &AMTNode, target_id: u64) -> Option<&AMTNode> {
    if node.id == target_id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_by_id(child, target_id) {
            return Some(found);
        }
    }
    None
}

/// Find the node matching `target_content` and append new leaf children for
/// each detail — new children are honestly marked unverified too (this is
/// still model inference without new source-chunk evidence, not a claim of
/// provenance), but the branch is now genuinely deeper. Returns false if
/// the target node couldn't be found (tree changed since detection).
fn add_children_to_unverified(node: &mut AMTNode, target_content: &str, details: &[String]) -> bool {
    // Thin-tree relaxation: a CHILDLESS node is a valid deepening target
    // even when verified — "verified" means provenance-backed, not
    // fully-expanded (found by the thin-tree test: the bare-root case
    // targeted the root, then this guard refused to add to it).
    if node.content == target_content && (!node.verified || node.children.is_empty()) {
        let mut next_id = node
            .children
            .iter()
            .map(|c| c.id)
            .max()
            .unwrap_or(node.id)
            + 1;
        for detail in details {
            node.children.push(AMTNode {
                id: next_id,
                node_type: crate::orchestrator::AMTNodeType::Leaf,
                content: detail.clone(),
                source_chunk_indices: vec![],
                children: vec![],
                relationships: vec![],
                methodology_ids: vec![],
                metadata: Default::default(),
                depth: node.depth + 1,
                verified: false,
            });
            next_id += 1;
        }
        return true;
    }
    for child in &mut node.children {
        if add_children_to_unverified(child, target_content, details) {
            return true;
        }
    }
    false
}

/// Extract the first well-formed JSON object from a raw LLM response.
/// Small local models (BitNet i2_s — live-observed 2026-09-20) wrap usable
/// JSON in prompt echo, `skip:` scaffolding, code fences, and hallucinated
/// follow-up instructions; the previous first-`{`-to-last-`}` slice spanned
/// all of that noise and failed to parse every time ("trailing characters").
/// Scans every `{` as a candidate start, tracks brace depth string-aware,
/// and returns the first candidate that both balances AND parses as JSON —
/// an answer embedded in noise is rescued instead of burned as a failed
/// attempt.
/// Placeholder-content detector — small models parrot the prompt's own
/// example values or emit "..." ellipsis shells (live-observed 2026-09-20:
/// BitNet persisted "specific detail 1/2/3" as AMT children and a
/// methodology whose only heuristic was {"name": "...", "description":
/// "..."}). Text that is empty, ellipsis-only, or an exact prompt-example
/// echo is NOT content.
fn is_placeholder_text(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t == "..." || t == "…" {
        return true;
    }
    // The deepening prompt's own JSON example — verbatim parrot bait.
    if t.eq_ignore_ascii_case("specific detail 1")
        || t.eq_ignore_ascii_case("specific detail 2")
        || t.eq_ignore_ascii_case("specific detail 3")
    {
        return true;
    }
    false
}

/// Confetti detection (found live 2026-09-22, `decision_review.rs`; same
/// vulnerability confirmed and fixed here): scans the WHOLE response for
/// every balanced, parseable `{...}` candidate — not just the first — and
/// returns only the non-empty ones (a bare `{}` carries nothing and would
/// otherwise masquerade as "the model's real answer"). More than one
/// candidate here means the response is confetti (multiple conflicting
/// JSON objects in one generation), which the caller treats as a real
/// failure requiring retry, not a value to guess between.
fn extract_all_json_objects(response: &str) -> Vec<String> {
    let bytes = response.as_bytes();
    let mut found = Vec::new();
    let mut start = 0usize;
    while start < bytes.len() {
        if bytes[start] != b'{' {
            start += 1;
            continue;
        }
        let mut depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        for (i, &c) in bytes.iter().enumerate().skip(start) {
            if in_string {
                if escaped {
                    escaped = false;
                } else if c == b'\\' {
                    escaped = true;
                } else if c == b'"' {
                    in_string = false;
                }
                continue;
            }
            match c {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        match end {
            Some(end) => {
                let candidate = &response[start..=end];
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(candidate) {
                    if parsed.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
                        found.push(candidate.to_string());
                    }
                }
                start = end + 1;
            }
            None => start += 1,
        }
    }
    found
}

fn extract_json_object(response: &str) -> String {
    let bytes = response.as_bytes();
    for start in 0..bytes.len() {
        if bytes[start] != b'{' {
            continue;
        }
        let mut depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        for (i, &c) in bytes.iter().enumerate().skip(start) {
            if in_string {
                if escaped {
                    escaped = false;
                } else if c == b'\\' {
                    escaped = true;
                } else if c == b'"' {
                    in_string = false;
                }
                continue;
            }
            match c {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(end) = end {
            let candidate = &response[start..=end];
            if serde_json::from_str::<serde_json::Value>(candidate).is_ok() {
                return candidate.to_string();
            }
        }
    }
    "{}".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_events::GraphEvent;
    use std::sync::atomic::{AtomicU32, Ordering};

    // LIVE REVIEW 2026-12-31: the path a CodeStaleness candidate names (so a candidate for a deleted file is not re-expanded)
    #[test]
    fn a_code_staleness_detail_names_its_file() {
        assert_eq!(
            code_staleness_path("code file changed — call graph / code analysis may be stale: /tmp/e2e_mod/a.js (container 43943)"),
            Some("/tmp/e2e_mod/a.js".to_string())
        );
        assert_eq!(code_staleness_path("code file changed — call graph / code analysis may be stale: /a b/c.rs (container 7)"), Some("/a b/c.rs".to_string()), "a space in the path is kept");
        assert_eq!(code_staleness_path("some other finding"), None);
        assert_eq!(code_staleness_path("may be stale:  (container 1)"), None, "an empty path is no path");
    }

    fn temp_path(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!(
            "amt_loop_{}_{}_{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("amt_reexpansion_candidates.json")
            .to_string_lossy()
            .into()
    }

    fn scoped_event(proj: Option<u64>, file: bool, event: &'static str) -> GraphEvent {
        let mut keywords = Vec::new();
        if let Some(p) = proj {
            keywords.push(format!("proj:{p}"));
        }
        if file {
            keywords.push("file:src/lib.rs".into());
        }
        GraphEvent {
            event,
            container_id: 30_001,
            parent_id: proj.unwrap_or(0),
            container_type: "FileGraph".into(),
            source: "test".into(),
            scope_keywords: keywords,
            timestamp: 0,
            trace_id: None,
            span_id: None,
        }
    }

    // ECHO FILTER (2026-11-01): the loop's own writes and non-deepenable
    // container types never become candidates, even when project-scoped.
    #[tokio::test]
    async fn self_caused_and_non_deepenable_events_create_no_candidate() {
        let path = temp_path("echo");
        let (store, _) = store_for_review();
        let mut own = scoped_event(Some(7), false, "updated");
        own.source = "amt-expansion".into();
        own.container_type = "AMTExpansion".into();
        assert_eq!(process_graph_event(&*store, &path, &own).await.unwrap(), None);
        let mut task = scoped_event(Some(7), false, "created");
        task.container_type = "Task".into();
        assert_eq!(process_graph_event(&*store, &path, &task).await.unwrap(), None);
        assert!(crate::orchestrator::amt_candidates::unhandled_at(&path).is_empty());
    }

    // T-S1: a project-scoped graph write converts into a re-expansion
    // candidate for the project's AMT container.
    #[tokio::test]
    async fn ripple_event_appends_candidate_for_project_amt() {
        let path = temp_path("s1");
        let store = MockStore::with_project_amt(7, 500); // project 7, AMT child 500

        let got = process_graph_event(
            &store,
            &path,
            &scoped_event(Some(7), false, "updated"),
        )
        .await
        .unwrap();

        assert_eq!(got, Some(500), "candidate recorded for the project's AMT");
        let candidates: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0]["container_id"], 500);
        assert_eq!(candidates[0]["handled"], false);
        assert_eq!(candidates[0]["source"], "graph-ripple: updated FileGraph (container 30001)");
    }

    // T-S2: repeated events don't duplicate unhandled candidates.
    #[tokio::test]
    async fn ripple_events_dedupe_per_amt() {
        let path = temp_path("s2");
        let store = MockStore::with_project_amt(7, 500);
        for _ in 0..3 {
            process_graph_event(&store, &path, &scoped_event(Some(7), false, "created"))
                .await
                .unwrap();
        }
        let candidates: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(candidates.len(), 1, "one unhandled candidate per AMT");
    }

    // T-S3: scope filter — global-only coordination chatter doesn't drive AMTs.
    #[tokio::test]
    async fn global_only_event_creates_no_candidate() {
        let path = temp_path("s3");
        let store = MockStore::with_project_amt(7, 500);
        let evt = GraphEvent {
            event: "created",
            container_id: 1,
            parent_id: 8,
            container_type: "CoordinationEvent".into(),
            source: "test".into(),
            scope_keywords: vec!["scope:global".into()],
            timestamp: 0,
            trace_id: None,
            span_id: None,
        };
        let got = process_graph_event(&store, &path, &evt).await.unwrap();
        assert_eq!(got, None);
        assert!(!std::path::Path::new(&path).exists(), "no candidates file written");
    }

    // T-S4: deletion events are ignored (deletions don't deepen branches).
    #[tokio::test]
    async fn delete_events_ignored() {
        let path = temp_path("s4");
        let store = MockStore::with_project_amt(7, 500);
        let got = process_graph_event(
            &store,
            &path,
            &scoped_event(Some(7), false, "deleted"),
        )
        .await
        .unwrap();
        assert_eq!(got, None);
    }

    // BITNET CAPTURE (2026-09-20) — real response shapes from the operator's
    // logs: small local models wrap usable JSON in prompt echo, skip
    // scaffolding, code fences, and hallucinated follow-ups. The old
    // first-{ -to-last-} slice burned every one of these as a failed attempt.
    #[test]
    fn extract_rescues_json_from_real_bitnet_noise() {
        // 1. valid object + trailing chatter (the live "trailing characters
        //    at line 3 column 2" failure)
        let r = extract_json_object(r#"{"details": ["concrete sub-detail"]}

Some trailing model chatter."#);
        assert_eq!(r, r#"{"details": ["concrete sub-detail"]}"#);

        // 2. leading junk + skip object + more junk (meta-loop shape)
        let r = extract_json_object(".

skip: {\"reason\": \"too vague\"}

more noise {\"a\": 1}");
        assert_eq!(r, "{\"reason\": \"too vague\"}");

        // 3. prompt echo, good object, hallucinated follow-up with fence
        let r = extract_json_object(r#"skip: false

{"name": "Real Draft", "decision_rules": [{"name": "r", "condition": "c", "outcome": "o"}]}

skip: true
}
```

Instruction with added constraints: IPv4 and IPv6..."#);
        assert!(r.contains("Real Draft"));
        assert!(serde_json::from_str::<serde_json::Value>(&r).is_ok());

        // 4. object containing strings with braces/escapes (string-aware depth)
        let r = extract_json_object(r#"{"content": "literal } and { inside", "n": 1} tail"#);
        assert_eq!(r, r#"{"content": "literal } and { inside", "n": 1}"#);

        // 5. no object at all
        assert_eq!(extract_json_object("no json here at all"), "{}");

        // 6. balanced but invalid JSON is skipped for a later valid one
        let r = extract_json_object(r#"{"broken": ,} {"ok": true}"#);
        assert_eq!(r, "{\"ok\": true}");
    }

    // THIN-TREE (2026-09-20): a bare verified root (no children — the exact
    // shape real orchestrates produced) must be deepened via the root
    // itself, not marked handled-without-deepening.
    #[tokio::test]
    async fn review_pass_deepens_bare_thin_tree_root() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let path = temp_path("thin");
        let data_dir = std::path::Path::new(&path)
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &data_dir);

        let store = MockStore::with_project_amt_bare(7, 501);
        process_graph_event(&store, &path, &scoped_event(Some(7), false, "updated"))
            .await
            .unwrap();

        let executor: std::sync::Arc<dyn PipelineExecutor> =
            std::sync::Arc::new(MockExecutor::success(r#"{"details": ["root sub-point A"]}"#));
        let models = vec![];
        let fallback = ModelFallbackConfig::default();
        let (review_store, review_amt_file) = store_for_review_bare();
        review_amt_candidates_once(&executor, &review_store, &models, &fallback, &std::sync::Arc::new(tokio::sync::RwLock::new(crate::task::TaskManager::new(crate::task::TaskQueueConfig::default(), Default::default()).unwrap())))
            .await
            .unwrap();

        let updated: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&review_amt_file).unwrap()).unwrap();
        let kids = updated["children"].as_array().unwrap();
        assert!(
            !kids.is_empty(),
            "bare verified root must gain children via the thin-tree path"
        );
        assert_eq!(kids[0]["content"], "root sub-point A");
    }

    // PLACEHOLDER REJECTION (2026-09-20): BitNet parroted the prompt's own
    // example values verbatim and they were persisted as real children.
    // A pure-example-echo response must be an honest "no usable answer"
    // (handled, nothing persisted), not fake content.
    #[tokio::test]
    async fn review_pass_rejects_placeholder_example_echo() {
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let path = temp_path("parrot");
        let data_dir = std::path::Path::new(&path)
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &data_dir);

        let store = MockStore::with_project_amt_bare(7, 502);
        process_graph_event(&store, &path, &scoped_event(Some(7), false, "updated"))
            .await
            .unwrap();

        let executor: std::sync::Arc<dyn PipelineExecutor> = std::sync::Arc::new(
            MockExecutor::success(
                r#"{"details": ["specific detail 1", "specific detail 2", "specific detail 3"]}"#,
            ),
        );
        let models = vec![];
        let fallback = ModelFallbackConfig::default();
        let store2 = std::sync::Arc::new(MockStore::with_project_amt_bare(7, 502));
        let review_amt_file = store2.amt_file.clone();
        review_amt_candidates_once(&executor, &(store2 as Arc<dyn StoreAccess>), &models, &fallback, &std::sync::Arc::new(tokio::sync::RwLock::new(crate::task::TaskManager::new(crate::task::TaskQueueConfig::default(), Default::default()).unwrap())))
            .await
            .unwrap();

        let updated: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&review_amt_file).unwrap()).unwrap();
        assert!(
            updated["children"].as_array().unwrap().is_empty(),
            "parroted prompt-example details must never be persisted as children"
        );

        // The candidate is marked handled — honest no-usable-answer, no retry loop.
        let candidates = crate::orchestrator::amt_candidates::load_all_at(&path);
        assert!(candidates.iter().all(|c| c.get("handled").and_then(|h| h.as_bool()) == Some(true)));
    }

    // T-S5: full consumption — review pass deepens the AMT file through the
    // mock executor and marks the candidate handled.
    #[tokio::test]
    async fn review_pass_consumes_ripple_candidate_end_to_end() {
        // Mutates the process-global OZONE_ZSEI_DATA_DIR — hold the shared
        // test-env lock (see amt::test_env) so parallel env-mutating tests
        // in sibling modules can't interleave.
        let _env_guard = crate::orchestrator::amt::test_env::ENV_LOCK.lock().unwrap();
        let path = temp_path("s5");
        // review_amt_candidates_once resolves its candidates file from
        // OZONE_ZSEI_DATA_DIR — point it at this test's dir.
        let data_dir = std::path::Path::new(&path)
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &data_dir);

        let store = MockStore::with_project_amt(7, 500);
        process_graph_event(&store, &path, &scoped_event(Some(7), false, "updated"))
            .await
            .unwrap();

        let executor: std::sync::Arc<dyn PipelineExecutor> =
            std::sync::Arc::new(MockExecutor::success(r#"{"details": ["concrete sub-detail"]}"#));
        let models = vec![];
        let fallback = ModelFallbackConfig::default();
        let (review_store, review_amt_file) = store_for_review();
        review_amt_candidates_once(&executor, &review_store, &models, &fallback, &std::sync::Arc::new(tokio::sync::RwLock::new(crate::task::TaskManager::new(crate::task::TaskQueueConfig::default(), Default::default()).unwrap())))
            .await
            .unwrap();

        let candidates: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(candidates[0]["handled"], true);
        // The AMT file was genuinely deepened:
        // The review pass used the second MockStore instance (store_for_review).
        let amt: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&review_amt_file).unwrap(),
        )
        .unwrap();
        // The detail lands UNDER the thin branch (depth 2) — search the
        // whole tree, not just the root's direct children.
        fn count_content(node: &serde_json::Value, needle: &str) -> usize {
            let mut hits = if node["content"] == needle { 1 } else { 0 };
            for c in node["children"].as_array().unwrap_or(&vec![]) {
                hits += count_content(c, needle);
            }
            hits
        }
        assert_eq!(
            count_content(&amt, "concrete sub-detail"),
            1,
            "new unverified leaf added from ripple candidate"
        );
    }

    // T-A3: retry/fallback escalation genuinely CYCLES through every
    // candidate instead of clamping to the last one once attempts exceed
    // the candidate count — the exact bug class found and fixed earlier
    // this session in this same function (and meta_loop.rs's identical
    // pattern): `.min(len - 1)` got stuck on the final candidate forever;
    // `% len` (the live fix, already in try_reexpand_one above) wraps back
    // around. Calls try_reexpand_one directly with successive attempts_before
    // values and records which model_override_config was actually sent on
    // each call — attempt 0 uses no override (primary model), attempts 1/2
    // use fallback-a/fallback-b in order, and attempt 3 (with only 2
    // fallback candidates) must cycle back to fallback-a, not stay clamped
    // on fallback-b.
    #[tokio::test]
    async fn reexpansion_retry_cycles_through_fallback_candidates_not_clamps() {
        let store: Arc<dyn StoreAccess> = Arc::new(MockStore::with_project_amt(7, 600));
        let recorder = Arc::new(std::sync::Mutex::new(Vec::<Option<String>>::new()));
        let executor: Arc<dyn PipelineExecutor> =
            Arc::new(RecordingExecutor { recorder: recorder.clone() });
        let models = vec![
            model_profile("fallback-a"),
            model_profile("fallback-b"),
        ];
        let fallback = ModelFallbackConfig {
            order: vec!["fallback-a".to_string(), "fallback-b".to_string()],
            free_only: false,
        };

        for attempts_before in 0..4u64 {
            try_reexpand_one(&executor, &store, 600, attempts_before, &models, &fallback, None)
                .await
                .unwrap();
        }

        let used = recorder.lock().unwrap().clone();
        assert_eq!(
            used,
            vec![
                None,                              // attempt 0: primary model, no override
                Some("fallback-a".to_string()),     // attempt 1: first fallback
                Some("fallback-b".to_string()),     // attempt 2: second fallback
                Some("fallback-a".to_string()),     // attempt 3: CYCLES back, doesn't clamp on b
            ],
            "retry escalation must cycle through every fallback candidate, not clamp to the last one"
        );
    }

    fn model_profile(identifier: &str) -> AvailableModel {
        serde_json::from_value(serde_json::json!({
            "name": identifier,
            "model_type": "api",
            "identifier": identifier,
        }))
        .unwrap()
    }

    struct RecordingExecutor {
        recorder: Arc<std::sync::Mutex<Vec<Option<String>>>>,
    }

    #[async_trait::async_trait]
    impl PipelineExecutor for RecordingExecutor {
        async fn execute(
            &self,
            _pipeline_id: u64,
            input: serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            let model_id = input
                .get("model_override_config")
                .and_then(|c| c.get("model_identifier"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            self.recorder.lock().unwrap().push(model_id);
            Ok(serde_json::json!({ "response": r#"{"details": ["x"]}"# }))
        }
        async fn pipeline_exists(&self, _pipeline_id: u64) -> bool {
            true
        }
    }

    // T-62: the re-expansion prompt is genuinely guided by the target
    // node's real methodology_ids + relationships, not built "naked" from
    // just root_content + target_content (task 62 — confirmed live
    // 2026-09-15 that this call never read either field despite both
    // already existing on AMTNode and the guidance mechanism
    // (load_methodology_rules_full) already working correctly elsewhere).
    // A purpose-built store is used here rather than the shared MockStore —
    // that one hardcodes single project/AMT ids and can't represent a
    // methodology container at a third id, so reusing it would produce a
    // test that can't actually exercise this path.
    #[tokio::test]
    async fn reexpansion_prompt_includes_methodology_guidance_and_related_branches() {
        let dir = std::env::temp_dir().join(format!(
            "amt_loop_t62_{}_{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let amt_file = dir.join("amt.json").to_string_lossy().into_owned();
        let methodology_file = dir.join("methodology.json").to_string_lossy().into_owned();

        std::fs::write(
            &methodology_file,
            serde_json::to_string_pretty(&serde_json::json!({
                "decision_rules": [{"condition": "handling PII", "action": "encrypt at rest"}],
                "heuristics": []
            }))
            .unwrap(),
        )
        .unwrap();

        let amt = serde_json::json!({
            "content": "root", "node_type": "Root", "verified": true, "confidence": 1.0,
            "id": 0, "depth": 0, "source_chunk_indices": [], "relationships": [],
            "methodology_ids": [], "metadata": {},
            "children": [
                {
                    "content": "a related, already-verified branch about data retention",
                    "node_type": "Leaf", "verified": true, "confidence": 1.0, "id": 2, "depth": 1,
                    "children": [], "source_chunk_indices": [], "relationships": [],
                    "methodology_ids": [], "metadata": {}
                },
                {
                    "content": "thin branch needing detail",
                    "node_type": "Leaf", "verified": false, "confidence": 0.0, "id": 1, "depth": 1,
                    "children": [], "source_chunk_indices": [],
                    "relationships": [{"target_id": 2, "relation_type": "RelatesTo", "confidence": 0.8}],
                    "methodology_ids": [900], "metadata": {}
                }
            ]
        });
        std::fs::write(&amt_file, serde_json::to_string_pretty(&amt).unwrap()).unwrap();

        struct T62Store {
            amt_file: String,
            methodology_file: String,
        }
        #[async_trait::async_trait]
        impl StoreAccess for T62Store {
            async fn query(&self, _q: serde_json::Value) -> Result<serde_json::Value, String> {
                Ok(serde_json::json!({}))
            }
            async fn traverse(&self, _r: serde_json::Value) -> Result<serde_json::Value, String> {
                Ok(serde_json::json!({}))
            }
            async fn create_container(&self, _p: u64, _c: serde_json::Value) -> Result<u64, String> {
                Ok(999)
            }
            async fn update_container(&self, _id: u64, _u: serde_json::Value) -> Result<(), String> {
                Ok(())
            }
            async fn get_container(&self, id: u64) -> Result<Option<serde_json::Value>, String> {
                if id == 500 {
                    return Ok(Some(serde_json::json!({
                        "local_state": {
                            "metadata": { "container_type": "Derived" },
                            "storage": { "object_store_path": self.amt_file }
                        }
                    })));
                }
                if id == 900 {
                    return Ok(Some(serde_json::json!({
                        "local_state": { "storage": { "object_store_path": self.methodology_file } }
                    })));
                }
                Ok(None)
            }
            async fn search_by_keywords(&self, _k: &[String], _t: Option<&str>) -> Result<Vec<u64>, String> {
                Ok(Vec::new())
            }
            async fn get_categories(&self, _m: &str) -> Result<Vec<u64>, String> {
                Ok(Vec::new())
            }
        }

        let store: Arc<dyn StoreAccess> =
            Arc::new(T62Store { amt_file: amt_file.clone(), methodology_file: methodology_file.clone() });
        let (executor_impl, captured) = MockExecutor::success_capturing(r#"{"details": []}"#);
        let executor: Arc<dyn PipelineExecutor> = Arc::new(executor_impl);

        let models: Vec<AvailableModel> = vec![];
        let fallback = ModelFallbackConfig::default();
        try_reexpand_one(&executor, &store, 500, 0, &models, &fallback, None).await.unwrap();

        let prompt = captured.lock().unwrap().clone().expect("executor should have been called with a prompt");
        assert!(
            prompt.contains("encrypt at rest"),
            "methodology guidance text missing from prompt:\n{}",
            prompt
        );
        assert!(
            prompt.contains("a related, already-verified branch about data retention"),
            "related-branch content missing from prompt:\n{}",
            prompt
        );
    }

    // ACTING LOOP (docs/ACTING_LOOP_GUIDE.md §3): a candidate's own real
    // trigger detail (a ripple actor's finding, amt_candidates' "source"
    // field) must actually reach the deepening prompt — found live
    // 2026-09-30 that it previously never did (try_reexpand_one had no
    // parameter for it at all), so a real SecurityFinding candidate
    // deepened generic content with zero trace of what triggered it.
    #[tokio::test]
    async fn reexpansion_prompt_includes_the_candidates_own_trigger_detail() {
        let store: Arc<dyn StoreAccess> = Arc::new(MockStore::with_project_amt(7, 700));
        let (executor_impl, captured) = MockExecutor::success_capturing(r#"{"details": []}"#);
        let executor: Arc<dyn PipelineExecutor> = Arc::new(executor_impl);
        let models: Vec<AvailableModel> = vec![];
        let fallback = ModelFallbackConfig::default();

        try_reexpand_one(
            &executor,
            &store,
            700,
            0,
            &models,
            &fallback,
            Some("security-mcp tool 'firewall_status' reported failure"),
        )
        .await
        .unwrap();

        let prompt = captured.lock().unwrap().clone().expect("executor should have been called");
        assert!(
            prompt.contains("security-mcp tool 'firewall_status' reported failure"),
            "the candidate's own real trigger detail must reach the deepening prompt:\n{}",
            prompt
        );
    }

    #[tokio::test]
    async fn reexpansion_prompt_omits_trigger_block_when_none() {
        let store: Arc<dyn StoreAccess> = Arc::new(MockStore::with_project_amt(7, 701));
        let (executor_impl, captured) = MockExecutor::success_capturing(r#"{"details": []}"#);
        let executor: Arc<dyn PipelineExecutor> = Arc::new(executor_impl);
        let models: Vec<AvailableModel> = vec![];
        let fallback = ModelFallbackConfig::default();

        try_reexpand_one(&executor, &store, 701, 0, &models, &fallback, None).await.unwrap();

        let prompt = captured.lock().unwrap().clone().expect("executor should have been called");
        assert!(
            !prompt.contains("WHAT TRIGGERED THIS RE-EXPANSION"),
            "no trigger-detail block should appear when none was given:\n{}",
            prompt
        );
    }

    // ── mocks ────────────────────────────────────────────────────────────

    struct MockStore {
        project_id: u64,
        amt_id: u64,
        calls: AtomicU32,
        amt_file: String,
    }

    impl MockStore {
        fn with_project_amt(project_id: u64, amt_id: u64) -> Self {
            // Unique file per instance — parallel tests must not share the
            // AMT content file (same isolation rule as the candidates path).
            static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let amt_file = format!(
                "{}_{}.json",
                MockStore::amt_file_base(),
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            // Materialize the AMT content file the loop reads.
            let amt = serde_json::json!({
                "content": "project root analysis",
                "node_type": "Root",
                "verified": true,
                "confidence": 1.0,
                "id": 0,
                "depth": 0,
                "source_chunk_indices": [],
                "relationships": [],
                "methodology_ids": [],
                "metadata": {},
                "children": [{
                    "content": "thin branch",
                    "node_type": "Leaf",
                    "verified": false,
                    "confidence": 0.0,
                    "id": 1,
                    "depth": 1,
                    "children": [],
                    "source_chunk_indices": [],
                    "relationships": [],
                    "methodology_ids": [],
                    "metadata": {},
                }]
            });
            let path = std::path::PathBuf::from(&amt_file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&amt).unwrap()).unwrap();
            Self { project_id, amt_id, calls: AtomicU32::new(0), amt_file }
        }

        /// Bare verified root, NO children — the shape real orchestrates
        /// produced (2026-09-20): the loop's thin-tree path must target the
        /// root itself.
        fn with_project_amt_bare(project_id: u64, amt_id: u64) -> Self {
            static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);
            let amt_file = format!(
                "{}_{}.json",
                MockStore::amt_file_base(),
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            let amt = serde_json::json!({
                "content": "project root analysis",
                "node_type": "Root",
                "verified": true,
                "confidence": 1.0,
                "id": 0,
                "depth": 0,
                "source_chunk_indices": [],
                "relationships": [],
                "methodology_ids": [],
                "metadata": {},
                "children": []
            });
            let path = std::path::PathBuf::from(&amt_file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&amt).unwrap()).unwrap();
            Self { project_id, amt_id, calls: AtomicU32::new(0), amt_file }
        }

        fn amt_file_base() -> String {
            let dir = std::env::temp_dir().join(format!("amt_loop_files_{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            dir.join("amt").to_string_lossy().into()
        }
    }

    impl MockStore {
        fn project_json(&self) -> serde_json::Value {
            serde_json::json!({
                "global_state": { "child_ids": [self.amt_id], "child_count": 1 },
                "local_state": { "metadata": { "container_type": "Project", "name": "p" } }
            })
        }
        fn amt_json(&self) -> serde_json::Value {
            serde_json::json!({
                "local_state": {
                    "metadata": { "container_type": "Derived" },
                    "storage": { "object_store_path": self.amt_file }
                }
            })
        }
    }

    #[async_trait::async_trait]
    impl StoreAccess for MockStore {
        async fn query(&self, _q: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({}))
        }
        async fn traverse(&self, _r: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({}))
        }
        async fn create_container(
            &self,
            _parent: u64,
            _c: serde_json::Value,
        ) -> Result<u64, String> {
            Ok(999)
        }
        async fn update_container(
            &self,
            _id: u64,
            _u: serde_json::Value,
        ) -> Result<(), String> {
            Ok(())
        }
        async fn get_container(
            &self,
            container_id: u64,
        ) -> Result<Option<serde_json::Value>, String> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if container_id == self.project_id {
                return Ok(Some(self.project_json()));
            }
            if container_id == self.amt_id {
                return Ok(Some(self.amt_json()));
            }
            Ok(None)
        }

        async fn search_by_keywords(
            &self,
            _keywords: &[String],
            _container_type: Option<&str>,
        ) -> Result<Vec<u64>, String> {
            Ok(Vec::new())
        }

        async fn get_categories(&self, _modality: &str) -> Result<Vec<u64>, String> {
            Ok(Vec::new())
        }
    }

    struct MockExecutor {
        response: String,
        captured_prompt: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    }

    impl MockExecutor {
        fn success(response: &str) -> Self {
            Self { response: response.to_string(), captured_prompt: Default::default() }
        }

        /// Same as `success`, but also records the real prompt text the
        /// caller sent — for tests asserting on prompt CONTENT (e.g. that
        /// real methodology guidance actually reached it), not just that a
        /// response came back.
        fn success_capturing(
            response: &str,
        ) -> (Self, std::sync::Arc<std::sync::Mutex<Option<String>>>) {
            let captured = std::sync::Arc::new(std::sync::Mutex::new(None));
            (
                Self { response: response.to_string(), captured_prompt: captured.clone() },
                captured,
            )
        }
    }

    #[async_trait::async_trait]
    impl PipelineExecutor for MockExecutor {
        async fn execute(
            &self,
            _pipeline_id: u64,
            _input: serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            if let Some(p) = _input.get("prompt").and_then(|v| v.as_str()) {
                *self.captured_prompt.lock().unwrap() = Some(p.to_string());
            }
            Ok(serde_json::json!({ "response": self.response }))
        }
        async fn pipeline_exists(&self, _pipeline_id: u64) -> bool {
            true
        }
    }

    fn store_for_review() -> (Arc<dyn StoreAccess>, String) {
        // The review pass needs the AMT container via get_container(amt_id)
        // — same mock, fresh counters. Returns its AMT file path so the
        // test asserts the file the review actually wrote.
        let store = std::sync::Arc::new(MockStore::with_project_amt(7, 500));
        let file = store.amt_file.clone();
        (store, file)
    }

    fn store_for_review_bare() -> (Arc<dyn StoreAccess>, String) {
        let store = std::sync::Arc::new(MockStore::with_project_amt_bare(7, 501));
        let file = store.amt_file.clone();
        (store, file)
    }
}

/// Bridge the graph ripple to the marketplace (operator 2026-11-10: NOTIFY AND GATE). Spawns a subscriber that turns `created` GraphEvents
/// of the ALLOWED kinds (methodology, jurisdiction rule set, pipeline — never tool RESULT nodes, never user data) into a MANIFEST on this instance's marketplace listing plus ONE
/// push notification (`NetworkManager::on_items_announced`). Blueprints are private and every other container is never announced.
///
/// COALESCING (operator 2026-11-10, event-driven — no timer, no window, no size cap): after one creation event the bridge takes every event
/// that is ALREADY available (`try_recv` until empty) and hands the whole batch over, so a burst of creations is ONE listing write and ONE push.
///
/// Gated by `NetworkConfig::publish_enabled()` (`marketplace_publish`, or the deprecated alias `auto_broadcast_sync`) at the one real call
/// site (src/lib.rs) — this function itself runs unconditionally once spawned, the gate is the caller's responsibility (only spawn it when
/// the operator opted in), matching every other boot-spawned loop's convention.
///
/// Takes the SAME `Arc<RwLock<NetworkManager>>` the runtime already stores
/// (not a bare `Arc<NetworkManager>` — there was no other real caller to
/// have fixed this mismatch before; `on_*` are all `&self` methods,
/// so a `.read().await` guard per batch is correct and does not block
/// unrelated readers for long).
pub fn spawn_network_hook_bridge(
    hub: &'static crate::graph_events::GraphEventHub,
    network: std::sync::Arc<tokio::sync::RwLock<crate::network::NetworkManager>>,
    store: std::sync::Arc<dyn crate::orchestrator::StoreAccess>,
) {
    use crate::network::{AnnounceItem, SyncItemType};
    use tokio::sync::broadcast::error::{RecvError, TryRecvError};
    let mut rx = hub.subscribe();
    tokio::spawn(async move {
        // One event -> one manifest (or None: not an allowed kind / no name / unreadable).
        async fn manifest_of(store: &std::sync::Arc<dyn crate::orchestrator::StoreAccess>, evt: &crate::graph_events::GraphEvent) -> Option<AnnounceItem> {
            if evt.event != "created" {
                return None;
            }
            // NOTIFY AND GATE (operator 2026-11-10): only these kinds are ever announced, and only as a MANIFEST (name + body hash +
            // keywords, no content). Blueprints are PRIVATE; findings, events, chat and every other container are never announced.
            let item_type = match evt.container_type.as_str() {
                "Methodology" => SyncItemType::Methodology,
                "JurisdictionRuleSet" => SyncItemType::JurisdictionRuleSet,
                "Pipeline" => SyncItemType::Pipeline,
                // NOT "McpEntity": an McpEntity container is a graph NODE built from an MCP tool's RESULT (e.g. every Element / StyleRule of an
                // ingested UI document) — user data, not a tool. Announcing those as "tool" offers would publish the user's own content to
                // peers. A tool offer, if ever published, comes from the tool REGISTRY, never from a container-created event.
                _ => return None,
            };
            let Ok(Some(c)) = store.get_container(evt.container_id).await else { return None };
            let name = c.pointer("/local_state/metadata/name").and_then(|n| n.as_str()).unwrap_or("").to_string();
            if name.is_empty() {
                return None;
            }
            let keywords: Vec<String> = c
                .pointer("/local_state/context/keywords")
                .and_then(|k| serde_json::from_value::<Vec<String>>(k.clone()).ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|k| !crate::shared_contracts::keyword_model::is_marker(k)) // scope markers can carry project ids — never announced
                .collect();
            // the body hash is the item's identity on the other side; an item with no readable body is announced without one
            let body_path = c.pointer("/local_state/storage/object_store_path").and_then(|v| v.as_str()).map(String::from);
            let hash = body_path
                .as_deref()
                .and_then(crate::orchestrator::tool_binding::read_object_file)
                .map(|body| crate::network::body_hash(body.as_bytes()))
                .unwrap_or_default();
            let manifest = crate::network::announce_envelope(&item_type, &name, &hash, &keywords, evt.container_id);
            Some(AnnounceItem { container_id: evt.container_id, item_type, manifest, body_path })
        }
        // CREATED-TOOL FINDINGS (operator 2026-11-10: a tool created on an identified need is a FINDING and is published like a created
        // methodology — automatically, as a manifest). They do not come from a container event (a created tool has no container; McpEntity rows
        // are tool-RESULT nodes and are never announced), so they arrive on their own channel (`network::publish_created_tool`).
        let mut tool_rx = crate::network::subscribe_created_tools();
        let mut tool_open = tool_rx.is_some();
        loop {
            let mut batch: Vec<AnnounceItem> = Vec::new();
            tokio::select! {
                got = rx.recv() => match got {
                    Ok(evt) => batch.extend(manifest_of(&store, &evt).await),
                    Err(RecvError::Lagged(n)) => {
                        tracing::warn!(lagged = n, "Network hook bridge: missed graph events");
                        continue;
                    }
                    Err(_) => break,
                },
                got = async { match tool_rx.as_mut() { Some(r) => r.recv().await, None => None } }, if tool_open => match got {
                    Some(f) => batch.push((*f).clone().into_announce_item()),
                    None => { tool_open = false; } // no receiver was available (another bridge holds it): stop polling this arm
                },
            }
            // created-tool findings that arrived meanwhile join the same batch (no timer: only what is already available)
            if let Some(r) = tool_rx.as_mut() {
                while let Ok(f) = r.try_recv() {
                    batch.push((*f).clone().into_announce_item());
                }
            }
            let mut closed = false;
            // everything that arrived meanwhile joins the SAME batch (no timer: only what is already available)
            loop {
                match rx.try_recv() {
                    Ok(evt) => batch.extend(manifest_of(&store, &evt).await),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Lagged(n)) => tracing::warn!(lagged = n, "Network hook bridge: missed graph events"),
                    Err(TryRecvError::Closed) => {
                        closed = true;
                        break;
                    }
                }
            }
            if !batch.is_empty() {
                let net = network.read().await;
                let _ = net.on_items_announced(batch).await;
            }
            if closed {
                break;
            }
        }
    });
}

/// Every node id in an AMT tree (E5: used to find what a deepening added).
fn amt_node_ids(root: &AMTNode) -> std::collections::HashSet<u64> {
    let mut out = std::collections::HashSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        out.insert(n.id);
        stack.extend(n.children.iter());
    }
    out
}

/// (node id, parent id, depth) of each node in `root` whose id is not in `before`, parents first.
fn amt_added_nodes(before: &std::collections::HashSet<u64>, root: &AMTNode) -> Vec<(u64, u64, u32)> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        for c in &n.children {
            if !before.contains(&c.id) {
                out.push((c.id, n.id, c.depth));
            }
            stack.push(c);
        }
    }
    out.sort_by_key(|(id, _, depth)| (*depth, *id));
    out
}
