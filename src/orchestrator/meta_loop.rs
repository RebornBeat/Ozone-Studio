//! Real methodology meta-loop: periodically reviews methodology gaps
//! recorded live during orchestration (see amt.rs's
//! PromptOrchestrator::record_methodology_gap, called from
//! enrich_with_zsei_knowledge whenever a real request's keyword signal
//! matched zero methodologies) and, for a gap not already covered by
//! something created since, drafts and persists a real new methodology.
//!
//! TRIGGER (EVENT-DRIVEN since 2026-11-04): wakes on a META RIPPLE — chiefly `MethodologyGap` (a request matched no methodology)
//! and `CapabilityGap` (a required provider is missing: the loop drafts a methodology around the missing capability) — with a
//! minimum gap between passes (default 10 min), a startup catch-up and a 6 h liveness heartbeat (`ripple_class.rs`). The
//! `RefinementConfig.interval_secs` it was built around is retained for compatibility but is no longer a schedule.
//!
//! Lives here (not on TaskManager, where the pre-existing but never-started
//! `start_refinement_daemon` lives) because drafting a genuine methodology
//! requires a real LLM call, and TaskManager only has ZSEI access — no
//! pipeline-executing capability. This loop takes the same PipelineExecutor/
//! StoreAccess contracts the rest of the orchestrator already uses, and
//! respects the same RefinementConfig (enabled/interval_secs) the dormant
//! daemon does rather than inventing a second config surface.
//!
//! Cross-referencing against duplication is real but intentionally simple:
//! before drafting anything, it re-runs the same relevance-filtered
//! search_by_keywords (zsei/query.rs's find_methodologies_by_keywords) the
//! live request path uses — if that now returns a match (created since the
//! gap was recorded, by this loop or anything else), the gap is considered
//! covered and skipped, not duplicated. A full pairwise similarity pass
//! across the whole methodology store is a larger, separate undertaking,
//! not built here.

use crate::config::{AvailableModel, ModelFallbackConfig};
use crate::orchestrator::{ModelConfigOverride, PipelineExecutor, StoreAccess};
use crate::orchestrator::run_spans::{self, PassStats};
use crate::task::RefinementConfig;
use std::sync::Arc;

const PROMPT_PIPELINE_ID: u64 = 9;
const METHODOLOGY_CREATE_PIPELINE_ID: u64 = 12;

/// Start the meta-loop. Returns immediately if disabled; otherwise runs
/// forever, waking on meta ripples (see the module doc) — NOT on `config.interval_secs`.
pub async fn run_methodology_meta_loop(
    executor: Arc<dyn PipelineExecutor>,
    store: Arc<dyn StoreAccess>,
    config: RefinementConfig,
    available_models: Vec<AvailableModel>,
    meta_fallback: ModelFallbackConfig,
    tasks: Arc<tokio::sync::RwLock<crate::task::TaskManager>>,
) {
    if !config.enabled {
        tracing::info!("Methodology meta-loop disabled (RefinementConfig.enabled = false)");
        return;
    }

    // EVENT-DRIVEN (2026-11-04): wakes on a META RIPPLE — chiefly the MethodologyGap signal
    // `record_methodology_gap` emits — with a minimum gap between passes and a long heartbeat.
    // `config.interval_secs` is retained for compatibility but is no longer a schedule.
    let heartbeat = crate::orchestrator::ripple_class::heartbeat_secs();
    let min_gap = crate::orchestrator::ripple_class::min_gap_secs();
    tracing::info!(
        heartbeat_secs = heartbeat,
        min_gap_secs = min_gap,
        configured_interval_secs = config.interval_secs,
        "Methodology meta-loop starting (event-driven: meta ripple + startup catch-up + heartbeat)"
    );
    let gate = crate::orchestrator::ripple_class::meta_loop_gate();

    // THE LAWS ARE KEPT CURRENT (2026-12-31): judge the check that finished, queue the next due source of this instance as a task. It is the meta's work and wakes on the
    // same ripples, on its own gate: a drafting pass below can last hours (live 12-31: more than two) and a law must not wait behind it.
    {
        let executor = executor.clone();
        tokio::spawn(crate::keyword_program::with_origin(crate::keyword_program::Origin::actor("law-check"), async move {
            let gate = crate::orchestrator::ripple_class::law_gate();
            loop {
                gate.wait_next(heartbeat, min_gap).await;
                let dir = crate::orchestrator::jurisdiction::policy::data_dir();
                crate::trace::with_trace(crate::trace::TraceCtx::new_root("law-check"), crate::orchestrator::jurisdiction::law_check::run_once(&*executor, &tasks, &dir)).await;
                gate.pass_finished();
            }
        }));
    }

    loop {
        let trigger = gate.wait_next(heartbeat, min_gap).await;
        tracing::info!(?trigger, "Methodology meta-loop: woken");

        tracing::info!("Methodology meta-loop: starting review pass");
        // TRACE ROOT (trace spine): one root per pass; every executor call
        // inside the pass (and every capture row it writes) carries it.
        let ctx = crate::trace::TraceCtx::new_root("loop-pass");
        let _own_pass = crate::orchestrator::ripple_class::pass_guard(&ctx.trace_id);
        let mut stats = PassStats::default();
        let tick = run_spans::TickInfo { loop_name: "meta_loop", trigger: format!("{:?}", trigger), previous_pass_end_secs: gate.last_pass_end_secs() };
        let outcome = run_spans::with_tick(tick, crate::trace::with_trace(
            ctx.clone(),
            crate::keyword_program::with_origin(crate::keyword_program::Origin::actor("meta-loop"), async {
                // 1) SUFFICIENCY REVIEW of queued requests → raises "new"/"modify" gaps; 2) act on every open gap.
                if let Err(e) = review_methodology_requests_once(&executor, &store, &available_models, &meta_fallback, &mut stats).await {
                    tracing::warn!(error = %e, "Methodology meta-loop: sufficiency review failed");
                    stats.notes.push(format!("sufficiency review failed: {}", e));
                }
                // 1b) QUALITY AUDIT (E18): thin methodologies raise `modify` gaps that the drafting pass below acts on.
                audit_methodology_quality_once(&store, &mut stats).await;
                // 1b') GRAPH COVERAGE (deterministic): relationships / child nodes vs keyword-only reach, per knowledge container type
                report_graph_coverage_once(&store).await;
                // 1b'') GRAPH WIRING (deterministic, additive): methodologies that name each other become graph neighbours; captured law text links to
                // its scope; the evidence for graph-vs-keyword reach; caught confetti becomes open items for review (#528)
                {
                    let _ = crate::orchestrator::method_graph::repair_same_name_reference_edges_once(&store).await;
                    let rep = crate::orchestrator::method_graph::wire_methodology_references_once(&store).await;
                    stats.notes.push(format!("methodology graph: {} reference(s) found, {} edge(s) added", rep.references_found, rep.edges_added));
                    // votes wait for a model for as long as it takes, so they run beside the pass, one run at a time, and never hold it
                    {
                        static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                        if !RUNNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                            let (store, executor) = (store.clone(), executor.clone());
                            tokio::spawn(async move {
                                let judged = crate::orchestrator::method_graph::wire_short_name_references_once(&store, &*executor).await;
                                if judged > 0 {
                                    tracing::info!(judged, "methodology graph: judged short-name reference edges added");
                                }
                                RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
                            });
                        }
                    }
                    let sources = crate::orchestrator::graph_on_link::register_source_graphs_once(&*store).await;
                    if sources > 0 {
                        stats.notes.push(format!("{sources} source graph(s) registered in the store"));
                    }
                    let _ = crate::orchestrator::method_graph::wire_duplicate_and_category_edges_once(&store).await;
                    let _ = crate::orchestrator::method_graph::refresh_adjacency_once(&store).await;
                    let _ = crate::orchestrator::method_graph::wire_legal_text_links_once(&store).await;
                    {
                        let prep = crate::orchestrator::provider_graph::wire_provider_edges_once(&store).await;
                        stats.notes.push(format!("provider graph: {} provider(s), {} requirement(s) resolved, {} unresolved, {} edge(s) added", prep.providers, prep.requirements_resolved, prep.requirements_unresolved, prep.edges_added));
                    }
                    crate::orchestrator::method_graph::report_retrieval_reach_once(&store).await;
                    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                    let queued = crate::orchestrator::method_graph::review_confetti_catches_once(&data_dir);
                    if queued > 0 {
                        stats.notes.push(format!("confetti: {} caught row(s) queued for review", queued));
                    }
                }
                // 1c) REFINEMENT REPORT (E26, deterministic): aggregates what the rule gate recorded — no model call, nothing changed
                summarize_refinement_candidates();
                // 1c') LEGAL KNOWLEDGE REVIEW (deterministic, no model call): which of the instance's laws / U.N. sources / requirements need a
                // (re-)check, with the walk prompt that captures each as text. Never changes a law. Kill switch OZONE_LEGAL_REVIEW=off.
                if let Some((queued, total)) = crate::orchestrator::jurisdiction::legal_review::run_once() {
                    tracing::info!(queued, total, "Methodology meta-loop: legal knowledge review queue rebuilt");
                }
                // 1d) REFINEMENT ACTION (operator 2026-11-10: "yes we want to refine, take action"): a rule that does not belong to its
                // methodology's own concern is split out into a focused methodology (create-only; nothing is edited or deleted)
                act_on_refinement_candidates(&executor, &store, &available_models, &meta_fallback, &mut stats).await;
                let gaps_result = review_methodology_gaps_once(&executor, &store, &available_models, &meta_fallback, &mut stats).await;
                // (the keyword program — rollup, continuous training, settlement — runs in its OWN actors: orchestrator/keyword_loops.rs. It used
                //  to run here and starved this pass for hours: no pass completed after 07:23 UTC on 2026-11-08.)
                gaps_result
            }),
        ))
        .await;
        if let Err(e) = outcome {
            tracing::warn!(error = %e, "Methodology meta-loop review pass failed");
            stats.notes.push(format!("pass failed: {}", e));
        }
        if stats.did_work() {
            let _ = run_spans::record_pass_span(&store, "meta", &ctx, stats.to_json()).await;
        } else {
            tracing::debug!("Methodology meta-loop: idle pass — no span recorded (no gaps consumed, no call made)");
        }
        tracing::info!("Methodology meta-loop: review pass complete");
        gate.pass_finished();
    }
}

/// The window of the model that will READ a detached meta call: the first usable entry of the meta fallback chain (its configured
/// `context_length`, e.g. 32,000 for the `openrouter/free` router), else the host default. Windowing follows the READING model, not the
/// largest configured number — a prompt sized for 128k would overflow a 32k member the router picks.
pub(crate) fn reader_window(available_models: &[AvailableModel], meta_fallback: &ModelFallbackConfig) -> (usize, &'static str) {
    meta_fallback
        .order
        .iter()
        .filter_map(|id| available_models.iter().find(|m| &m.identifier == id))
        .find(|m| !meta_fallback.free_only || m.is_free)
        .map(|m| run_spans::profile_window(m.context_length))
        .unwrap_or_else(run_spans::default_model_window)
}

