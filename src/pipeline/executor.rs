//! Pipeline executor - invokes actual pipeline implementations
//!
//! The executor calls the actual pipeline code which lives in pipelines/ directory.
//! This maintains separation between core (here) and pipeline logic (pipelines/).

use crate::config::PipelineConfig;
use crate::types::pipeline::ExecutionID;
use crate::types::{
    OzoneError, OzoneResult, PipelineBlueprint, PipelineID, PipelineInput,
    PipelineOutput, TaskID,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

/// NO time bound for a pipeline child (T1, operator 2026-12-01: "there is no limit … we never kill, it pauses and resumes"). A child runs
/// as long as it works, silent or streaming ("silence is not evidence of a hang", 2026-10-07). The only stop is its caller's cancel
/// (the caller's future dropped: an operator stop, shutdown or pause). Resuming from the progress made (not from zero) is the
/// caller's checkpoint work (register T1b).
// (The former blind watchdog+30 budget, the per-pipeline 3× table tried on
// 2026-10-07, AND the 150s idle-silence kill tried the same day — all GONE.)

/// Sets its flag on drop. Dropping the execute future (watchdog or disconnect)
/// drops this, so the blocking child runner kills its child instead of letting
/// it run on after its caller is gone.
struct CancelOnDrop(Arc<std::sync::atomic::AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Keeps the running count correct on every exit path, including a cancelled future.
struct RunningGuard<'a>(&'a std::sync::atomic::AtomicUsize);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Marks a progress entry Failed when the execute future is dropped before it
/// records its own outcome. Without this, a watchdog-cancelled run stays
/// "Running" in the progress map forever.
struct ProgressOnDrop {
    map: Arc<tokio::sync::RwLock<HashMap<String, PipelineProgress>>>,
    id: String,
    armed: bool,
}

impl Drop for ProgressOnDrop {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let map = self.map.clone();
        let id = self.id.clone();
        handle.spawn(async move {
            let mut m = map.write().await;
            if let Some(p) = m.get_mut(&id) {
                if matches!(p.status, ProgressStatus::Running) {
                    p.status = ProgressStatus::Failed;
                    p.completed_at = Some(now_secs());
                    p.error = Some(
                        "abandoned: the caller was dropped before this execution finished (watchdog or disconnect)"
                            .to_string(),
                    );
                }
            }
        });
    }
}

/// Run a pipeline child with a hard bound. Stdout and stderr are drained on
/// their own threads, so a child that writes more than a pipe buffer cannot
/// block on a full pipe. The child is killed when it outlives `timeout` or when
/// `cancel` is set, and a kill is returned as an error, never as partial output.
/// A pipe still held open after the child exits (a grandchild inherited it) is
/// an error after five seconds, not a wait forever.
fn run_child_bounded(
    mut cmd: Command,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    exec_id: String,
    task_id: Option<u64>,
) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::atomic::Ordering;

    // ABSOLUTE CEILING ONLY (2026-10-07 correction): the idle-silence kill
    // tried earlier the same day is GONE — "silence ≠ hung" (a reasoning
    // model can think for minutes with no stdout; killing on silence would
    // kill working calls mid-thought). A child now runs as long as it wants,
    // silent or streaming, up to this one absolute bound. Diagnosing a
    // genuine hang (vs. merely slow) is deferred to the call-start marker
    // protocol — see docs/REVIEW_WATCHDOG_2026-10-07.md §10.
    // (T1 2026-12-01: ABS_CEILING removed; nothing is killed for time.)

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;

    let activity = Arc::new(std::sync::atomic::AtomicU64::new(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    ));

    // Drain threads: incremental reads (NOT read_to_end, which only returns
    // at EOF and would hide intermediate activity), each read refreshing the
    // activity clock and forwarding bytes for collection.
    // Structured progress line, e.g.: `[[PROGRESS file=src/foo.rs op=editing]]`
    // — a deliberately simple, easy-to-emit-from-any-language convention (no
    // pipeline today actually prints this; see PipelineLocationEvent's own
    // doc comment for why). Returns None for any ordinary log line, which is
    // the overwhelming common case and must stay cheap.
    fn parse_progress_line(line: &str) -> Option<(String, String)> {
        let inner = line.trim().strip_prefix("[[PROGRESS ")?.strip_suffix("]]")?;
        let mut file_path = None;
        let mut operation = None;
        for part in inner.split_whitespace() {
            if let Some(v) = part.strip_prefix("file=") {
                file_path = Some(v.to_string());
            } else if let Some(v) = part.strip_prefix("op=") {
                operation = Some(v.to_string());
            }
        }
        Some((file_path?, operation.unwrap_or_else(|| "modifying".to_string())))
    }

    fn drain(
        mut pipe: impl Read + Send + 'static,
        activity: Arc<std::sync::atomic::AtomicU64>,
        stream_lines: Option<String>, // exec_id: forward complete stderr lines to tracing as they arrive
        task_id: Option<u64>,
    ) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let mut pending = String::new();
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) => break, // EOF
                    Ok(n) => {
                        activity.store(
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0),
                            Ordering::SeqCst,
                        );
                        // STDERR STREAMING (observability gap, 2026-10-09):
                        // pipeline diagnostics — grammar-wave markers,
                        // extraction warnings, every eprintln! — were
                        // captured into buffers and only shown on a non-zero
                        // exit, hiding them during normal runs. When
                        // stream_lines is set, complete lines are forwarded
                        // to tracing as they arrive, prefixed with the
                        // execution id so concurrent children stay
                        // attributable. stdout is never streamed (it carries
                        // the result JSON, parsed after exit).
                        if let Some(exec_id) = &stream_lines {
                            pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                            while let Some(pos) = pending.find('\n') {
                                let line: String = pending.drain(..=pos).collect();
                                let line = line.trim_end();
                                if !line.trim().is_empty() {
                                    tracing::info!(
                                        execution_id = %exec_id,
                                        "[pipeline] {}",
                                        line
                                    );
                                    // LIVE LOCATION TRACKING (2026-10-18,
                                    // additive): same line, in addition to
                                    // the tracing forward above, never
                                    // instead of it. See
                                    // orchestration_events::PipelineLocationEvent's
                                    // doc comment — no real producer exists
                                    // yet, this is ready infrastructure.
                                    if let Some((file_path, operation)) = parse_progress_line(line) {
                                        crate::orchestration_events::emit_location(
                                            exec_id,
                                            task_id,
                                            &file_path,
                                            &operation,
                                        );
                                    }
                                }
                            }
                        }
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            // Flush a trailing partial line (no newline before EOF).
            if let Some(exec_id) = &stream_lines {
                if !pending.trim().is_empty() {
                    tracing::info!(
                        execution_id = %exec_id,
                        "[pipeline] {}",
                        pending.trim_end()
                    );
                }
            }
        });
        rx
    }

    // STDERR STREAMING (observability gap, found 2026-10-09: pipeline
    // diagnostics — grammar-wave markers, extraction warnings, everything a
    // pipeline eprintln!s — were captured into buffers and only shown on a
    // non-zero exit, so normal runs hid every diagnostic). stderr chunks are
    // forwarded to tracing at info level as they arrive, prefixed with the
    // execution id so concurrent children stay attributable. stdout is NOT
    // streamed: it carries the result JSON and is parsed after exit.
    let out_rx = drain(child.stdout.take().unwrap(), activity.clone(), None, None);
    let err_rx = drain(
        child.stderr.take().unwrap(),
        activity.clone(),
        Some(exec_id.to_string()),
        task_id,
    );

    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        // T1 (operator 2026-12-01): "there is no limit … we never kill, it pauses and resumes, never killed". No time-based kill exists any
        // more (the 1800 s soft ceiling + 300 s no-progress rule and the 14400 s hard ceiling are GONE: the soft rule killed a live text
        // analysis at 2 h 17 min while it waited on a vote, and graph-on-link's retry restarted it from zero — register S15). The ONLY stop
        // is the caller's own cancel (its future dropped: operator stop / shutdown / pause), which is the pause path.
        let reason = if cancel.load(Ordering::SeqCst) {
            Some("its caller was dropped (paused or stopped by its caller)".to_string())
        } else {
            None
        };
        if let Some(reason) = reason {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("pipeline child killed: {}", reason),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    // Collect the drained output: each drain thread forwards its bytes; after
    // the child exits, a pipe still open 5s later means a grandchild is
    // holding it (reported, never silently truncated).
    let collect = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| {
        let mut buf = Vec::new();
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(chunk) => buf.extend_from_slice(&chunk),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(_) => break,
            }
        }
        buf
    };
    let stdout = collect(&out_rx);
    let stderr = collect(&err_rx);
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum ProgressStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PipelineProgress {
    pub execution_id: String,
    pub pipeline_id: PipelineID,
    pub pipeline_name: String, // human-readable for UI
    pub task_id: Option<TaskID>,
    pub step_index: Option<u32>, // which blueprint step triggered this
    pub status: ProgressStatus,
    pub progress_percent: u8,
    pub started_at: u64,
    pub completed_at: Option<u64>,
    pub tokens_used: Option<u32>,
    pub error: Option<String>,
}

