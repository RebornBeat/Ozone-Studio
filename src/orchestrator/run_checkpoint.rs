//! Run checkpoints and failure-pause/resume (2026-11-02).
//!
//! FAILURE DOCTRINE: the walk never continues past a failed step. When a step fails the
//! task is PAUSED at that step (status `paused`, error `paused at step N: …`), the
//! failure is surfaced, and the task can be resumed from exactly that step at any time —
//! from the Tasks tab, the project tabs, or the meta chat — with `POST /task/resume_run`.
//! Completed steps are never re-run; their recorded outputs are restored.
//!
//! To make "exactly where it left off" real, the walk writes a checkpoint
//! (`<data>/runs/<task_id>.json`) after task creation and after every completed step. It
//! holds the original request plus everything the step loop reads: the cleaned prompt,
//! keywords/topics, methodology + category ids, graph ids, the blueprint steps, the
//! applicable tools, attached-file contents, and each completed step's output. Resume
//! rebuilds a fresh `OrchestrationState` for that request, overlays the checkpoint, and
//! re-enters the step loop (which skips completed steps), then runs the same result
//! collection / post-execution / delivery stages as a normal run.
//!
//! What is NOT restored (documented, not hidden): the in-memory AMT tree object and the
//! intent/branch capture lists (branches discovered mid-walk and not yet expanded ARE kept: `walk_expansion`) — steps reach the AMT through its container id and the
//! span-out context, and `on_step_complete` alignment reviews degrade to the captured
//! graph state. The checkpoint file is the record; nothing is capped or truncated.
//!
//! 2026-12-18 (master prompt 0.13 C): the BRANCH ARCHIVE IS RESTORED. A checkpoint now carries the branches a unanimous judge set aside, each with its
//! details (`set_aside_branches`), and the branches already restored (`restored_branches`). A checkpoint written before they existed loads with none, and
//! the archive is then rebuilt from the AMT root's own metadata, where `apply_branch_quality` keeps a copy. The intent / branch capture lists themselves
//! are still not restored.