/// A methodology's current content, WHOLE: (name, keywords, content-file JSON text). Read from the container + its content file.
pub(crate) async fn methodology_whole(store: &Arc<dyn StoreAccess>, id: u64) -> Option<(String, Vec<String>, String)> {
    let c = store.get_container(id).await.ok().flatten()?;
    let name = c.pointer("/local_state/metadata/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let kws: Vec<String> = c
        .pointer("/local_state/context/keywords")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    // the shared reader: data dir first, then the path as given (see tool_binding::read_object_file)
    let body = c
        .pointer("/local_state/storage/object_store_path")
        .and_then(|v| v.as_str())
        .and_then(crate::orchestrator::tool_binding::read_object_file)
        .unwrap_or_default();
    Some((name, kws, body))
}

/// REFINEMENT NOTIFICATION (operator 2026-11-10). A SOUND methodology is one where ALL of its rules apply to the requests it is gathered for; a
/// rule that does not apply means the methodology is too broad / unrefined and should be refined (e.g. split into focused ones). The rule gate
/// (`stages::judge_rule_applicability`) therefore reports every rule it judges "clearly NOT applicable" here: one durable, append-only line per
/// (request, methodology) with the evidence — never a `new`/`modify` gap (the meta loop would draft a new methodology from those), and nothing
/// is changed or removed. The refinement meta loop reads `methodology_refinement_candidates.jsonl`. Durable (src/durable_write.rs): a failed
/// append is retried in order until it succeeds and never affects a walk.
pub(crate) fn record_refinement_candidate(methodology_id: u64, name: &str, rules: &[(String, String)], not_applicable: &std::collections::BTreeSet<String>, request_terms: &[String]) {
    if not_applicable.is_empty() {
        return;
    }
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = format!("{}/methodology_refinement_candidates.jsonl", data_dir);
    let left_out: Vec<serde_json::Value> =
        rules.iter().filter(|(k, _)| not_applicable.contains(k)).map(|(k, t)| serde_json::json!({"rule": k, "text": t})).collect();
    let line = serde_json::json!({
        "ts_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        "methodology_id": methodology_id,
        "methodology": name,
        "rules_total": rules.len(),
        "rules_not_applicable": left_out,
        "request_terms": request_terms,
        "reason": "rule gate: rules clearly NOT applicable to a request this methodology was gathered for — a sound methodology has no optional rules; refine or split it",
    })
    .to_string();
    crate::durable_write::append(path, line);
}

/// REFINEMENT REPORT (E26, operator 2026-11-10: a sound methodology has no optional rules). Deterministic and read-only toward methodologies:
/// aggregates `methodology_refinement_candidates.jsonl` into `methodology_refinement_report.json` — per methodology, how many walks flagged
/// it, which rules were judged clearly-not-applicable (with counts), which applicable rules no step cited (with counts). No threshold decides
/// anything and no methodology is split / changed here: the report is the evidence a refinement (split / rewrite) works from, and the UI /
/// operator can read it. Rewritten whole each pass (the jsonl is the durable record), so it is always consistent with the log. Durable replace
/// (src/durable_write.rs): a failed write is retried until it succeeds.
pub(crate) fn summarize_refinement_candidates() {
    use std::collections::BTreeMap;
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let Ok(text) = std::fs::read_to_string(format!("{}/methodology_refinement_candidates.jsonl", data_dir)) else { return };
    // methodology id -> (name, walks flagged, rule text -> count)
    let mut inapplicable: BTreeMap<u64, (String, u64, BTreeMap<String, u64>)> = BTreeMap::new();
    let mut uncovered: BTreeMap<String, u64> = BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if v.get("kind").and_then(|k| k.as_str()) == Some("uncovered_rules") {
            for r in v.get("rule_refs").and_then(|a| a.as_array()).into_iter().flatten().filter_map(|x| x.as_str()) {
                *uncovered.entry(r.to_string()).or_insert(0) += 1;
            }
            continue;
        }
        let Some(id) = v.get("methodology_id").and_then(|x| x.as_u64()) else { continue };
        let e = inapplicable.entry(id).or_insert_with(|| (v.get("methodology").and_then(|x| x.as_str()).unwrap_or("").to_string(), 0, BTreeMap::new()));
        e.1 += 1;
        for r in v.get("rules_not_applicable").and_then(|a| a.as_array()).into_iter().flatten() {
            let key = format!("{}: {}", r.get("rule").and_then(|x| x.as_str()).unwrap_or("?"), r.get("text").and_then(|x| x.as_str()).unwrap_or(""));
            *e.2.entry(key).or_insert(0) += 1;
        }
    }
    let report = serde_json::json!({
        "methodologies_with_inapplicable_rules": inapplicable.iter().map(|(id, (name, walks, rules))| serde_json::json!({
            "methodology_id": id, "methodology": name, "walks_flagged": walks, "rules_not_applicable": rules,
        })).collect::<Vec<_>>(),
        "uncovered_rule_refs": uncovered,
        "actions": crate::durable_write::read_jsonl::<serde_json::Value>(format!("{}/methodology_refinement_actions.jsonl", data_dir)),   // 2026-11-27: lossy + counted reader
        "note": "evidence only — no methodology is changed by this report; a sound methodology has no optional rules",
    });
    crate::durable_write::replace(format!("{}/methodology_refinement_report.json", data_dir), serde_json::to_string_pretty(&report).unwrap_or_default().into_bytes());
}

/// REFINEMENT ACTION (operator 2026-11-10). Evidence = `methodology_refinement_candidates.jsonl` (the rule gate's "clearly NOT applicable" records with
/// the request terms they were flagged on). For every flagged (methodology, rule) with NEW evidence since it was last judged:
///   1. VOTE (strength N, asymmetric — the action CHANGES content): "does this rule belong to the methodology's own concern, or to a different,
///      focused one?" The vote sees the methodology's whole body (principles included), the rule and the request terms it was flagged on. The rule
///      is split out only if EVERY round says "different concern"; one "belongs" or an unanswered / failed round = no action; an empty body = no
///      evidence = no action. Judgments are recorded as `refinement_split` samples.
///   2. DRAFT + CREATE: a focused methodology that restates / refines ONLY what the original contained (no new facts) is created through the
///      existing create path (pipeline 12 `Create`; keywords go through the write gate and are validated like any other).
///   3. RETIRE the moved rule from the ORIGINAL (`retire_moved_rule`: pipeline 12 `Update` `remove_decision_rules` / `remove_heuristics`, exact
///      text, versioned body, refuses to leave a methodology empty) — only after the new methodology is verified readable with real rules; a
///      failure leaves the original untouched. Kill switch `OZONE_REFINEMENT_RETIRE=off`.
///   4. RECORD (`methodology_refinement_actions.jsonl`, append-only): the split (original id, original body path, the rule, evidence count, new
///      id), the retirement outcome (with the replaced body path — reversible) or the declined verdict. Nothing is ever deleted.
/// Kill switch: `OZONE_REFINEMENT_ACTION=off`. A failed call never acts.
async fn act_on_refinement_candidates(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    stats: &mut PassStats,
) {
    use std::collections::BTreeMap;
    if std::env::var("OZONE_REFINEMENT_ACTION").map(|v| v.eq_ignore_ascii_case("off")).unwrap_or(false) {
        return;
    }
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let read_lines = |name: &str| -> Vec<serde_json::Value> {
        crate::durable_write::read_jsonl(format!("{}/{}", data_dir, name))   // 2026-11-27: lossy + counted reader
    };
    // methodology id -> (name, rule text -> (rule key, request-term sets it was flagged on))
    let mut flagged: BTreeMap<u64, (String, BTreeMap<String, (String, Vec<Vec<String>>)>)> = BTreeMap::new();
    for v in read_lines("methodology_refinement_candidates.jsonl") {
        if v.get("kind").and_then(|k| k.as_str()) == Some("uncovered_rules") {
            continue;
        }
        let Some(id) = v.get("methodology_id").and_then(|x| x.as_u64()) else { continue };
        let terms: Vec<String> = v.get("request_terms").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let e = flagged.entry(id).or_insert_with(|| (v.get("methodology").and_then(|x| x.as_str()).unwrap_or("").to_string(), BTreeMap::new()));
        for r in v.get("rules_not_applicable").and_then(|a| a.as_array()).into_iter().flatten() {
            let text = r.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if text.is_empty() {
                continue;
            }
            e.1.entry(text).or_insert_with(|| (r.get("rule").and_then(|x| x.as_str()).unwrap_or("").to_string(), Vec::new())).1.push(terms.clone());
        }
    }
    if flagged.is_empty() {
        return;
    }
    // how much evidence each (methodology, rule) had when it was last judged (split OR declined) — only NEW evidence is judged again
    let mut judged_at: BTreeMap<(u64, String), usize> = BTreeMap::new();
    for a in read_lines("methodology_refinement_actions.jsonl") {
        if let (Some(id), Some(text)) = (a.get("methodology_id").and_then(|x| x.as_u64()), a.get("rule_text").and_then(|x| x.as_str())) {
            let n = a.get("evidence_count").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            let e = judged_at.entry((id, text.to_string())).or_insert(0);
            *e = (*e).max(n);
        }
    }
    let strength = crate::shared_contracts::k_validation::configured_strength().max(1);
    for (mid, (mname, rules)) in flagged {
        let todo: Vec<(String, String, Vec<Vec<String>>)> = rules
            .into_iter()
            .filter(|(text, (_, ev))| ev.len() > judged_at.get(&(mid, text.clone())).copied().unwrap_or(0))
            .map(|(text, (key, ev))| (key, text, ev))
            .collect();
        if todo.is_empty() {
            continue;
        }
        let Some((name, _kws, body)) = methodology_whole(store, mid).await else { continue };
        if body.trim().is_empty() {
            continue; // no evidence (the methodology's own content) = no action
        }
        let body_path = store
            .get_container(mid)
            .await
            .ok()
            .flatten()
            .and_then(|c| c.pointer("/local_state/storage/object_store_path").and_then(|v| v.as_str()).map(String::from))
            .unwrap_or_default();
        let (window, window_source) = reader_window(available_models, meta_fallback);
        // ---- the vote: survivors = unanimously "a different concern"
        let mut alive: Vec<usize> = (0..todo.len()).collect();
        for round in 1..=strength {
            if alive.is_empty() {
                break;
            }
            let rot = ((round - 1) as usize * alive.len()) / strength as usize;
            let rot_by = rot.min(alive.len() - 1); // computed first: `rotate_left` derefs `alive` mutably, so `alive.len()` cannot sit in its argument
            alive.rotate_left(rot_by);
            let list = alive
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    let (_, text, ev) = &todo[*i];
                    let seen: Vec<String> = ev.iter().map(|t| t.join(", ")).collect();
                    format!("{}. RULE: {}\n   it was judged NOT applicable on {} request(s), whose key terms were: {}", n + 1, text, ev.len(), seen.join(" | "))
                })
                .collect::<Vec<_>>()
                .join("\n");
            let want_output = 400usize;
            let budget = run_spans::input_budget_tokens(window, want_output);
            let assembled = crate::context_budget::assemble(
                vec![
                    crate::context_budget::ContextSection::new("head", 0, format!("{}\n\nMETHODOLOGY {mid}: {name}\n\nITS WHOLE CONTENT (principles, heuristics, rules):\n", run_spans::now_line())),
                    crate::context_budget::ContextSection::new("body", 3, body.clone()),
                    crate::context_budget::ContextSection::new(
                        "tail",
                        0,
                        format!(
                            "\n\nRULES THAT DID NOT APPLY to requests this methodology was gathered for:\n{list}\n\nQUESTION: for EACH numbered rule — does it belong to THIS methodology's own concern (its principles and purpose), so the mismatch was just a request that did not need it? Or is it a DIFFERENT concern that deserves its own focused methodology? When it plausibly belongs here, or you are unsure, it BELONGS.\nReturn ONLY JSON: {{\"belongs\": [numbers], \"different_concern\": [numbers]}} — every number in exactly one list."
                        ),
                    ),
                ],
                budget,
            );
            run_spans::record_view_trims("meta_loop_refinement_vote", "", window, window_source, want_output, &assembled);
            let prompt = assembled.text;
            let input = serde_json::json!({"prompt": prompt, "max_tokens": want_output, "temperature": 0.1,
                "system_prompt": "You decide whether a methodology rule belongs to its methodology's own concern. Return only valid JSON."});
            stats.calls_made += 1;
            let res = executor.execute(PROMPT_PIPELINE_ID, input).await;
            crate::orchestrator::PromptOrchestrator::capture_loop_model_call("meta_loop_refinement_vote", &prompt, &res);
            let parsed = match &res {
                Ok(v) => v.get("response").and_then(|r| r.as_str()).filter(|t| !t.trim().is_empty()).and_then(|t| serde_json::from_str::<serde_json::Value>(extract_json_object(t).trim()).ok()),
                Err(_) => None,
            };
            let Some(v) = parsed else {
                stats.failures += 1;
                alive.clear(); // a failed call never acts
                break;
            };
            let nums = |key: &str| -> std::collections::BTreeSet<usize> {
                v.get(key).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize).or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))).collect()).unwrap_or_default()
            };
            let (belongs, different) = (nums("belongs"), nums("different_concern"));
            // 1-based numbers in this round's order; only a clear single "different_concern" survives into the next round
            let next: Vec<usize> = alive.iter().enumerate().filter(|(n, _)| different.contains(&(n + 1)) && !belongs.contains(&(n + 1))).map(|(_, i)| *i).collect();
            alive = next;
        }
        for (i, (_, text, ev)) in todo.iter().enumerate() {
            let split = alive.contains(&i);
            let terms: Vec<String> = ev.iter().map(|t| t.join(", ")).collect();
            crate::keyword_program::record_judgment("refinement_split", Some(mid), text, &terms.join(" | "), "does this rule belong to a DIFFERENT concern than its methodology's own?", split, strength);
        }
        // ---- the action: one focused methodology per surviving rule; every verdict is recorded
        for (i, (key, text, ev)) in todo.iter().enumerate() {
            let mut record = serde_json::json!({
                "ts_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
                "methodology_id": mid, "methodology": mname, "rule": key, "rule_text": text, "evidence_count": ev.len(),
                "original_body_path": body_path, "strength": strength,
            });
            if !alive.contains(&i) {
                record["kind"] = serde_json::json!("declined");
                record["reason"] = serde_json::json!("not unanimously a different concern (or a call failed) — the rule stays; judged again only when new evidence arrives");
                append_jsonl(&data_dir, "methodology_refinement_actions.jsonl", &record);
                continue;
            }
            match draft_focused_methodology(executor, available_models, meta_fallback, stats, mid, &name, &body, text).await {
                Some(create_input) => match executor.execute(METHODOLOGY_CREATE_PIPELINE_ID, create_input.clone()).await {
                    Ok(res) => {
                        let new_id = res.get("methodology_id").and_then(|m| m.as_u64());
                        tracing::info!(original = mid, new = ?new_id, "refinement: a rule that did not belong was split into a focused methodology");
                        record["kind"] = serde_json::json!("split");
                        record["new_methodology_id"] = serde_json::json!(new_id);
                        record["new_name"] = create_input["name"].clone();
                        stats.successes += 1;
                        // RETIRE the moved rule from the ORIGINAL — only after the focused methodology is created AND verified readable with real rules.
                        // Every outcome (retired / refused / skipped) is recorded with the body path that was replaced, so it is reversible; a failure
                        // changes nothing else (the split already stands, the original keeps the rule).
                        record["original_rule_retirement"] = retire_moved_rule(executor, store, mid, text, new_id).await;
                        append_jsonl(&data_dir, "methodology_refinement_actions.jsonl", &record);
                    }
                    Err(e) => {
                        stats.failures += 1;
                        tracing::warn!(error = %e, original = mid, "refinement: create call failed — judged again next pass (nothing recorded)");
                    }
                },
                None => {
                    stats.failures += 1; // nothing recorded: the same evidence is judged again next pass
                }
            }
        }
    }
}