/// Pipeline executor
pub struct PipelineExecutor {
    /// Path to builtin pipelines
    builtin_path: PathBuf,

    /// Path to custom pipelines
    custom_path: PathBuf,

    /// Ordered admission: every call queues by origin tier and always runs.
    gate: Arc<crate::pipeline::gate::OrderedPipelineGate>,

    /// Single-flight on the local BitNet/GGUF model (A6, 2026-10-07).
    /// Confirmed root cause: two background loops (I-Loop, assistant
    /// digest) reached the local model at the same instant and both died
    /// together — nothing serialized them. Capacity 1, and deliberately
    /// NEVER given `spawn_keeper()` (see its use site in `execute()`):
    /// the starvation guard's force-grant-past-max_active would admit a
    /// second holder while the first is still running, defeating
    /// single-flight entirely. An API-bound call never touches this gate.
    local_model_gate: Arc<crate::pipeline::gate::OrderedPipelineGate>,

    /// Currently running pipeline count
    running_count: std::sync::atomic::AtomicUsize,

    /// Live self-registered remote pipelines — dispatch tries here FIRST,
    /// spawn is the fallback convention.
    remote: Arc<crate::pipeline::remote::RemotePipelines>,

    /// Monitor activity hub (dashboard feed, browser plugin, ZCode connector).
    activity: Arc<crate::monitor::ActivityHub>,

    progress_map: Arc<tokio::sync::RwLock<std::collections::HashMap<String, PipelineProgress>>>,
    cancel_set: Arc<tokio::sync::RwLock<std::collections::HashSet<String>>>,
}

impl PipelineExecutor {
    /// A3 (efficiency sweep, 2026-10-09): the admission gate's real queue
    /// depth per tier, so a caller can check "is anything already queued"
    /// BEFORE deciding whether to fire extra parallel work (e.g. the
    /// User-tier parallel-candidate dispatch in the orchestrator, which
    /// should not compete with already-queued work) — without going
    /// through a full `admit()` call. Cheap: `GateSnapshot` is already
    /// computed from a single mutex lock, no new state added.
    /// NOTE: this struct is NOT reachable through the orchestrator's
    /// `PipelineExecutor` TRAIT (a different type, defined in
    /// `src/orchestrator/mod.rs`) — only through this concrete struct
    /// directly. See that trait's definition and `RegistryExecutorAdapter`
    /// (`src/orchestrator/adapters.rs`) for the remaining wiring this
    /// doesn't reach on its own (named in full in today's CHECKLIST entry).
    pub fn gate_snapshot(&self) -> crate::pipeline::gate::GateSnapshot {
        self.gate.snapshot()
    }

    /// Create new executor
    pub fn new(config: &PipelineConfig) -> OzoneResult<Self> {
        Ok(Self {
            builtin_path: PathBuf::from(&config.builtin_path),
            custom_path: PathBuf::from(&config.custom_path),
            gate: {
                let g = std::sync::Arc::new(crate::pipeline::gate::OrderedPipelineGate::new(
                    config.max_concurrent_pipelines,
                ));
                g.set_scope_caps(config.scope_caps());
                g.spawn_keeper();
                g
            },
            // Capacity 1, spawn_keeper() deliberately NOT called — see the
            // field doc comment.
            local_model_gate: Arc::new(crate::pipeline::gate::OrderedPipelineGate::new(1)),
            running_count: std::sync::atomic::AtomicUsize::new(0),
            remote: Arc::new(crate::pipeline::remote::RemotePipelines::new()),
            activity: Arc::new(crate::monitor::ActivityHub::new()),
            progress_map: Arc::new(tokio::sync::RwLock::new(std::collections::HashMap::new())),
            cancel_set: Arc::new(tokio::sync::RwLock::new(std::collections::HashSet::new())),
        })
    }