use super::*;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointStep {
    pub step_index: u32,
    pub pipeline_id: u64,
    pub output: serde_json::Value,
    pub tokens_used: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunCheckpoint {
    pub task_id: u64,
    pub request: OrchestrationRequest,
    pub trace_id: Option<String>,
    pub cleaned_prompt: String,
    pub keywords: Vec<String>,
    pub topics: Vec<String>,
    pub methodologies: Vec<u64>,
    pub categories: Vec<u64>,
    pub amt_container_id: Option<u64>,
    pub blueprint_id: Option<u64>,
    pub blueprint_steps: Vec<BlueprintStep>,
    pub modality_graphs: HashMap<String, u64>,
    pub file_graphs: HashMap<String, u64>,
    pub chunk_graph_ids: Vec<u64>,
    pub applicable_tools: Vec<serde_json::Value>,
    /// per-rule provider bindings + missing capabilities (2026-11-04) — a resumed run keeps the same manifest; older checkpoints default to empty
    #[serde(default)]
    pub tool_manifest: Vec<serde_json::Value>,
    #[serde(default)]
    pub missing_capabilities: Vec<serde_json::Value>,
    /// AMT branches discovered mid-walk and not yet expanded into steps (`walk_expansion.rs`); older checkpoints default to empty
    #[serde(default)]
    pub walk_expansion: Vec<serde_json::Value>,
    /// AMT branches set aside from the active plan, each whole with its details (2026-12-18, master prompt 0.13 C). A resumed walk still shows them to the planner as
    /// set aside and restores them by itself when a later pass discovers them again. Private: the capture types are private to the orchestrator. Older checkpoints
    /// default to empty; the resume then rebuilds the list from the AMT root's own metadata.
    #[serde(default)]
    set_aside_branches: Vec<(BranchCapture, Vec<DetailCapture>)>,
    /// (branch, intent) keys that were set aside and then rediscovered in this walk: never nominated for setting aside again. Older checkpoints default to empty.
    #[serde(default)]
    restored_branches: std::collections::HashSet<(String, String)>,
    pub attached_file_contents: HashMap<String, String>,
    pub tokens_used_so_far: u32,
    pub completed_steps: Vec<CheckpointStep>,
    pub paused_at_step: Option<u32>,
    pub pause_error: Option<String>,
    /// 2026-12-31: paused BEFORE the step loop began (planning, simulation or a gate). Resuming re-runs the request from the start, through every gate: a plan drafted
    /// before the pause was never simulated or judged. (Such a checkpoint used to resume straight into step execution whenever a plan existed.) Older checkpoints: false.
    #[serde(default)]
    pub before_steps: bool,
    pub saved_at_ms: u64,
}

fn runs_dir(data_dir: &str) -> PathBuf {
    let base = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| data_dir.to_string());
    PathBuf::from(base).join("runs")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl PromptOrchestrator {
    fn checkpoint_path(&self, task_id: u64) -> PathBuf {
        runs_dir(&self.data_dir).join(format!("{task_id}.json"))
    }

    /// Persist the run's resumable state. Durable (src/durable_write.rs): one synchronous attempt; a failed write is retried until it
    /// succeeds (visible as a `durable_write_stalled` event) — a run's checkpoint is never lost to a transient I/O error. Reads in this
    /// process (`load_checkpoint`) see a snapshot whose write is still being retried.
    pub(crate) fn write_checkpoint(&self, state: &OrchestrationState, paused: Option<(u32, &str)>) {
        let Some(task_id) = state.task_id else { return };
        let cp = RunCheckpoint {
            task_id,
            request: state.request.clone(),
            trace_id: state.trace_id.clone(),
            cleaned_prompt: state.cleaned_prompt.clone(),
            keywords: state.keywords.iter().cloned().collect(),
            topics: state.topics.clone(),
            methodologies: state.methodologies.clone(),
            categories: state.categories.clone(),
            amt_container_id: state.amt_container_id,
            blueprint_id: state.blueprint_id,
            blueprint_steps: state.blueprint_steps.clone(),
            modality_graphs: state.modality_graphs.clone(),
            file_graphs: state.file_graphs.clone(),
            chunk_graph_ids: state.chunk_graph_ids.clone(),
            applicable_tools: state.applicable_tools.clone(),
            tool_manifest: state.tool_manifest.clone(),
            missing_capabilities: state.missing_capabilities.clone(),
            walk_expansion: state.walk_expansion.clone(),
            set_aside_branches: state.set_aside_branches.clone(),
            restored_branches: state.restored_branches.clone(),
            attached_file_contents: state.attached_file_contents.clone(),
            tokens_used_so_far: state.tokens_used_so_far,
            completed_steps: state
                .step_results
                .iter()
                .map(|r| CheckpointStep {
                    step_index: r.step_index,
                    pipeline_id: r.pipeline_id,
                    output: r.output.clone(),
                    tokens_used: r.tokens_used,
                })
                .collect(),
            paused_at_step: paused.map(|(i, _)| i),
            pause_error: paused.map(|(_, e)| e.to_string()),
            before_steps: !state.steps_begun,
            saved_at_ms: now_ms(),
        };
        let path = self.checkpoint_path(task_id);
        match serde_json::to_vec_pretty(&cp) {
            // write-then-rename (inside durable_write::replace) so a crash never leaves a half-written checkpoint
            Ok(bytes) => crate::durable_write::replace(path, bytes),
            Err(e) => tracing::error!(task_id, error = %e, "run checkpoint serialize FAILED"),
        }
    }

    pub(crate) fn load_checkpoint(&self, task_id: u64) -> Result<RunCheckpoint, String> {
        let path = self.checkpoint_path(task_id);
        let raw = crate::durable_write::read_to_string(&path)
            .map_err(|e| format!("no run checkpoint for task {task_id} ({}): {e}", path.display()))?;
        serde_json::from_str(&raw).map_err(|e| format!("run checkpoint for task {task_id} is unreadable: {e}"))
    }

    /// A step failed: write the checkpoint at that step, PAUSE the task, and return the
    /// error the walk reports. The walk stops here — it does not continue past a failure.
    pub(crate) async fn pause_on_step_error(
        &self,
        state: &OrchestrationState,
        step_index: u32,
        error: &str,
    ) -> String {
        self.write_checkpoint(state, Some((step_index, error)));
        match state.task_id {
            Some(task_id) => {
                let paused = self
                    .task_manager
                    .read()
                    .await
                    .pause_for_error(task_id, step_index, error)
                    .await;
                tracing::warn!(task_id, step_index, paused, error, "step failed — task PAUSED (resume from the Tasks tab / POST /task/resume_run)");
                format!(
                    "PAUSED: task {task_id} paused at step {step_index}: {error}. It was not continued. Resume it from exactly this step from the Tasks tab, the project tab, or the meta chat (POST /task/resume_run)."
                )
            }
            None => format!("step {step_index} failed before a task record existed: {error}"),
        }
    }

    /// Failures that are DECISIONS (a jurisdiction block, a declined gate, a
    /// clarification request, an awaiting/pause marker already in place) are not "failed runs" and
    /// must not be turned into a resumable pause.
    ///
    /// A policy or usage-limit HOLD (`AWAITING_OPERATOR:`) IS pausable: nothing was decided yet, and the pause is what lets the walk run once the operator has decided
    /// (adapters.rs, the outbound gate: "the pause/resume machinery retries it"). 2026-12-31: a change made the day before listed it as a decision, which returned such a
    /// walk as a plain failure with no checkpoint, so the request was lost; undone here.
    pub(crate) fn is_pausable_failure(error: &str) -> bool {
        const DECISIONS: [&str; 8] = [
            "blocked by jurisdiction",
            "Consciousness gate declined",
            "held for human review",
            "AWAITING:",
            "PAUSED:",
            "Prompt cannot be empty",
            "declined",
            "clarification",
        ];
        !DECISIONS.iter().any(|d| error.contains(d))
    }

    /// Open the walk's task at INTAKE (2026-12-31, operator: the meta and the consciousness watch the TASKS first, "the window"). The task used to be created at Stage 9,
    /// after the intake review, the consciousness gate and the full jurisdiction gate, so for the whole planning phase (hours, live) no window showed the walk, a wait at a gate
    /// had no task to park and a block had no task to fail. A resumed walk keeps the task it has. When the record cannot be made the walk goes on and Stage 9 asks again.
    pub(crate) async fn open_walk_task(&self, state: &mut OrchestrationState) {
        if state.task_id.is_some() {
            return;
        }
        let inputs = HashMap::from([("prompt".to_string(), serde_json::json!(state.request.prompt))]);
        let tm = self.task_manager.read().await;
        let created = tm
            .enqueue_task(
                None,
                inputs,
                state.request.user_id,
                state.request.device_id,
                state.request.workspace_id,
                state.request.project_id,
                TaskPriority::Normal,
            )
            .await;
        match created {
            Ok(task_id) => {
                state.task_id = Some(task_id);
                tm.begin_walk(task_id).await;
                // participants (src/walk_feed.rs): the walk is resolvable by task id for its whole life
                if let Some(t) = crate::trace::current_trace() {
                    crate::walk_feed::bind_task(&t.trace_id, task_id);
                }
            }
            Err(e) => tracing::error!(error = %e, "the walk's task could not be opened at intake; it is asked for again at Stage 9"),
        }
    }

    /// How a walk that ended BEFORE its first step settles its task (2026-12-31). A failure or an operator hold: paused, resumable from the start. A decision (a jurisdiction
    /// block, a declined gate, an empty prompt): the task FAILS with the reason, which is the ripple the meta hears. A question back to the user: paused with the questions.
    /// A task the operator cancelled stays cancelled. Returns the walk's result.
    pub(crate) async fn settle_before_steps(&self, state: &mut OrchestrationState, result: Result<(), String>) -> Result<(), String> {
        if state.steps_begun {
            return result;
        }
        if let Some(t) = state.task_id {
            if self.task_manager.read().await.is_cancelled(t).await {
                return result;
            }
        }
        match result {
            Err(e) if Self::is_pausable_failure(&e) => Err(self.pause_pre_task(state, &e).await),
            // a pause or an awaiting marker already says what the task is
            Err(e) if e.contains("PAUSED:") || e.contains("AWAITING:") => Err(e),
            Err(e) => {
                if let Some(t) = state.task_id {
                    let _ = self.task_manager.read().await.fail_task(t, e.clone()).await;
                }
                Err(e)
            }
            Ok(()) if state.needs_clarification => {
                let asked = format!("needs an answer from the user: {}", state.clarification_points.join(" | "));
                let _ = self.pause_pre_task(state, &asked).await;
                Ok(())
            }
            Ok(()) => Ok(()),
        }
    }

    /// FAILURE DOCTRINE for failures before the first step (stages 0-8: the model chain exhausted, a store error, an operator hold, ...): the walk's task is paused with the
    /// error and checkpointed with the original request; resuming it re-runs the walk from the start under the SAME task (nothing is lost: the prompt, scope and model config
    /// are the checkpoint). Returns the walk's error text.
    pub(crate) async fn pause_pre_task(&self, state: &mut OrchestrationState, error: &str) -> String {
        self.open_walk_task(state).await; // only when intake could not open it
        let Some(task_id) = state.task_id else {
            return error.to_string(); // cannot record a task: report the plain failure
        };
        self.write_checkpoint(state, Some((0, error)));
        self.task_manager.read().await.pause_for_error(task_id, 0, error).await;
        tracing::warn!(task_id, error, "walk stopped before its first step — task PAUSED (resume re-runs the walk from the start)");
        format!(
            "PAUSED: task {task_id} paused at step 0: {error}. The run failed before any step executed; nothing was continued. Resume it (Tasks tab / project tab / meta chat / POST /task/resume_run) to re-run from the start."
        )
    }

    /// Resume a failure-paused task from the step it stopped at. Completed steps are
    /// restored from the checkpoint and not re-run.
    pub async fn resume_run(&self, task_id: u64) -> OrchestrationResponse {
        let ctx = crate::trace::child_or_root("resume_run", "resume-run");
        crate::trace::with_trace(ctx.clone(), self.resume_run_traced(task_id, ctx.trace_id.clone())).await
    }

    async fn resume_run_traced(&self, task_id: u64, trace_id: String) -> OrchestrationResponse {
        let cp = match self.load_checkpoint(task_id) {
            Ok(cp) => cp,
            Err(e) => {
                return OrchestrationResponse {
                    success: false,
                    response: None,
                    task_id: Some(task_id),
                    blueprint_id: None,
                    stages_completed: Vec::new(),
                    consciousness_gate: None,
                    jurisdiction_gate: None,
                    error: Some(e),
                    total_tokens_used: None,
                    execution_time_ms: 0,
                    methodologies_used: Vec::new(),
                    categories_created: 0,
                    blueprints_created: 0,
                    clarification_points: Vec::new(),
                    needs_clarification: false,
                    amt_summary: None,
                    model_used: None,
                    thinking_log: Vec::new(),
                    trace_id: Some(trace_id),
                };
            }
        };

        if cp.blueprint_steps.is_empty() || cp.before_steps {
            // Paused before the step loop began: resume = re-run the saved request from the start, under the SAME task, through every gate (2026-12-31: it used to make a
            // second task, and a pause that already held a drafted plan went straight to step execution with no simulation and no gate).
            let resumable = {
                let tm = self.task_manager.read().await;
                tm.resume_paused(task_id).await || tm.get_task(task_id).await.map(|t| t.status == "running").unwrap_or(false)
            };
            if !resumable {
                let mut state = self.init_state(cp.request.clone(), trace_id).await;
                state.task_id = Some(task_id);
                return self.build_error_response(&mut state, format!("task {task_id} is not paused — nothing to resume"));
            }
            tracing::info!(task_id, "resuming a walk that stopped before its first step: re-running the saved request from the start");
            crate::walk_feed::alias_resumed(&trace_id, task_id);
            let origin = crate::keyword_program::Origin::for_request("resume_run", cp.request.workspace_id, cp.request.project_id, &cp.request.prompt);
            return crate::keyword_program::with_origin(origin, self.orchestrate_traced(cp.request.clone(), trace_id, Some(task_id))).await;
        }
        // participants (src/walk_feed.rs): a resumed run has a NEW trace id — alias it to the walk the task belongs to so the
        // agents following the walk keep seeing it (no-op for a task that is not a recorded walk)
        crate::walk_feed::alias_resumed(&trace_id, cp.task_id);
        let mut state = self.init_state(cp.request.clone(), trace_id).await;
        state.task_id = Some(cp.task_id);
        state.steps_begun = true; // this pause happened inside the step loop
        state.cleaned_prompt = cp.cleaned_prompt.clone();
        state.keywords = cp.keywords.iter().cloned().collect();
        state.topics = cp.topics.clone();
        state.methodologies = cp.methodologies.clone();
        state.categories = cp.categories.clone();
        state.amt_container_id = cp.amt_container_id;
        state.blueprint_id = cp.blueprint_id;
        state.blueprint_steps = cp.blueprint_steps.clone();
        state.modality_graphs = cp.modality_graphs.clone();
        state.file_graphs = cp.file_graphs.clone();
        state.chunk_graph_ids = cp.chunk_graph_ids.clone();
        state.applicable_tools = cp.applicable_tools.clone();
        state.tool_manifest = cp.tool_manifest.clone();
        state.missing_capabilities = cp.missing_capabilities.clone();
        state.walk_expansion = cp.walk_expansion.clone();
        // 2026-12-18 (master prompt 0.13 C): the branches set aside from the plan and the keys that stop them being nominated again travel in the checkpoint. A checkpoint
        // older than that has none, and the list is then rebuilt from the AMT root's own metadata (nothing is deleted from a plan).
        state.set_aside_branches = cp.set_aside_branches.clone();
        state.restored_branches = cp.restored_branches.clone();
        let rebuilt = self.restore_set_aside_from_amt_root(&mut state).await;
        if rebuilt > 0 {
            tracing::info!(task_id, rebuilt, "resumed walk: set-aside AMT branches rebuilt from the AMT root's metadata");
        }
        state.attached_file_contents = cp.attached_file_contents.clone();
        state.tokens_used_so_far = cp.tokens_used_so_far;
        for st in &cp.completed_steps {
            // a provider step's handles (browser `session`) are rebuilt so a resumed run can continue with them
            if let (Some(pv), Some(h)) = (st.output.get("provider").and_then(|p| p.as_str()), st.output.get("provider_state").and_then(|h| h.as_object())) {
                if !h.is_empty() {
                    state.provider_session.entry(pv.to_string()).or_default().extend(h.clone());
                }
            }
            let text = self.extract_output_text(&st.output);
            state
                .step_outputs
                .insert(st.step_index, serde_json::json!({ "output": text }));
            state.step_results.push(StepResult {
                step_index: st.step_index,
                pipeline_id: st.pipeline_id,
                output: st.output.clone(),
                tokens_used: st.tokens_used,
                iterations: 0,
                sub_step_results: Vec::new(),
                compliance_check: None,
            });
        }

        // Either we flip paused -> running here (direct callers), or the HTTP route already
        // did (so the UI never sees a stale "paused"); anything else is not resumable.
        let resumed = {
            let tm = self.task_manager.read().await;
            tm.resume_paused(task_id).await
                || tm.get_task(task_id).await.map(|t| t.status == "running").unwrap_or(false)
        };
        if !resumed {
            // Not failure-paused (already running, finished, cancelled…): refuse rather than
            // run a second copy of the same task.
            return self.build_error_response(
                &mut state,
                format!("task {task_id} is not paused for a step failure — nothing to resume"),
            );
        }
        tracing::info!(
            task_id,
            from_step = ?cp.paused_at_step,
            completed = cp.completed_steps.len(),
            "resuming failure-paused task from its checkpoint"
        );

        // FAILURE-AWARE RE-SIMULATION (operator 2026-11-17: "if a step failed we go back to simulation, take into account what failed, and continue where it
        // left off if nothing prior is needed — or redo what is"): before the paused run continues, ONE zero-shot call (`resume_resimulation`, registry §35)
        // sees the plan, every completed step's output, the failed step and its error, and decides: continue / redo from an earlier step / adjust the
        // remaining steps. The failure is always carried into the retried step's context. A failed call re-pauses the task (no skip).
        if let (Some(failed), Some(err)) = (cp.paused_at_step, cp.pause_error.clone()) {
            if let Err(e) = self.resimulate_after_failure(&mut state, failed, &err).await {
                let _ = self.pause_on_step_error(&state, failed, &format!("resume re-simulation failed: {e}")).await;
                return self.build_error_response(&mut state, format!("resume re-simulation failed: {e} — the task stays paused; resume it again"));
            }
        }

        // 2026-12-31: the plan is judged AGAIN before it continues. The re-simulation above may have rewritten steps and their arguments, and the law or the project's scopes may
        // have changed while the task was paused. (An unchanged plan already allowed today is answered from the saved verdict, with no new call.)
        let result = match self.stage_jurisdiction_full_gate(&mut state).await {
            Ok(()) => self.execute_resumed_stages(&mut state).await,
            Err(e) => {
                let _ = self.task_manager.read().await.fail_task(task_id, e.clone()).await;
                Err(e)
            }
        };
        let response = match result {
            Ok(_) => self.build_success_response(&state),
            Err(e) => self.build_error_response(&mut state, e),
        };
        let _ = self.persist_chat_turn(&state, &response).await;
        response
    }
}


impl PromptOrchestrator {
    /// One zero-shot judgment (`resume_resimulation`) on how to continue a failure-paused run. Applies its answer within hard bounds:
    /// `redo_from_step` must be a COMPLETED step at or before the failed one (its output and every later output are dropped, so those steps run again);
    /// `adjustments` may change only the `description` and `args` of steps that have no output (never the pipeline/provider/tool); the failure note is
    /// appended to the failed step's description whatever the answer is.
    pub(crate) async fn resimulate_after_failure(&self, state: &mut OrchestrationState, failed_step: u32, error: &str) -> Result<(), String> {
        let steps: Vec<String> = state
            .blueprint_steps
            .iter()
            .map(|st| {
                let done = if state.step_outputs.contains_key(&st.step_index) { "DONE" } else if st.step_index == failed_step { "FAILED" } else { "pending" };
                format!(
                    "step {} [{}] {} — {} (depends on {:?}{})",
                    st.step_index,
                    done,
                    st.action,
                    st.description,
                    st.depends_on,
                    st.provider.as_ref().map(|p| format!(", provider {p}")).unwrap_or_default()
                )
            })
            .collect();
        let outputs: Vec<String> = state
            .blueprint_steps
            .iter()
            .filter_map(|st| state.step_outputs.get(&st.step_index).map(|o| format!("--- output of step {} ---\n{}", st.step_index, o["output"].as_str().map(String::from).unwrap_or_else(|| o.to_string()))))
            .collect();
        let prompt = format!(
            "{now}\n\nA walk paused because a step failed. Decide how it should CONTINUE, taking into account exactly what failed.\n\nREQUEST:\n{request}\n\nTHE PLAN:\n{steps}\n\nOUTPUTS OF THE COMPLETED STEPS:\n{outputs}\n\nTHE FAILURE (step {failed}):\n{error}\n\nQUESTION: What should happen next? Choose ONE action: \"continue\" (re-run the failed step as it is, with the failure now known, and carry on — nothing before it needs redoing), \"redo_from\" (a completed step at or before the failure produced something wrong or missing that the failed step depended on: name its step index, and it and everything after it will run again), or \"adjust\" (the remaining steps need a changed description or arguments: list them). Be conservative: prefer \"continue\" unless the failure shows an earlier step's output was unusable.\n\nReturn ONLY valid JSON: {{\"action\": \"continue|redo_from|adjust\", \"redo_from_step\": null, \"adjustments\": [{{\"step_index\": 0, \"description\": \"...\", \"args\": null}}], \"reason\": \"one sentence\"}}",
            now = crate::orchestrator::run_spans::now_line(),
            request = state.request.prompt,
            steps = steps.join("\n"),
            outputs = if outputs.is_empty() { "(none)".to_string() } else { outputs.join("\n\n") },
            failed = failed_step,
            error = error,
        );
        let input = serde_json::json!({ "prompt": prompt, "max_tokens": 600, "temperature": 0.2, "system_prompt": "Decide how a paused plan continues. Return only valid JSON." });
        let result = self.metered_execute_resilient(state, input, "resume_resimulation").await.map_err(|e| format!("the re-simulation call failed: {e}"))?;
        let text = self.extract_output_text(&result);
        let parsed: serde_json::Value = serde_json::from_str(Self::extract_json_object_shared(&text).trim()).map_err(|e| format!("the re-simulation answer was not valid JSON: {e}"))?;
        let action = parsed.get("action").and_then(|a| a.as_str()).unwrap_or("continue").to_lowercase();
        let reason = parsed.get("reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
        let mut applied = serde_json::json!({ "action": action, "reason": reason });
        if action == "redo_from" {
            if let Some(n) = parsed.get("redo_from_step").and_then(|n| n.as_u64()).map(|n| n as u32) {
                let valid = n <= failed_step && state.blueprint_steps.iter().any(|st| st.step_index == n) && state.step_outputs.contains_key(&n);
                if valid {
                    let drop: Vec<u32> = state.blueprint_steps.iter().map(|st| st.step_index).filter(|i| *i >= n).collect();
                    for i in &drop {
                        state.step_outputs.remove(i);
                    }
                    state.step_results.retain(|r| r.step_index < n);
                    state.provider_session.clear(); // a re-run opens its own handles
                    applied["redo_from_step"] = serde_json::json!(n);
                } else {
                    applied["ignored"] = serde_json::json!(format!("redo_from_step {n} is not a completed step at or before the failed step"));
                }
            }
        }
        if action == "adjust" {
            let mut changed: Vec<u32> = Vec::new();
            for a in parsed.get("adjustments").and_then(|a| a.as_array()).cloned().unwrap_or_default() {
                let Some(i) = a.get("step_index").and_then(|i| i.as_u64()).map(|i| i as u32) else { continue };
                if state.step_outputs.contains_key(&i) {
                    continue; // a completed step is not rewritten
                }
                if let Some(st) = state.blueprint_steps.iter_mut().find(|st| st.step_index == i) {
                    if let Some(d) = a.get("description").and_then(|d| d.as_str()).filter(|d| !d.trim().is_empty()) {
                        st.description = d.to_string();
                    }
                    if let Some(args) = a.get("args").filter(|v| v.is_object()) {
                        st.args = args.clone();
                    }
                    changed.push(i);
                }
            }
            applied["adjusted_steps"] = serde_json::json!(changed);
        }
        // the failure is ALWAYS carried into the retried step
        if let Some(st) = state.blueprint_steps.iter_mut().find(|st| st.step_index == failed_step) {
            if !st.description.contains("[RETRY NOTE") {
                st.description = format!("{}\n[RETRY NOTE: the previous attempt of this step failed: {error}. Account for this; do not repeat the same failing action.]", st.description);
            }
        }
        super::amt::record_intent_event(state, "resume_resimulated", applied.clone());
        tracing::info!(failed_step, applied = %applied, "resume: failure-aware re-simulation applied");
        Ok(())
    }
}

impl PromptOrchestrator {
    /// 2026-12-18 (master prompt 0.13 C). A checkpoint written before set-aside branches were stored carries none. They are never deleted: the AMT root's own
    /// metadata holds each one whole (`amt.rs`, `set_aside_branches`). This rebuilds the walk's list from it, so the planner is shown what was set aside and a
    /// branch discovered again is restored with its details. Returns how many were rebuilt; 0 when there is nothing to rebuild.
    pub(crate) async fn restore_set_aside_from_amt_root(&self, state: &mut OrchestrationState) -> usize {
        if !state.set_aside_branches.is_empty() {
            return 0;
        }
        let Some(container_id) = state.amt_container_id else { return 0 };
        let Ok(Some(container)) = self.store.get_container(container_id).await else { return 0 };
        let Some(path) = container["local_state"]["storage"]["object_store_path"].as_str().filter(|p| !p.is_empty()) else { return 0 };
        let base = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| self.data_dir.clone());
        let Ok(text) = tokio::fs::read_to_string(std::path::Path::new(&base).join(path)).await else { return 0 };
        let Ok(root) = serde_json::from_str::<AMTNode>(&text) else { return 0 };
        let rebuilt = set_aside_from_root_metadata(root.metadata.get("set_aside_branches").map(String::as_str));
        let n = rebuilt.len();
        state.set_aside_branches = rebuilt;
        n
    }
}

/// The AMT root's `set_aside_branches` metadata (a JSON array `amt.rs` writes when the tree is built) back into whole captures with their details. Each entry states
/// the branch, its intent, its sentences, chunks and methodology ids, and every detail it owns.
pub(crate) fn set_aside_from_root_metadata(raw: Option<&str>) -> Vec<(BranchCapture, Vec<DetailCapture>)> {
    let Some(raw) = raw else { return Vec::new() };
    let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(raw) else { return Vec::new() };
    let u32s = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).collect::<Vec<u32>>()).unwrap_or_default();
    let strs = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect::<Vec<String>>()).unwrap_or_default();
    entries.into_iter().filter_map(|e| {
        let branch = e["branch"].as_str()?.to_string();
        let intent = e["intent"].as_str().unwrap_or_default().to_string();
        let details = e["details"].as_array().map(|ds| ds.iter().map(|d| DetailCapture {
            content: d["content"].as_str().unwrap_or_default().to_string(),
            detail_type: d["type"].as_str().unwrap_or_default().to_string(),
            parent_branch: branch.clone(),
            parent_intent: intent.clone(),
            source_chunk_indices: u32s(&d["chunks"]),
            source_sentences: Vec::new(),
            node_id: 0,
        }).collect()).unwrap_or_default();
        Some((BranchCapture {
            source_methodology_ids: e["methodology_ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default(),
            source_chunk_indices: u32s(&e["chunks"]),
            source_sentences: strs(&e["sentences"]),
            branch,
            parent_intent: intent,
            node_id: 0,
        }, details))
    }).collect()
}