/// RETIREMENT of a moved rule (pipeline 12 Update `remove_decision_rules` / `remove_heuristics`, 2026-11-10). Returns the record stored under
/// `original_rule_retirement`: `{status: "retired"|"skipped"|"refused", ...}`.
///   * VERIFY first: the new focused methodology's body must be readable and carry at least one real rule (`rule_items`) — a split that did not
///     really produce a methodology never removes the original's rule.
///   * IDENTIFY the rule in the original's CURRENT body by the same text `rule_items` rendered when it was flagged (positions shift; text is the
///     identity), and hand the pipeline its raw `condition` / `when_to_apply` text — the pipeline matches exactly and refuses on a miss or when the
///     methodology would end up empty.
///   * Kill switch `OZONE_REFINEMENT_RETIRE=off` (split only, the original keeps the rule). The crate `methodology_create` must be REBUILT with the
///     removal fields before this can succeed; an older binary rejects/ignores the fields and the record says so.
async fn retire_moved_rule(executor: &Arc<dyn PipelineExecutor>, store: &Arc<dyn StoreAccess>, original_id: u64, rule_text: &str, new_id: Option<u64>) -> serde_json::Value {
    use serde_json::json;
    if std::env::var("OZONE_REFINEMENT_RETIRE").map(|v| v.eq_ignore_ascii_case("off")).unwrap_or(false) {
        return json!({"status": "skipped", "reason": "OZONE_REFINEMENT_RETIRE=off"});
    }
    let Some(new_id) = new_id else {
        return json!({"status": "skipped", "reason": "the create call returned no methodology id — nothing to verify, the original keeps the rule"});
    };
    // 1. verify the new methodology
    let verified = match methodology_whole(store, new_id).await {
        Some((_, _, body)) => serde_json::from_str::<serde_json::Value>(&body).map(|v| !crate::orchestrator::PromptOrchestrator::rule_items(&v).is_empty()).unwrap_or(false),
        None => false,
    };
    if !verified {
        return json!({"status": "skipped", "reason": "the new methodology's body is not readable or carries no real rule — the original keeps the rule"});
    }
    // 2. identify the rule in the original's CURRENT body
    let Some((_, _, body)) = methodology_whole(store, original_id).await else {
        return json!({"status": "skipped", "reason": "the original's body could not be read"});
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&body) else {
        return json!({"status": "skipped", "reason": "the original's body is not JSON"});
    };
    let Some((is_heuristic, raw)) = retirement_target(&parsed, rule_text) else {
        return json!({"status": "skipped", "reason": "the rule is no longer in the original's body (already retired or reworded)"});
    };
    let input = if is_heuristic {
        json!({"action": "Update", "methodology_id": original_id, "remove_heuristics": [raw]})
    } else {
        json!({"action": "Update", "methodology_id": original_id, "remove_decision_rules": [raw]})
    };
    // 3. retire through the pipeline (exact text, versioned body, refuses to leave the methodology empty)
    match executor.execute(METHODOLOGY_CREATE_PIPELINE_ID, input).await {
        Ok(res) => {
            if res.get("removed").is_none() {
                // an older pipeline binary ignores the removal fields: it "succeeds" but removed nothing — never claim a retirement that did not happen
                return json!({"status": "refused", "reason": "the pipeline did not report a removal (methodology_create has not been rebuilt with remove_decision_rules / remove_heuristics?) — the original is unchanged"});
            }
            tracing::info!(original = original_id, new = new_id, "refinement: the moved rule was retired from the original");
            json!({"status": "retired", "removed": res.get("removed").cloned(), "previous_body_path": res.get("previous_body_path").cloned(), "new_version": res.get("version").cloned()})
        }
        Err(e) => json!({"status": "refused", "reason": e.to_string()}),
    }
}

/// Find the rule whose `rule_items` text equals `rule_text` in `body`; returns (is_heuristic, the raw `condition` / `when_to_apply` text the
/// pipeline matches on).
fn retirement_target(body: &serde_json::Value, rule_text: &str) -> Option<(bool, String)> {
    let key = crate::orchestrator::PromptOrchestrator::rule_items(body).into_iter().find(|(_, t)| t == rule_text).map(|(k, _)| k)?;
    let (is_heuristic, idx) = if let Some(i) = key.strip_prefix('h') { (true, i.parse::<usize>().ok()?) } else { (false, key.strip_prefix('r')?.parse::<usize>().ok()?) };
    let (arr, field) = if is_heuristic { ("heuristics", "when_to_apply") } else { ("decision_rules", "condition") };
    let raw = body.get(arr)?.as_array()?.get(idx)?.get(field)?.as_str()?.trim().to_string();
    if raw.is_empty() {
        None
    } else {
        Some((is_heuristic, raw))
    }
}

/// Draft the focused methodology for ONE split-out rule: restates / refines ONLY what the original contained. Returns the pipeline-12 `Create`
/// input, or `None` when the draft is empty / placeholder / unparsable (nothing is created from a shell).
#[allow(clippy::too_many_arguments)]
async fn draft_focused_methodology(
    executor: &Arc<dyn PipelineExecutor>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    stats: &mut PassStats,
    original_id: u64,
    original_name: &str,
    original_body: &str,
    rule_text: &str,
) -> Option<serde_json::Value> {
    let (window, window_source) = reader_window(available_models, meta_fallback);
    let want_output = 1200usize;
    let budget = run_spans::input_budget_tokens(window, want_output);
    let assembled = crate::context_budget::assemble(
        vec![
            crate::context_budget::ContextSection::new("head", 0, format!("{}\n\nA rule does not belong to methodology {original_id}: {original_name}. It needs its own FOCUSED methodology.\n\nORIGINAL METHODOLOGY (whole):\n", run_spans::now_line())),
            crate::context_budget::ContextSection::new("body", 3, original_body.to_string()),
            crate::context_budget::ContextSection::new(
                "tail",
                0,
                format!(
                    "\n\nTHE RULE TO SPLIT OUT:\n{rule_text}\n\nKEYWORD RULES (the keywords you give are validated one by one before they are stored): {}\n\nWrite the focused methodology using ONLY what the original contains: restate the rule and carry over just the principles / heuristics of the original that this rule depends on. Add NO new facts. Every rule you write must apply whenever this methodology is gathered (no optional rules).\nReturn ONE JSON object: {{\"name\": \"...\", \"description\": \"...\", \"principles\": [{{\"name\": \"...\", \"description\": \"...\", \"priority\": 5}}], \"heuristics\": [{{\"condition\": \"...\", \"action\": \"...\"}}], \"decision_rules\": [{{\"name\": \"...\", \"condition\": \"...\", \"outcome\": \"...\", \"requires\": []}}], \"keywords\": [\"...\"], \"topics\": [\"...\"]}}",
                    crate::shared_contracts::keyword_model::KEYWORD_RULES
                ),
            ),
        ],
        budget,
    );
    run_spans::record_view_trims("meta_loop_refinement_draft", "", window, window_source, want_output, &assembled);
    let prompt = assembled.text;
    let input = serde_json::json!({"prompt": prompt, "max_tokens": want_output, "temperature": 0.2,
        "system_prompt": "Restate methodology content faithfully; invent nothing. Return only valid JSON."});
    stats.calls_made += 1;
    let res = executor.execute(PROMPT_PIPELINE_ID, input).await;
    crate::orchestrator::PromptOrchestrator::capture_loop_model_call("meta_loop_refinement_draft", &prompt, &res);
    let text = match res {
        Ok(v) => v.get("response").and_then(|r| r.as_str()).unwrap_or("").to_string(),
        Err(_) => return None,
    };
    if text.trim().is_empty() || extract_all_json_objects(&text).len() > 1 {
        return None;
    }
    let parsed: serde_json::Value = serde_json::from_str(extract_json_object(&text).trim()).ok()?;
    let real = |e: &serde_json::Value, fields: &[&str]| fields.iter().all(|f| e.get(f).and_then(|v| v.as_str()).map(|s| { let t = s.trim(); !(t.is_empty() || t == "..." || t == "…") }).unwrap_or(false));
    // at least one decision rule with a real condition AND outcome — a shell is never created
    let has_rule = parsed.get("decision_rules").and_then(|d| d.as_array()).map(|a| a.iter().any(|e| real(e, &["condition", "outcome"]))).unwrap_or(false);
    let name = parsed.get("name").and_then(|n| n.as_str()).map(str::trim).filter(|n| !n.is_empty())?.to_string();
    if !has_rule {
        return None;
    }
    Some(serde_json::json!({
        "action": "Create", "name": name,
        "description": parsed.get("description").and_then(|d| d.as_str()).unwrap_or(""),
        "category_id": 0,
        "principles": parsed.get("principles").cloned().unwrap_or(serde_json::json!([])),
        "heuristics": parsed.get("heuristics").cloned().unwrap_or(serde_json::json!([])),
        "decision_rules": parsed.get("decision_rules").cloned().unwrap_or(serde_json::json!([])),
        "keywords": parsed.get("keywords").cloned().unwrap_or(serde_json::json!([])),
        "topics": parsed.get("topics").cloned().unwrap_or(serde_json::json!([])),
    }))
}

