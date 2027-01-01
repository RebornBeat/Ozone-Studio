//! Runtime adapters — the standardized abstract calls.
//!
//! These impls are the ONLY place where the orchestrator's abstract
//! contracts (`PipelineExecutor`, `StoreAccess`) meet concrete backends.
//! Swapping the pipeline registry or the ZSEI store for another backend
//! means writing a new adapter here — no orchestrator changes.

use crate::pipeline::PipelineRegistry;
use crate::types::container::Container;
use crate::types::pipeline::{ExecutionContext, PipelineInput};
use crate::types::zsei::{ContainerUpdate, TraversalRequest, ZSEIQuery, ZSEIQueryResult};
use crate::zsei::ZSEI;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

// ============================================================================
// PIPELINE EXECUTION ADAPTER
// ============================================================================

/// Adapter: orchestrator's abstract pipeline call → the runtime pipeline
/// registry (which spawns/loads pipeline binaries per the executor).
pub struct RegistryExecutorAdapter {
    pub registry: Arc<RwLock<PipelineRegistry>>,
}

/// Convert untyped JSON into the pipeline input's typed value map.
fn json_to_types_value(v: serde_json::Value) -> crate::types::Value {
    use crate::types::Value as V;
    match v {
        serde_json::Value::Null => V::Null,
        serde_json::Value::Bool(b) => V::Bool(b),
        serde_json::Value::Number(n) if n.is_i64() => V::Int(n.as_i64().unwrap_or(0)),
        serde_json::Value::Number(n) => V::Float(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => V::String(s),
        serde_json::Value::Array(a) => V::Array(a.into_iter().map(json_to_types_value).collect()),
        serde_json::Value::Object(m) => {
            V::Map(m.into_iter().map(|(k, v)| (k, json_to_types_value(v))).collect())
        }
    }
}

/// The pipelines whose graph is built in two passes: a structural `CreateGraph` with no vote, then a judged pass on the stored graph (`EnrichGraph`, run by
/// `graph_enrichment.rs`). 2026-12-30 (W1.3c, the host half; the operator decided on 2026-12-18 to extend the split to every pipeline whose crate has an `EnrichGraph`):
/// 100 text, 101 code, 105 math, 106 chemistry, 107 dna, 109 3D, 110 sound, 111 biology, 112 proteomics, 113 haptic, 114 thermal, 115 depth, 116 IMU, 117 geospatial,
/// 118 electromagnetic, 119 BCI, 120 CAD, 121 kinematics, 123 network, 124 radar, 125 sonar, 126 hyperspectral. (Not in the set: 102 image, 103 audio, 104 video, 108 EEG,
/// 122 control, 127 uidocument: no `EnrichGraph`.)
pub(crate) const TWO_PASS_GRAPH_PIPELINES: [u64; 22] = [100, 101, 105, 106, 107, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 123, 124, 125, 126];

/// Whether this call created a graph whose judged pass is still owed: a two-pass pipeline's `CreateGraph` that did not state `judge: true` (an action that
/// asked for the judge ran its judged parts itself). The action is read wrapped or bare, as the pipeline takes it.
pub(crate) fn two_pass_graph_created(pipeline_id: u64, input: &serde_json::Value) -> Option<u64> {
    if !TWO_PASS_GRAPH_PIPELINES.contains(&pipeline_id) {
        return None;
    }
    let wrapped = input.get("action").map(|a| a.is_object()).unwrap_or(false);
    let action = if wrapped { input.get("action") } else { Some(input) };
    action
        .filter(|a| {
            let kind = a.get("type").and_then(|t| t.as_str());
            // 2026-12-30 (W1.3c): geospatial's place-geocoding action makes a graph of its own and has no `judge` field: its graph is always structural, so its judged pass is always owed
            let creates = kind == Some("CreateGraph") || (pipeline_id == 117 && kind == Some("GeocodeReferences"));
            creates && a.get("judge").and_then(|j| j.as_bool()) != Some(true)
        })
        .map(|_| pipeline_id)
}

#[async_trait::async_trait]
impl super::PipelineExecutor for RegistryExecutorAdapter {
    async fn execute(
        &self,
        pipeline_id: u64,
        mut input: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        // PER-WALK MODEL (edit #561b, live-found 2026-11-15): a walk submitted with a per-walk model (e.g. the agent as a subscription-class
        // MCP model) registered its override under its trace id. EVERY host-side pipeline-9 call of that walk — labelled sites and the
        // unlabelled strength-N votes alike — crosses this seam, so the override is applied HERE (unless the call carries its own). Without
        // it the AMT/blueprint calls of such a walk went to the default chain (held by the unaccepted agreements) and the walk paused.
        if pipeline_id == 9 && input.get("model_override_config").map(|v| v.is_null()).unwrap_or(true) {
            if let Some(tc) = crate::trace::current_trace() {
                if let Some(j) = crate::trace::trace_model_override(&tc.trace_id) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&j) {
                        input["model_override_config"] = v;
                    }
                }
            }
        }
        // JUDGEMENT FLAG (2026-12-01, MASTER_OPEN_ITEMS 18): the E10 judgement sites of the modality pipelines run only when the action carries `judge: true`
        // (default false). The host's own graph-creation payloads set it (file_reader); an action a methodology STEP sends to a modality pipeline (AnalyzeMusic,
        // ComputeTileZones, ReadRegulatoryNetwork, ClassifyTexture, SignalWindows, ReadKicadPcb, AnalyzeFile, AnalyzeMolecule, AnalyzeEnvi …) crosses THIS seam,
        // so the flag is set here — unless the caller states its own value. A crate whose action has no `judge` field ignores it. `OZONE_JUDGE_INJECT=0` switches it off.
        if (100..=140).contains(&pipeline_id) && std::env::var("OZONE_JUDGE_INJECT").map(|v| v != "0").unwrap_or(true) {
            // 2026-12-25 (master prompt 0.14, W1.3e): `ReadKgml` (signal order read from a directed relation's direction) and `AnalyzeSpatialTranscriptomics` (k-means domains and their marker
            // genes) gained judged sites in the biology pipeline; both are creations that are judged in the call itself, as `ReadRegulatoryNetwork` is.
            const JUDGED_ACTIONS: &[&str] = &["AnalyzeMusic", "ComputeTileZones", "ReadRegulatoryNetwork", "ReadKgml", "AnalyzeSpatialTranscriptomics", "ClassifyTexture", "SignalWindows", "ReadKicadPcb", "AnalyzeFile", "AnalyzeMolecule", "AnalyzeReaction", "IdentifyMaterial", "SegmentNetwork", "ModelPropagation", "ClassifySignature", "AnalyzeEnvi", "SortSpikes", "ExtractSSVEP", "ReadProteinGroups", "ReadUniProt",
            // 2026-12-25 (master prompt 0.14, W1.3e, geospatial): `ComputeRoute` joins each waypoint to the network at the nearest candidate within twice the nearest
            // node's distance, asked at geo:route_snap (the action's own `judge` field; default false when the caller states none).
            "ComputeRoute",
            // 2026-12-25 (master prompt 0.14, W1.3e, chemistry): `PredictProperties` asks each computed value at chemistry:computed_property and `FindSubstructure` each
            // match at chemistry:substructure_match (each action's own `judge` field; default false when the caller states none).
            "PredictProperties", "FindSubstructure"];
            let wrapped = input.get("action").map(|a| a.is_object()).unwrap_or(false);
            let target = if wrapped { input.get_mut("action") } else { Some(&mut input) };
            if let Some(a) = target {
                // 2026-12-30 (W1.3c): the `CreateGraph` clause that stood in this list is gone. A creation of a two-pass pipeline (TWO_PASS_GRAPH_PIPELINES) is structural: its
                // judged pass is queued below, and the flag is not forced on a creation that did not ask for it.
                let is_judged = a.get("type").and_then(|t| t.as_str()).map(|t| JUDGED_ACTIONS.contains(&t) || (t == "Analyze" && (pipeline_id == 108 || pipeline_id == 103 || pipeline_id == 104 || pipeline_id == 101)) || (t == "DetectAnomalies" && pipeline_id == 114) || (t == "Cinema" && pipeline_id == 104)
                    // 2026-12-26 (master prompt 0.14, W1.3e, math): `VerifyStep` gained a `judge` flag for its assumption-introduction site (it was asked on every call). The flag is
                    // set for the host's own calls, so they judge as before. `AnalyzeContent`, `ParseExpression`, `AnalyzeProof` and `CheckCompleteness` are NOT listed: their claims
                    // are judged where the graph is drawn (the math graph's judged pass, `EnrichGraph`: since 2026-12-30 the host's own payloads send `judge: false` and the pass is queued below), so nothing waits on a vote at the analysis.
                    || (t == "VerifyStep" && pipeline_id == 105)).unwrap_or(false); // 108 = EEG: its Analyze judges annotation event types; math / dna / 3D / sound / proteomics / haptic / thermal / depth / geospatial / electromagnetic / CAD / radar / sonar / hyperspectral judge relationships at CreateGraph; 101 = code (2026-12-26, master prompt 0.14, W1.3e): its Analyze judges each rule-derived claim (an import's is_external, each entry point, the detected language). since 2026-12-30 (W1.3c) NO `CreateGraph` is in the list: every pipeline of TWO_PASS_GRAPH_PIPELINES (the 22 that have an `EnrichGraph`; text and kinematics since 2026-12-18) builds a graph in two passes, and the flag is not forced on a creation that did not ask for it (the judged pass is queued below); the judged sites this line used to force inside `CreateGraph` run in `EnrichGraph`
                if is_judged && a.get("judge").is_none() {
                    a["judge"] = serde_json::json!(true);
                }
            }
        }
        // AUTOMATIC CODE RELATIONS (operator 2026-12-01): remember the project when this call is the code pipeline's CreateGraph; after it succeeds the project's
        // SimilarTo relations are re-judged in the background (src/orchestrator/code_relations.rs).
        let (code_graph_project, code_graph_file): (Option<u64>, Option<String>) = if pipeline_id == 101 {
            let a = input.get("action").filter(|a| a.get("type").and_then(|t| t.as_str()) == Some("CreateGraph"));
            (a.and_then(|a| a.get("project_id").and_then(|p| p.as_u64())), a.and_then(|a| a.pointer("/analysis_result/file_path").and_then(|p| p.as_str()).map(String::from)))
        } else { (None, None) };
        // JUDGED PARTS OF A NEW GRAPH (2026-12-18, master prompt 0.13 B): text (100) and kinematics (121) build a graph in two passes. A `CreateGraph` that did
        // not state `judge: true` returned only the structural graph; after it succeeds its judged pass is queued (src/orchestrator/graph_enrichment.rs).
        let two_pass_create = two_pass_graph_created(pipeline_id, &input);
        // LOCK-SCOPE FIX (found live 2026-10-02 via 6-thread all-futex dump):
        // this fn used to hold `self.registry.read()` across the ENTIRE
        // pipeline execution. A queued writer (a boot-time self-registration)
        // then blocked every subsequent read forever — all tokio workers
        // parked on futexes, walks frozen at Stage 4b with nothing in the
        // log. Clone the Arc, drop the guard, let registry.execute() take
        // its own internal lock for the brief blueprint lookup it needs.
        let registry = self.registry.clone();
        // Blueprint must exist before execution (registry owns the map).
        if registry.read().await.get_blueprint(pipeline_id).await.is_none() {
            return Err(format!("Pipeline {} not found", pipeline_id));
        }
        drop(registry);

        // JURISDICTION OUTBOUND GATE (jurisdiction/policy.rs): the single seam every pipeline call crosses (model calls, graph analysis,
        // loop prompts, tool-creation drafts). It reads the instance's jurisdiction policy: destination region, accepted agreements,
        // personal-data detection, operator approvals. A call that cannot be cleared is HELD (AWAITING_OPERATOR, durable awaiting item) —
        // never let through unjudged — and the pause/resume machinery retries it once the operator decides.
        let verdict = crate::orchestrator::jurisdiction::policy::check_outbound(pipeline_id, &input, Some(self)).await;
        if !verdict.allow {
            // G11: pace the caller's retries of a held call (never an allow; ends early when the operator decides).
            crate::orchestrator::jurisdiction::policy::held_backoff(verdict.await_id.as_deref().unwrap_or(&verdict.reason)).await;
            return Err(verdict.reason);
        }
        // OPT-IN USAGE LIMIT for model calls (non-MCP class; src/usage_limits.rs — none established by default). Counted AFTER the
        // jurisdiction gate so a call held there is not counted; a reached limit HOLDS the call (never failed open, never moved).
        if matches!(pipeline_id, 9 | 16) && !crate::usage_limits::is_mcp_model(&input) {
            if let crate::usage_limits::Verdict::Held(h) = crate::usage_limits::check_and_count(crate::usage_limits::Class::NonMcp, &crate::usage_limits::model_keys(&input)) {
                crate::orchestrator::jurisdiction::policy::held_backoff(&format!("usage:{}", h.rule)).await;
                return Err(h.message());
            }
        }

        // "_execution_context", if present, carries the caller's real
        // ExecutionContext (user/device/workspace/project ids) — e.g. a step
        // rerun (grpc/mod.rs rerun_step) needs the ORIGINAL task's context,
        // not a default one, so the reran step is scoped correctly. Reserved
        // key, stripped before the rest becomes `data`; absent → unchanged
        // default behavior for every existing caller.
        let (context, input) = match input {
            serde_json::Value::Object(mut m) => {
                let context = m
                    .remove("_execution_context")
                    .and_then(|v| serde_json::from_value::<ExecutionContext>(v).ok())
                    .unwrap_or_default();
                (context, serde_json::Value::Object(m))
            }
            other => (ExecutionContext::default(), other),
        };

        let data: HashMap<String, crate::types::Value> = match input {
            serde_json::Value::Object(m) => {
                m.into_iter().map(|(k, v)| (k, json_to_types_value(v))).collect()
            }
            serde_json::Value::Null => HashMap::new(),
            other => {
                let mut m = HashMap::new();
                m.insert("payload".to_string(), json_to_types_value(other));
                m
            }
        };

        // TRACE: stamp the current trace onto the ExecutionContext metadata so
        // the pipeline envelope (and a remote pipeline's request body) carries
        // it even where the environment cannot. Existing keys win — a caller
        // that already set trace metadata keeps its own. The executor layer
        // additionally exports it as OZONE_TRACE_ID / OZONE_PARENT_SPAN to the
        // spawned process. Untraced calls are left exactly as before.
        let mut context = context;
        if let Some(t) = crate::trace::current_trace() {
            for (k, v) in [
                ("trace_id", Some(t.trace_id.clone())),
                ("span_id", Some(t.span_id.clone())),
                ("parent_span", t.parent_span.clone()),
            ] {
                if let Some(v) = v {
                    context.metadata.entry(k.to_string()).or_insert(v);
                }
            }
        }

        let pipeline_input = PipelineInput { data, context };

        // ADAPTER BACKSTOP (rescaled 2026-10-10 after walk B died at exactly
        // 300s in Stage 2): this watchdog predates the subprocess refactor —
        // its original target was an IN-PROCESS hang (15-21 min, no
        // subprocess alive, no other timeout). Every builtin pipeline now
        // runs as a subprocess that self-bounds at its own ABS_CEILING
        // (1800s) with per-call inner bounds, so this seam must BACKSTOP
        // that ceiling, not compete with legitimate multi-call extractions
        // (a 3-section prompt's Stage 2 legitimately exceeds 300s). The
        // registry value is respected when the operator tunes it UPWARD;
        // the child's own 1800s ceiling is the floor here.
        let registry_secs =
            crate::k_registry::KAlgorithms::global().current_watchdog_secs();
        let watchdog_secs = if registry_secs == u64::MAX {
            u64::MAX
        } else {
            registry_secs.max(1800)
        };
        let output = if watchdog_secs == u64::MAX {
            crate::orchestrator::jurisdiction::policy::scoped_passed(async {
                self.registry.read().await.execute(pipeline_id, pipeline_input, None).await
            })
            .await
            .map_err(|e| e.to_string())?
        } else {
            let exec_fut = async {
                let registry = self.registry.read().await;
                crate::orchestrator::jurisdiction::policy::scoped_passed(registry.execute(pipeline_id, pipeline_input, None)).await
            };
            // PROGRESS-AWARE WATCHDOG (operator 2026-11-06: "timeouts should not be a limiter as long as it is doing work"): the budget
            // is a STALL budget, not a wall-clock cap. Past `watchdog_secs` the invocation is kept while a model call made progress in
            // the last 300 s (the prompt binary stamps liveness while streaming); it is abandoned when it stalls, or at a very large
            // hard ceiling (OZONE_WATCHDOG_HARD_SECS, default 14400). A pipeline that does no model calls gets the old behaviour.
            // T1 (operator 2026-12-01: never kill — pause and resume): the stall abandon and the hard ceiling are GONE. A stalled invocation
            // is reported (WARN every 5 min) and kept; only its caller / the operator stops it, as a pause.
            let started = std::time::Instant::now();
            let mut last_warn: u64 = 0;
            tokio::pin!(exec_fut);
            loop {
                tokio::select! {
                    r = &mut exec_fut => break r.map_err(|e| e.to_string())?,
                    _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => {
                        let elapsed = started.elapsed().as_secs();
                        if elapsed >= watchdog_secs {
                            let working = crate::model_ledger::model_activity_within(300) || crate::agent_requests::has_pending();
                            if !working && elapsed.saturating_sub(last_warn) >= 300 {
                                last_warn = elapsed;
                                tracing::warn!(pipeline_id, secs = elapsed, "pipeline invocation STALLED: no model-call progress for 300 s — kept, never killed (T1)");
                                crate::orchestrator::record_stall_row("pipeline_invocation", Some(pipeline_id as u64), elapsed); // E14 capture row
                            }
                        }
                    }
                }
            }
        };

        // PipelineOutput wraps the pipeline's own result fields under `data`
        // (alongside execution_id/task_id/success/error, which belong to the
        // dispatch envelope, not the pipeline's contract). Every orchestrator
        // caller (extract_output_text, metered_execute, and every direct
        // `.get("response")` / `.get("tokens_used")` / `.get("model_used")`
        // site) expects the pipeline's own fields directly at the top level —
        // returning the full wrapper here meant every one of those lookups
        // silently missed and fell through to its default (empty response,
        // 0 tokens), even on pipelines that ran successfully. And because
        // `output.success`/`output.error` were never checked here, a pipeline
        // that reported failure (e.g. "binary not built") still came back as
        // Ok(...) to every caller instead of propagating as an Err via `?`.
        if !output.success {
            return Err(output
                .error
                .unwrap_or_else(|| format!("Pipeline {} execution failed", pipeline_id)));
        }

        if let Some(pid) = code_graph_project {
            crate::orchestrator::code_relations::note_code_graph(self.registry.clone(), pid);
            if let Some(f) = code_graph_file { crate::orchestrator::code_relations::note_code_file(self.registry.clone(), pid, f); }
        }
        let result = serde_json::to_value(&output.data).map_err(|e| e.to_string())?;
        // 2026-12-30 (W1.3c, Finding 13): the host read no `save_error` from any pipeline. A pipeline that built a graph but could not save it says so in this field; it is
        // logged here, whichever pipeline it is, and the output goes on unchanged.
        if let Some(e) = result.get("save_error").filter(|v| !v.is_null()) {
            tracing::warn!(pipeline_id, save_error = %e, "pipeline reports a save problem: its output is passed on unchanged");
        }
        if let Some(pid) = two_pass_create {
            // 2026-12-30 (W1.3c): the id sits where the pipeline's output shape puts it (math, chemistry and dna nest it under `result`), read as the file reader reads it; a
            // top-level read found nothing for those three, so their judged pass would never have been queued
            match super::graphs::file_reader::graph_id_of(pid, &result) {
                Some(graph) => super::graph_enrichment::request(&super::tool_creation::data_dir(), pid, graph),
                None => tracing::error!(pipeline_id, "graph enrichment: the graph was created without an id, so its judged pass cannot be queued; it stays owed"),
            }
        }
        Ok(result)
    }

    async fn pipeline_exists(&self, pipeline_id: u64) -> bool {
        self.registry
            .read()
            .await
            .get_blueprint(pipeline_id)
            .await
            .is_some()
    }
}