#[cfg(test)]
mod set_aside_checkpoint_tests {
    use super::*;

    /// The two fields `RunCheckpoint` carries for 0.13 C, declared here exactly as there, apart from the rest of a run (so the round trip needs no walk).
    #[derive(Serialize, Deserialize)]
    struct SetAsideFields {
        #[serde(default)]
        set_aside_branches: Vec<(BranchCapture, Vec<DetailCapture>)>,
        #[serde(default)]
        restored_branches: std::collections::HashSet<(String, String)>,
    }

    fn branch(name: &str) -> BranchCapture {
        BranchCapture { branch: name.into(), parent_intent: "build the gearbox".into(), source_methodology_ids: vec![7, 9], source_chunk_indices: vec![0, 2], source_sentences: vec!["the gearbox needs a casing".into()], node_id: 41 }
    }
    fn detail(content: &str, parent: &str) -> DetailCapture {
        DetailCapture { content: content.into(), detail_type: "constraint".into(), parent_branch: parent.into(), parent_intent: "build the gearbox".into(), source_chunk_indices: vec![2], source_sentences: vec![], node_id: 42 }
    }

    // 2026-12-31: a policy or usage-limit hold pauses the walk (resumable once the operator decided); a decision does not
    #[test]
    fn an_operator_hold_pauses_the_walk_and_a_decision_does_not() {
        for held in ["AWAITING_OPERATOR: personal data (email) bound for region 'x'", "stage failed: AWAITING_OPERATOR: usage limit reached", "HTTP 429: rate limited"] {
            assert!(PromptOrchestrator::is_pausable_failure(held), "{held}");
        }
        for decided in ["Request blocked by jurisdiction gate: ...", "Consciousness gate declined: no", "AWAITING:aw-1 cancelled", "PAUSED: task 3 paused at step 0: x", "Prompt cannot be empty"] {
            assert!(!PromptOrchestrator::is_pausable_failure(decided), "{decided}");
        }
    }