/// Append one line to a data-dir jsonl. Durable (src/durable_write.rs): a failed append is retried in order until it succeeds; it never
/// affects a pass.
fn append_jsonl(data_dir: &str, file: &str, line: &serde_json::Value) {
    crate::durable_write::append_json(format!("{}/{}", data_dir, file), line);
}

/// COVERAGE RECORD: rules the gate judged applicable that no blueprint step cites (`stages::audit_rule_refs`). Append-only, one line per walk,
/// into the same refinement file (`reason` distinguishes it); nothing is changed. Durable (src/durable_write.rs).
pub(crate) fn record_uncovered_rules(rule_refs: &[String], request_terms: &[String]) {
    if rule_refs.is_empty() {
        return;
    }
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = format!("{}/methodology_refinement_candidates.jsonl", data_dir);
    let line = serde_json::json!({
        "ts_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        "kind": "uncovered_rules",
        "rule_refs": rule_refs,
        "request_terms": request_terms,
        "reason": "blueprint gate: rules judged applicable that no step cites — the plan missed them or the rule is not actionable as a step",
    })
    .to_string();
    crate::durable_write::append(path, line);
}

/// GRAPH COVERAGE REPORT (operator 2026-11-16: "should we be focusing so much on keywords where we should be focusing more on graphed data … fan out
/// relationships"). Deterministic, no model call, read-only: for each knowledge container type, how many containers have at least one
/// relationship, how many have child nodes, and how many are reachable only by keywords. Fan-out needs edges; a methodology with no relationship
/// and no child is found only by keyword search. The report is the evidence the graphing work (methodology bodies as nodes, relationships between
/// methodologies, legal laws as linked text graphs) is measured against. Rewritten whole each pass (`graph_coverage_report.json`).
async fn report_graph_coverage_once(store: &Arc<dyn StoreAccess>) {
    let mut by_type = serde_json::Map::new();
    for ty in ["Methodology", "Blueprint", "JurisdictionRuleSet", "Category", "Pipeline"] {
        let Ok(ids) = store.list_ids(Some(ty)).await else { continue };
        let (mut total, mut with_rel, mut rel_entries, mut with_children, mut keyword_only) = (0u64, 0u64, 0u64, 0u64, 0u64);
        // the keyword hit funnel per container type, summed from each container's own `keyword_meta[*].hits` (what keyword search returned, what the
        // relevance filter kept, what was packed into a prompt, what a plan applied): the labelled data a hybrid ranker would learn from
        let mut funnel: std::collections::BTreeMap<&str, u64> = [("returned", 0u64), ("kept", 0), ("packed", 0), ("applied", 0), ("dropped", 0)].into_iter().collect();
        for id in ids {
            let Ok(Some(c)) = store.get_container(id).await else { continue };
            total += 1;
            let rels = c.pointer("/local_state/context/relationships").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0) as u64;
            let kids = c.pointer("/global_state/child_ids").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
            let kws = c.pointer("/local_state/context/keywords").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
            rel_entries += rels;
            if let Some(km) = c.pointer("/local_state/context/keyword_meta").and_then(|v| v.as_object()) {
                for (_kw, meta) in km {
                    for (k, tot) in funnel.iter_mut() {
                        *tot += meta.pointer(&format!("/hits/{k}")).and_then(|v| v.as_u64()).unwrap_or(0);
                    }
                }
            }
            if rels > 0 {
                with_rel += 1;
            }
            if kids > 0 {
                with_children += 1;
            }
            if rels == 0 && kids == 0 && kws > 0 {
                keyword_only += 1;
            }
        }
        by_type.insert(ty.to_string(), serde_json::json!({
            "containers": total, "with_relationships": with_rel, "relationship_entries": rel_entries,
            "with_child_nodes": with_children, "reachable_only_by_keywords": keyword_only, "keyword_hit_funnel": funnel,
        }));
    }
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let report = serde_json::json!({
        "generated_at_unix": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        "by_type": by_type,
        "note": "evidence only. relationships = entries in context.relationships; child nodes = global_state.child_ids; keyword-only = neither, but keywords present",
    });
    crate::durable_write::replace(format!("{}/graph_coverage_report.json", data_dir), serde_json::to_string_pretty(&report).unwrap_or_default().into_bytes());
}