// ============================================================================
// ZSEI STORE ADAPTER (the swappable store contract)
// ============================================================================

/// Adapter: orchestrator's abstract store contract → the ZSEI container
/// store, routed through the `ZSEIQuery` enum — the standardized store call.
/// Any other backend implements the same trait without touching the
/// orchestrator or the pipelines.
pub struct ZseiStoreAdapter {
    pub zsei: Arc<RwLock<ZSEI>>,
}

/// Turn the legacy flat container JSON into the full `Container` shape.
/// Already-full JSON (has `global_state` and `local_state`) is returned as is.
/// Any payload the typed shape has no slot for (an arbitrary `storage` object,
/// extra `local_state` keys such as `voice`) is written to a content file under
/// the ZSEI data dir and referenced via `object_store_path`, so nothing the
/// caller supplied is dropped.
fn normalize_container_json(
    parent_id: u64,
    v: serde_json::Value,
) -> Result<serde_json::Value, String> {
    use serde_json::{json, Value};
    if v.get("global_state").is_some() && v.get("local_state").is_some() {
        return Ok(v);
    }
    let Value::Object(mut flat) = v else {
        return Err("container JSON must be an object".to_string());
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // Start from the typed defaults, then overlay what the caller gave.
    let mut local = serde_json::to_value(crate::types::container::LocalState::default())
        .map_err(|e| e.to_string())?;
    let nested_local = flat.remove("local_state").unwrap_or(Value::Null);
    let meta_in = flat
        .remove("metadata")
        .or_else(|| nested_local.get("metadata").cloned())
        .unwrap_or(Value::Null);
    let ctx_in = flat
        .remove("context")
        .or_else(|| nested_local.get("context").cloned())
        .unwrap_or(Value::Null);
    let storage_in = flat
        .remove("storage")
        .or_else(|| nested_local.get("storage").cloned())
        .unwrap_or(Value::Null);

    let type_name = flat
        .remove("container_type")
        .or_else(|| meta_in.get("container_type").cloned())
        .and_then(|t| t.as_str().map(String::from))
        .ok_or_else(|| "container JSON has no container_type".to_string())?;
    let ctype: crate::types::container::ContainerType =
        serde_json::from_value(json!(type_name))
            .map_err(|_| format!("unknown container_type '{type_name}'"))?;
    let modality = flat
        .remove("modality")
        .or_else(|| meta_in.get("modality").cloned())
        .filter(|m| m.is_string())
        .unwrap_or_else(|| json!("Unknown"));

    local["metadata"]["container_type"] = serde_json::to_value(ctype).map_err(|e| e.to_string())?;
    local["metadata"]["modality"] = modality;
    local["metadata"]["created_at"] = json!(now);
    local["metadata"]["updated_at"] = json!(now);
    local["metadata"]["provenance"] = json!(meta_in
        .get("created_by")
        .and_then(|c| c.as_str())
        .unwrap_or("orchestrator"));
    if let Some(name) = meta_in.get("name").and_then(|n| n.as_str()) {
        local["metadata"]["name"] = json!(name);
    }
    for key in ["keywords", "topics", "categories", "methodologies"] {
        if let Some(arr) = ctx_in.get(key).filter(|a| a.is_array()) {
            local["context"][key] = arr.clone();
        }
    }

    // Payload with no typed slot -> content file (never dropped).
    let known_storage = ["db_shard_id", "vector_index_ref", "object_store_path", "compression_type"];
    let mut payload = serde_json::Map::new();
    if let Value::Object(st) = &storage_in {
        if st.keys().any(|k| known_storage.contains(&k.as_str())) {
            for k in known_storage {
                if let Some(x) = st.get(k) {
                    local["storage"][k] = x.clone();
                }
            }
        } else if !st.is_empty() {
            payload.insert("storage".to_string(), storage_in.clone());
        }
    }
    if let Value::Object(nl) = &nested_local {
        for (k, val) in nl {
            if !["metadata", "context", "storage", "hints", "integrity"].contains(&k.as_str()) {
                payload.insert(k.clone(), val.clone());
            }
        }
    }
    if let Some(d) = meta_in.get("description") {
        payload.insert("description".to_string(), d.clone());
    }
    if !payload.is_empty() && local["storage"]["object_store_path"].is_null() {
        let base = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let rel = format!(
            "flat_payload/{}-{}.json",
            type_name.to_lowercase(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let abs = std::path::Path::new(&base).join(&rel);
        if let Some(dir) = abs.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&abs, serde_json::to_vec_pretty(&Value::Object(payload)).unwrap_or_default()) {
            Ok(()) => local["storage"]["object_store_path"] = json!(rel),
            Err(e) => tracing::error!(path = %abs.display(), error = %e, "create_container: payload file write failed — payload not stored"),
        }
    }

    tracing::info!(container_type = %type_name, "create_container: normalized legacy flat container JSON");
    Ok(json!({
        "global_state": {
            "container_id": 0,
            "parent_id": parent_id,
            "child_ids": [],
            "child_count": 0,
            "version": 1
        },
        "local_state": local
    }))
}

#[async_trait::async_trait]
impl super::StoreAccess for ZseiStoreAdapter {
    async fn query(&self, query: serde_json::Value) -> Result<serde_json::Value, String> {
        let q: ZSEIQuery = serde_json::from_value(query).map_err(|e| e.to_string())?;
        let zsei = self.zsei.read().await;
        let result = zsei.query(q).await.map_err(|e| e.to_string())?;
        serde_json::to_value(result).map_err(|e| e.to_string())
    }

    async fn traverse(&self, request: serde_json::Value) -> Result<serde_json::Value, String> {
        let req: TraversalRequest = serde_json::from_value(request).map_err(|e| e.to_string())?;
        let zsei = self.zsei.read().await;
        let result = zsei.traverse(req).await.map_err(|e| e.to_string())?;
        serde_json::to_value(result).map_err(|e| e.to_string())
    }

    async fn create_container(
        &self,
        parent_id: u64,
        container: serde_json::Value,
    ) -> Result<u64, String> {
        // FLAT-SHAPE NORMALIZATION (2026-11-02 audit): several orchestrator sites
        // (auto-created categories, synthesized methodologies, voice identity)
        // passed a flat JSON ({container_type, metadata, context, storage}) that
        // does not deserialize into `Container` (needs global_state/local_state).
        // Their callers ignore the Err, so those containers were silently never
        // created. Normalize here — one place — and surface real failures.
        let container = normalize_container_json(parent_id, container)?;
        let c: Container = serde_json::from_value(container).map_err(|e| {
            tracing::error!(error = %e, "create_container: JSON does not form a Container");
            e.to_string()
        })?;
        let zsei = self.zsei.read().await;
        // Route through the query processor: it allocates the container id,
        // links the parent, and seeds version history.
        let result = zsei
            .query(ZSEIQuery::CreateContainer {
                parent_id,
                container: c,
            })
            .await
            .map_err(|e| e.to_string())?;
        match result {
            ZSEIQueryResult::ContainerID(id) => Ok(id),
            _ => Err("CreateContainer returned an unexpected result".to_string()),
        }
    }

    async fn add_relationship(&self, container_id: u64, relation: serde_json::Value) -> Result<(), String> {
        let relation: crate::types::container::Relation = serde_json::from_value(relation).map_err(|e| e.to_string())?;
        let zsei = self.zsei.read().await;
        zsei.query(ZSEIQuery::AddRelationship { container_id, relation }).await.map(|_| ()).map_err(|e| e.to_string())
    }

    async fn update_container(
        &self,
        container_id: u64,
        updates: serde_json::Value,
    ) -> Result<(), String> {
        let u: ContainerUpdate = serde_json::from_value(updates).map_err(|e| e.to_string())?;
        let zsei = self.zsei.read().await;
        let result = zsei
            .query(ZSEIQuery::UpdateContainer {
                container_id,
                updates: u,
            })
            .await
            .map_err(|e| e.to_string())?;
        match result {
            ZSEIQueryResult::Success => Ok(()),
            _ => Err("UpdateContainer returned an unexpected result".to_string()),
        }
    }

    async fn get_container(
        &self,
        container_id: u64,
    ) -> Result<Option<serde_json::Value>, String> {
        let zsei = self.zsei.read().await;
        let container = zsei
            .get_container(container_id)
            .await
            .map_err(|e| e.to_string())?;
        match container {
            Some(c) => serde_json::to_value(c)
                .map(Some)
                .map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    async fn search_by_keywords(
        &self,
        keywords: &[String],
        container_type: Option<&str>,
    ) -> Result<Vec<u64>, String> {
        let q = match container_type {
            Some("Methodology") => {
                ZSEIQuery::GetMethodologiesByKeywords {
                    keywords: keywords.to_vec(),
                }
            }
            Some("Blueprint") => {
                ZSEIQuery::SearchBlueprintsByKeywords {
                    keywords: keywords.to_vec(),
                }
            }
            other => ZSEIQuery::SearchContainersByKeywords {
                keywords: keywords.to_vec(),
                container_type: other.map(String::from),
                // JurisdictionRuleSet lookups are exact-match on a real
                // ISO-3166-1 alpha-2 region code ("eu", "gb", ...) — the
                // default "scan" strategy's length/stopword filter treats
                // any 2-char keyword as noise and silently drops it,
                // confirmed live to make every national-scope jurisdiction
                // lookup return zero results regardless of real content
                // existing. Every other caller keeps today's default
                // ("scan") behavior unchanged.
                // (a JurisdictionDecision is looked up by its own id: any looser match would take one decision for another)
                strategy: if matches!(other, Some("JurisdictionRuleSet") | Some("ChatSession") | Some("JurisdictionDecision") | Some("User")) {
                    Some("exact".to_string())
                } else {
                    None
                },
            },
        };
        let result = {
            let zsei = self.zsei.read().await;
            zsei.query(q).await.map_err(|e| e.to_string())?
        };
        match result {
            ZSEIQueryResult::Containers(mut ids) => {
                // a hit on a graph whose matching node is linked to a node of another graph also finds that graph (after the direct hits)
                if matches!(container_type, None | Some("ModalityGraph")) {
                    let base = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
                    let linked = super::cross_modal_nodes::graphs_linked_from_matching(std::path::Path::new(&base), &ids, keywords);
                    ids.extend(linked);
                }
                Ok(ids)
            }
            _ => Err("Keyword search returned an unexpected result".to_string()),
        }
    }

    async fn list_ids(&self, container_type: Option<&str>) -> Result<Vec<u64>, String> {
        let q = ZSEIQuery::SearchContainersByKeywords {
            keywords: Vec::new(),
            container_type: container_type.map(String::from),
            strategy: Some("all".to_string()),
        };
        let zsei = self.zsei.read().await;
        let result = zsei.query(q).await.map_err(|e| e.to_string())?;
        match result {
            ZSEIQueryResult::Containers(ids) => Ok(ids),
            _ => Err("list_ids returned an unexpected result".to_string()),
        }
    }

    async fn search_ranked(
        &self,
        keywords: &[String],
        container_type: Option<&str>,
    ) -> Result<Vec<u64>, String> {
        // Methodology / Blueprint searches have their own typed queries; everything else goes through the `token` strategy.
        if matches!(container_type, Some("Methodology") | Some("Blueprint")) {
            return self.search_by_keywords(keywords, container_type).await;
        }
        let q = ZSEIQuery::SearchContainersByKeywords {
            keywords: keywords.to_vec(),
            container_type: container_type.map(String::from),
            strategy: Some("token".to_string()),
        };
        let zsei = self.zsei.read().await;
        let result = zsei.query(q).await.map_err(|e| e.to_string())?;
        match result {
            ZSEIQueryResult::Containers(ids) => Ok(ids),
            _ => Err("Ranked keyword search returned an unexpected result".to_string()),
        }
    }

    async fn get_categories(&self, modality: &str) -> Result<Vec<u64>, String> {
        use crate::types::container::Modality;
        let m: Modality = serde_json::from_value(serde_json::Value::String(
            modality.to_string(),
        ))
        .map_err(|e| e.to_string())?;
        let zsei = self.zsei.read().await;
        let result = zsei
            .query(ZSEIQuery::GetCategories {
                modality: m,
                parent_category: None,
            })
            .await
            .map_err(|e| e.to_string())?;
        match result {
            ZSEIQueryResult::Containers(ids) => Ok(ids),
            _ => Err("GetCategories returned an unexpected result".to_string()),
        }
    }
}

#[cfg(test)]
mod normalize_tests {
    use super::normalize_container_json;
    use crate::types::container::{Container, ContainerType};

    #[test]
    fn flat_category_becomes_a_real_container() {
        let flat = serde_json::json!({
            "container_type": "Category",
            "modality": "Text",
            "metadata": { "name": "physics", "description": "auto" },
            "context": { "keywords": ["physics"], "topics": [] }
        });
        let v = normalize_container_json(0, flat).unwrap();
        let c: Container = serde_json::from_value(v).unwrap();
        assert_eq!(c.local_state.metadata.container_type, ContainerType::Category);
        assert_eq!(c.local_state.metadata.name.as_deref(), Some("physics"));
        assert_eq!(c.local_state.context.keywords, vec!["physics".to_string()]);
    }

    #[test]
    fn unknown_type_is_a_loud_error_not_a_silent_drop() {
        let flat = serde_json::json!({ "container_type": "NoSuchType" });
        assert!(normalize_container_json(0, flat).unwrap_err().contains("unknown container_type"));
    }

    #[test]
    fn full_shape_passes_through_untouched() {
        let full = serde_json::json!({ "global_state": {}, "local_state": {} });
        assert_eq!(normalize_container_json(5, full.clone()).unwrap(), full);
    }
}

#[cfg(test)]
mod two_pass_graph_tests {
    use super::two_pass_graph_created;

    /// 2026-12-18 (master prompt 0.13 B): exactly the creations whose judged pass is owed are queued.
    #[test]
    fn a_structural_creation_of_a_two_pass_pipeline_owes_its_judged_pass() {
        let wrapped = serde_json::json!({ "action": { "type": "CreateGraph", "analysis_result": {}, "judge": false } });
        assert_eq!(two_pass_graph_created(100, &wrapped), Some(100));
        assert_eq!(two_pass_graph_created(121, &wrapped), Some(121));
        // the flag not stated at all: structural on a two-pass pipeline (the judge is not forced on a creation any more)
        let unstated = serde_json::json!({ "action": { "type": "CreateGraph", "analysis": {} } });
        assert_eq!(two_pass_graph_created(100, &unstated), Some(100));
        // a bare action, as the registry passes some pipelines' input
        let bare = serde_json::json!({ "type": "CreateGraph", "analysis": {} });
        assert_eq!(two_pass_graph_created(121, &bare), Some(121));
    }

    #[test]
    fn nothing_else_owes_a_judged_pass() {
        // the action asked for the judge: it ran its judged parts itself
        let judged = serde_json::json!({ "action": { "type": "CreateGraph", "analysis_result": {}, "judge": true } });
        assert_eq!(two_pass_graph_created(100, &judged), None);
        assert_eq!(two_pass_graph_created(121, &judged), None);
        // another action of the same pipelines
        let analyse = serde_json::json!({ "action": { "type": "Analyze", "text": "x" } });
        assert_eq!(two_pass_graph_created(100, &analyse), None);
        // a single-pass pipeline's creation is judged inside itself (2026-12-30: image and control have no `EnrichGraph`; math and code are two-pass now)
        let other = serde_json::json!({ "action": { "type": "CreateGraph", "analysis": {} } });
        assert_eq!(two_pass_graph_created(102, &other), None);
        assert_eq!(two_pass_graph_created(122, &other), None);
        assert_eq!(two_pass_graph_created(9, &serde_json::json!({ "prompt": "x" })), None);
    }

    /// 2026-12-30 (W1.3c): the set is the 22 pipelines whose crates have an `EnrichGraph`; each owes its judged pass after a structural creation.
    #[test]
    fn every_pipeline_with_an_enrich_graph_owes_its_judged_pass() {
        let structural = serde_json::json!({ "action": { "type": "CreateGraph", "analysis": {} } });
        for pid in super::TWO_PASS_GRAPH_PIPELINES {
            assert_eq!(two_pass_graph_created(pid, &structural), Some(pid), "pipeline {pid}");
        }
        assert_eq!(super::TWO_PASS_GRAPH_PIPELINES.len(), 22);
        // geospatial's geocoding action makes a graph with no judge field: owed; any other action of geospatial is not a creation
        let geocode = serde_json::json!({ "action": { "type": "GeocodeReferences", "text": "x", "project_id": 1 } });
        assert_eq!(two_pass_graph_created(117, &geocode), Some(117));
        assert_eq!(two_pass_graph_created(105, &geocode), None);
        assert_eq!(two_pass_graph_created(117, &serde_json::json!({ "action": { "type": "ComputeRoute" } })), None);
    }

    /// 2026-12-30 (W1.3c): the adapter reads the new graph's id where the pipeline's output shape puts it, so the judged pass of every two-pass pipeline can be queued.
    /// Math, chemistry and dna nest it under `result`; a top-level read finds nothing for them.
    #[test]
    fn the_new_graph_id_is_found_for_every_two_pass_pipeline_in_its_own_shape() {
        use crate::orchestrator::graphs::file_reader::{graph_id_of, shape_of, Shape};
        for pid in super::TWO_PASS_GRAPH_PIPELINES {
            let output = match shape_of(pid) {
                Shape::Math | Shape::Wrapped => serde_json::json!({ "success": true, "result": { "graph_id": 77 } }),
                Shape::TextLike | Shape::Bare => serde_json::json!({ "success": true, "graph_id": 77 }),
            };
            assert_eq!(graph_id_of(pid, &output), Some(77), "pipeline {pid}");
        }
        let nested = serde_json::json!({ "success": true, "result": { "graph_id": 77 } });
        for pid in [105u64, 106, 107] {
            assert_eq!(nested.get("graph_id").and_then(|g| g.as_u64()), None, "a top-level read finds nothing for {pid}");
            assert_eq!(graph_id_of(pid, &nested), Some(77), "pipeline {pid}");
        }
    }
}