    #[test]
    fn a_checkpoint_written_before_set_asides_existed_loads_with_none() {
        let f: SetAsideFields = serde_json::from_str("{}").unwrap();
        assert!(f.set_aside_branches.is_empty());
        assert!(f.restored_branches.is_empty());
    }

    /// pause → resume: the set-aside branches come back whole, each with its own details, and so do the keys that stop them being nominated again
    #[test]
    fn set_aside_branches_survive_a_checkpoint_whole_with_their_details() {
        let before = SetAsideFields {
            set_aside_branches: vec![(branch("casing"), vec![detail("must be aluminium", "casing"), detail("must clear the shaft", "casing")]), (branch("gasket"), vec![])],
            restored_branches: [("gasket".to_string(), "build the gearbox".to_string())].into_iter().collect(),
        };
        let after: SetAsideFields = serde_json::from_str(&serde_json::to_string(&before).unwrap()).unwrap();
        assert_eq!(after.set_aside_branches.len(), 2);
        assert_eq!(after.set_aside_branches[0].0.branch, "casing");
        assert_eq!(after.set_aside_branches[0].0.source_methodology_ids, vec![7, 9]);
        let mut contents: Vec<&str> = after.set_aside_branches[0].1.iter().map(|d| d.content.as_str()).collect();
        contents.sort();
        assert_eq!(contents, vec!["must be aluminium", "must clear the shaft"]);
        assert!(after.restored_branches.contains(&("gasket".to_string(), "build the gearbox".to_string())));
    }