/// METHODOLOGY QUALITY AUDIT (E18, 2026-11-07). Deterministic, no model call: a methodology with fewer than 3 usable keywords (after
/// `request_terms` hygiene) feeds the Stage 3 floor and keyword search badly; one with no decision rule or heuristic carrying real text
/// cannot steer a plan. Each such methodology raises ONE `modify` gap (target = its id, reason starts "quality audit") — the existing
/// modify pass drafts the additions (nothing existing is dropped). Idempotent: a methodology that already has a quality-audit gap
/// (open or handled) is not raised again, so a methodology the modify pass could not improve does not loop.
async fn audit_methodology_quality_once(store: &Arc<dyn StoreAccess>, stats: &mut PassStats) {
    // EVERY methodology, not just the root's children: live EU 2026-11-10 — the root has 55 children and they are exactly the 55 methodologies
    // WITH rules; the 43 without (auto-synthesized, parented elsewhere) were never audited, so nothing ever repaired them.
    let children: Vec<u64> = match store.list_ids(Some("Methodology")).await {
        Ok(ids) if !ids.is_empty() => ids,
        _ => {
            let Ok(Some(root)) = store.get_container(2).await else { return };
            let Some(kids) = root.pointer("/global_state/child_ids").and_then(|c| serde_json::from_value::<Vec<u64>>(c.clone()).ok()) else {
                return;
            };
            kids
        }
    };
    let existing: Vec<serde_json::Value> = crate::durable_write::read_to_string(gaps_log_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let audited = |id: u64| {
        existing.iter().any(|g| {
            g.get("target_id").and_then(|t| t.as_u64()) == Some(id)
                && g.get("reason").and_then(|r| r.as_str()).map(|r| r.starts_with("quality audit")).unwrap_or(false)
        })
    };
    let mut raised = 0usize;
    for id in children {
        if audited(id) {
            continue;
        }
        let Some((name, kws, body)) = methodology_whole(store, id).await else { continue };
        // retirement is the marker this system writes, not the word (call-site row 13: "Handling retired hardware" was never audited)
        if name.starts_with("[retired]") {
            continue;
        }
        let mut problems: Vec<&str> = Vec::new();
        if crate::orchestrator::request_terms::sanitize_keywords("", kws.clone()).len() < 3 {
            problems.push("fewer than 3 usable keywords");
        }
        let parsed: Option<serde_json::Value> = serde_json::from_str(&body).ok();
        // the same structured reader the blueprint uses: a methodology counts as having rules only if the blueprint would actually render one
        let has_rule = parsed.as_ref().map(|b| !crate::orchestrator::PromptOrchestrator::rule_items(b).is_empty()).unwrap_or(false);
        if parsed.is_some() && !has_rule {
            problems.push("no decision rule or heuristic with real text");
        }
        if problems.is_empty() {
            continue;
        }
        let reason = format!("quality audit: {}", problems.join("; "));
        let request = format!("Quality audit of methodology \"{}\": {}. Add real keywords and concrete decision rules without removing anything existing.", name, problems.join("; "));
        crate::orchestrator::PromptOrchestrator::record_methodology_gap_ex(&kws, &[], "modify", Some(id), &reason, &request);
        raised += 1;
    }
    if raised > 0 {
        tracing::info!(raised, "Methodology quality audit: thin methodologies raised modify gaps");
        stats.notes.push(format!("quality audit raised {} modify gap(s)", raised));
    }
}

/// METHODOLOGY SUFFICIENCY REVIEW (operator 2026-11-05: "we should never skip due to no methodology ... even if we find some we
/// still identify if we need new ones or to modify the ones we have ... like we do missing capabilities"). For every queued
/// request (Stage 3 queues ALL of them in `methodology_reviews.json`): one zero-shot, YES/NO-style judgement over the request
/// WHOLE and the gathered methodologies WHOLE — is a NEW methodology needed (yes/no + why), does any EXISTING one need
/// modification (which, why)? Verdicts become gaps (`kind` new/modify) that the drafting pass below acts on. No confidence number
/// is asked for. Failures retry next pass; a review is never silently dropped.
async fn review_methodology_requests_once(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    stats: &mut PassStats,
) -> Result<(), String> {
    let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = format!("{}/methodology_reviews.json", data_dir);
    // EDIT #522: fold entries captured to the pending side file (while the log was unreadable) back in before judging.
    crate::orchestrator::PromptOrchestrator::reconcile_pending_log(&path)?;
    let mut reviews: Vec<serde_json::Value> = match crate::durable_write::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("parse {}: {}", path, e))?,
        Err(_) => return Ok(()),
    };
    let mut changed = false;
    for rv in reviews.iter_mut() {
        if rv.get("handled").and_then(|h| h.as_bool()).unwrap_or(false) {
            continue;
        }
        let attempts = rv.get("attempts").and_then(|a| a.as_u64()).unwrap_or(0);
        if attempts >= 10 {
            rv["handled"] = serde_json::json!(true);
            rv["outcome"] = serde_json::json!("failed_after_max_attempts");
            changed = true;
            continue;
        }
        rv["attempts"] = serde_json::json!(attempts + 1);
        changed = true;
        let request = rv.get("request").and_then(|q| q.as_str()).unwrap_or("").to_string();
        let keywords: Vec<String> = rv.get("keywords").and_then(|k| serde_json::from_value(k.clone()).ok()).unwrap_or_default();
        let topics: Vec<String> = rv.get("topics").and_then(|k| serde_json::from_value(k.clone()).ok()).unwrap_or_default();
        let ids: Vec<u64> = rv.get("gathered_ids").and_then(|k| serde_json::from_value(k.clone()).ok()).unwrap_or_default();

        let (window, window_source) = reader_window(available_models, meta_fallback);
        let want_output = 1200usize;
        let budget = run_spans::input_budget_tokens(window, want_output);
        let head = format!(
            "{}\n\nA real request was received. Decide whether the methodologies the system gathered for it are SUFFICIENT.\n\nREQUEST (whole):\n",
            crate::orchestrator::run_spans::now_line()
        );
        let gathered_hdr = "\n\nGATHERED METHODOLOGIES (id, name, content whole):\n";
        let tail_text = "\nAnswer with ONE JSON object, no prose:\n{\"new_needed\": true|false, \"new_reason\": \"why a NEW methodology is needed (or empty)\", \"new_keywords\": [\"keywords the new methodology should be found by\"], \"modify\": [{\"id\": <a gathered methodology id>, \"reason\": \"what must be ADDED to or CHANGED in it, in light of this request\"}]}\nnew_needed is true ONLY if the request needs guidance no gathered methodology provides. List a methodology under modify ONLY if it is relevant but is missing something this request reveals. If everything is sufficient: {\"new_needed\": false, \"new_reason\": \"\", \"new_keywords\": [], \"modify\": []}. Do not rate your certainty.";
        // CHUNK, never cut: the gathered methodologies are packed WHOLE into window-sized groups (greedy, in gather order); each group is
        // one call. A single methodology larger than a window cannot be split further and is the only thing `assemble` may still trim
        // (recorded). Verdicts merge: modify = union; new_needed only if EVERY group says nothing in it provides the guidance.
        let mut blocks: Vec<(u64, String)> = Vec::new();
        for id in &ids {
            if let Some((name, kws, body)) = methodology_whole(store, *id).await {
                blocks.push((*id, format!("--- METHODOLOGY {id}: {name}\nkeywords: {}\n{body}\n", kws.join(", "))));
            }
        }
        let known_ids: Vec<u64> = blocks.iter().map(|b| b.0).collect();
        let fixed_tokens = crate::context_budget::estimate_tokens(&head)
            + crate::context_budget::estimate_tokens(&request)
            + crate::context_budget::estimate_tokens(gathered_hdr)
            + crate::context_budget::estimate_tokens(&tail_text)
            + 200; // part-note reserve
        let room = budget.saturating_sub(fixed_tokens).max(1);
        let mut groups: Vec<Vec<(u64, String)>> = Vec::new();
        let (mut cur, mut cur_t): (Vec<(u64, String)>, usize) = (Vec::new(), 0);
        for b in blocks {
            let t = crate::context_budget::estimate_tokens(&b.1);
            if !cur.is_empty() && cur_t + t > room {
                groups.push(std::mem::take(&mut cur));
                cur_t = 0;
            }
            cur_t += t;
            cur.push(b);
        }
        if !cur.is_empty() {
            groups.push(cur);
        }
        if groups.is_empty() {
            groups.push(Vec::new()); // nothing gathered: one call, "(none were gathered)"
        }
        let n_groups = groups.len();
        let mut verdicts: Vec<serde_json::Value> = Vec::new();
        let mut call_failed = false;
        for (gi, group) in groups.iter().enumerate() {
            let part_note = if n_groups > 1 {
                format!("\n(PART {} of {} of the gathered methodologies. Judge ONLY the methodologies shown here: list under modify only ids shown here; new_needed is true only if NONE of the methodologies shown here provides the guidance — the other parts are judged separately.)\n", gi + 1, n_groups)
            } else {
                String::new()
            };
            let mut sections = vec![
                crate::context_budget::ContextSection::new("scaffold-head", 0, head.clone()),
                crate::context_budget::ContextSection::new("request", 1, request.clone()),
                crate::context_budget::ContextSection::new("scaffold-gathered", 0, format!("{gathered_hdr}{part_note}")),
            ];
            for (_, blk) in group {
                sections.push(crate::context_budget::ContextSection::new("methodology", 3, blk.clone()));
            }
            if group.is_empty() {
                sections.push(crate::context_budget::ContextSection::new("none", 0, "(none were gathered)\n"));
            }
            sections.push(crate::context_budget::ContextSection::new("scaffold-tail", 0, tail_text));
            let assembled = crate::context_budget::assemble(sections, budget);
            run_spans::record_view_trims("meta_loop_methodology_review", "", window, window_source, want_output, &assembled);
            let prompt = assembled.text;
            let input = serde_json::json!({
                "prompt": prompt, "max_tokens": want_output, "temperature": 0.1,
                "system_prompt": "You judge whether the system's methodologies suffice for a request. Return only valid JSON."
            });
            stats.calls_made += 1;
            let res = executor.execute(PROMPT_PIPELINE_ID, input).await;
            crate::orchestrator::PromptOrchestrator::capture_loop_model_call("meta_loop_methodology_review", &prompt, &res);
            let text = match res {
                Ok(v) => v.get("response").and_then(|r| r.as_str()).unwrap_or("").to_string(),
                Err(e) => {
                    tracing::warn!(error = %e, part = gi + 1, "Methodology review: model call failed — whole review retried next pass");
                    call_failed = true;
                    break;
                }
            };
            let cands = extract_all_json_objects(&text);
            if text.trim().is_empty() || cands.len() > 1 {
                call_failed = true;
                break;
            }
            match serde_json::from_str::<serde_json::Value>(cands.into_iter().next().unwrap_or_default().trim()) {
                Ok(v) => verdicts.push(v),
                Err(_) => {
                    call_failed = true;
                    break;
                }
            }
        }
        if call_failed || verdicts.is_empty() {
            stats.failures += 1;
            continue; // attempts already counted; retried next pass
        }
        // merge the per-group verdicts into one
        let all_new = verdicts.iter().all(|v| v.get("new_needed").and_then(|b| b.as_bool()).unwrap_or(false));
        let first_new = verdicts.iter().find(|v| v.get("new_needed").and_then(|b| b.as_bool()).unwrap_or(false));
        let mut modify_all: Vec<serde_json::Value> = Vec::new();
        for v in &verdicts {
            if let Some(a) = v.get("modify").and_then(|m| m.as_array()) {
                modify_all.extend(a.iter().cloned());
            }
        }
        let verdict = serde_json::json!({
            "new_needed": all_new,
            "new_reason": first_new.and_then(|v| v.get("new_reason")).cloned().unwrap_or(serde_json::json!("")),
            "new_keywords": first_new.and_then(|v| v.get("new_keywords")).cloned().unwrap_or(serde_json::json!([])),
            "modify": modify_all,
        });
        let mut raised = 0usize;
        if verdict.get("new_needed").and_then(|b| b.as_bool()).unwrap_or(false) {
            let reason = verdict.get("new_reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
            let kws: Vec<String> = verdict
                .get("new_keywords")
                .and_then(|k| serde_json::from_value(k.clone()).ok())
                .filter(|k: &Vec<String>| !k.is_empty())
                .unwrap_or_else(|| keywords.clone());
            if !kws.is_empty() {
                crate::orchestrator::PromptOrchestrator::record_methodology_gap_ex(&kws, &topics, "new", None, if reason.is_empty() { "new methodology needed for this request" } else { &reason }, &request);
                raised += 1;
            }
        }
        if let Some(arr) = verdict.get("modify").and_then(|m| m.as_array()) {
            for m in arr {
                let Some(id) = m.get("id").and_then(|i| i.as_u64()) else { continue };
                if !known_ids.contains(&id) {
                    continue; // only methodologies that were actually gathered can be modified
                }
                let reason = m.get("reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
                if reason.trim().is_empty() {
                    continue;
                }
                let mut kws = keywords.clone();
                kws.push(format!("modify:{id}"));
                crate::orchestrator::PromptOrchestrator::record_methodology_gap_ex(&kws, &topics, "modify", Some(id), &reason, &request);
                raised += 1;
            }
        }
        rv["handled"] = serde_json::json!(true);
        rv["outcome"] = serde_json::json!(if raised > 0 { "gaps_raised" } else { "sufficient" });
        rv["raised"] = serde_json::json!(raised);
        stats.successes += 1;
        changed = true;
        tracing::info!(raised, "Methodology review: request judged ({})", if raised > 0 { "new/modify gaps raised" } else { "sufficient" });
    }
    if changed {
        // Durable replace (retried until written; same path as amt.rs's recorders, so queue order is shared). EDIT #129: merged with rows
        // the walks appended during this pass (the append-only log's tail), never a blind overwrite with the pass's stale copy.
        crate::orchestrator::PromptOrchestrator::write_json_log_merged(&path, &reviews)?;
    }
    Ok(())
}

/// Act on a `modify` gap: draft the ADDITIONS to an existing methodology (nothing existing is dropped) and apply them through
/// pipeline 12 `Update` (real read-merge-write, versioned).
async fn modify_methodology_for_gap(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    gap: &mut serde_json::Value,
    stats: &mut PassStats,
) -> bool {
    let target = gap.get("target_id").and_then(|t| t.as_u64()).unwrap_or(0);
    let reason = gap.get("reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
    let request = gap.get("request").and_then(|r| r.as_str()).unwrap_or("").to_string();
    let attempts = gap.get("attempts").and_then(|a| a.as_u64()).unwrap_or(0);
    if attempts >= 10 {
        gap["handled"] = serde_json::json!(true);
        gap["outcome"] = serde_json::json!("failed_after_max_attempts");
        return true;
    }
    gap["attempts"] = serde_json::json!(attempts + 1);
    let Some((name, kws, body)) = methodology_whole(store, target).await else {
        gap["handled"] = serde_json::json!(true);
        gap["outcome"] = serde_json::json!("target_missing");
        return true;
    };
    let (window, window_source) = reader_window(available_models, meta_fallback);
    let want_output = 1200usize;
    let budget = run_spans::input_budget_tokens(window, want_output);
    let assembled = crate::context_budget::assemble(
        vec![
            crate::context_budget::ContextSection::new("head", 0, format!("{}\n\nAn existing methodology needs ADDITIONS.\n\nREQUEST (whole):\n", crate::orchestrator::run_spans::now_line())),
            crate::context_budget::ContextSection::new("request", 1, request),
            crate::context_budget::ContextSection::new("why", 0, format!("\n\nWHAT IS MISSING: {reason}\n\nEXISTING METHODOLOGY {target}: {name}\nkeywords: {}\n", kws.join(", "))),
            crate::context_budget::ContextSection::new("body", 3, body),
            crate::context_budget::ContextSection::new(
                "keyword-rules",
                0,
                format!("\n\nKEYWORD RULES (any \"add_keywords\" you give are validated one by one before they are stored): {}", crate::shared_contracts::keyword_model::KEYWORD_RULES),
            ),
            crate::context_budget::ContextSection::new(
                "tail",
                0,
                "\n\nReturn ONE JSON object with ONLY the additions (existing content is kept as is): {\"skip\": false, \"add_principles\": [{\"name\": \"...\", \"description\": \"...\", \"priority\": 5}], \"add_heuristics\": [{\"condition\": \"...\", \"action\": \"...\"}], \"add_decision_rules\": [{\"name\": \"...\", \"condition\": \"...\", \"outcome\": \"...\", \"requires\": [{\"kind\": \"provider\", \"name\": \"<mcp provider id>\", \"purpose\": \"...\"}]}], \"add_keywords\": [\"...\"]}. Add only real, specific content. If nothing should be added: {\"skip\": true}.",
            ),
        ],
        budget,
    );
    run_spans::record_view_trims("meta_loop_methodology_modify", "", window, window_source, want_output, &assembled);
    let prompt = assembled.text;
    let input = serde_json::json!({"prompt": prompt, "max_tokens": want_output, "temperature": 0.2,
        "system_prompt": "Extend methodologies with real, specific additions only. Return only valid JSON."});
    stats.calls_made += 1;
    let res = executor.execute(PROMPT_PIPELINE_ID, input).await;
    crate::orchestrator::PromptOrchestrator::capture_loop_model_call("meta_loop_methodology_modify", &prompt, &res);
    let text = match res {
        Ok(v) => v.get("response").and_then(|r| r.as_str()).unwrap_or("").to_string(),
        Err(_) => {
            stats.failures += 1;
            return true;
        }
    };
    let cands = extract_all_json_objects(&text);
    if text.trim().is_empty() || cands.len() > 1 {
        stats.failures += 1;
        return true;
    }
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(cands.into_iter().next().unwrap_or_default().trim()) else {
        stats.failures += 1;
        return true;
    };
    if parsed.get("skip").and_then(|s| s.as_bool()).unwrap_or(false) {
        gap["handled"] = serde_json::json!(true);
        gap["outcome"] = serde_json::json!("model_judged_nothing_to_add");
        return true;
    }
    let mut upd = serde_json::json!({"action": "Update", "methodology_id": target});
    for k in ["add_principles", "add_heuristics", "add_decision_rules", "add_keywords"] {
        if let Some(v) = parsed.get(k).filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false)) {
            upd[k] = v.clone();
        }
    }
    if upd.as_object().map(|o| o.len()).unwrap_or(0) <= 2 {
        stats.failures += 1;
        return true; // nothing real drafted — retried next pass
    }
    match executor.execute(METHODOLOGY_CREATE_PIPELINE_ID, upd).await {
        Ok(_) => {
            tracing::info!(methodology_id = target, "Methodology meta-loop: existing methodology extended (versioned read-merge-write)");
            gap["handled"] = serde_json::json!(true);
            gap["outcome"] = serde_json::json!("methodology_updated");
            stats.successes += 1;
        }
        Err(e) => {
            stats.failures += 1;
            tracing::warn!(error = %e, "Methodology meta-loop: Update call failed, will retry next cycle");
        }
    }
    true
}