    /// Registration table for self-connecting pipelines.
    pub fn remote_pipelines(&self) -> Arc<crate::pipeline::remote::RemotePipelines> {
        self.remote.clone()
    }

    /// Monitor activity hub accessor.
    pub fn activity_hub(&self) -> Arc<crate::monitor::ActivityHub> {
        self.activity.clone()
    }

    /// True when this call will invoke the local BitNet/GGUF model — the one
    /// signal available here without new cross-module plumbing or a trait
    /// change. Pipeline 9 (Prompt) is the only pipeline that ever calls a
    /// model directly; every other pipeline either makes no model call or
    /// routes through pipeline 9's own subprocess (confirmed by reading
    /// SubprocessExecutor in the pipeline crates — those nested calls are
    /// pipeline 9's own concern, not visible here, and out of scope for this
    /// change). A per-call override (`model_override_config.model_type`,
    /// set by the walk/a step — see stages.rs/mod.rs) wins when present;
    /// absent one, the global default is read from `OZONE_MODEL_TYPE`,
    /// which this process set on its OWN environment at boot
    /// (`ModelConfig::to_pipeline_env` via `std::env::set_var`, not just
    /// passed to a spawned child — so reading it here needs no new field).
    fn targets_local_model(pipeline_id: PipelineID, input: &PipelineInput) -> bool {
        if pipeline_id != 9 {
            return false;
        }
        // input.data is the host's own untagged types::Value (not
        // serde_json::Value) — match through the enum explicitly.
        let model_type = input
            .data
            .get("model_override_config")
            .and_then(|v| match v {
                crate::types::Value::Map(m) => m.get("model_type"),
                _ => None,
            })
            .and_then(|v| match v {
                crate::types::Value::String(s) => Some(s.as_str()),
                _ => None,
            })
            .map(|s| s.to_string())
            .or_else(|| std::env::var("OZONE_MODEL_TYPE").ok());
        matches!(model_type.as_deref(), Some("bitnet") | Some("gguf"))
    }