    /// resume of a walk whose checkpoint predates the fields: the list is rebuilt from what the AMT root states
    #[test]
    fn an_older_checkpoint_is_rebuilt_from_the_amt_root_metadata() {
        let archived = serde_json::json!([{ "branch": "casing", "intent": "build the gearbox", "sentences": ["the gearbox needs a casing"], "chunks": [0, 2], "methodology_ids": [7], "details": [{ "type": "constraint", "content": "must be aluminium", "chunks": [2] }] }]).to_string();
        let rebuilt = set_aside_from_root_metadata(Some(&archived));
        assert_eq!(rebuilt.len(), 1);
        assert_eq!(rebuilt[0].0.branch, "casing");
        assert_eq!(rebuilt[0].0.parent_intent, "build the gearbox");
        assert_eq!(rebuilt[0].0.source_chunk_indices, vec![0, 2]);
        assert_eq!(rebuilt[0].1.len(), 1);
        assert_eq!(rebuilt[0].1[0].content, "must be aluminium");
        assert_eq!(rebuilt[0].1[0].parent_branch, "casing");
        assert!(set_aside_from_root_metadata(None).is_empty());
        assert!(set_aside_from_root_metadata(Some("not json")).is_empty());
    }

    /// rediscover: a set-aside branch that is active again comes back with its details and is never nominated again; one that is not stays set aside, whole
    #[test]
    fn a_rediscovered_set_aside_branch_is_restored_with_its_details() {
        let mut set_aside = vec![(branch("casing"), vec![detail("must be aluminium", "casing")]), (branch("gasket"), vec![detail("must seal", "gasket")])];
        let mut restored = std::collections::HashSet::new();
        let mut details = Vec::new();
        let back = PromptOrchestrator::restore_set_asides_into(&[branch("casing")], &mut set_aside, &mut restored, &mut details);
        assert_eq!(back.iter().map(|b| b.branch.as_str()).collect::<Vec<_>>(), vec!["casing"]);
        assert_eq!(set_aside.len(), 1);
        assert_eq!(set_aside[0].0.branch, "gasket");
        assert_eq!(set_aside[0].1.len(), 1, "what stays set aside keeps its details");
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].content, "must be aluminium");
        assert_eq!(restored.len(), 1);
    }
}