fn gaps_log_path() -> String {
    let data_dir =
        std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    format!("{}/methodology_gaps.json", data_dir)
}

async fn review_methodology_gaps_once(
    executor: &Arc<dyn PipelineExecutor>,
    store: &Arc<dyn StoreAccess>,
    available_models: &[AvailableModel],
    meta_fallback: &ModelFallbackConfig,
    stats: &mut PassStats,
) -> Result<(), String> {
    let path = gaps_log_path();
    // EDIT #522: fold entries captured to the pending side file (while the log was unreadable) back in before judging.
    crate::orchestrator::PromptOrchestrator::reconcile_pending_log(&path)?;

    let mut gaps: Vec<serde_json::Value> = match crate::durable_write::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("parse {}: {}", path, e))?,
        Err(_) => return Ok(()), // nothing recorded yet — not an error
    };

    let mut any_change = false;

    // NO PER-PASS GAP BOUND (operator 2026-11-11: no fixed limits; parity with amt_loop, which dropped its candidate bound): every unhandled gap is
    // attempted in this pass, oldest first (store order). The only guard is the host-memory floor, waited on before each attempt (a pause, never a skip).
    for gap in gaps.iter_mut() {
        if gap.get("handled").and_then(|h| h.as_bool()).unwrap_or(false) {
            continue;
        }
        crate::wait_for_memory_floor("meta-loop gap").await;
        stats.candidates_consumed += 1;

        let keywords: Vec<String> = gap
            .get("keywords")
            .and_then(|k| serde_json::from_value(k.clone()).ok())
            .unwrap_or_default();
        let topics: Vec<String> = gap
            .get("topics")
            .and_then(|t| serde_json::from_value(t.clone()).ok())
            .unwrap_or_default();

        if keywords.is_empty() {
            continue;
        }

        // A gap raised by the sufficiency review KNEW what already exists: `modify` extends a named methodology; `new` skips the
        // "already covered by keyword match" shortcut below (the review judged the matches insufficient).
        let gap_kind = gap.get("kind").and_then(|k| k.as_str()).unwrap_or("new").to_string();
        let raised_by_review = !gap.get("reason").and_then(|r| r.as_str()).unwrap_or("").is_empty();
        if gap_kind == "modify" {
            if modify_methodology_for_gap(executor, store, available_models, meta_fallback, gap, stats).await {
                any_change = true;
            }
            continue;
        }

        // Cross-reference for duplication: has this gap already been
        // covered since it was recorded (by this loop on a prior cycle, or
        // by anything else)?
        let existing = store
            .search_by_keywords(&keywords, Some("Methodology"))
            .await
            .unwrap_or_default();
        // Retired shells still carry the gap's keywords verbatim (that is
        // HOW they were created — the model parroted the signal), so a
        // keyword-only coverage match keeps re-covering gaps with garbage.
        // A methodology whose name carries the retirement marker is not
        // coverage (found live 2026-09-20: shell 30420 re-covered its gaps
        // within one pass of them being re-opened).
        let mut existing = existing;
        if !existing.is_empty() {
            let mut live = Vec::new();
            for id in existing {
                let retired = store
                    .get_container(id)
                    .await
                    .ok()
                    .flatten()
                    .and_then(|c| {
                        c.get("local_state")?.get("metadata")?.get("name")?.as_str().map(|s| s.to_string())
                    })
                    .map(|name| name.starts_with("[placeholder shell"))
                    .unwrap_or(false);
                if !retired {
                    live.push(id);
                }
            }
            existing = live;
        }
        if !existing.is_empty() && !raised_by_review {
            tracing::info!(
                ?keywords,
                covered_by = ?existing,
                "Methodology gap now covered by an existing methodology — marking handled"
            );
            gap["handled"] = serde_json::json!(true);
            any_change = true;
            continue;
        }

        // A gap whose draft keeps coming back empty or invalid is not dropped and not marked failed: it is PARKED with a growing
        // wait (30 min, doubling, held at 6 h) and tried again, so it neither burns a call every pass nor disappears.
        const PARK_AFTER_ATTEMPTS: u64 = 3;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if gap.get("parked_until").and_then(|v| v.as_u64()).map_or(false, |until| until > now) {
            continue;
        }
        let attempts = gap.get("attempts").and_then(|a| a.as_u64()).unwrap_or(0);
        if attempts >= PARK_AFTER_ATTEMPTS {
            let wait = (1800u64 << (attempts - PARK_AFTER_ATTEMPTS).min(4)).min(21_600);
            gap["parked_until"] = serde_json::json!(now + wait);
            tracing::warn!(?keywords, attempts, wait_secs = wait, "methodology gap: still no draft — parked, will be tried again");
        }
        gap["attempts"] = serde_json::json!(attempts + 1);
        any_change = true;

        // Model fallback escalation on retry — the first-ever attempt
        // (attempts == 0) uses the primary/default model as before;
        // attempt 2 onward escalates through the real meta_fallback chain
        // (config.toml's [models.meta_fallback] — this loop is genuinely
        // detached background work, the exact case that config was always
        // reserved for) rather than blindly repeating a primary that keeps
        // returning empty/invalid responses. CYCLES through the fallback
        // candidates (never back to the primary, which has already failed
        // at least once by then) rather than clamping to the last one —
        // confirmed live 2026-09-15: with candidates [bitnet-i2_s,
        // openrouter/free], clamping meant every attempt from #4 onward
        // retried the SAME broken openrouter/free (daily quota exhausted)
        // forever, never giving bitnet-i2_s — a real, working fallback —
        // another turn. That wasted 6 of the 10-attempt retry budget on a
        // guaranteed-fail target for one real gap. Cycling gives every
        // fallback a fair rotation on every retry instead.
        let fallback_candidates: Vec<&AvailableModel> = meta_fallback
            .order
            .iter()
            .filter_map(|id| available_models.iter().find(|m| &m.identifier == id))
            .filter(|m| !meta_fallback.free_only || m.is_free)
            .collect();
        let escalated_model = if attempts > 0 && !fallback_candidates.is_empty() {
            let idx = ((attempts - 1) as usize) % fallback_candidates.len();
            Some(fallback_candidates[idx])
        } else {
            None
        };

        tracing::info!(
            ?keywords,
            attempt = attempts + 1,
            fallback_model = ?escalated_model.map(|m| m.identifier.as_str()),
            "Methodology meta-loop: drafting a new methodology for a real gap"
        );

        // CONTEXT BUDGET (operator ruling: budgets follow the model window,
        // every cut recorded): keywords/topics are the only variable inputs;
        // the scaffold is protected and the topics trim before the keywords.
        // All-fits output is byte-identical to the old format! prompt.
        let (window, window_source) = match escalated_model {
            Some(m) => run_spans::profile_window(m.context_length),
            None => run_spans::default_model_window(),
        };
        let want_output = 800usize;
        let budget = run_spans::input_budget_tokens(window, want_output);
        let assembled = crate::context_budget::assemble(
            vec![
                crate::context_budget::ContextSection::new(
                    "scaffold-head",
                    0,
                    format!("{}\n\nA real user request's keyword signal repeatedly matched no existing methodology:\n\nKEYWORDS: ", crate::orchestrator::run_spans::now_line()),
                ),
                crate::context_budget::ContextSection::new("keywords", 2, keywords.join(", ")),
                crate::context_budget::ContextSection::new("scaffold-mid", 0, "\nTOPICS: "),
                crate::context_budget::ContextSection::new("topics", 4, topics.join(", ")),
                crate::context_budget::ContextSection::new(
                    "review-context",
                    1,
                    if raised_by_review {
                        format!(
                            "\n\nA sufficiency review judged the existing methodologies INSUFFICIENT for this request:\nWHY A NEW METHODOLOGY IS NEEDED: {}\nREQUEST (whole): {}\n",
                            gap.get("reason").and_then(|r| r.as_str()).unwrap_or(""),
                            gap.get("request").and_then(|r| r.as_str()).unwrap_or("")
                        )
                    } else {
                        String::new()
                    },
                ),
                crate::context_budget::ContextSection::new(
                    "keyword-rules",
                    0,
                    format!("\n\nKEYWORD RULES (the \"keywords\" you give are validated one by one before they are stored): {}", crate::shared_contracts::keyword_model::KEYWORD_RULES),
                ),
                crate::context_budget::ContextSection::new(
                    "scaffold-tail",
                    0,
                    "\n\nIf — and only if — this is a genuinely coherent, real, methodology-worthy\npattern (specific enough to give concrete, actionable guidance, not vague or\noverly broad), draft ONE real methodology for it. Every decision rule must be\na concrete \"if X then do Y\" a person or system could actually follow — not a\nrestatement of the keywords. Return ONLY valid JSON:\n{\n    \"name\": \"short methodology name\",\n    \"description\": \"one sentence description\",\n    \"keywords\": [\"...\", \"...\"],\n    \"topics\": [\"...\", \"...\"],\n    \"principles\": [{\"name\": \"...\", \"description\": \"...\", \"priority\": 1}],\n    \"heuristics\": [{\"condition\": \"...\", \"action\": \"...\"}],\n    \"decision_rules\": [{\"name\": \"...\", \"condition\": \"...\", \"outcome\": \"...\", \"requires\": [{\"kind\": \"provider\", \"name\": \"<MCP provider id this rule needs, e.g. threed-mcp>\", \"purpose\": \"why\", \"optional\": false}]}]\n}\n`requires` lists the MCP PROVIDERS a rule needs in order to be carried out (omit or leave [] when the rule needs none). If the keywords name a MISSING CAPABILITY (they start with \"capability\"), draft the methodology around how that capability should be provided and declare it in `requires`; never invent a provider id you were not given.\nIf this keyword set is too vague, too broad, or not actually a coherent\nmethodology-worthy pattern, return exactly: {\"skip\": true}",
                ),
            ],
            budget,
        );
        run_spans::record_view_trims(
            "meta_loop_draft",
            escalated_model.map(|m| m.identifier.as_str()).unwrap_or(""),
            window,
            window_source,
            want_output,
            &assembled,
        );
        if !assembled.trims.is_empty() {
            tracing::warn!(
                trims = assembled.trims.len(),
                budget_tokens = budget,
                window,
                "Methodology meta-loop: gap view trimmed to the model's window (recorded, markers emitted)"
            );
        }
        let draft_prompt = assembled.text;

        let mut draft_input = serde_json::json!({
            "prompt": draft_prompt,
            "max_tokens": 800,
            "temperature": 0.3,
            "system_prompt": "Draft real, practical methodologies only when the pattern genuinely warrants one. Return only valid JSON."
        });
        if let Some(profile) = escalated_model {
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
                draft_input["model_override_config"] = v;
            }
        }

        stats.calls_made += 1;
        let draft_result = executor.execute(PROMPT_PIPELINE_ID, draft_input).await;
        crate::orchestrator::PromptOrchestrator::capture_loop_model_call("meta_loop_draft", &draft_prompt, &draft_result);
        let result = match draft_result {
            Ok(v) => v,
            Err(e) => {
                stats.failures += 1;
                tracing::warn!(error = %e, ?keywords, "Methodology meta-loop: draft LLM call failed, will retry next cycle");
                continue;
            }
        };

        let response_text = result.get("response").and_then(|r| r.as_str()).unwrap_or("");
        if response_text.trim().is_empty() {
            // A blank draft is a FAILED call (retried next cycle) — it used to flow into
            // extract_json_object -> "{}" and be logged as "draft had no real rules".
            stats.failures += 1;
            tracing::warn!(?keywords, "Methodology meta-loop: draft response was blank — failed attempt, will retry next cycle");
            continue;
        }
        // BitNet "confetti" (found live 2026-09-22 in decision_review.rs,
        // same vulnerability confirmed here): a response can contain
        // MULTIPLE conflicting JSON candidates (a leading empty `{}`,
        // prose, a real draft, more JSON). The old single-candidate
        // extract_json_object returns the first candidate that merely
        // parses — an empty `{}` parses fine, so `has_decision_rules`/
        // `has_heuristics` below would both silently read false, and a
        // genuinely real draft later in the response gets discarded and
        // logged as "no real decision_rules or heuristics — discarding
        // rather than persisting a shell" — indistinguishable from BitNet
        // actually producing a shell, when it may not have. Detect
        // confetti explicitly and treat it as a real failure to retry,
        // not a shell to reject.
        let candidates = extract_all_json_objects(response_text);
        if candidates.len() > 1 {
            tracing::warn!(
                count = candidates.len(),
                ?keywords,
                "Methodology meta-loop: draft response contained conflicting JSON candidates (confetti) — refusing to guess which is real, will retry next cycle"
            );
            continue;
        }
        let json_str = candidates.into_iter().next().unwrap_or_else(|| extract_json_object(response_text));
        let parsed: serde_json::Value = match serde_json::from_str(json_str.trim()) {
            Ok(v) => v,
            Err(_) => {
                tracing::warn!(raw = %response_text, ?keywords, "Methodology meta-loop: draft response wasn't valid JSON, will retry next cycle");
                continue;
            }
        };

        if parsed.get("skip").and_then(|s| s.as_bool()).unwrap_or(false) {
            tracing::info!(?keywords, "Methodology meta-loop: model judged this not methodology-worthy — marking handled");
            gap["handled"] = serde_json::json!(true);
            any_change = true;
            continue;
        }

        // Require at least one real decision_rule or heuristic before
        // persisting — a "methodology" with only principles and no
        // actionable rule is exactly the low-content shell this whole
        // effort exists to avoid creating more of.
        let has_decision_rules = parsed
            .get("decision_rules")
            .and_then(|d| d.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        let has_heuristics = parsed
            .get("heuristics")
            .and_then(|h| h.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if !has_decision_rules && !has_heuristics {
            tracing::warn!(?keywords, "Methodology meta-loop: draft had no real decision_rules or heuristics — discarding rather than persisting a shell");
            continue;
        }

        // CONTENT-DEPTH gate (live catch 2026-09-20): methodology 30420
        // passed the length gate above with one heuristic whose every field
        // was literal "..." — placeholder shells are not content, and
        // marking a gap "covered" by one corrupts the gap queue. At least
        // one rule/heuristic must carry REAL text.
        fn is_placeholder_text(s: &str) -> bool {
            let t = s.trim();
            t.is_empty() || t == "..." || t == "…"
        }
        fn entry_has_real_text(entry: &serde_json::Value, fields: &[&str]) -> bool {
            fields
                .iter()
                .any(|f| entry.get(f).and_then(|v| v.as_str()).map(|s| !is_placeholder_text(s)).unwrap_or(false))
        }
        let has_real_content = parsed
            .get("decision_rules")
            .and_then(|d| d.as_array())
            .map(|a| a.iter().any(|e| entry_has_real_text(e, &["condition", "outcome", "name", "description"])))
            .unwrap_or(false)
            || parsed
                .get("heuristics")
                .and_then(|h| h.as_array())
                .map(|a| a.iter().any(|e| entry_has_real_text(e, &["condition", "action", "when_to_apply", "description", "name"])))
                .unwrap_or(false);
        if !has_real_content {
            tracing::warn!(?keywords, "Methodology meta-loop: draft's rules/heuristics are pure placeholders (\"...\") — discarding rather than persisting a shell");
            continue;
        }

        let create_input = serde_json::json!({
            "action": "Create",
            "name": parsed.get("name").and_then(|n| n.as_str()).unwrap_or("Untitled Methodology"),
            "description": parsed.get("description").and_then(|d| d.as_str()).unwrap_or(""),
            "category_id": 0,
            "principles": parsed.get("principles").cloned().unwrap_or(serde_json::json!([])),
            "heuristics": parsed.get("heuristics").cloned().unwrap_or(serde_json::json!([])),
            "decision_rules": parsed.get("decision_rules").cloned().unwrap_or(serde_json::json!([])),
            "keywords": parsed.get("keywords").cloned().unwrap_or(serde_json::json!(keywords)),
            "topics": parsed.get("topics").cloned().unwrap_or(serde_json::json!(topics)),
        });

        match executor
            .execute(METHODOLOGY_CREATE_PIPELINE_ID, create_input)
            .await
        {
            Ok(create_result) => {
                let new_id = create_result.get("methodology_id").and_then(|m| m.as_u64());
                tracing::info!(
                    methodology_id = ?new_id,
                    ?keywords,
                    "Methodology meta-loop: created a new methodology for a real gap"
                );
                gap["handled"] = serde_json::json!(true);
                any_change = true;
                stats.successes += 1;
            }
            Err(e) => {
                stats.failures += 1;
                tracing::warn!(error = %e, ?keywords, "Methodology meta-loop: create call failed, will retry next cycle");
            }
        }
    }

    if any_change {
        // EDIT #129: merge with gaps recorded while this pass ran (see write_json_log_merged) instead of overwriting with the stale copy.
        crate::orchestrator::PromptOrchestrator::write_json_log_merged(&path, &gaps)?;
    }

    Ok(())
}