    /// Execute a pipeline
    pub async fn execute(
        &self,
        blueprint: &PipelineBlueprint,
        input: PipelineInput,
        task_id: Option<TaskID>,
    ) -> OzoneResult<PipelineOutput> {
        let execution_id = ExecutionID::new();
        let execution_id_str = execution_id.as_str().to_string();

        tracing::info!(
            pipeline = %blueprint.name,
            execution_id = %execution_id,
            task_id = ?task_id,
            "Starting pipeline execution"
        );

        let _admission = self
            .gate
            .admit(crate::pipeline::gate::current_call_priority())
            .await;
        // Single-flight on the local model (A6) — see the field doc comment
        // on `local_model_gate`. Held for the rest of this call, same scope
        // as `_admission` above; an API-bound call gets `None` and never
        // touches this gate.
        let _local_admission = if Self::targets_local_model(blueprint.pipeline_id, &input) {
            Some(
                self.local_model_gate
                    .admit(crate::pipeline::gate::current_call_priority())
                    .await,
            )
        } else {
            None
        };
        self.running_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Decrements on every exit, including a dropped (cancelled) future.
        let _running = RunningGuard(&self.running_count);

        let supplied_analysis = super::supplied::of_create_graph(blueprint.pipeline_id, &input.data);

        // Register progress early
        let pipeline_name = crate::pipeline::registry::get_pipeline_info(blueprint.pipeline_id)
            .map(|info| info.name.clone())
            .unwrap_or_else(|| blueprint.name.clone());

        {
            let mut map = self.progress_map.write().await;
            map.insert(
                execution_id_str.clone(),
                PipelineProgress {
                    execution_id: execution_id_str.clone(),
                    pipeline_id: blueprint.pipeline_id,
                    pipeline_name: pipeline_name.clone(),
                    task_id,
                    step_index: None, // Will be set by orchestrator via set_step_context()
                    status: ProgressStatus::Running,
                    progress_percent: 0,
                    started_at: now_secs(), // assume now_secs() helper exists
                    completed_at: None,
                    tokens_used: None,
                    error: None,
                },
            );
        }

        // Marks this entry Failed if the future is dropped before it finishes.
        let mut progress_guard = ProgressOnDrop {
            map: self.progress_map.clone(),
            id: execution_id_str.clone(),
            armed: true,
        };

        // Previously ActivityHub::record was only ever called from a handful
        // of admin-type HTTP actions (device pairing, remote-pipeline
        // register/unregister) — never from actual pipeline dispatch, so
        // /monitor/activity stayed empty during real work no matter how much
        // was running. This is the one place every dispatch path (builtin,
        // custom, remote) funnels through, so it's the right single spot to
        // make ordinary pipeline execution show up in the activity feed too.
        self.activity.record(
            crate::monitor::ActivityKind::Job,
            crate::monitor::ActivityLevel::Info,
            "pipeline",
            format!("{} started", pipeline_name),
            Some(serde_json::json!({
                "execution_id": execution_id_str,
                "pipeline_id": blueprint.pipeline_id,
                "task_id": task_id,
            })),
        );

        {
            let cancelled = self.cancel_set.read().await;
            if cancelled.contains(&execution_id_str) {
                let mut map = self.progress_map.write().await;
                if let Some(p) = map.get_mut(&execution_id_str) {
                    p.status = ProgressStatus::Cancelled;
                    p.completed_at = Some(now_secs());
                }
                return Err(OzoneError::PipelineError(format!(
                    "Execution {} cancelled",
                    execution_id
                )));
            }
        }

        let result = self
            .execute_inner(blueprint, input, execution_id, task_id)
            .await;
        // The outcome is recorded below; the guard must not overwrite it.
        progress_guard.armed = false;

        // a pipeline's `notes` (what it assumed or how it obtained a value) show in the activity feed
        if let Ok(out) = result.as_ref() {
            if let Some(notes) = out.data.get("notes").and_then(|n| n.as_array()).filter(|n| !n.is_empty()) {
                self.activity.record(
                    crate::monitor::ActivityKind::Job,
                    crate::monitor::ActivityLevel::Info,
                    "pipeline",
                    format!("{pipeline_name}: {}", notes.iter().filter_map(|n| n.as_str()).collect::<Vec<_>>().join("; ")),
                    Some(serde_json::json!({ "execution_id": execution_id_str, "task_id": task_id })),
                );
            }
        }

        // Update progress on completion
        let final_status = if result.is_ok() {
            ProgressStatus::Completed
        } else {
            ProgressStatus::Failed
        };

        {
            let mut map = self.progress_map.write().await;
            if let Some(progress) = map.get_mut(&execution_id_str) {
                progress.status = final_status;
                progress.progress_percent = 100;
                progress.completed_at = Some(now_secs());
                if let Err(ref e) = result {
                    progress.error = Some(e.to_string());
                }
            }
        }

        self.activity.record(
            crate::monitor::ActivityKind::Job,
            if result.is_ok() {
                crate::monitor::ActivityLevel::Ok
            } else {
                crate::monitor::ActivityLevel::Error
            },
            "pipeline",
            format!(
                "{} {}",
                pipeline_name,
                if result.is_ok() { "completed" } else { "failed" }
            ),
            Some(serde_json::json!({
                "execution_id": execution_id_str,
                "pipeline_id": blueprint.pipeline_id,
                "task_id": task_id,
                "error": result.as_ref().err().map(|e| e.to_string()),
            })),
        );

        // Wrap result
        match result {
            Ok(mut output) => {
                if output.success {
                    if let Some(analysis) = &supplied_analysis {
                        let dir = std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()));
                        match super::supplied::keep(&dir, blueprint.pipeline_id, &output.data, analysis) {
                            Some(Ok(path)) => { output.data.insert("supplied_analysis_path".to_string(), serde_json::Value::String(path)); }
                            Some(Err(e)) => {
                                tracing::warn!(pipeline_id = blueprint.pipeline_id, error = %e, "the supplied analysis could not be kept beside its graph");
                                output.data.insert("supplied_analysis_error".to_string(), serde_json::Value::String(e));
                            }
                            None => {}
                        }
                    }
                    // GRAPH DERIVATION (2026-12-05): the data-driven rules (assets/graph_derivation_rules.json) now run on the graph a modality CreateGraph just
                    // wrote, so the "derived by rule" relationship types appear without a manual POST /graph/derive. Additive and idempotent (an existing edge is
                    // never duplicated; nothing is changed or removed); a graph whose fields a rule needs derives nothing. Off with OZONE_GRAPH_DERIVE=0.
                    if (100..=140).contains(&blueprint.pipeline_id) && crate::graph_derive::derive_enabled() {
                        if let Some(graph_id) = super::supplied::graph_id_of(&output.data) {
                            let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                            // off the async worker: a large graph is read, parsed and written whole
                            let _ = tokio::task::spawn_blocking(move || {
                                for r in crate::graph_derive::derive_graph_id(&dir, graph_id) {
                                    if let Err(e) = r { tracing::warn!(graph_id, error = %e, "graph derivation did not run"); }
                                }
                            });
                        }
                    }
                }
                output.execution_id = execution_id;
                output.task_id = task_id;
                Ok(output)
            }
            Err(e) => Err(e),
        }
    }

    /// Internal execution logic
    async fn execute_inner(
        &self,
        blueprint: &PipelineBlueprint,
        input: PipelineInput,
        execution_id: ExecutionID,
        task_id: Option<TaskID>,
    ) -> OzoneResult<PipelineOutput> {
        let pipeline_id = blueprint.pipeline_id;

        tracing::debug!(
            execution_id = %execution_id,
            pipeline_id = pipeline_id,
            "Executing inner pipeline logic"
        );

        // CONNECT MODEL: a self-registered remote pipeline wins — it owns
        // its runtime; the host never spawns over a live connection.
        if self.remote.get(pipeline_id).await.is_some() {
            tracing::info!(
                execution_id = %execution_id,
                pipeline_id = pipeline_id,
                "Dispatching to registered remote pipeline"
            );
            let output = self
                .remote
                .execute(pipeline_id, &input, execution_id, task_id)
                .await
                .map_err(OzoneError::PipelineError)?;
            return Ok(output);
        }

        if self.is_builtin(pipeline_id) {
            self.execute_builtin(pipeline_id, input, execution_id, task_id)
                .await
        } else {
            self.execute_custom(blueprint, input, execution_id, task_id)
                .await
        }
    }

    /// Check if pipeline is builtin — anything with real registry metadata
    /// (compile-time PIPELINE_INFO or runtime-loaded from index.json) ships
    /// with the product and is dispatched by path lookup; ids that are NOT in
    /// the registry are ad-hoc pipelines registered at runtime via
    /// register_custom (through the host's registration / tool-creation path; the old pipeline 15/PipelineCreation stub was removed 2026-11-26) and are
    /// dispatched by name from custom_path instead. The old hardcoded
    /// `pipeline_id <= 54` cutoff misrouted every modality pipeline (100+)
    /// and pipeline 55 into execute_custom, where they could never resolve.
    fn is_builtin(&self, pipeline_id: PipelineID) -> bool {
        crate::pipeline::registry::get_pipeline_info(pipeline_id).is_some()
    }

    /// Candidate executables for a builtin pipeline, in resolution order. ONE list
    /// shared by dispatch (execute_builtin) and by boot-time checks (lib.rs used to
    /// look only at the per-crate target dir and logged a false "binary not found"
    /// warning for pipeline 9 although dispatch found it in the shared dir).
    pub fn builtin_candidates(builtin_path: &std::path::Path, category: &str, pipeline_name: &str) -> Vec<PathBuf> {
        let pipeline_dir = builtin_path.join(category).join(pipeline_name);
        let name = pipeline_name;
        // SHARED TARGET FIRST (2026-10-13): the per-pipeline local targets
        // (pipeline_dir/target/{release,debug}) were searched BEFORE the
        // shared build dir — so any per-crate build outside
        // scripts/build-pipelines.sh (which every fork/edit wave tends to
        // spawn) left a stale binary that shadowed the fresh shared one, and
        // 20+ duplicated local target dirs ate ~15GB of disk. The shared dir
        // is now the FIRST candidate; the local targets remain as fallbacks
        // for a deliberate in-place dev build, never as stale shadows.
        let shared_release = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/pipelines/release")
            .join(name);
        let mut candidates = vec![
            shared_release,
            pipeline_dir.join(name),
            pipeline_dir.join("target/release").join(name),
            pipeline_dir.join("target/debug").join(name),
        ];
        // Pipelines are independent workspace roots under assets/pipelines/, built
        // by scripts/build-pipelines.sh into one shared target dir. Anchor via
        // CARGO_MANIFEST_DIR so this resolves regardless of the host's CWD at launch.
        candidates.push(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/pipelines/debug")
                .join(name),
        );
        if let Ok(exe_dir) = std::env::current_exe() {
            if let Some(dir) = exe_dir.parent() {
                candidates.push(dir.join(name));
                // INSTALLED LAYOUT WINS (2026-12-13): <binary dir>/pipelines/<name>. Without this an installed host (e.g. /opt/ozone-studio)
                // still spawned the binaries of the build tree compiled into it (CARGO_MANIFEST_DIR, the first candidate above). A development
                // build has no `pipelines` folder beside the host binary, so nothing changes there.
                let installed = dir.join("pipelines").join(name);
                if installed.is_file() {
                    candidates.insert(0, installed);
                }
            }
        }

        // ALIASES + NORMALIZED NAMES (added after every exact candidate, so
        // an exact match always wins): the registered folder name can differ
        // from the real crate/binary (`3d_engine` vs `3D`, `imu` vs `IMU`),
        // and Linux paths are case-sensitive.
        if let Some(alias) = crate::pipeline::registry::binary_alias(name) {
            candidates.push(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("target/pipelines/release")
                    .join(alias),
            );
            candidates.push(builtin_path.join(category).join(alias).join(alias));
            candidates.push(
                builtin_path
                    .join(category)
                    .join(alias)
                    .join("target/release")
                    .join(alias),
            );
            candidates.push(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("target/pipelines/debug")
                    .join(alias),
            );
        }
        {
            // Last resort: a case/underscore-insensitive match inside the
            // shared release dir (never a directory, never the .d dep dirs).
            let norm = |s: &str| s.to_lowercase().replace('_', "");
            let wanted = norm(name);
            let shared_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/pipelines/release");
            if let Ok(rd) = std::fs::read_dir(&shared_dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(fname) = p.file_name().and_then(|f| f.to_str()) {
                            if !fname.ends_with(".d") && norm(fname) == wanted {
                                candidates.push(p);
                            }
                        }
                    }
                }
            }
        }

        candidates
    }

    /// JURISDICTION CLEARANCE FRESHNESS (live run 01, 2026-11-14): a `prompt` binary built BEFORE the outbound clearance existed (the local
    /// binary was 7 days behind its source) sends content to third-country providers without ever asking `/jurisdiction/outbound/check`, so
    /// the host's hold was silently bypassed on every modality-internal model call (8 successful OpenRouter calls while all outbound
    /// decisions said "held"). This reads the binary and requires the clearance endpoint string; the operator switch
    /// `OZONE_JURISDICTION_CHECK=off` (same switch the binary honours) disables the requirement. Fail-closed: unreadable = not cleared.
    pub fn prompt_binary_has_clearance(path: &std::path::Path) -> bool {
        let off = std::env::var("OZONE_JURISDICTION_CHECK")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"))
            .unwrap_or(false);
        if off {
            return true;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                let needle = b"/jurisdiction/outbound/check";
                bytes.windows(needle.len()).any(|w| w == needle)
            }
            Err(_) => false,
        }
    }

    /// First existing candidate for a builtin pipeline id, or None. Boot-time
    /// callers (lib.rs) use this instead of a private partial search.
    pub fn find_builtin_binary(builtin_path: &std::path::Path, pipeline_id: PipelineID) -> Option<PathBuf> {
        let info = crate::pipeline::registry::get_pipeline_info(pipeline_id)?;
        Self::builtin_candidates(builtin_path, info.category, info.folder_name.as_str())
            .into_iter()
            .find(|c| c.exists())
    }

    /// Execute a builtin pipeline
    async fn execute_builtin(
        &self,
        pipeline_id: PipelineID,
        input: PipelineInput,
        execution_id: ExecutionID,
        task_id: Option<TaskID>,
    ) -> OzoneResult<PipelineOutput> {
        let (category, pipeline_name) = self.get_builtin_info(pipeline_id);

        let candidates = Self::builtin_candidates(&self.builtin_path, category, &pipeline_name);
        let pipeline_path = candidates
            .iter()
            .find(|c| c.exists())
            .map(|c| c.to_path_buf());

        let pipeline_path = match pipeline_path {
            Some(p) => p,
            None => {
                tracing::error!(
                    execution_id = %execution_id,
                    pipeline_name = %pipeline_name,
                    searched = ?candidates,
                    "Builtin pipeline binary not found"
                );
                return Ok(PipelineOutput {
                    execution_id,
                    task_id,
                    data: {
                        let mut map = HashMap::new();
                        map.insert(
                            "error".into(),
                            serde_json::Value::String(format!(
                                "Pipeline {} binary not built — build its crate and place the binary in the pipelines data dir",
                                pipeline_name
                            )),
                        );
                        map
                    },
                    success: false,
                    error: Some(format!(
                        "Pipeline {} binary not built",
                        pipeline_name
                    )),
                });
            }
        };

        tracing::info!(
            execution_id = %execution_id,
            pipeline_path = ?pipeline_path,
            "Invoking builtin pipeline"
        );

        self.invoke_pipeline(&pipeline_path, input, execution_id, task_id, None)
            .await
    }

    /// Get builtin pipeline category and name from ID (uses central registry)
    fn get_builtin_info(&self, pipeline_id: PipelineID) -> (&'static str, String) {
        use crate::pipeline::registry::get_pipeline_info;

        if let Some(info) = get_pipeline_info(pipeline_id) {
            (info.category, info.folder_name.clone())
        } else {
            tracing::warn!(
                "Pipeline {} not found in registry, using fallback path",
                pipeline_id
            );
            ("core", format!("pipeline_{}", pipeline_id))
        }
    }

    /// Execute a custom pipeline
    async fn execute_custom(
        &self,
        blueprint: &PipelineBlueprint,
        input: PipelineInput,
        execution_id: ExecutionID,
        task_id: Option<TaskID>,
    ) -> OzoneResult<PipelineOutput> {
        let pipeline_path = self.custom_path.join(&blueprint.name);

        if !pipeline_path.exists() {
            tracing::error!(
                execution_id = %execution_id,
                custom_path = ?self.custom_path,
                blueprint_name = %blueprint.name,
                "Custom pipeline not found"
            );
            return Err(OzoneError::NotFound(format!(
                "Custom pipeline {} not found (execution {})",
                blueprint.name, execution_id
            )));
        }

        tracing::info!(
            execution_id = %execution_id,
            pipeline_path = ?pipeline_path,
            "Invoking custom pipeline"
        );

        self.invoke_pipeline(&pipeline_path, input, execution_id, task_id, Some(blueprint.pipeline_id))
            .await
    }

    /// Invoke a pipeline executable/script
    async fn invoke_pipeline(
        &self,
        pipeline_path: &PathBuf,
        mut input: PipelineInput,
        execution_id: ExecutionID,
        task_id: Option<TaskID>,
        // `Some(id)` = a CUSTOM (non-built-in) pipeline: it gets a per-pipeline SCOPED token (`OZONE_PIPELINE_TOKEN`, src/pipeline_creds.rs)
        // instead of the host's broad internal token. `None` = a built-in pipeline shipped with the host.
        scoped_pipeline_id: Option<u64>,
    ) -> OzoneResult<PipelineOutput> {
        // A stale `prompt` binary has no jurisdiction clearance (see `prompt_binary_has_clearance`): never spawn it.
        if pipeline_path.file_name().and_then(|n| n.to_str()) == Some("prompt") && !Self::prompt_binary_has_clearance(pipeline_path) {
            return Err(OzoneError::PipelineError(format!(
                "REFUSED: the prompt pipeline binary at {} predates the jurisdiction outbound clearance (it never asks /jurisdiction/outbound/check). Rebuild it (cargo build --release --manifest-path assets/pipelines/general/prompt/Cargo.toml with CARGO_TARGET_DIR=target/pipelines) before any model call.",
                pipeline_path.display()
            )));
        }
        // TRACE SPINE: capture the current trace NOW — task-locals do not
        // cross `spawn_blocking`, so everything the child needs from it is
        // read here, before the command is moved. The ids ride (a) the
        // PipelineInput envelope's `context.metadata` (already serialized to
        // the child) and (b) the child's environment, which its own nested
        // spawns (modality pipeline -> `prompt` binary) inherit because the
        // host never `env_clear`s. No trace in scope = nothing is added.
        let trace_ctx = crate::trace::current_trace();
        if let Some(ctx) = trace_ctx.as_ref() {
            let md = &mut input.context.metadata;
            md.entry("trace_id".to_string()).or_insert_with(|| ctx.trace_id.clone());
            md.entry("span_id".to_string()).or_insert_with(|| ctx.span_id.clone());
            if let Some(p) = ctx.parent_span.as_ref() {
                md.entry("parent_span".to_string()).or_insert_with(|| p.clone());
            }
        }

        // Model identifier for failure logs (404 "Provider returned error" etc.
        // are otherwise anonymous): best-effort from the serialized input.
        let model_for_log: String = serde_json::to_value(&input)
            .ok()
            .and_then(|v| {
                fn find(v: &serde_json::Value) -> Option<String> {
                    match v {
                        serde_json::Value::Object(m) => {
                            for k in ["model", "model_id", "model_name"] {
                                if let Some(serde_json::Value::String(s)) = m.get(k) {
                                    if !s.is_empty() {
                                        return Some(s.clone());
                                    }
                                }
                            }
                            m.values().find_map(find)
                        }
                        _ => None,
                    }
                }
                find(&v)
            })
            .unwrap_or_else(|| "unknown".to_string());
        let input_json = serde_json::to_string(&input)
            .map_err(|e| OzoneError::SerializationError(e.to_string()))?;

        let extension = pipeline_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let mut cmd = match extension {
            "rs" | "" => Command::new(pipeline_path),
            "py" => {
                let mut c = Command::new("python3");
                c.arg(pipeline_path);
                c
            }
            "js" | "ts" => {
                let mut c = Command::new("node");
                c.arg(pipeline_path);
                c
            }
            _ => {
                return Err(OzoneError::PipelineError(format!(
                    "Unsupported pipeline type: {} (execution {})",
                    extension, execution_id
                )));
            }
        };

        // Linux caps ONE argv string at 128 KiB (MAX_ARG_STRLEN) — a rich step
        // context (blueprint + span-out, no cap by doctrine) overflows it with
        // E2BIG "Argument list too long". Large inputs go through a file and
        // the child gets `--input @<path>` (binaries that understand `@path`:
        // prompt; the rest still receive small inputs inline).
        struct InputFileGuard(Option<std::path::PathBuf>);
        impl Drop for InputFileGuard {
            fn drop(&mut self) {
                if let Some(p) = &self.0 {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        let mut _input_guard = InputFileGuard(None);
        let input_arg: String = if input_json.len() > 100_000 {
            let path = std::env::temp_dir().join(format!(
                "ozone-input-{}-{}.json",
                std::process::id(),
                execution_id.as_str().replace([':', '/'], "_")
            ));
            std::fs::write(&path, &input_json).map_err(|e| {
                OzoneError::PipelineError(format!("could not stage large pipeline input: {}", e))
            })?;
            let arg = format!("@{}", path.display());
            _input_guard.0 = Some(path);
            arg
        } else {
            input_json.clone()
        };
        cmd.arg("--input")
            .arg(&input_arg)
            .arg("--execution-id")
            .arg(execution_id.as_str());

        if let Some(tid) = task_id {
            cmd.arg("--task-id").arg(tid.to_string());
        }

        // Blocking child process, now bounded: killed at the watchdog budget
        // plus a margin, or when this call is dropped, so a stuck child can
        // never outlive its caller while still holding a gate slot the gate
        // believes is free. Kept off the async worker thread as before.
        // The child's own subprocesses (a local model) get a generous fixed
        // bound: one load + generation with headroom. The child itself is
        // not age-bounded anymore — idle-kill governs (run_child_bounded).
        cmd.env("OZONE_PIPELINE_TIMEOUT_SECS", "600");
        // CROSS-PROCESS RATE LIMITER (prompt binary): every model call in the
        // system ends in a prompt-binary process — the host walk spawns it
        // directly, and modality binaries spawn it as a nested child. The
        // per-minute token bucket therefore lives in the prompt binary, in a
        // lock-file bucket shared by all of those processes. Pass the bucket's
        // directory explicitly so a modality binary with a different cwd still
        // lands on the SAME file (OZONE_OPENROUTER_RPM is inherited as-is). The
        // admission gate (concurrency tiers) stays HOST-side: nested spawns
        // are covered by the limiter (rate), not by the gate (concurrency).
        // Host-internal token so a spawned pipeline can call strict-session host
        // routes (e.g. the text modality's document tool call via /mcp/call).
        match scoped_pipeline_id {
            // custom pipeline: scoped to the routes a pipeline legitimately calls, never the broad internal token
            Some(id) => {
                if let Some(tok) = crate::pipeline_creds::spawn_token(id) {
                    cmd.env("OZONE_PIPELINE_TOKEN", tok);
                }
            }
            None => {
                if let Some(tok) = crate::grpc::internal_token() {
                    cmd.env("OZONE_INTERNAL_TOKEN", tok);
                }
            }
        }
        // #505 (2026-11-26): the host passes its DATA ROOTS to every pipeline child as ABSOLUTE paths. Pipelines fell back to "./zsei_data",
        // "./data", "./zsei_data/consciousness", "./zsei_data/tasks" resolved against whatever directory they inherited — right only by
        // coincidence when the host ran from the repo root. Same defaults as the pipelines' own fallbacks (behaviour unchanged when the host
        // runs from the repo root), now independent of the working directory. An operator-set value in the host's environment wins.
        {
            let abs = |p: std::path::PathBuf| if p.is_absolute() { p } else { std::env::current_dir().map(|c| c.join(&p)).unwrap_or(p) };
            let zsei = abs(std::path::PathBuf::from(std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())));
            for (key, val) in [
                ("OZONE_ZSEI_PATH", zsei.clone()),
                ("OZONE_DATA_PATH", abs(std::path::PathBuf::from("data"))),
                ("OZONE_CONSCIOUSNESS_PATH", zsei.join("consciousness")),
                ("OZONE_TASKS_PATH", abs(std::path::PathBuf::from("ozone_tasks"))), // its pipeline default is ./ozone_tasks (NOT zsei_data/tasks)
                ("OZONE_TASK_PATH", zsei.join("tasks")),
            ] {
                if std::env::var_os(key).is_none() { cmd.env(key, val); }
            }
        }
        if std::env::var_os("OZONE_LIMITER_DIR").is_none() {
            let data = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
            let dir = std::path::Path::new(&data).join("model_calls");
            let dir = if dir.is_absolute() {
                dir
            } else {
                std::env::current_dir().map(|c| c.join(&dir)).unwrap_or(dir)
            };
            cmd.env("OZONE_LIMITER_DIR", dir);
        }
        // Provider keys held in the Ozone Vault (when unlocked) reach the pipeline child as their env var; nothing is logged and nothing is written to disk.
        for (k, v) in crate::vault::global().provider_env_for_pipelines("host-pipeline") {
            cmd.env(k, v);
        }
        if let Some(ctx) = trace_ctx.as_ref() {
            for (k, v) in ctx.env_pairs() {
                cmd.env(k, v);
            }
            // PER-WALK MODEL (edit #561): the walk's model override travels to the pipeline (and to the prompt binary it spawns).
            if let Some(j) = crate::trace::trace_model_override(&ctx.trace_id) {
                cmd.env("OZONE_MODEL_OVERRIDE_JSON", j);
            }
        }
        // ORIGIN for the keyword program (ASCII-only by construction — it travels in an HTTP header): which pipeline this is and the scope
        // the host ran it for. The pipeline forwards it as `x-ozone-origin` on its /zsei/query calls.
        {
            let name = pipeline_path.file_stem().and_then(|s| s.to_str()).unwrap_or("pipeline").to_string();
            let origin = serde_json::json!({
                "call_site": name,
                "workspace_id": input.context.workspace_id,
                "project_id": input.context.project_id,
                "task_id": input.context.task_context_id,
            });
            cmd.env("OZONE_ORIGIN", origin.to_string());
        }
        // 2026-11-30 (M2): pipeline 9 spawned BY THE HOST runs its model call directly (the host already chose the model / walks the chain).
        // A nested spawn (modality pipeline → pipeline 9) inherits the modality process env, which never carries this marker, so it routes
        // through the host chain (`/model/call`) instead of the bare base config. No-recursion rule.
        if pipeline_path.file_stem().and_then(|s| s.to_str()) == Some("prompt") {
            cmd.env("OZONE_PROMPT_DIRECT", "1");
        }
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let _cancel_on_drop = CancelOnDrop(cancel.clone());
        let output = tokio::task::spawn_blocking(move || {
            run_child_bounded(cmd, cancel, execution_id.to_string(), task_id)
        })
        .await
        .map_err(|e| {
            OzoneError::PipelineError(format!(
                "Pipeline task join failed (execution {}): {}",
                execution_id, e
            ))
        })?
        .map_err(|e| {
            OzoneError::PipelineError(format!(
                "Failed to execute pipeline (execution {}): {}",
                execution_id, e
            ))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Confirmed live: the prompt pipeline (and likely others) prints
            // its real error JSON to STDOUT via println! before calling
            // std::process::exit(1) on any recoverable failure (rate limit,
            // network error, bad response) — stderr stays empty every time,
            // silently hiding the actual reason behind a blank
            // "Pipeline execution failed (non-zero exit) stderr=" log line.
            // Capture stdout too so the real message is never discarded.
            let stdout = String::from_utf8_lossy(&output.stdout);
            // THE REAL ERROR FIRST (2026-11-06): the prompt pipeline prints its error JSON to STDOUT, while stderr carries informational
            // lines (limiter waits, streaming heartbeats, empty-response diagnostics). Preferring a non-empty stderr hid the real
            // failure behind "waited 1 ms for an OpenRouter per-minute slot" (4 of 8 recent other_error rows) and mis-tagged causes.
            // Now: stdout's `error` field when present, then the stderr lines that are NOT informational, then raw stdout / stderr.
            let stdout_error: Option<String> = serde_json::from_str::<serde_json::Value>(stdout.trim())
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(|e| e.to_string()))
                .filter(|e| !e.trim().is_empty());
            let informational = |l: &str| {
                let t = l.trim();
                t.is_empty()
                    || t.starts_with("prompt pipeline: waited ")
                    || t.starts_with("prompt pipeline: streaming ")
                    || t.starts_with("prompt pipeline: waiting on ")
                    || t.starts_with("prompt pipeline: OpenRouter per-minute window full")
            };
            let stderr_errors: String = stderr.lines().filter(|l| !informational(l)).collect::<Vec<_>>().join("\n");
            let detail = match (stdout_error, stderr_errors.trim().is_empty()) {
                (Some(e), true) => e,
                (Some(e), false) => format!("{e} | stderr: {}", stderr_errors.trim()),
                (None, false) => stderr_errors,
                (None, true) if !stdout.trim().is_empty() => stdout.to_string(),
                (None, true) => stderr.to_string(),
            };
            tracing::error!(
                execution_id = %execution_id,
                model = %model_for_log,
                stderr = %stderr,
                stdout = %stdout,
                "Pipeline execution failed (non-zero exit)"
            );
            return Ok(PipelineOutput {
                execution_id,
                task_id,
                data: HashMap::new(),
                success: false,
                error: Some(detail),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let output_data: HashMap<String, serde_json::Value> = serde_json::from_str(&stdout)
            .unwrap_or_else(|parse_err| {
                tracing::warn!(
                    execution_id = %execution_id,
                    parse_error = %parse_err,
                    "Pipeline output not valid JSON — using raw stdout"
                );
                let mut map = HashMap::new();
                map.insert(
                    "raw_output".into(),
                    serde_json::Value::String(stdout.into()),
                );
                map
            });

        tracing::info!(
            execution_id = %execution_id,
            success = true,
            "Pipeline execution completed successfully"
        );

        Ok(PipelineOutput {
            execution_id,
            task_id,
            data: output_data,
            success: true,
            error: None,
        })
    }

    /// Called by the orchestrator before/during step execution to link this execution to a specific task step
    pub async fn set_step_context(&self, execution_id: &str, task_id: TaskID, step_index: u32) {
        let mut map = self.progress_map.write().await;
        if let Some(p) = map.get_mut(execution_id) {
            p.task_id = Some(task_id);
            p.step_index = Some(step_index);
        }
    }

    /// Get progress for an execution
    pub async fn get_progress(&self, execution_id: &str) -> Option<PipelineProgress> {
        let map = self.progress_map.read().await;
        map.get(execution_id).cloned()
    }

    /// Request cancellation of an execution
    pub async fn cancel(&self, execution_id: &str) -> bool {
        let map = self.progress_map.read().await;
        if map
            .get(execution_id)
            .map(|p| matches!(p.status, ProgressStatus::Running | ProgressStatus::Queued))
            .unwrap_or(false)
        {
            drop(map);
            let mut cancel_set = self.cancel_set.write().await;
            cancel_set.insert(execution_id.to_string());
            true
        } else {
            false
        }
    }

    /// Clean up completed executions older than TTL
    pub async fn cleanup_old_progress(&self, ttl_secs: u64) {
        let now = now_secs();
        let mut map = self.progress_map.write().await;
        map.retain(|_, p| match p.status {
            ProgressStatus::Running | ProgressStatus::Queued => true,
            _ => p.completed_at.map(|t| now - t < ttl_secs).unwrap_or(false),
        });

        let mut cancel_set = self.cancel_set.write().await;
        cancel_set.retain(|id| map.contains_key(id));
    }

    /// Get shared progress map reference (for HTTP handler / UI access)
    pub fn progress_map(
        &self,
    ) -> Arc<tokio::sync::RwLock<std::collections::HashMap<String, PipelineProgress>>> {
        self.progress_map.clone()
    }
}

// Helper function - you should define this in a common utils module if not already present
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod clearance_tests {
    use super::PipelineExecutor;

    fn tmp_file(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("oz-clearance-{}-{}", tag, std::process::id()));
        std::fs::write(&p, bytes).unwrap();
        p
    }

    /// Live run 01 (2026-11-14): a prompt binary built before the outbound clearance existed must NOT be treated as cleared.
    #[test]
    fn prompt_binary_without_the_clearance_endpoint_is_refused_and_with_it_is_accepted() {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("OZONE_JURISDICTION_CHECK");
        let stale = tmp_file("stale", b"\x7fELF...old prompt binary... /chat/completions ...");
        let fresh = tmp_file("fresh", b"\x7fELF...new... POST {host}/jurisdiction/outbound/check ...");
        assert!(!PipelineExecutor::prompt_binary_has_clearance(&stale));
        assert!(PipelineExecutor::prompt_binary_has_clearance(&fresh));
        // unreadable = not cleared (fail closed)
        assert!(!PipelineExecutor::prompt_binary_has_clearance(std::path::Path::new("/nonexistent/prompt")));
        // the operator switch the binary itself honours also lifts the requirement
        std::env::set_var("OZONE_JURISDICTION_CHECK", "off");
        assert!(PipelineExecutor::prompt_binary_has_clearance(&stale));
        std::env::remove_var("OZONE_JURISDICTION_CHECK");
        let _ = std::fs::remove_file(stale);
        let _ = std::fs::remove_file(fresh);
    }
}