/// Confetti detection (found live 2026-09-22, `decision_review.rs`; same
/// vulnerability confirmed and fixed here): scans the WHOLE response for
/// every balanced, parseable `{...}` candidate, not just the first, and
/// returns only the non-empty ones (a bare `{}` carries nothing and would
/// otherwise masquerade as "the model said nothing useful"). More than one
/// candidate means the response is confetti — multiple conflicting JSON
/// objects in one generation — which the caller treats as a real failure
/// requiring retry, not a shell draft to reject.
fn extract_all_json_objects(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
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
                let candidate = &s[start..=end];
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

/// Extract the first well-formed JSON object from a raw LLM response.
/// Small local models (BitNet i2_s — live-observed 2026-09-20) wrap usable
/// JSON in prompt echo, `skip:` scaffolding, code fences, and hallucinated
/// follow-up instructions; a naive first-`{`-to-last-`}` slice spans all of
/// that noise and fails to parse every time ("trailing characters"). Scans
/// every `{` as a candidate start, tracks brace depth string-aware, and
/// returns the first candidate that both balances AND parses as JSON — an
/// answer embedded in noise is rescued instead of burned as a failed
/// attempt.
fn extract_json_object(s: &str) -> String {
    let bytes = s.as_bytes();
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
            let candidate = &s[start..=end];
            if serde_json::from_str::<serde_json::Value>(candidate).is_ok() {
                return candidate.to_string();
            }
        }
    }
    "{}".to_string()
}

/// Awaiting drain (2026-11-01 doctrine): wake every walk parked on a
/// meta/consciousness gate whose backoff elapsed so it re-asks meta now.
/// Bounded to 12 items per pass. Walks re-judge themselves (stage 8 loop);
/// items with no live walk (e.g. after restart) stay `awaiting` and are
/// surfaced by `awaiting::pending_actions` for the resume driver.
/// Returns the number of due items woken.
pub fn drain_awaiting_once(data_dir: &str) -> usize {
    let due = super::awaiting::due_items(data_dir, 12);
    if !due.is_empty() {
        super::awaiting::await_wake().notify_waiters();
    }
    due.len()
}

/// The awaiting kinds the jurisdiction path opens: a review that could not be judged, an operator-held confirmation, a held outbound transfer, an
/// agreement that is not accepted.
fn is_jurisdiction_attention_kind(kind: &str) -> bool {
    matches!(kind, "jurisdiction_review") || is_operator_held_kind(kind)
}
/// Of those, the kinds a person (not a re-judging walk) has to clear: they get an order item (a todo) as well as the ripple.
fn is_operator_held_kind(kind: &str) -> bool {
    matches!(kind, "jurisdiction_confirm" | "outbound_transfer" | "jurisdiction_agreement" | "jurisdiction_unknown_region" | "jurisdiction_law_change")
}
/// What the order item says. It names the KIND, the id and the date only: never the request, the reasoning or any subject, which can quote personal data.
fn held_item_prompt(kind: &str, await_id: &str, created_ms: u64) -> String {
    let day = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(created_ms as i64)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "an unknown date".to_string());
    if kind == super::awaiting::KIND_LAW_CHANGE {
        return format!("Law change to review (id {await_id}), found on {day}: a checked source no longer clearly supports its rule. Open the Jurisdiction panel (holds), read the proposal, then mark it applied or dismiss it. No law was changed.");
    }
    // WHERE it is resolved: the holds list (`GET /jurisdiction/held`) does not carry confirmations, which are decided in the pending-review window
    let place = if kind == "jurisdiction_confirm" { "Decide it in the pending-review window (Proceed or Decline)" } else { "Open the Jurisdiction panel (holds) to resolve it" };
    format!("Jurisdiction hold ({kind}, id {await_id}) has been awaiting since {day}. {place}; nothing proceeds on the held call until then.")
}

/// A walk that waits INSIDE a gate (the jurisdiction review, the consciousness gate) says so on its TASK (2026-12-31): running -> awaiting while the gate waits, and back to
/// running once it is judged. The task is the window the meta, the consciousness and the assistant watch, so the wait is one Task ripple and needs no signal of its own.
/// Called from the 15 s awaiting loop. Returns how many tasks changed.
pub async fn mirror_gate_waits_once(data_dir: &str, tasks: &std::sync::Arc<tokio::sync::RwLock<crate::task::TaskManager>>) -> usize {
    use super::awaiting::{KIND_CONSCIOUSNESS_GATE, KIND_JURISDICTION_REVIEW, STATUS_AWAITING};
    let mut changed = 0usize;
    for item in super::awaiting::load_all(data_dir) {
        if !matches!(item.kind.as_str(), KIND_CONSCIOUSNESS_GATE | KIND_JURISDICTION_REVIEW) {
            continue;
        }
        let Some(tid) = item.task_id.as_deref().and_then(|t| t.parse::<u64>().ok()) else { continue };
        let tm = tasks.read().await;
        let Some(task) = tm.get_task(tid).await else { continue };
        let waits_on_this = task.inputs.as_ref().and_then(|i| i.get("await_id")).and_then(|v| v.as_str()) == Some(item.await_id.as_str());
        let moved = match (item.status == STATUS_AWAITING, task.status.as_str()) {
            (true, "running") => tm.mark_awaiting(&tid, &item.await_id).await,
            (false, "awaiting") if waits_on_this => tm.resume_awaiting(&tid).await,
            _ => false,
        };
        changed += moved as usize;
    }
    changed
}

/// 2026-12-31 (health review 15b / 15d, operator: "what the meta hears is part of the health monitor ... all via all registries"): the jurisdiction path used
/// to emit NOTHING when a review could not be judged or a call was held, so no meta loop, no consciousness record and no assistant digest ever heard of it
/// (one `jurisdiction_confirm` sat for 54 days). The meta and the consciousness watch TASKS first (the window), so nothing is doubled: a hold bound to a task
/// whose status is already `awaiting` (`mirror_gate_waits_once` puts it there while a walk waits in a gate) is heard through that task and surfaces nothing here. Any other
/// hold gets the finding ripple (`JurisdictionHold`: wakes the meta loops and the assistant through their own gates, echo protection and minimum gap
/// included; the I-Loop is not given the hold: it is the self-question bank tied to identity, not a reviewer of the law) and, for the kinds a person has to clear, one `kind=todo` order item with a `remind_at`. That order item is
/// for a person: the auto-executor never runs it (`task::executor_may_run`). Each OPENING of an item is surfaced once (ledger
/// `legal_attention_ledger.json`): when an item is no longer awaiting its todo is completed, and the same item held again later is surfaced again (2026-12-31: every restart
/// cancels open holds, so a hold that came back afterwards used to stay silent). No model call. Returns how many items were newly surfaced.
pub async fn surface_held_items_once(data_dir: &str, tasks: &std::sync::Arc<tokio::sync::RwLock<crate::task::TaskManager>>) -> usize {
    use std::path::Path;
    let ledger_path = Path::new(data_dir).join("legal_attention_ledger.json");
    let mut ledger: serde_json::Map<String, serde_json::Value> = crate::durable_write::read_to_string(&ledger_path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let all = super::awaiting::load_all(data_dir);
    let open: Vec<&super::awaiting::AwaitingItem> = {
        // the latest row per await_id wins (load_all returns every row)
        let mut latest: std::collections::HashMap<&str, &super::awaiting::AwaitingItem> = std::collections::HashMap::new();
        for i in &all {
            latest.insert(i.await_id.as_str(), i);
        }
        latest.into_values().filter(|i| i.status == super::awaiting::STATUS_AWAITING && is_jurisdiction_attention_kind(&i.kind)).collect()
    };
    let mut surfaced = 0usize;
    let mut ledger_dirty = false;
    for item in &open {
        // a ledger row marks an item as surfaced; one marked `todo_pending` had its finding sent but its order item could not be created yet (retried below)
        let todo_pending = ledger.get(&item.await_id).and_then(|e| e.get("todo_pending")).and_then(|v| v.as_bool()) == Some(true);
        // an entry marked `closed` belongs to an earlier opening of the same item: this is a new one
        let closed = ledger.get(&item.await_id).and_then(|e| e.get("closed")).and_then(|v| v.as_bool()) == Some(true);
        if ledger.contains_key(&item.await_id) && !todo_pending && !closed {
            continue;
        }
        // NO DOUBLING (operator 2026-12-31: "meta and consciousness monitor the tasks, it is the window ... not doubling"). A hold whose task is `awaiting` is heard through
        // the task (a Task ripple the meta already woke on, and the assistant's order reads), and that is the todo; nothing more is added.
        let task_state: Option<String> = match item.task_id.as_deref().and_then(|t| t.parse::<u64>().ok()) {
            Some(tid) => {
                let tm = tasks.read().await;
                tm.get_task(tid).await.map(|t| t.status)
            }
            None => None,
        };
        if task_state.as_deref() == Some("awaiting") {
            // already visible through the task: record that it was seen, surface nothing
            ledger.insert(item.await_id.clone(), serde_json::json!({ "surfaced_at_ms": chrono::Utc::now().timestamp_millis(), "kind": item.kind, "via_task": item.task_id, "todo_task_id": null }));
            ledger_dirty = true;
            continue;
        }
        // the finding is sent ONCE: not again on a retry of a failed order item (an earlier version sent it before knowing the todo existed, so a persistent
        // enqueue failure would have re-sent it every 15 s)
        if !todo_pending {
            super::ripple_class::emit_finding("JurisdictionHold");
        }
        let mut todo_id: Option<u64> = None;
        // a person has to clear it, whether or not a (paused) walk is behind it: the pause says the walk stopped, the order item says what to decide and where
        if is_operator_held_kind(&item.kind) {
            let mut inputs = std::collections::HashMap::new();
            inputs.insert("prompt".to_string(), serde_json::json!(held_item_prompt(&item.kind, &item.await_id, item.created_at_ms)));
            inputs.insert("kind".to_string(), serde_json::json!("todo"));
            inputs.insert("source".to_string(), serde_json::json!("legal-attention"));
            inputs.insert("remind_at".to_string(), serde_json::json!(item.created_at_ms / 1000));
            inputs.insert("external_ref".to_string(), serde_json::json!({ "provider": "jurisdiction", "await_id": item.await_id }));
            let res = {
                let tm = tasks.write().await;
                tm.enqueue_task(None, inputs, 0, 0, None, None, crate::task::TaskPriority::Normal).await
            };
            match res {
                Ok(id) => todo_id = Some(id),
                Err(e) => {
                    // the finding is already sent: record that only the order item is outstanding, and retry just that on the next pass
                    tracing::warn!(await_id = %item.await_id, error = %e, "legal attention: the order item for a held jurisdiction item was not created (retried next pass)");
                    ledger.insert(item.await_id.clone(), serde_json::json!({ "surfaced_at_ms": chrono::Utc::now().timestamp_millis(), "kind": item.kind, "todo_pending": true, "todo_task_id": null }));
                    ledger_dirty = true;
                    continue;
                }
            }
        }
        ledger.insert(item.await_id.clone(), serde_json::json!({ "surfaced_at_ms": chrono::Utc::now().timestamp_millis(), "kind": item.kind, "todo_task_id": todo_id }));
        surfaced += 1;
        tracing::warn!(await_id = %item.await_id, kind = %item.kind, "jurisdiction hold surfaced to the meta loops (finding ripple){}", if todo_id.is_some() { " and the order" } else { "" });
    }
    // an item that is no longer awaiting closes its order item (once)
    let still_open: std::collections::HashSet<&str> = open.iter().map(|i| i.await_id.as_str()).collect();
    let mut closed_any = false;
    let ids: Vec<String> = ledger.keys().cloned().collect();
    for id in ids {
        if still_open.contains(id.as_str()) {
            continue;
        }
        let entry = ledger.get(&id).cloned().unwrap_or_default();
        if entry.get("closed").and_then(|c| c.as_bool()) == Some(true) {
            continue;
        }
        if let Some(tid) = entry.get("todo_task_id").and_then(|t| t.as_u64()) {
            let tm = tasks.read().await;
            let _ = tm.complete_task(tid, Some(serde_json::json!({ "resolved": "the jurisdiction hold is no longer awaiting", "await_id": id })), 0).await;
        }
        let mut e = entry;
        e["closed"] = serde_json::Value::Bool(true);
        ledger.insert(id, e);
        closed_any = true;
    }
    if surfaced > 0 || closed_any || ledger_dirty {
        crate::durable_write::replace(&ledger_path, serde_json::to_vec_pretty(&serde_json::Value::Object(ledger)).unwrap_or_default());
    }
    surfaced
}

#[cfg(test)]
mod legal_attention_tests {
    use super::*;
    #[test]
    fn only_jurisdiction_kinds_are_surfaced_and_only_operator_held_ones_get_an_order_item() {
        for k in ["jurisdiction_review", "jurisdiction_confirm", "outbound_transfer", "jurisdiction_agreement"] {
            assert!(is_jurisdiction_attention_kind(k), "{k}");
        }
        assert!(!is_jurisdiction_attention_kind("consciousness_gate") && !is_jurisdiction_attention_kind("usage_limit"));
        assert!(!is_operator_held_kind("jurisdiction_review"), "a review the meta re-judges needs no todo");
        assert!(is_operator_held_kind("jurisdiction_confirm") && is_operator_held_kind("outbound_transfer"));
    }
    #[test]
    fn the_order_item_text_names_kind_id_and_date_only() {
        let p = held_item_prompt("jurisdiction_confirm", "abc123", 1_794_000_000_000);
        assert!(p.contains("jurisdiction_confirm") && p.contains("abc123") && p.contains("2026-"), "{p}");
        assert!(p.contains("pending-review window"), "a confirmation is not in the holds list: {p}");
        assert!(held_item_prompt("outbound_transfer", "x", 0).contains("Jurisdiction panel"));
    }

    fn temp(name: &str) -> (String, std::sync::Arc<tokio::sync::RwLock<crate::task::TaskManager>>) {
        let dir = std::env::temp_dir().join(format!("oz-attn-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = crate::task::TaskQueueConfig::default();
        config.consciousness_enabled = false;
        config.storage_path = dir.join("tasks").to_string_lossy().to_string();
        let tm = crate::task::TaskManager::new(config, crate::task::RefinementConfig { enabled: false, ..Default::default() }).unwrap();
        (dir.to_string_lossy().to_string(), std::sync::Arc::new(tokio::sync::RwLock::new(tm)))
    }

    // 2026-12-31: held -> to-do; released (or cancelled at a restart) -> the to-do closes; held AGAIN -> a new to-do. And the auto-executor never runs it.
    #[tokio::test]
    async fn a_hold_that_comes_back_is_surfaced_again_and_its_order_item_is_never_run() {
        use crate::orchestrator::awaiting;
        let (dir, tasks) = temp("again");
        let item = awaiting::open(&dir, "outbound_transfer", "hash-1", None, None, "held").unwrap();
        assert_eq!(surface_held_items_once(&dir, &tasks).await, 1);
        assert_eq!(surface_held_items_once(&dir, &tasks).await, 0, "once per opening");
        let queued = tasks.read().await.list_tasks(Some("queued"), None, 10, 0).await;
        assert_eq!(queued.len(), 1);
        assert!(!crate::task::executor_may_run(&queued[0]));
        awaiting::mark_cancelled(&dir, &item.await_id, "host restarted");
        surface_held_items_once(&dir, &tasks).await;
        assert!(tasks.read().await.list_tasks(Some("queued"), None, 10, 0).await.is_empty(), "the order item is closed");
        awaiting::open(&dir, "outbound_transfer", "hash-1", None, None, "held").unwrap();
        assert_eq!(surface_held_items_once(&dir, &tasks).await, 1, "the same hold, back after a restart, is not silent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 2026-12-31: a walk waiting in a gate shows as an awaiting TASK, and as running again once judged
    #[tokio::test]
    async fn a_gate_wait_is_visible_on_the_walks_task() {
        use crate::orchestrator::awaiting;
        let (dir, tasks) = temp("mirror");
        let inputs = std::collections::HashMap::from([("prompt".to_string(), serde_json::json!("p"))]);
        let id = {
            let tm = tasks.read().await;
            let id = tm.enqueue_task(None, inputs, 1, 1, None, None, crate::task::TaskPriority::Normal).await.unwrap();
            tm.begin_walk(id).await;
            id
        };
        let status = || async { tasks.read().await.get_task(id).await.unwrap().status };
        let item = awaiting::open(&dir, awaiting::KIND_JURISDICTION_REVIEW, "rev-1", Some(&id.to_string()), Some("rev-1"), "models held").unwrap();
        assert_eq!(mirror_gate_waits_once(&dir, &tasks).await, 1);
        assert_eq!(status().await, "awaiting");
        assert_eq!(surface_held_items_once(&dir, &tasks).await, 0, "heard through the task, not doubled");
        awaiting::mark_resolved(&dir, &item.await_id, "judged");
        assert_eq!(mirror_gate_waits_once(&dir, &tasks).await, 1);
        assert_eq!(status().await, "running");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod refinement_retire_tests {
    use super::retirement_target;

    #[test]
    fn the_rule_is_found_by_its_rendered_text_even_after_positions_shift() {
        let before = serde_json::json!({
            "decision_rules": [{"condition": "a", "action": "do a"}, {"condition": "b", "action": "do b"}],
            "heuristics": [{"when_to_apply": "w", "description": "d"}]
        });
        // the rule was flagged as "IF b THEN do b" (key r1); after "a" is retired it sits at r0 — the TEXT is the identity
        let after = serde_json::json!({"decision_rules": [{"condition": "b", "action": "do b"}], "heuristics": [{"when_to_apply": "w", "description": "d"}]});
        assert_eq!(retirement_target(&before, "IF b THEN do b"), Some((false, "b".to_string())));
        assert_eq!(retirement_target(&after, "IF b THEN do b"), Some((false, "b".to_string())));
        assert_eq!(retirement_target(&before, "WHEN w: d"), Some((true, "w".to_string())), "a heuristic is identified by its when_to_apply");
        assert_eq!(retirement_target(&before, "IF zzz THEN nothing"), None, "a rule that is not there is not a target");
    }

    #[test]
    fn a_placeholder_or_unreal_rule_is_never_a_target() {
        let body = serde_json::json!({"decision_rules": [{"condition": "...", "action": "x"}]});
        assert_eq!(retirement_target(&body, "IF ... THEN x"), None);
    }
}
