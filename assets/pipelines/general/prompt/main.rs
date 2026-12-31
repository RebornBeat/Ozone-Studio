//! PromptPipeline - Pipeline #9
//! 
//! The core LLM interface that handles all model interactions.
//! Supports: API (Claude, OpenAI, etc.), GGUF (llama.cpp), ONNX (local), BitNet (1-bit)
//! 
//! Model selection is determined by config, NOT hardcoded.
//! Users can select models via the SettingsPipeline.
//!
//! v0.4.0 UPDATES:
//! - Added BitNet support (1-bit quantized models)
//! - Added context limit awareness
//! - Added token budget management
//!
//! NOTE: This is the LOW-LEVEL LLM call pipeline.
//! The FULL orchestration flow (14 stages from Master Alignment Report) is handled by:
//! - task_manager.Create() which orchestrates the full flow
//! - This pipeline is called at STAGE 11 during step execution
//!
//! For the full flow see: docs/PIPELINE_ORDER_OF_EVENTS.md

//! ═══════════════════════════════════════════════════════════════════════════
//! PIPELINE-9 MODEL-CALL CONTRACT (the standardized wire contract)
//! ═══════════════════════════════════════════════════════════════════════════
//! Callers (orchestrator, pipelines, serve mode) speak ONLY this shape:
//!   IN : { prompt, system_prompt?, temperature?, max_tokens?, … }
//!   OUT: { response, model_used, tokens_used?, finish_reason?, … }
//!
//! Wire protocols (HOW the request reaches a model) are adapters BEHIND this
//! contract, selected by config — never by callers. Adapters ship for:
//!   anthropic          — Anthropic Messages (/v1/messages)
//!   chat_completions   — OpenAI Chat Completions (/chat/completions)
//! Selection: ModelConfig.wire_protocol ("anthropic" | "chat_completions");
//! when unset, the endpoint URL is sniffed for backward compatibility.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

/// Run a local child process with a hard bound. The host sets
/// OZONE_PIPELINE_TIMEOUT_SECS a margin below its own kill of this process, so
/// the child dies first and cannot be left orphaned. Stdout and stderr drain on
/// their own threads so a large write cannot block on a full pipe. A kill is an
/// error, never partial output.
fn run_bounded_child(cmd: &mut std::process::Command) -> std::io::Result<std::process::Output> {
    run_bounded_child_stdin(cmd, None)
}

/// `run_bounded_child` with an optional stdin payload (host-managed CLI providers read the prompt from stdin: no argv-length limit, and
/// the prompt does not appear in the process list). The payload is written on its own thread and the pipe is then closed.
fn run_bounded_child_stdin(cmd: &mut std::process::Command, stdin_data: Option<Vec<u8>>) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let secs = env::var("OZONE_PIPELINE_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(285)
        .max(1);
    cmd.stdin(if stdin_data.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    if let Some(data) = stdin_data {
        if let Some(mut si) = child.stdin.take() {
            std::thread::spawn(move || {
                use std::io::Write;
                // A child that exits before reading everything closes the pipe: that surfaces through its exit status, not here.
                let _ = si.write_all(&data);
            });
        }
    }
    // PROGRESS-BASED (operator 2026-11-06): the reader threads stamp `activity` on every read (a local model prints tokens/log lines
    // as it works). The child is killed when it has been SILENT for `secs` (idle limit; OZONE_PIPELINE_TIMEOUT_SECS, default 285) —
    // or when it exceeds a very large safety ceiling (OZONE_LOCAL_MAX_SECS, default 7200). Taking long while producing output is
    // never a reason to kill it.
    let activity = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
    ));
    fn drain_stamped<R: Read + Send + 'static>(
        mut pipe: R,
        activity: std::sync::Arc<std::sync::atomic::AtomicU64>,
        tx: std::sync::mpsc::Sender<Vec<u8>>,
    ) {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        activity.store(
                            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
                            std::sync::atomic::Ordering::Relaxed,
                        );
                    }
                }
            }
            let _ = tx.send(buf);
        });
    }
    let (out_tx, out_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    if let Some(p) = child.stdout.take() {
        drain_stamped(p, activity.clone(), out_tx);
    }
    let (err_tx, err_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    if let Some(p) = child.stderr.take() {
        drain_stamped(p, activity.clone(), err_tx);
    }
    let max_secs: u64 = env::var("OZONE_LOCAL_MAX_SECS").ok().and_then(|v| v.parse().ok()).filter(|v| *v > 0).unwrap_or(7200);
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let idle_ms = now_ms.saturating_sub(activity.load(std::sync::atomic::Ordering::Relaxed));
        if idle_ms >= secs * 1000 || started.elapsed().as_secs() >= max_secs {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("local child process killed: no output for {}s (idle limit {secs}s) after {}s running", idle_ms / 1000, started.elapsed().as_secs()),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let collect = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| {
        rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "pipe still open 5 seconds after the child exited; a grandchild process may hold it",
            )
        })
    };
    Ok(std::process::Output {
        status,
        stdout: collect(&out_rx)?,
        stderr: collect(&err_rx)?,
    })
}

/// Pipeline input
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptInput {
    pub prompt: String,
    pub system_prompt: Option<String>,
    pub context: Option<Vec<u64>>,  // Container IDs for RAG
    pub model_override: Option<String>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub stream: Option<bool>,
    /// Token budget for context (respects model's context_length)
    pub token_budget: Option<u32>,
    /// Pre-aggregated context string (from context_aggregation pipeline)
    pub aggregated_context: Option<String>,
    /// Per-call backend override (real multi-model routing) — unlike
    /// `model_override` above (just a model NAME string on the currently-
    /// configured backend), this can redirect the call to a genuinely
    /// different backend (e.g. bitnet for this one call, api for the rest
    /// of the run). Wire counterpart of orchestrator::ModelConfigOverride's
    /// connection fields.
    pub model_override_config: Option<ModelOverrideConfig>,
    /// OpenRouter unified `reasoning` control forwarded verbatim (e.g. `{"enabled": false}`); models/providers that do not support it
    /// ignore it. Used by the K-validation votes (config `[optimization] vote_reasoning = "off"`): a one-word vote was costing a median
    /// ~1,000 tokens of hidden reasoning. `None` = provider default (unchanged behaviour).
    #[serde(default)]
    pub reasoning: Option<serde_json::Value>,
    /// 2026-11-30 (M2): the calling pipeline's call-site label (e.g. text_sentence_list), carried to the host's `/model/call` so the call is
    /// captured under its real site. Absent = the caller did not say.
    #[serde(default)]
    pub call_site: Option<String>,
    /// 2026-12-30 (jurisdiction review finding 5): set ONLY by a review's own model calls: the id of the review being judged. It rides on the `/mcp/call`
    /// context so the host can ENSURE (not skip) that call: the host lets it through only while that review is in flight, and records it.
    #[serde(default)]
    pub origin_review_id: Option<String>,
    /// S19 / T5b (2026-12-01): the models this call must NOT use (a validation vote excludes the model that made the proposal it validates,
    /// as `model_used` labels). The field was missing, so serde DROPPED it from every nested call and `/model/call` never saw an exclusion:
    /// the proposing agent answered its own votes even after the host-side matcher was fixed (T5). Carried through unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_models: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelOverrideConfig {
    pub model_type: Option<String>,
    pub model_identifier: Option<String>,
    /// The CANDIDATE model's real context window, sent by the host's
    /// fallback walk per attempt (orchestrator/mod.rs). Without this field
    /// the override silently dropped it, so the pipeline sized budgets and
    /// truncation checks against the BASE config's window even when the
    /// walk had routed the call to a much smaller local model.
    #[serde(default)]
    pub context_length: Option<usize>,
    pub api_endpoint: Option<String>,
    pub api_key_env: Option<String>,
    pub api_key: Option<String>,
    pub wire_protocol: Option<String>,
    pub bitnet_cli_path: Option<String>,
    pub local_model_path: Option<String>,
}

/// Pipeline output
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PromptOutput {
    pub response: String,
    pub model_used: String,
    pub tokens_used: Option<u32>,
    pub finish_reason: Option<String>,
    /// Actual tokens in prompt (for tracking)
    pub prompt_tokens: Option<u32>,
    /// Whether context was truncated due to limits
    pub context_truncated: Option<bool>,
    /// Real generation throughput (tokens/sec) — BitNet only, from
    /// llama.cpp's own perf counters. None for API-backed calls (Anthropic/
    /// OpenAI/OpenRouter don't expose an equivalent local timing signal —
    /// left absent rather than fabricated).
    #[serde(default)]
    pub eval_tokens_per_sec: Option<f32>,
    #[serde(default)]
    pub prompt_eval_tokens_per_sec: Option<f32>,
    #[serde(default)]
    pub load_time_ms: Option<f32>,
    #[serde(default)]
    pub total_time_ms: Option<f32>,
    /// OpenAI-compatible path only: diagnostics read from the provider's own
    /// response fields, so an empty answer can be told apart as a provider
    /// fault or as our own output cap. Absent (not false) on other paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_null: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_reasoning: Option<bool>,
    /// Which response field carried the reasoning text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_field: Option<String>,
    /// The reasoning text itself, when present and non-empty — distinct from
    /// `reasoning_field` (which only names the key it came from). Lets a
    /// caller salvage a drafted answer when `response` is empty because our
    /// own cap cut generation short during reasoning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    /// The max_tokens value this call sent, or absent if none was sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens_sent: Option<u32>,
}

/// Model configuration (read from OzoneConfig)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub model_type: String,  // "api", "gguf", "onnx", "bitnet", "cli", "mcp"
    pub api_endpoint: Option<String>,
    pub api_key_env: Option<String>,
    /// Raw key value — only ever populated by a per-call model_override_config
    /// merge (see merge_override), never by load_model_config_from_env. The
    /// base/env path keeps using api_key_env + env::var(...) unchanged.
    #[serde(default)]
    pub api_key: Option<String>,
    pub api_model: Option<String>,
    pub local_model_path: Option<String>,
    pub context_length: usize,
    pub gpu_layers: Option<u32>,
    /// BitNet-specific: path to bitnet.cpp binary
    pub bitnet_cli_path: Option<String>,
    /// Named wire protocol: "anthropic" | "chat_completions".
    /// Unset → sniffed from the endpoint URL (backward compatible).
    #[serde(default)]
    pub wire_protocol: Option<String>,
}

/// Named wire protocols — the K-registry `model_call` family members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireProtocol {
    /// Anthropic Messages: system as top-level field, content blocks,
    /// `x-api-key` header, `anthropic-version` required.
    Anthropic,
    /// OpenAI Chat Completions: system as a message, `choices[0]`,
    /// `Authorization: Bearer` header.
    ChatCompletions,
}

impl WireProtocol {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "anthropic" | "messages" => Some(Self::Anthropic),
            "chat_completions" | "chatcompletions" | "openai" => Some(Self::ChatCompletions),
            _ => None,
        }
    }
}

/// Overlay a per-call override onto the env-derived base config. Every field
/// is independently optional — a step can redirect just the model_type
/// (e.g. switch to bitnet with its already-configured path) or a full
/// different backend (new endpoint + key + wire_protocol) in one shot.
fn merge_override(base: &ModelConfig, over: &ModelOverrideConfig) -> ModelConfig {
    let mut merged = base.clone();
    if let Some(v) = &over.model_type {
        merged.model_type = v.clone();
    }
    if let Some(v) = &over.model_identifier {
        merged.api_model = Some(v.clone());
    }
    if over.api_endpoint.is_some() {
        merged.api_endpoint = over.api_endpoint.clone();
    }
    if over.api_key_env.is_some() {
        merged.api_key_env = over.api_key_env.clone();
    }
    if over.api_key.is_some() {
        merged.api_key = over.api_key.clone();
    }
    if over.wire_protocol.is_some() {
        merged.wire_protocol = over.wire_protocol.clone();
    }
    if over.bitnet_cli_path.is_some() {
        merged.bitnet_cli_path = over.bitnet_cli_path.clone();
    }
    if over.local_model_path.is_some() {
        merged.local_model_path = over.local_model_path.clone();
    }
    if let Some(cl) = over.context_length {
        if cl > 0 {
            merged.context_length = cl;
        }
    }
    merged
}

/// Execute the prompt pipeline
/// Ask the host whether this provider request may leave (see the call site). A switch like every switch (default ON): an instance that
/// runs this binary standalone, with no host, sets OZONE_JURISDICTION_CHECK=off in its own environment. An unreachable host is NOT an allow.
async fn jurisdiction_clearance(input: &PromptInput, effective: &ModelConfig) -> Result<(), String> {
    let off = std::env::var("OZONE_JURISDICTION_CHECK")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"))
        .unwrap_or(false);
    if off {
        return Ok(());
    }
    let host = std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let mut payload = serde_json::to_value(input).unwrap_or(serde_json::Value::Null);
    if let Some(o) = payload.as_object_mut() {
        o.insert(
            "model_override_config".to_string(),
            serde_json::json!({ "api_endpoint": effective.api_endpoint, "model_type": effective.model_type }),
        );
    }
    let resp = reqwest::Client::new()
        .post(format!("{host}/jurisdiction/outbound/check"))
        .json(&serde_json::json!({ "pipeline_id": 9, "input": payload }))
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("jurisdiction check unreachable ({e}) — the provider request was NOT sent (an unjudged call is never let through)"))?;
    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("jurisdiction check unreadable ({e}) — the provider request was NOT sent"))?;
    if v.get("allow").and_then(|a| a.as_bool()) == Some(true) {
        Ok(())
    } else {
        Err(v
            .get("reason")
            .and_then(|r| r.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| "AWAITING_OPERATOR: jurisdiction check did not clear this call".to_string()))
    }
}

/// M2: send a nested call to the host's chain. No client timeout: an agent-backed model in the chain awaits its report by design.
async fn route_via_host_chain(input: &PromptInput) -> Result<PromptOutput, String> {
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let token = env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Err("nested model call: no OZONE_INTERNAL_TOKEN in this process, so it cannot be routed through the host's model chain — FAILED (paused, retried), never sent to an unchosen model".to_string());
    }
    let body = serde_json::json!({
        "call_site": input.call_site.clone(),
        "input": serde_json::to_value(input).map_err(|e| format!("nested model call: input not serialisable ({e})"))?,
        "trace_id": env::var("OZONE_TRACE_ID").ok().filter(|v| !v.is_empty()),
    });
    let resp = reqwest::Client::new()
        .post(format!("{host}/model/call"))
        .header("x-oz-internal", token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("nested model call: the host's /model/call is unreachable ({e})"))?;
    let status = resp.status();
    let v: serde_json::Value = resp.json().await.map_err(|e| format!("nested model call: unreadable /model/call reply (HTTP {status}): {e}"))?;
    if v.get("success").and_then(|b| b.as_bool()) != Some(true) {
        return Err(v.get("error").and_then(|e| e.as_str()).map(str::to_string).unwrap_or_else(|| format!("nested model call failed (HTTP {status})")));
    }
    let out = v.get("output").cloned().ok_or_else(|| "nested model call: /model/call returned no output".to_string())?;
    serde_json::from_value::<PromptOutput>(out).map_err(|e| format!("nested model call: output is not a pipeline-9 PromptOutput ({e})"))
}

/// The input to send down the user's chain after the model a call was PINNED to failed: no override, and the failed model excluded so the chain
/// does not hand the call straight back to it.
fn input_for_chain_after(mut input: PromptInput, failed: &str) -> PromptInput {
    input.model_override_config = None;
    let mut ex = input.exclude_models.take().unwrap_or_default();
    if !failed.is_empty() && !ex.iter().any(|e| e == failed) { ex.push(failed.to_string()); }
    input.exclude_models = (!ex.is_empty()).then_some(ex);
    input
}

/// One rule for every call (2026-12-13, operator: "it should fall back"; ZCode spec mxlb8136jflq). A nested call PINNED to a model (a per-walk
/// or per-call choice) asks that model first; when it fails, the call goes down the user's chain like any other, without that model. An empty
/// chain therefore still means "no fallback". A jurisdiction hold is not a failure: it is returned as it is and waits for the operator.
pub async fn execute(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let direct = std::env::var("OZONE_PROMPT_DIRECT").map(|v| v.trim() == "1").unwrap_or(false);
    let walk_pin: Option<ModelOverrideConfig> = std::env::var("OZONE_MODEL_OVERRIDE_JSON").ok().filter(|v| !v.trim().is_empty()).and_then(|v| serde_json::from_str(&v).ok());
    let pinned = input.model_override_config.as_ref().or(walk_pin.as_ref())
        .and_then(|o| o.model_identifier.clone().or_else(|| o.api_endpoint.clone()));
    // the host's own pipeline-9 process runs the model it was told to (the HOST walks the chain for it): never recurse
    let retry = (!direct && pinned.is_some()).then(|| input.clone());
    match execute_one(input, config).await {
        Err(why) if retry.is_some() && !why.starts_with("AWAITING_OPERATOR") => {
            let failed = pinned.unwrap_or_default();
            eprintln!("[prompt pipeline] nested call: the pinned model '{failed}' failed ({why}) — going down the user's chain without it");
            route_via_host_chain(&input_for_chain_after(retry.unwrap(), &failed)).await.map_err(|e| format!("pinned model '{failed}' failed: {why}; then the chain: {e}"))
        }
        other => other,
    }
}

async fn execute_one(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    // 2026-11-30 (M2; §A row 69-D): a NESTED call (a modality pipeline's call site → this binary) with no per-call and no per-walk model goes
    // through the host's user-defined chain (`/model/call`) instead of the bare base config. Pipeline 9 spawned by the host itself carries
    // OZONE_PROMPT_DIRECT=1 and runs directly (no recursion). A failure is returned as a failure (the caller pauses and retries).
    let walk_override_set = std::env::var("OZONE_MODEL_OVERRIDE_JSON").map(|v| !v.trim().is_empty()).unwrap_or(false);
    let direct = std::env::var("OZONE_PROMPT_DIRECT").map(|v| v.trim() == "1").unwrap_or(false);
    if input.model_override_config.is_none() && !walk_override_set && !direct {
        return route_via_host_chain(&input).await;
    }
    // A per-call override (real multi-model routing) takes precedence over
    // the process's env-derived base config for this call only — nothing
    // process-wide is mutated, so concurrent serve-mode requests each get
    // their own effective config.
    let effective_owned;
    // PER-WALK MODEL (edit #561): a call with no override of its own follows the walk's model (set by the host as OZONE_MODEL_OVERRIDE_JSON for
    // every pipeline the walk spawns — this includes the modality pipelines' internal prompt calls). An explicit per-call override still wins.
    let walk_override: Option<ModelOverrideConfig> = if input.model_override_config.is_none() {
        std::env::var("OZONE_MODEL_OVERRIDE_JSON").ok().filter(|v| !v.trim().is_empty()).and_then(|v| serde_json::from_str(&v).ok())
    } else {
        None
    };
    let effective: &ModelConfig = match input.model_override_config.as_ref().or(walk_override.as_ref()) {
        Some(over) => {
            effective_owned = merge_override(config, over);
            &effective_owned
        }
        None => config,
    };

    // Check if prompt + context exceeds context_length
    let estimated_tokens = estimate_tokens(&input, effective);
    let context_truncated = estimated_tokens > effective.context_length;

    // Determine which model to use
    let model_type = effective.model_type.clone();

    // JURISDICTION (phase 3): this binary is where model content actually LEAVES the machine. It also runs when a modality / zero-shot
    // pipeline spawns it directly (never crossing the host's registry seam), so the clearance is asked of the host HERE, once per provider
    // request: same gate (agreements, destination region, personal-data shapes, operator approvals). A held or unjudgeable call is NOT sent.
    // A `cli` model (a host-managed CLI agent: codex / claude / zcode) sends the same content to its vendor, so it is judged by the same gate;
    // its destination is `api_endpoint = cli:<name>` (a policy `providers` row, else the unlisted-endpoint region).
    // An `mcp` model is NOT cleared here: it is a tool call through the host's `/mcp/call`, and THAT hop judges the tool's real destination
    // (its sidecar endpoint / `tool_egress` row, or the agent's own-terms region) with the same gate, decision log and ledger.
    if model_type == "api" || model_type == "cli" {
        if let Err(held) = jurisdiction_clearance(&input, effective).await {
            return Err(held);
        }
    }

    let mut result = match model_type.as_str() {
        "api" => execute_api(input, effective).await,
        "gguf" => execute_gguf(input, effective).await,
        "onnx" => execute_onnx(input, effective).await,
        "bitnet" => execute_bitnet(input, effective).await,
        "cli" => execute_cli(input, effective).await,
        "mcp" => execute_mcp(input, effective).await,
        _ => Err(format!("Unsupported model type: {}", model_type)),
    };

    // Add context_truncated info to output
    if let Ok(ref mut output) = result {
        output.context_truncated = Some(context_truncated);
    }

    result
}

/// Estimate token count for the input (rough approximation)
fn estimate_tokens(input: &PromptInput, config: &ModelConfig) -> usize {
    // Rough estimation: ~4 chars per token for English text
    let chars_per_token = 4;
    
    let mut total_chars = input.prompt.len();
    
    if let Some(ref system) = input.system_prompt {
        total_chars += system.len();
    }
    
    if let Some(ref context) = input.aggregated_context {
        total_chars += context.len();
    }
    
    total_chars / chars_per_token
}

/// Execute using API-based model (Claude, OpenAI, etc.)
async fn execute_api(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let endpoint = config.api_endpoint.as_ref()
        .ok_or("API endpoint not configured")?;
    
    let api_key = if let Some(k) = &config.api_key {
        k.clone()
    } else {
        let api_key_env = config.api_key_env.as_ref()
            .ok_or("API key env var not configured")?;
        env::var(api_key_env)
            .map_err(|_| format!("API key not found in env var: {}", api_key_env))?
    };
    
    // Clone: input is borrowed by the wire calls below — a by-value move
    // here would partially move it.
    let model = input.model_override.clone()
        .or_else(|| config.api_model.clone())
        .ok_or("No model specified")?;
    
    // Build request via the NAMED wire protocol when configured; sniff the
    // endpoint URL otherwise (backward compatibility).
    let wire = config
        .wire_protocol
        .as_deref()
        .and_then(WireProtocol::parse)
        .unwrap_or_else(|| {
            if endpoint.contains("anthropic") {
                WireProtocol::Anthropic
            } else {
                WireProtocol::ChatCompletions
            }
        });

    let response = match wire {
        WireProtocol::Anthropic => call_anthropic_api(
            endpoint,
            &api_key,
            &model,
            &input,
        ).await?,
        WireProtocol::ChatCompletions => {
            // ROUTER MEMBERS (operator 2026-11-05): `openrouter/*` rotates its member models and the requested id says nothing about who
            // answered. If the SERVED member is not a chat model (safety classifier, music, embedding ... — same markers as the host's
            // model_windows::NON_CHAT_ID_MARKERS), its text is not an answer: re-call so the router re-picks (bounded; the router stays
            // the model, nothing is promoted above it). Every caller — including modality pipelines that nest this binary — gets this.
            let is_router = model.starts_with("openrouter/");
            // PROVEN-IN-SLOT (operator 2026-11-05): inside the `openrouter/free` slot only — if the ledger shows a concrete `:free`
            // model with a PROVEN record (>= 30 attempts, >= 70% success, still listed free in the live catalog, a chat model), call
            // IT first; any failure / empty / non-chat answer falls through to the router itself. The fallback chain is untouched.
            let mut early: Option<PromptOutput> = None;
            if model == "openrouter/free" && env::var("OZONE_PROVEN_FIRST").map(|v| v != "0").unwrap_or(true) {
                for proven in proven_free_models() {
                    match call_openai_api(endpoint, &api_key, &proven, &input).await {
                        Ok(r) if !r.response.trim().is_empty() && !served_is_non_chat(&r.model_used) => {
                            early = Some(r);
                            break;
                        }
                        Ok(_) => eprintln!("prompt pipeline: proven free model {} returned an unusable answer — trying the next proven model / openrouter/free", proven),
                        Err(e) => eprintln!("prompt pipeline: proven free model {} failed ({}) — trying the next proven model / openrouter/free", proven, e.chars().take(160).collect::<String>()),
                    }
                }
            }
            if let Some(r) = early {
                r
            } else {
                let mut attempt = 0u32;
                loop {
                    let r = call_openai_api(endpoint, &api_key, &model, &input).await?;
                    attempt += 1;
                    if is_router && attempt < 4 && served_is_non_chat(&r.model_used) {
                        eprintln!("prompt pipeline: router served a non-chat member ({}) — re-calling (attempt {}/3)", r.model_used, attempt);
                        continue;
                    }
                    break r;
                }
            }
        }
    };

    Ok(response)
}

const NON_CHAT_ID_MARKERS: &[&str] = &[
    "guard", "moderation", "shield", "safety", "classif", "lyria", "embed", "rerank", "whisper", "tts", "image", "imagen", "veo",
];

fn served_is_non_chat(id: &str) -> bool {
    let l = id.to_lowercase();
    !l.starts_with("openrouter/") && NON_CHAT_ID_MARKERS.iter().any(|m| l.contains(m))
}

/// The proven concrete `:free` model, if any, read from the derived `model_calls/model_stats.json` (ledger fallback) and the live catalog
/// (`model_catalog.json`): >= 30 attempts, >= 70% success, listed free, a chat model. Best success rate first, then most attempts.
/// Unreadable/garbled ledger rows are skipped. `None` => the router handles the call.
fn proven_free_models_opt() -> Option<Vec<String>> {
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let catalog: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/model_catalog.json")).ok()?).ok()?;
    // `entries` is a list of {id, context_length, max_completion_tokens, is_free} (a keyed object is accepted too).
    let free_ids: std::collections::HashSet<String> = match catalog.get("entries")? {
        serde_json::Value::Array(a) => a
            .iter()
            .filter(|e| e.get("is_free").and_then(|f| f.as_bool()).unwrap_or(false))
            .filter_map(|e| e.get("id").and_then(|i| i.as_str()).map(String::from))
            .collect(),
        serde_json::Value::Object(o) => o
            .iter()
            .filter(|(_, e)| e.get("is_free").and_then(|f| f.as_bool()).unwrap_or(false))
            .map(|(k, _)| k.clone())
            .collect(),
        _ => return None,
    };
    // Per-model (attempts, successes). PRIMARY: the host's derived `model_calls/model_stats.json` (~10 KB, rewritten after every
    // recorded row). FALLBACK (file absent, e.g. first boot): parse the ledger itself — it is 29 MB and ~90% prompt bodies, so this is
    // the slow path.
    let mut stats: std::collections::HashMap<String, (u64, u64)> = std::collections::HashMap::new();
    let derived = std::fs::read_to_string(format!("{dir}/model_calls/model_stats.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if let Some(models) = derived.as_ref().and_then(|d| d.get("models")).and_then(|m| m.as_object()) {
        for (m, e) in models {
            if m.ends_with(":free") {
                // RECENT window first (the host writes recent_* over the last OZONE_PROVEN_RECENT_DAYS days, default 7) so an old
                // outage cannot disqualify a model that works now; all-time counts only if the file predates the recent fields.
                let attempts = e.get("recent_attempts").and_then(|v| v.as_u64()).or_else(|| e.get("attempts").and_then(|v| v.as_u64())).unwrap_or(0);
                let successes = e.get("recent_successes").and_then(|v| v.as_u64()).or_else(|| e.get("successes").and_then(|v| v.as_u64())).unwrap_or(0);
                stats.insert(m.clone(), (attempts, successes));
            }
        }
    } else {
        let ledger = std::fs::read_to_string(format!("{dir}/model_calls/model_ledger.jsonl")).ok()?;
        for line in ledger.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let (Some(m), Some(k)) = (v.get("model").and_then(|m| m.as_str()), v.get("kind").and_then(|k| k.as_str())) else { continue };
            if !m.ends_with(":free") {
                continue;
            }
            let e = stats.entry(m.to_string()).or_insert((0, 0));
            e.0 += 1;
            if k == "success" {
                e.1 += 1;
            }
        }
    }
    let mut ranked: Vec<(f64, u64, String)> = Vec::new();
    for (m, (attempts, successes)) in stats {
        if attempts < 30 || successes * 10 < attempts * 7 || served_is_non_chat(&m) {
            continue;
        }
        if !free_ids.contains(&m) {
            continue;
        }
        ranked.push((successes as f64 / attempts as f64, attempts, m));
    }
    // best success rate first, then most evidence; EVERY qualifying model is a candidate (no count cap)
    ranked.sort_by(|a, b| (b.0, b.1).partial_cmp(&(a.0, a.1)).unwrap_or(std::cmp::Ordering::Equal));
    Some(ranked.into_iter().map(|r| r.2).collect())
}

/// Every PROVEN concrete `:free` model, best first (see `proven_free_models_opt`); empty when none qualifies or data is unavailable.
fn proven_free_models() -> Vec<String> {
    proven_free_models_opt().unwrap_or_default()
}

/// Call Anthropic API (Claude)

// ============================================================================
// CROSS-PROCESS OPENROUTER PER-MINUTE LIMITER (2026-11-01)
// ============================================================================
// The free pool is limited per MINUTE account-wide (`free-models-per-min`),
// and every model call in the system ends in a process running THIS binary:
// the host walk spawns it, and modality binaries spawn it as a nested child.
// A per-process limiter would not see the other processes, so the bucket is a
// sliding-window file under a directory every process agrees on
// (OZONE_LIMITER_DIR, set by the host executor; else OZONE_ZSEI_DATA_DIR/
// model_calls; else ./zsei_data/model_calls). Mutual exclusion is a lock file
// created with O_EXCL (std only; a lock older than 10 s is treated as stale).
// Acquire WAITS for a slot instead of failing; it is bounded by an overall
// deadline (OZONE_LIMITER_DEADLINE_SECS, default 150) after which the call
// proceeds and the provider/host 429 handling decides — a waiting call is
// never silently dropped. A 429 pushes the whole bucket forward
// (`blocked_until_ms`) from Retry-After / X-RateLimit-Reset, so the other
// processes stop sending too. OZONE_OPENROUTER_RPM (default 20, 0 = off).

fn limiter_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn limiter_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("OZONE_LIMITER_DIR") {
        if !d.is_empty() {
            return std::path::PathBuf::from(d);
        }
    }
    let base = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    std::path::Path::new(&base).join("model_calls")
}

/// Only OpenRouter's free pool is rate limited per minute. Paid/direct
/// providers and local models are untouched.
fn is_limited_endpoint(endpoint: &str, model: &str) -> bool {
    endpoint.contains("openrouter.ai") && (model.ends_with(":free") || model.starts_with("openrouter/"))
}

struct LimiterLock(std::path::PathBuf);
impl Drop for LimiterLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn limiter_lock(dir: &std::path::Path) -> Option<LimiterLock> {
    let path = dir.join("openrouter_bucket.lock");
    for _ in 0..400 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Some(LimiterLock(path)),
            Err(_) => {
                if let Ok(md) = std::fs::metadata(&path) {
                    if let Ok(m) = md.modified() {
                        if m.elapsed().map(|e| e.as_secs() > 10).unwrap_or(false) {
                            let _ = std::fs::remove_file(&path);
                            continue;
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
        }
    }
    None
}

/// S20 decided (CC, 2026-12-01, operator: "you decide"): ONE local CLI inference per model file at a time, across every process. The
/// concurrent-vote route (4 votes at once) spawned 4 llama-cli processes against one local model on the same CPU, and each vote took
/// 219–334 s instead of ~10–30 s alone. Concurrent votes stay concurrent for remote models, agents and a keep-warm server (it queues its
/// own requests); for the CLI spawn path the votes now QUEUE here. The lock file holds the owner's pid; a lock whose pid is gone is stale
/// (no age limit — an inference may legitimately run for minutes). Waiting is unbounded (never kill — pause semantics), logged every 60 s.
async fn local_cli_lock(model_path: &str) -> LimiterLock {
    use std::hash::{Hash, Hasher};
    let dir = limiter_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    model_path.hash(&mut h);
    let path = dir.join(format!("local_cli_{:016x}.lock", h.finish()));
    let started = std::time::Instant::now();
    let mut last_log = 0u64;
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write;
                let _ = write!(f, "{}", std::process::id());
                return LimiterLock(path);
            }
            Err(_) => {
                let owner = std::fs::read_to_string(&path).ok().and_then(|t| t.trim().parse::<u32>().ok());
                let alive = owner.map(|pid| std::path::Path::new(&format!("/proc/{pid}")).exists()).unwrap_or(true);
                if !alive {
                    let _ = std::fs::remove_file(&path);
                    continue;
                }
                let waited = started.elapsed().as_secs();
                if waited >= last_log + 60 {
                    last_log = waited;
                    eprintln!("prompt: local model busy (another inference on {model_path}) — queued {waited} s (S20: one local CLI inference at a time)");
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        }
    }
}

fn limiter_load(dir: &std::path::Path) -> (Vec<u64>, u64) {
    let raw = std::fs::read_to_string(dir.join("openrouter_bucket.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
    let stamps = v["stamps"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
        .unwrap_or_default();
    (stamps, v["blocked_until_ms"].as_u64().unwrap_or(0))
}

fn limiter_save(dir: &std::path::Path, stamps: &[u64], blocked_until_ms: u64) {
    let body = serde_json::json!({ "stamps": stamps, "blocked_until_ms": blocked_until_ms }).to_string();
    let tmp = dir.join(format!("openrouter_bucket.json.tmp{}", std::process::id()));
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("openrouter_bucket.json"));
    }
}

/// Wait for a free slot in the shared per-minute window. Returns the
/// milliseconds waited. Never fails: lock trouble or the deadline lets the
/// call proceed (logged), because the host's 429 handling is the backstop.
async fn openrouter_limiter_acquire() -> u64 {
    let rpm: usize = std::env::var("OZONE_OPENROUTER_RPM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    if rpm == 0 {
        return 0;
    }
    let deadline_ms: u64 = std::env::var("OZONE_LIMITER_DEADLINE_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(150)
        * 1000;
    let dir = limiter_dir();
    let _ = std::fs::create_dir_all(&dir);
    let started = limiter_now_ms();
    loop {
        let wait_ms;
        {
            let lock = limiter_lock(&dir).await;
            if lock.is_none() {
                eprintln!("prompt pipeline: rate limiter lock unavailable — proceeding without the shared bucket");
                return limiter_now_ms().saturating_sub(started);
            }
            let (mut stamps, blocked_until) = limiter_load(&dir);
            let now = limiter_now_ms();
            stamps.retain(|t| now.saturating_sub(*t) < 60_000);
            let blocked = blocked_until.saturating_sub(now);
            if blocked == 0 && stamps.len() < rpm {
                stamps.push(now);
                limiter_save(&dir, &stamps, blocked_until);
                return now.saturating_sub(started);
            }
            wait_ms = if blocked > 0 {
                blocked
            } else {
                stamps.iter().min().map(|o| (o + 60_000).saturating_sub(now)).unwrap_or(500)
            };
            limiter_save(&dir, &stamps, blocked_until);
        }
        let elapsed = limiter_now_ms().saturating_sub(started);
        if elapsed + wait_ms > deadline_ms {
            eprintln!(
                "prompt pipeline: rate limiter deadline reached after {} ms — proceeding; the host 429 handling decides",
                elapsed
            );
            return elapsed;
        }
        eprintln!(
            "prompt pipeline: OpenRouter per-minute window full ({} rpm) — waiting {} ms for a slot",
            rpm, wait_ms
        );
        tokio::time::sleep(std::time::Duration::from_millis(wait_ms.min(5000) + 20)).await;
    }
}

/// A 429 pushes the shared bucket forward so the other processes stop too.
async fn openrouter_limiter_penalize(delay_ms: u64) {
    let dir = limiter_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Some(_lock) = limiter_lock(&dir).await {
        let (stamps, blocked_until) = limiter_load(&dir);
        let until = (limiter_now_ms() + delay_ms).max(blocked_until);
        limiter_save(&dir, &stamps, until);
    }
}

/// Delay in ms from the provider's own headers: `retry-after` (seconds) or
/// `x-ratelimit-reset` (OpenRouter sends a ms epoch; seconds epoch and a
/// relative seconds value are also decoded). None when neither is present.
fn retry_delay_ms(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let now = limiter_now_ms();
    let get = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<f64>().ok());
    if let Some(s) = get("retry-after") {
        return Some((s * 1000.0) as u64);
    }
    if let Some(r) = get("x-ratelimit-reset") {
        let r = r as u64;
        return Some(if r > 1_000_000_000_000 {
            r.saturating_sub(now)
        } else if r > 1_000_000_000 {
            (r * 1000).saturating_sub(now)
        } else {
            r * 1000
        });
    }
    None
}

/// Error text for a non-success HTTP status, shaped "HTTP <code>: <message>".
/// The message is the provider's error.message when it has one, else the raw
/// body. Cut to 300 characters with an explicit marker, so the host reads the
/// status and the cause from one string.
fn http_error_text(status: reqwest::StatusCode, body: &str) -> String {
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["error"].as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| body.trim().to_string());
    let total = message.chars().count();
    let shown: String = message.chars().take(300).collect();
    if total > 300 {
        format!("HTTP {}: {} ... [truncated, {} chars total]", status.as_u16(), shown, total)
    } else {
        format!("HTTP {}: {}", status.as_u16(), shown)
    }
}

/// Per-request HTTP timeout (2026-11-04). The flat 120 s was applied even to tiny stage-2 validation calls: one hung provider burned 120 s per
/// fallback candidate, ~10 min per call across a 5-model chain, and a one-sentence prompt hit the 30-min watchdog. Derived from the PROMPT
/// SIZE (never from `max_tokens` — that is a caller hint, not a cap, and deriving a wait from it made small hints shorten the wait for
/// reasoning models; doctrine audit #31): floor 90 s + 1 s per 2,000 prompt characters, cap 600 s. `OZONE_PROMPT_TIMEOUT_SECS` overrides.
/// This bounds WAITING, never the response length (no response cap).
fn request_timeout(input: &PromptInput) -> std::time::Duration {
    if let Some(v) = std::env::var("OZONE_PROMPT_TIMEOUT_SECS").ok().and_then(|v| v.parse::<u64>().ok()) {
        return std::time::Duration::from_secs(v.max(5));
    }
    let size = input.prompt.len() + input.system_prompt.as_ref().map(|s| s.len()).unwrap_or(0);
    std::time::Duration::from_secs((90 + (size as u64) / 2000).clamp(90, 600))
}

/// Anthropic's API REQUIRES `max_tokens`. The doctrine is "no response cap" (a caller's `max_tokens` is a hint, never a cap), so the
/// value sent is the model family's real output ceiling, not the old hidden 4096 default or the caller's small hint (doctrine audit #7).
/// Unknown families keep the conservative 4096; `OZONE_ANTHROPIC_MAX_TOKENS` overrides.
fn anthropic_max_output(model: &str) -> u64 {
    if let Some(v) = std::env::var("OZONE_ANTHROPIC_MAX_TOKENS").ok().and_then(|v| v.parse::<u64>().ok()) {
        return v;
    }
    let m = model.to_lowercase();
    if m.contains("opus-4") || m.contains("sonnet-4") || m.contains("haiku-4") || m.contains("-5") || m.contains("fable") {
        32_000 // below every 4.x/5.x family's real ceiling
    } else if m.contains("3-5") || m.contains("3.5") {
        8_192
    } else {
        4_096
    }
}

async fn call_anthropic_api(
    endpoint: &str,
    api_key: &str,
    model: &str,
    input: &PromptInput,
) -> Result<PromptOutput, String> {
    // reqwest's default client has NO request timeout — a stalled
    // connection (dead peer, silent rate-limit, network black-hole) hung
    // this call forever with nothing surfacing to the caller. 120s is
    // generous for real generation latency while still bounding it.
    let client = reqwest::Client::builder()
        .timeout(request_timeout(input))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;
    
    // Build messages
    let mut messages = vec![];
    
    if let Some(system) = &input.system_prompt {
        // Anthropic uses system as top-level field, not in messages
        messages.push(serde_json::json!({
            "role": "user",
            "content": input.prompt.clone()
        }));
    } else {
        messages.push(serde_json::json!({
            "role": "user", 
            "content": input.prompt.clone()
        }));
    }
    
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "max_tokens": anthropic_max_output(model), // the model's real output ceiling — NOT the caller's hint, NOT a hidden 4096 (audit #7)
    });
    
    if let Some(system) = &input.system_prompt {
        body["system"] = serde_json::json!(system);
    }
    
    if let Some(temp) = input.temperature {
        body["temperature"] = serde_json::json!(temp);
    }
    
    let response = client
        .post(endpoint)
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                format!("Request timed out (client timeout): {}", e)
            } else {
                format!("Request failed: {}", e)
            }
        })?;
    
    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        return Err(http_error_text(status, &error_text));
    }
    
    let result: serde_json::Value = response.json().await
        .map_err(|e| format!("Failed to parse response: {}", e))?;
    
    // Extract response from Anthropic format. Search every content block
    // for the first one with type=="text" rather than blindly indexing 0 —
    // a response can carry non-text blocks first (e.g. a `thinking` block
    // under extended-thinking configs), which would silently read as empty
    // content despite the real answer sitting in a later block.
    let content = result["content"]
        .as_array()
        .and_then(|blocks| {
            blocks
                .iter()
                .find(|b| b["type"].as_str() == Some("text"))
        })
        .and_then(|b| b["text"].as_str())
        .unwrap_or("")
        .to_string();

    let tokens = result["usage"]["output_tokens"]
        .as_u64()
        .map(|t| t as u32);

    let finish_reason = result["stop_reason"]
        .as_str()
        .map(|s| s.to_string());

    // Diagnostic only, never changes behavior: when content still ends up
    // empty despite a successful (2xx) response, capture WHY so a future
    // debugging session doesn't have to re-derive it from scratch — the
    // caller-side retry/fallback (is_unusable_pipeline9_result and callers)
    // already handles the empty case correctly regardless of the reason.
    if content.trim().is_empty() {
        let block_types: Vec<String> = result["content"]
            .as_array()
            .map(|blocks| {
                blocks
                    .iter()
                    .map(|b| b["type"].as_str().unwrap_or("?").to_string())
                    .collect()
            })
            .unwrap_or_default();
        eprintln!(
            "prompt pipeline: Anthropic response had no usable text content \
             (stop_reason={:?}, content block types={:?})",
            finish_reason, block_types
        );
    }

    // Report the real model the API actually used, not just the identifier
    // requested — Anthropic's response echoes the resolved model at the top
    // level; fall back to the requested identifier only if that's absent.
    let actual_model = result["model"].as_str().unwrap_or(model).to_string();

    Ok(PromptOutput {
        response: content,
        model_used: actual_model,
        tokens_used: tokens,
        finish_reason,
        prompt_tokens: result["usage"]["input_tokens"].as_u64().map(|t| t as u32),
        context_truncated: None, // Set by execute() wrapper
        eval_tokens_per_sec: None,
        prompt_eval_tokens_per_sec: None,
        load_time_ms: None,
        total_time_ms: None,
        ..Default::default()
    })
}

/// Provider-side output cap for chat-completions calls: **none**.
/// A generated response is data — it is stored, graphed and reasoned over — and a
/// cap silently corrupts it (cut JSON, cut sentences, and on reasoning models an
/// empty answer because hidden thinking spent the whole budget). The caller's
/// `max_tokens` is therefore treated as an ANSWER-LENGTH HINT only (the prompt
/// itself already asks for brief/structured output) and is NOT sent. The provider
/// bounds output by the remaining context window; runaway generation is bounded
/// by the host watchdog, not by truncating the answer.
/// Opt-in escape hatch for an operator who really wants a hard provider cap:
/// `OZONE_API_FORCE_MAX_TOKENS=1` sends the caller's value unchanged.
fn effective_api_cap(input: &PromptInput) -> Option<u32> {
    if std::env::var("OZONE_API_FORCE_MAX_TOKENS").as_deref() == Ok("1") {
        input.max_tokens
    } else {
        None
    }
}

/// Call OpenAI-compatible API
fn stream_enabled() -> bool {
    env::var("OZONE_PROMPT_STREAM").map(|v| v != "0").unwrap_or(true)
}

/// (first-output limit, idle limit, safety ceiling) in seconds for a STREAMED call. A call is abandoned only when it produces no
/// content/reasoning for the limit (queue wait before the first token is allowed longer) — never merely for taking long while working.
fn stream_limits() -> (u64, u64, u64) {
    let get = |k: &str, d: u64| env::var(k).ok().and_then(|v| v.parse::<u64>().ok()).filter(|v| *v > 0).unwrap_or(d);
    (get("OZONE_PROMPT_FIRST_TOKEN_SECS", 300), get("OZONE_PROMPT_IDLE_SECS", 120), get("OZONE_PROMPT_MAX_SECS", 3600))
}

/// Liveness stamp for the HOST: `<limiter dir>/model_activity.stamp` is rewritten (throttled to once per 5 s unless `force`) whenever a
/// model call starts, streams output, or ends. The host's watchdogs read its mtime so a Stage that is steadily making model calls is
/// never killed merely for exceeding a wall-clock budget. Best-effort.
fn touch_model_activity(force: bool) {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = limiter_now_ms();
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    if !force && now.saturating_sub(last) < 5_000 {
        return;
    }
    LAST.store(now, std::sync::atomic::Ordering::Relaxed);
    let dir = limiter_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("model_activity.stamp"), now.to_string());
}

/// Read an OpenAI-compatible SSE stream to the end and return it as the SAME JSON shape a non-streamed response has
/// (`model`, `choices[0].message.{content,reasoning}`, `choices[0].finish_reason`, `usage`), so everything downstream is unchanged.
/// Keepalive comments (`: ...`) show the connection is alive but are NOT progress; content/reasoning deltas are.
async fn assemble_openai_stream(mut response: reqwest::Response, requested_model: &str) -> Result<serde_json::Value, String> {
    use std::time::{Duration, Instant};
    let (first_limit, idle_limit, max_total) = stream_limits();
    let started = Instant::now();
    let mut last_progress = Instant::now();
    let mut got_progress = false;
    let mut last_heartbeat = Instant::now();
    let mut pending: Vec<u8> = Vec::new();
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut reasoning_key = "reasoning";
    let mut finish: Option<String> = None;
    let mut model: Option<String> = None;
    let mut usage: Option<serde_json::Value> = None;
    let mut done = false;
    while !done {
        let limit = if got_progress { idle_limit } else { first_limit };
        let remaining = Duration::from_secs(limit).saturating_sub(last_progress.elapsed());
        if remaining.is_zero() || started.elapsed() > Duration::from_secs(max_total) {
            return Err(format!(
                "Request timed out (stalled: no output for {}s after {} chars; elapsed {}s)",
                limit,
                content.len() + reasoning.len(),
                started.elapsed().as_secs()
            ));
        }
        let chunk = match tokio::time::timeout(remaining.min(Duration::from_secs(30)), response.chunk()).await {
            Err(_) => {
                if last_heartbeat.elapsed() >= Duration::from_secs(30) {
                    eprintln!("prompt pipeline: waiting on {} — {}s elapsed, {} chars so far", requested_model, started.elapsed().as_secs(), content.len() + reasoning.len());
                    last_heartbeat = Instant::now();
                }
                continue;
            }
            Ok(Err(e)) => return Err(format!("Stream failed after {}s: {}", started.elapsed().as_secs(), e)),
            Ok(Ok(None)) => break,
            Ok(Ok(Some(c))) => c,
        };
        pending.extend_from_slice(&chunk);
        while let Some(pos) = pending.iter().position(|b| *b == b'\n') {
            let line_bytes: Vec<u8> = pending.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line_bytes).trim().to_string();
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            let Some(data) = line.strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                done = true;
                break;
            }
            let Ok(ev) = serde_json::from_str::<serde_json::Value>(data) else { continue };
            if let Some(err) = ev.get("error") {
                return Err(format!("Provider stream error: {}", err));
            }
            if let Some(m) = ev["model"].as_str() {
                model = Some(m.to_string());
            }
            if ev.get("usage").map_or(false, |u| !u.is_null()) {
                usage = Some(ev["usage"].clone());
            }
            let mut progressed = false;
            if let Some(ch) = ev["choices"].get(0) {
                let d = &ch["delta"];
                if let Some(c) = d["content"].as_str() {
                    if !c.is_empty() {
                        content.push_str(c);
                        progressed = true;
                    }
                }
                for f in ["reasoning", "reasoning_content"] {
                    if let Some(r) = d[f].as_str() {
                        if !r.is_empty() {
                            reasoning.push_str(r);
                            reasoning_key = f;
                            progressed = true;
                        }
                    }
                }
                if let Some(fr) = ch["finish_reason"].as_str() {
                    finish = Some(fr.to_string());
                }
            }
            if progressed {
                last_progress = Instant::now();
                got_progress = true;
                touch_model_activity(false);
            }
        }
        if last_heartbeat.elapsed() >= Duration::from_secs(30) {
            eprintln!("prompt pipeline: streaming {} — {}s elapsed, {} chars", requested_model, started.elapsed().as_secs(), content.len() + reasoning.len());
            last_heartbeat = Instant::now();
        }
    }
    let mut message = serde_json::Map::new();
    message.insert("content".to_string(), if content.is_empty() { serde_json::Value::Null } else { serde_json::json!(content) });
    if !reasoning.is_empty() {
        message.insert(reasoning_key.to_string(), serde_json::json!(reasoning));
    }
    Ok(serde_json::json!({
        "model": model.unwrap_or_else(|| requested_model.to_string()),
        "choices": [{"message": message, "finish_reason": finish}],
        "usage": usage.unwrap_or(serde_json::Value::Null),
    }))
}

async fn call_openai_api(
    endpoint: &str,
    api_key: &str,
    model: &str,
    input: &PromptInput,
) -> Result<PromptOutput, String> {
    // PROGRESS-BASED TIMEOUTS (operator 2026-11-06: "timeouts should not be a limiter as long as it is doing work"). The call is
    // STREAMED; there is NO total request deadline — it is abandoned only when it STALLS (no content/reasoning for the first-token /
    // idle limit) or hits a very large safety ceiling (OZONE_PROMPT_MAX_SECS, default 3600). `OZONE_PROMPT_STREAM=0` restores the
    // old single-shot request with the total `request_timeout` deadline.
    let streaming = stream_enabled();
    let client = if streaming {
        reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(30)).build()
    } else {
        // See call_anthropic_api's comment — same missing-timeout bug, same fix.
        reqwest::Client::builder().timeout(request_timeout(input)).build()
    }
    .map_err(|e| format!("Failed to build HTTP client: {}", e))?;
    
    let mut messages = vec![];
    
    if let Some(system) = &input.system_prompt {
        messages.push(serde_json::json!({
            "role": "system",
            "content": system
        }));
    }
    
    messages.push(serde_json::json!({
        "role": "user",
        "content": input.prompt.clone()
    }));
    
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
    });
    if streaming {
        body["stream"] = serde_json::json!(true);
        body["stream_options"] = serde_json::json!({"include_usage": true});
    }
    
    if let Some(eff) = effective_api_cap(input) {
        body["max_tokens"] = serde_json::json!(eff);
    }
    
    if let Some(temp) = input.temperature {
        body["temperature"] = serde_json::json!(temp);
    }
    if let Some(r) = &input.reasoning {
        body["reasoning"] = r.clone();
    }
    
    let limited = is_limited_endpoint(endpoint, model);
    if limited {
        let waited = openrouter_limiter_acquire().await;
        if waited > 0 {
            eprintln!("prompt pipeline: waited {} ms for an OpenRouter per-minute slot (model={})", waited, model);
        }
    }

    touch_model_activity(true);
    let response = client
        .post(endpoint)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                format!("Request timed out (client timeout): {}", e)
            } else {
                format!("Request failed: {}", e)
            }
        })?;
    
    if !response.status().is_success() {
        let status = response.status();
        let delay = retry_delay_ms(response.headers());
        let error_text = response.text().await.unwrap_or_default();
        let mut text = http_error_text(status, &error_text);
        if status.as_u16() == 429 {
            // Push the shared bucket forward so every process backs off, and
            // tell the host how long (machine-readable suffix, parsed by the
            // walk's cooldown). No header => a conservative 15 s default.
            let d = delay.unwrap_or(15_000).min(120_000);
            if limited {
                openrouter_limiter_penalize(d).await;
            }
            text.push_str(&format!(" [retry_after_ms={}]", d));
        }
        return Err(text);
    }
    
    let result: serde_json::Value = if streaming {
        assemble_openai_stream(response, model).await?
    } else {
        response.json().await.map_err(|e| format!("Failed to parse response: {}", e))?
    };
    touch_model_activity(true);
    
    let message = &result["choices"][0]["message"];
    // content may be JSON null or absent; both mean "no content field".
    let content_null = message.get("content").map_or(true, |c| c.is_null());
    let content = message["content"]
        .as_str()
        .unwrap_or("")
        .to_string();

    let tokens = result["usage"]["total_tokens"]
        .as_u64()
        .map(|t| t as u32);

    let finish_reason = result["choices"][0]["finish_reason"]
        .as_str()
        .map(|s| s.to_string());

    // Reasoning models carry their text in `reasoning` (OpenRouter) or
    // `reasoning_content` (other providers). Record which one carried it.
    let reasoning_field: Option<String> = ["reasoning", "reasoning_content"]
        .iter()
        .find(|f| message[**f].as_str().map_or(false, |s| !s.trim().is_empty()))
        .map(|f| f.to_string());
    // The actual reasoning text, not just which field carried it — a reasoning
    // model that exhausted our max_tokens cap still often drafted the real
    // answer here before being cut off (2026-10-08: this was previously
    // discarded after only computing reasoning_field/has_reasoning, so a
    // host-side salvage attempt reading for the text had nothing to read).
    let reasoning_text: Option<String> = reasoning_field
        .as_deref()
        .and_then(|f| message[f].as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let has_reasoning = reasoning_field.is_some();
    let completion_tokens = result["usage"]["completion_tokens"].as_u64();
    let reasoning_tokens = result["usage"]["completion_tokens_details"]["reasoning_tokens"].as_u64();
    let max_tokens_sent = effective_api_cap(input);

    // Report the real model that actually served this call, not just the
    // requested identifier — this matters specifically for "auto" routing
    // (e.g. OpenRouter's "openrouter/auto"), where the caller genuinely
    // doesn't know in advance which underlying model will handle the
    // request. OpenRouter's response includes the resolved model at the
    // top level; without reading it back, model_used always echoed
    // "openrouter/auto" regardless of what actually ran, making any
    // per-call model switch invisible even though it was really happening.
    let actual_model = result["model"].as_str().unwrap_or(model).to_string();

    // Diagnostic only, never changes behavior: the host decides retry and
    // fallback from the Ok result. These lines say WHY the content is empty,
    // from the provider's own fields.
    if content.trim().is_empty() {
        let message_preview = serde_json::to_string(message).unwrap_or_default();
        let message_preview: String = message_preview.chars().take(300).collect();
        eprintln!(
            "prompt pipeline: OpenAI-compatible response had no usable content \
             (finish_reason={:?}, message={})",
            finish_reason, message_preview
        );
        let absent = || "absent".to_string();
        eprintln!(
            "prompt pipeline: empty response model={} served={} finish_reason={} content_null={} has_reasoning={} completion_tokens={} reasoning_tokens={} max_tokens_sent={}",
            model,
            actual_model,
            finish_reason.as_deref().unwrap_or("absent"),
            content_null,
            has_reasoning,
            completion_tokens.map_or_else(absent, |v| v.to_string()),
            reasoning_tokens.map_or_else(absent, |v| v.to_string()),
            max_tokens_sent.map_or_else(absent, |v| v.to_string()),
        );
    }

    Ok(PromptOutput {
        response: content,
        model_used: actual_model,
        tokens_used: tokens,
        finish_reason,
        prompt_tokens: result["usage"]["prompt_tokens"].as_u64().map(|t| t as u32),
        context_truncated: None, // Set by execute() wrapper
        eval_tokens_per_sec: None,
        prompt_eval_tokens_per_sec: None,
        load_time_ms: None,
        total_time_ms: None,
        content_null: Some(content_null),
        has_reasoning: Some(has_reasoning),
        reasoning_field,
        reasoning_text,
        completion_tokens,
        reasoning_tokens,
        max_tokens_sent,
    })
}

/// Execute using GGUF model (llama.cpp compatible via candle)
/// 
/// Uses the candle crate for GGUF model loading and inference.
/// Supports quantized models (Q4_0, Q4_1, Q5_0, Q5_1, Q8_0, etc.)
async fn execute_gguf(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let model_path = config.local_model_path.as_ref()
        .ok_or("Local model path not configured")?;
    
    // Verify model file exists
    if !std::path::Path::new(model_path).exists() {
        return Err(format!("GGUF model not found at: {}", model_path));
    }
    
    // Build the prompt
    let prompt = build_prompt(&input);
    
    // GGUF execution via subprocess (using llama.cpp CLI if available)
    // This is a practical approach that works without complex bindings
    let llama_cli = std::env::var("LLAMA_CLI_PATH")
        .unwrap_or_else(|_| "llama-cli".to_string());

    // Same fix as execute_bitnet: never request more generation tokens than
    // this model's actual context window can reasonably support, regardless
    // of what the caller asked for (which may reflect a totally different,
    // larger model this step originally targeted before falling back here).
    // LOCAL RUNTIME: -n must be a number and the context window is a hard physical
    // limit, so generation is bounded by half the window (the other half holds the
    // prompt) — NOT by the caller's answer-length hint, which would cut real output.
    let max_tokens = ((config.context_length / 2).max(256) as u32).to_string();

    // Same anti-repetition fix as execute_bitnet (see its comment) — applies
    // equally to any local llama.cpp-served GGUF model.
    let (prompt_args, _prompt_file) = stage_prompt_args(&prompt);
    let output = run_bounded_child(std::process::Command::new(&llama_cli)
        .args(["-m", model_path])
        .args(&prompt_args)
        .args([
            "-n", &max_tokens,
            "--temp", &input.temperature.unwrap_or(0.7).to_string(),
            "-ngl", &config.gpu_layers.unwrap_or(0).to_string(),
            "-c", &config.context_length.to_string(),
            "--repeat-penalty", "1.3",
            "--repeat-last-n", "1024",
            "--no-display-prompt",
        ])
        );
    
    match output {
        Ok(result) => {
            if result.status.success() {
                let response = String::from_utf8_lossy(&result.stdout).to_string();
                let tokens = response.split_whitespace().count() as u32;
                
                Ok(PromptOutput {
                    response: response.trim().to_string(),
                    model_used: model_path.to_string(),
                    tokens_used: Some(tokens),
                    finish_reason: Some("stop".to_string()),
                    prompt_tokens: None, // Not available from CLI
                    context_truncated: None,
                    eval_tokens_per_sec: None,
                    prompt_eval_tokens_per_sec: None,
                    load_time_ms: None,
                    total_time_ms: None,
                    ..Default::default()
                })
            } else {
                let error = String::from_utf8_lossy(&result.stderr);
                Err(format!("GGUF inference failed: {}", error))
            }
        }
        Err(e) => {
            // Fallback: If llama-cli not available, provide helpful error
            if e.kind() == std::io::ErrorKind::NotFound {
                Err(format!(
                    "llama-cli not found. Install llama.cpp and set LLAMA_CLI_PATH, or use API models. Model path: {}",
                    model_path
                ))
            } else {
                Err(format!("Failed to execute GGUF model: {}", e))
            }
        }
    }
}

/// Execute using ONNX model via onnxruntime
/// 
/// Uses the ort crate for ONNX Runtime integration.
/// Supports transformer models exported to ONNX format.
async fn execute_onnx(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let model_path = config.local_model_path.as_ref()
        .ok_or("Local model path not configured")?;
    
    // Verify model file exists
    if !std::path::Path::new(model_path).exists() {
        return Err(format!("ONNX model not found at: {}", model_path));
    }
    
    // Build the prompt
    let prompt = build_prompt(&input);
    
    // ONNX execution via Python bridge (practical approach)
    // Uses transformers library with ONNX Runtime
    let python_script = format!(r#"
import sys
import json
try:
    from optimum.onnxruntime import ORTModelForCausalLM
    from transformers import AutoTokenizer
    
    model_path = "{}"
    prompt = '''{}'''
    max_tokens = {}
    temperature = {}
    
    tokenizer = AutoTokenizer.from_pretrained(model_path)
    model = ORTModelForCausalLM.from_pretrained(model_path)
    
    inputs = tokenizer(prompt, return_tensors="pt")
    outputs = model.generate(
        **inputs,
        max_new_tokens=max_tokens,
        temperature=temperature,
        do_sample=temperature > 0
    )
    
    response = tokenizer.decode(outputs[0], skip_special_tokens=True)
    # Remove the prompt from the response
    if response.startswith(prompt):
        response = response[len(prompt):].strip()
    
    print(json.dumps({{"response": response, "tokens": len(outputs[0])}}))
except ImportError as e:
    print(json.dumps({{"error": f"Missing dependency: {{e}}. Install: pip install optimum[onnxruntime] transformers"}}))
except Exception as e:
    print(json.dumps({{"error": str(e)}}))
"#, 
        model_path.replace("\\", "\\\\").replace("'", "\\'"),
        prompt.replace("\\", "\\\\").replace("'", "\\'"),
        (config.context_length / 2).max(256), // half the loaded window, like -n (no hidden 1024; audit #30)
        input.temperature.unwrap_or(0.7)
    );
    
    let output = run_bounded_child(std::process::Command::new("python3")
        .args(["-c", &python_script])
        );
    
    match output {
        Ok(result) => {
            let stdout = String::from_utf8_lossy(&result.stdout);
            
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                if let Some(error) = json.get("error").and_then(|e| e.as_str()) {
                    return Err(error.to_string());
                }
                
                let response = json.get("response")
                    .and_then(|r| r.as_str())
                    .unwrap_or("")
                    .to_string();
                let tokens = json.get("tokens")
                    .and_then(|t| t.as_u64())
                    .unwrap_or(0) as u32;
                
                Ok(PromptOutput {
                    response,
                    model_used: model_path.to_string(),
                    tokens_used: Some(tokens),
                    finish_reason: Some("stop".to_string()),
                    prompt_tokens: None, // Not available from Python bridge
                    context_truncated: None,
                    eval_tokens_per_sec: None,
                    prompt_eval_tokens_per_sec: None,
                    load_time_ms: None,
                    total_time_ms: None,
                    ..Default::default()
                })
            } else {
                Err(format!("Failed to parse ONNX output: {}", stdout))
            }
        }
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                Err("Python3 not found. ONNX execution requires Python with optimum[onnxruntime] installed.".to_string())
            } else {
                Err(format!("Failed to execute ONNX model: {}", e))
            }
        }
    }
}

/// Token metrics as printed by the llama.cpp family CLI on stderr:
///   llama_perf_context_print: prompt eval time =  487.15 ms /     5 tokens
///   llama_perf_context_print:        eval time = 7570.76 ms /    23 runs
/// These are counts from the model's ACTUAL tokenizer — proven, not
/// estimated. `runs` is generated tokens; the total line cross-checks
/// (prompt + completion == total).
struct BitnetTokenMetrics {
    prompt_tokens: u32,
    completion_tokens: u32,
    /// Model load time (ms) — separate from generation time. Dominates wall
    /// time for short generations (confirmed: ~1.9s load vs ~2.5s eval for a
    /// 19-token completion in a live test), so must never be folded into a
    /// tokens/sec figure derived from wall-clock duration.
    load_time_ms: Option<f32>,
    /// Prompt-processing throughput (tokens/sec), llama.cpp's own perf
    /// counter — not derived from wall-clock.
    prompt_eval_tokens_per_sec: Option<f32>,
    /// Generation throughput (tokens/sec) — the actual "tokens output per
    /// second" figure: how fast the model generates, excluding load and
    /// prompt-processing time.
    eval_tokens_per_sec: Option<f32>,
    total_time_ms: Option<f32>,
}

/// Extract the float immediately after '=' on a llama.cpp perf-print line,
/// e.g. "...load time =    1934.35 ms" -> 1934.35.
fn extract_ms_value(line: &str) -> Option<f32> {
    line.split('=').nth(1)?.split_whitespace().next()?.parse::<f32>().ok()
}

/// Extract the "tokens per second" figure from a line shaped like
/// "...(   73.50 ms per token,    13.61 tokens per second)" -> 13.61.
fn extract_tokens_per_second(line: &str) -> Option<f32> {
    let paren = line.split('(').nth(1)?;
    let after_comma = paren.rsplit(',').next()?;
    after_comma.split_whitespace().next()?.parse::<f32>().ok()
}

fn parse_bitnet_metrics(stderr: &str) -> Option<BitnetTokenMetrics> {
    let mut prompt_tokens: Option<u32> = None;
    let mut completion_tokens: Option<u32> = None;
    let mut load_time_ms: Option<f32> = None;
    let mut prompt_eval_tokens_per_sec: Option<f32> = None;
    let mut eval_tokens_per_sec: Option<f32> = None;
    let mut total_time_ms: Option<f32> = None;

    for line in stderr.lines() {
        if line.contains("load time") {
            // "llama_perf_context_print:        load time =    1934.35 ms"
            load_time_ms = extract_ms_value(line);
        } else if line.contains("prompt eval time") {
            // …"/     5 tokens (…    13.61 tokens per second)"
            if let Some(rest) = line.rsplit("/").next() {
                prompt_tokens = rest
                    .split_whitespace()
                    .find_map(|w| w.parse::<u32>().ok());
            }
            prompt_eval_tokens_per_sec = extract_tokens_per_second(line);
        } else if line.contains("eval time") && !line.contains("prompt eval") {
            // "…/    23 runs   (…     7.74 tokens per second)"
            if let Some(rest) = line.rsplit("/").next() {
                completion_tokens = rest
                    .split_whitespace()
                    .find_map(|w| w.parse::<u32>().ok());
            }
            eval_tokens_per_sec = extract_tokens_per_second(line);
        } else if line.contains("total time") {
            // "llama_perf_context_print:       total time =    2614.02 ms /    21 tokens"
            total_time_ms = extract_ms_value(line);
        }
    }
    match (prompt_tokens, completion_tokens) {
        (Some(p), Some(c)) => Some(BitnetTokenMetrics {
            prompt_tokens: p,
            completion_tokens: c,
            load_time_ms,
            prompt_eval_tokens_per_sec,
            eval_tokens_per_sec,
            total_time_ms,
        }),
        // No fabricated fallback: metrics are None when the CLI did not
        // report them (captured-only, per the confidence doctrine).
        _ => None,
    }
}

/// A single argv string is capped at 128 KiB (MAX_ARG_STRLEN); a rich step prompt exceeds it and the
/// spawn fails with E2BIG "Argument list too long" (found by the pause/resume E2E, 2026-11-04).
/// Large prompts go to a file (`-f`), small ones stay inline (`-p`). The guard removes the file on drop.
struct PromptFileGuard(Option<std::path::PathBuf>);
impl Drop for PromptFileGuard {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}
fn stage_prompt_args(prompt: &str) -> (Vec<String>, PromptFileGuard) {
    if prompt.len() > 100_000 {
        let path = std::env::temp_dir().join(format!(
            "ozone-prompt-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
        ));
        if std::fs::write(&path, prompt).is_ok() {
            return (vec!["-f".to_string(), path.display().to_string()], PromptFileGuard(Some(path)));
        }
    }
    (vec!["-p".to_string(), prompt.to_string()], PromptFileGuard(None))
}

/// Execute using BitNet model (1-bit quantized, CPU-efficient)
///
/// Runs the llama.cpp-fork CLI (BitNet i2_s kernels) and derives token
/// usage from the CLI's own tokenizer perf report on stderr — real counts,
/// cross-checked against the reported total where present.
/// KEEP-WARM BITNET via llama-server (throughput lever #2, guide §10 —
/// the per-call `llama-cli` spawn pays ~25-40s model load EVERY call;
/// measured: 64.1s cold → 38.0s page-cache warm → target: sub-2s warm
/// server completions). When OZONE_LLAMA_SERVER_URL is set AND the server
/// health-checks OK, generation goes over HTTP to the persistent server
/// (OpenAI-compatible /v1/chat/completions) instead of spawning a fresh
/// CLI. Falls through to the spawn path on any server problem — the
/// warm server is an optimization, never a dependency. Launch story
/// (operator/harness): llama-server -m <model> -c 8192 --host 127.0.0.1
/// --port 8081 — the same BitNet i2_s model file the CLI path uses.
// ============================================================================
// CLI PROVIDERS (bridges incorporation 2026-11-12) — codex / claude / zcode as MODELS behind the same contract
// ============================================================================
// The standalone provider console (tools/bridges control-plane) spawned these CLIs behind its own door. They are now an ordinary model
// transport: `model_type = "cli"`, `api_endpoint = "cli:<name>"`. The prompt goes in on STDIN (never argv), the CLI's stdout is the response
// (parsed like any model answer; an empty answer is an error, never a silent success), a non-zero exit is an error carrying the CLI's own stderr.
// JURISDICTION: the call is cleared by the host first (see `execute`); `cli:<name>` is a policy `providers` destination, so a CLI whose vendor is
// not listed takes the instance's unlisted-endpoint region and is HELD until the operator decides — never allowed unjudged.
// HARDENING: the child runs in a scratch directory (not the repo or the data dir) with a CLEARED environment: only PATH/HOME-class variables
// and that CLI's own credentials pass through, so the host's provider keys never reach it.
// Operator knobs (env): OZONE_CLI_<NAME>_COMMAND (command path; REQUIRED for any name other than codex/claude/zcode — an arbitrary
// `cli:` endpoint is never spawned), OZONE_CLI_<NAME>_ARGS (whitespace-separated args replacing the preset), OZONE_CLI_<NAME>_ENV
// (comma list of extra env names to pass), OZONE_CLI_CWD. Legacy names CODEX_COMMAND / CLAUDE_CODE_COMMAND / ZCODE_COMMAND are honoured.

struct CliSpec {
    command: String,
    args: Vec<String>,
    pass_env: Vec<String>,
    model_flag: Option<&'static str>,
}

fn cli_spec(name: &str) -> Result<CliSpec, String> {
    let lower = name.trim().to_ascii_lowercase();
    let key: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' })
        .collect();
    let nonempty = |k: &str| env::var(k).ok().filter(|s| !s.trim().is_empty());
    // (default command, default args, legacy command env, own credential env names, model flag)
    let (def_cmd, def_args, legacy, creds, model_flag): (Option<&str>, Vec<&str>, &str, Vec<&str>, Option<&'static str>) = match lower.as_str() {
        "codex" => (Some("codex"), vec!["exec", "--skip-git-repo-check", "-"], "CODEX_COMMAND", vec!["OPENAI_API_KEY", "CODEX_HOME"], Some("-m")),
        "claude" | "claude-code" => (Some("claude"), vec!["-p", "--output-format", "text"], "CLAUDE_CODE_COMMAND", vec!["ANTHROPIC_API_KEY", "CLAUDE_CONFIG_DIR"], Some("--model")),
        "zcode" => (Some("zcode"), vec!["-p", "--output-format", "text"], "ZCODE_COMMAND", vec!["ZAI_API_KEY", "ZCODE_HOME"], Some("--model")),
        _ => (None, vec![], "", vec![], None),
    };
    let command = nonempty(&format!("OZONE_CLI_{key}_COMMAND"))
        .or_else(|| if legacy.is_empty() { None } else { nonempty(legacy) })
        .or_else(|| def_cmd.map(str::to_string))
        .ok_or_else(|| format!("cli provider '{name}' is not configured: set OZONE_CLI_{key}_COMMAND (only codex, claude and zcode have built-in presets; an arbitrary cli: endpoint is never spawned)"))?;
    let args: Vec<String> = match nonempty(&format!("OZONE_CLI_{key}_ARGS")) {
        Some(a) => a.split_whitespace().map(str::to_string).collect(),
        None => def_args.iter().map(|a| a.to_string()).collect(),
    };
    let mut pass_env: Vec<String> = creds.iter().map(|s| s.to_string()).collect();
    if let Some(extra) = nonempty(&format!("OZONE_CLI_{key}_ENV")) {
        pass_env.extend(extra.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
    }
    Ok(CliSpec { command, args, pass_env, model_flag })
}

async fn execute_cli(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let endpoint = config.api_endpoint.clone().unwrap_or_default();
    let name = endpoint.strip_prefix("cli:").unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err("cli model needs api_endpoint = cli:<codex|claude|zcode|name>".to_string());
    }
    let spec = cli_spec(&name)?;
    let prompt = build_prompt(&input);
    let mut args = spec.args.clone();
    // A concrete model id selects the CLI's own model; the placeholder ids never do.
    if let (Some(flag), Some(model)) = (spec.model_flag, config.api_model.as_deref()) {
        let m = model.trim();
        if !m.is_empty() && !m.eq_ignore_ascii_case("default") && !m.starts_with("cli/") && !args.iter().any(|a| a == flag) {
            // flags go BEFORE a trailing "-" (stdin marker) when the preset ends with one
            let at = if args.last().map(|a| a == "-").unwrap_or(false) { args.len() - 1 } else { args.len() };
            args.insert(at, m.to_string());
            args.insert(at, flag.to_string());
        }
    }
    let workdir = env::var("OZONE_CLI_CWD").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
        format!("{}/cli_workdir", env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string()))
    });
    std::fs::create_dir_all(&workdir).map_err(|e| format!("cli provider: cannot create the scratch directory {workdir}: {e}"))?;
    let started = std::time::Instant::now();
    let command = spec.command.clone();
    let pass_env = spec.pass_env.clone();
    let output = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(&command);
        cmd.args(&args).current_dir(&workdir).env_clear();
        for k in ["PATH", "HOME", "USER", "LOGNAME", "LANG", "LC_ALL", "TERM", "TMPDIR", "SHELL", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"] {
            if let Ok(v) = env::var(k) {
                cmd.env(k, v);
            }
        }
        for k in &pass_env {
            if let Ok(v) = env::var(k) {
                cmd.env(k, v);
            }
        }
        run_bounded_child_stdin(&mut cmd, Some(prompt.into_bytes()))
    })
    .await
    .map_err(|e| format!("cli provider task failed: {e}"))?
    .map_err(|e| format!("cli provider '{name}' could not run ({}): {e}", spec.command))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        return Err(format!(
            "cli provider '{name}' exited with {}: {}",
            output.status.code().map(|c| c.to_string()).unwrap_or_else(|| "a signal".into()),
            if stderr.is_empty() { "(no stderr)".to_string() } else { stderr }
        ));
    }
    if stdout.is_empty() {
        return Err(format!("cli provider '{name}' returned an empty answer{}", if stderr.is_empty() { String::new() } else { format!(" (stderr: {stderr})") }));
    }
    Ok(PromptOutput {
        response: stdout,
        model_used: format!("cli:{name}"),
        finish_reason: Some("stop".to_string()),
        total_time_ms: Some(started.elapsed().as_millis() as f32),
        ..Default::default()
    })
}

// ============================================================================
// MCP AS A MODEL (operator 2026-11-12): an MCP tool — or a participating agent — is a selectable MODEL. `model_type = "mcp"`,
// `api_endpoint = "mcp:<tool>"` (a registered tool row) or `"mcp:agent:<name>"` (shorthand for the tool row an agent registered with
// `ozone_agent_offer`, named `agent_<name>`). Context + instruction go to the tool through the host's own `/mcp/call` (internal token, never a
// session); the reply is parsed like any model answer. Two kinds of provider behind the same contract:
//   * host-callable MCP servers (http/sse tool rows): answered synchronously by the tool;
//   * agents (transport `agent`): the host files a durable request and AWAITS the agent's report (no timeout, no fail-open: it waits like a gate).
// JURISDICTION: judged at the `/mcp/call` hop (sidecar endpoint / `tool_egress` row / agent own-terms region), not here — one gate, one decision
// log. A held call comes back as an `AWAITING_OPERATOR…` error, which the orchestrator pauses and retries like any held model call.
// An empty reply or a tool error is an ERROR (never a silent `{}`); a JSON object reply is returned as its JSON text (the caller parses it
// like any model's JSON answer). Cost is unknown: the host only lets such an entry be selected with allow_paid_models and never auto-adds it
// to a fallback chain.

fn mcp_reply_text(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Null => None,
        serde_json::Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }
        serde_json::Value::Array(a) => {
            let parts: Vec<String> = a.iter().filter_map(mcp_reply_text).collect();
            if parts.is_empty() { None } else { Some(parts.join("\n")) }
        }
        serde_json::Value::Object(o) => {
            for k in ["response", "text", "content", "answer", "result", "message", "output"] {
                if let Some(x) = o.get(k) {
                    if let Some(t) = mcp_reply_text(x) {
                        return Some(t);
                    }
                }
            }
            // No conventional text field: the object itself is the (JSON) answer, minus transport bookkeeping.
            let mut rest = o.clone();
            for k in ["success", "error", "usage", "ok"] {
                rest.remove(k);
            }
            if rest.is_empty() { None } else { serde_json::to_string(&serde_json::Value::Object(rest)).ok() }
        }
        other => Some(other.to_string()),
    }
}

async fn execute_mcp(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    let endpoint = config.api_endpoint.clone().unwrap_or_default();
    let target = endpoint.strip_prefix("mcp:").unwrap_or("").trim().to_string();
    if target.is_empty() {
        return Err("mcp model needs api_endpoint = mcp:<tool> or mcp:agent:<name>".to_string());
    }
    // `mcp:agent:<name>` -> the tool row an agent registered (ozone_agent_offer: default name `agent_<name>`)
    let tool = match target.strip_prefix("agent:") {
        Some(name) if !name.trim().is_empty() => format!("agent_{}", name.trim()),
        _ => target.clone(),
    };
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let token = env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default();
    let started = std::time::Instant::now();
    let body = serde_json::json!({
        "tool": tool,
        "agent": "orchestrator",
        "input": {
            "kind": "model_call",
            "instruction": input.prompt,
            "system": input.system_prompt,
            "context": input.aggregated_context,
            "context_ids": input.context,
            "temperature": input.temperature,
            "max_tokens": input.max_tokens,
            "model": config.api_model,
        },
        // 2026-11-30: the call carries WHERE it came from (the walk's trace + the host-set origin: pipeline, workspace, project, task), so the
        // host's tool-call event can be re-expanded into the AMT / task it belongs to (it reached the AMT only as a flat child of the
        // SharedContext root: 1,024 such events in one I-Loop context). Absent values are absent, never invented.
        "context": {
            "source": "mcp-model", "internal": true,
            // 2026-12-30 (jurisdiction review finding 5): WHICH call site this model hop serves, and (a review's own calls only) the review it belongs to.
            // The host reviews every model hop; a hop that names a review being judged right now is ENSURED against it and recorded, never silently skipped.
            "call_site": input.call_site.clone(),
            "origin_review_id": input.origin_review_id.clone(),
            "trace_id": env::var("OZONE_TRACE_ID").ok().filter(|v| !v.is_empty()),
            "parent_span": env::var("OZONE_PARENT_SPAN").ok().filter(|v| !v.is_empty()),
            "origin": env::var("OZONE_ORIGIN").ok().and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()),
            // read by the host's CalledFrom (top-level task_id), from the same origin
            "task_id": env::var("OZONE_ORIGIN").ok().and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()).and_then(|o| o.get("task_id").and_then(|t| t.as_u64())),
        },
    });
    // No client timeout: an agent-backed model AWAITS its report by design (the same as an agent provider step); a host-callable tool answers on its own.
    let mut req = reqwest::Client::new().post(format!("{host}/mcp/call")).json(&body);
    if !token.is_empty() {
        req = req.header("x-oz-internal", token);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("mcp model '{tool}': the host's /mcp/call is unreachable ({e})"))?;
    let status = resp.status();
    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("mcp model '{tool}': unreadable /mcp/call reply (HTTP {status}): {e}"))?;
    let failed = v.get("success").and_then(|b| b.as_bool()) == Some(false) || !status.is_success();
    if failed {
        let why = v
            .get("error")
            .and_then(|e| e.as_str())
            .map(str::to_string)
            .or_else(|| v.get("output").and_then(mcp_reply_text))
            .unwrap_or_else(|| format!("HTTP {status}"));
        // A jurisdiction hold arrives as `AWAITING_OPERATOR: …` — passed through untouched so the caller pauses and retries it.
        return Err(format!("mcp model '{tool}' failed: {why}"));
    }
    let text = v
        .get("output")
        .and_then(mcp_reply_text)
        .ok_or_else(|| format!("mcp model '{tool}' returned an empty answer"))?;
    Ok(PromptOutput {
        response: text,
        model_used: format!("mcp:{target}"),
        finish_reason: Some("stop".to_string()),
        total_time_ms: Some(started.elapsed().as_millis() as f32),
        ..Default::default()
    })
}

async fn execute_bitnet_server(
    input: PromptInput,
    config: &ModelConfig,
    server_url: &str,
) -> Option<Result<PromptOutput, String>> {
    let health = reqwest::Client::new()
        .get(format!("{server_url}/health"))
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await;
    if health.as_ref().map(|r| !r.status().is_success()).unwrap_or(true) {
        return None; // server not up — caller falls back to the spawn path
    }

    let effective_ctx = config.context_length.min(8192);
    // Window-derived physical limit (half the context), not the caller's hint.
    let max_tokens = ((effective_ctx / 2).max(256) as u32).to_string();
    let temp = input.temperature.unwrap_or(0.7).to_string();
    let prompt = build_prompt(&input);

    let body = serde_json::json!({
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": ((effective_ctx / 2).max(256)) as u64, // window-derived (audit #30)
        "temperature": input.temperature.unwrap_or(0.7),
        // S11c (2026-12-01): BitNet works with OR without llama-cli; this keep-warm server path stops at the same end-of-turn marker the
        // CLI path does (`<|im_sep|>`, written as text instead of EOS on some prompts; see execute_bitnet).
        "stop": ["<|im_sep|>"],
    });
    let resp = reqwest::Client::new()
        .post(format!("{server_url}/v1/chat/completions"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(300))
        .send()
        .await
        .ok()?;
    let v: serde_json::Value = resp.json().await.ok()?;
    let content = strip_bitnet_turn_markers(v["choices"][0]["message"]["content"].as_str()?);
    let tokens_used = v["usage"]["completion_tokens"].as_u64().map(|t| t as u32);
    let prompt_tokens = v["usage"]["prompt_tokens"].as_u64().map(|t| t as u32);

    Some(Ok(PromptOutput {
        response: content,
        model_used: format!("bitnet-server:{}", config.local_model_path.as_deref().unwrap_or("bitnet")),
        tokens_used,
        finish_reason: v["choices"][0]["finish_reason"].as_str().map(String::from),
        prompt_tokens,
        context_truncated: None,
        eval_tokens_per_sec: None,
        prompt_eval_tokens_per_sec: None,
        load_time_ms: Some(0.0), // warm server: zero load
        total_time_ms: None,
        ..Default::default()
    }))
}

async fn execute_bitnet(input: PromptInput, config: &ModelConfig) -> Result<PromptOutput, String> {
    // KEEP-WARM path (guide §10 lever #2): warm llama-server first, spawn
    // fallback second. Measured motivation: cold spawn = 25-40s load every
    // call; a persistent server makes short completions ~10-30x faster.
    if let Some(url) = std::env::var("OZONE_LLAMA_SERVER_URL").ok().filter(|s| !s.is_empty()) {
        if let Some(result) = execute_bitnet_server(input.clone(), config, &url).await {
            return result;
        }
        eprintln!("BitNet keep-warm server unavailable at {url} — falling back to CLI spawn");
    }

    let model_path = config.local_model_path.as_ref()
        .ok_or("Local model path not configured for BitNet")?;

    // Verify model file exists
    if !std::path::Path::new(model_path).exists() {
        return Err(format!("BitNet model not found at: {}", model_path));
    }

    // Owned String — the env-var fallback would otherwise return a
    // reference into a temporary.
    let bitnet_cli: String = config.bitnet_cli_path.as_ref()
        .map(|s| s.clone())
        .unwrap_or_else(|| {
            std::env::var("BITNET_CLI_PATH").unwrap_or_else(|_| "llama-cli".to_string())
        });

    // S20: queue behind any other CLI inference on this model (held until this function returns)
    let _local_lock = local_cli_lock(model_path).await;

    // Build the prompt
    let prompt = build_bitnet_chat_prompt(&input);

    // Confirmed live: input.max_tokens is computed by the caller from
    // whichever model was ORIGINALLY intended for this step (e.g.
    // OpenRouter's 128K context / 4 = 32000) and is passed through
    // unchanged even when the fallback chain lands on BitNet — a real,
    // much smaller local model. Requesting -n far larger than the actual
    // context window doesn't error, it just runs for real: at BitNet's
    // observed ~7-9 tokens/sec on this machine, -n 32000 is a 60+ minute
    // generation, not a hang. Cap generation to half of BitNet's real
    // context window (the other half reserved for the prompt itself,
    // which -c must also hold) regardless of what the caller asked for.
    let effective_ctx = config.context_length.min(8192);
    // Window-derived physical limit (half the context), not the caller's hint.
    let max_tokens = ((effective_ctx / 2).max(256) as u32).to_string();
    let temp = input.temperature.unwrap_or(0.7).to_string();
    let ctx = effective_ctx.to_string();

    // Blocking child process — keep it off the async runtime's core.
    let clone_model_path = model_path.clone();
    let clone_cli = bitnet_cli.clone();
    // Confirmed live, two distinct degenerate-generation failure modes on
    // this 1-bit quantized model:
    // 1. Literal token repetition ("## Pipeline: Core\nKeywords: core, core,
    //    core, ...") — the original finding this repeat-penalty was added
    //    for, at repeat-penalty=1.1 / repeat-last-n=256.
    // 2. STRUCTURAL pattern repetition (found later, still live at those
    //    settings): the model hallucinates an endless list of fictional
    //    "## Pipeline: X\nKeywords: Y" catalog entries with DIFFERENT
    //    content each time (invented names like DataApproval, DataReview,
    //    DataMigration — none of them real registered pipelines) — it's
    //    extending the FORMAT of real catalog-style content in its own
    //    background context rather than answering the actual question.
    //    Each entry's tokens differ enough that a 256-token lookback and a
    //    mild 1.1 penalty didn't suppress it: one real request burned
    //    10,080 tokens and ~27 minutes almost entirely on this. Strengthened
    //    to make the repeated structural markers ("##", "Pipeline", ":",
    //    "Keywords") costlier across a much longer span.
    // Fixed 2026-10-08: this call never passed -ngl at all, unlike the
    // sibling execute_gguf two functions away — BitNet got zero GPU
    // acceleration regardless of what the user configured, on any
    // hardware (CUDA/ROCm/Metal/Vulkan builds of llama-cli alike). Same
    // safe pattern as execute_gguf: defaults to 0 (CPU-only) when unset,
    // so this cannot regress a GPU-less machine (this session's own dev
    // box included) — it only enables acceleration that was always
    // configurable but never actually reached the process.
    let gpu_layers = config.gpu_layers.unwrap_or(0).to_string();
    let (prompt_args, prompt_file_guard) = stage_prompt_args(&prompt);
    let run = tokio::task::spawn_blocking(move || {
        let _keep = &prompt_file_guard;
        run_bounded_child(std::process::Command::new(&clone_cli)
            .args(["-m", &clone_model_path])
            .args(&prompt_args)
            .args([
                "-n", &max_tokens,
                "--temp", &temp,
                "-ngl", &gpu_layers,
                "-c", &ctx,
                "--repeat-penalty", "1.3",
                "--repeat-last-n", "1024",
                "--no-display-prompt",
                // S11b (2026-12-01): BitNet often ends its turn by writing `<|im_sep|>` as TEXT instead of emitting its EOS token, then keeps
                // generating to the window limit (live: a voice vote answered `{"answer": "YES"}<|im_sep|>` then 2,047 tokens / 6 min of prose).
                // Stopping at its own end-of-turn marker is the turn boundary, not a response cap: same vote = 11 tokens, 10 s (probe rp_out.txt).
                // stdin is null (run_bounded_child), so the reverse prompt never waits for input.
                "-r", "<|im_sep|>",
            ])
            )
    })
    .await
    .map_err(|e| format!("BitNet task join failed: {}", e))?;

    match run {
        Ok(result) => {
            if result.status.success() {
                let response = strip_bitnet_turn_markers(&String::from_utf8_lossy(&result.stdout));
                let stderr = String::from_utf8_lossy(&result.stderr);
                let metrics = parse_bitnet_metrics(&stderr);
                if metrics.is_none() {
                    eprintln!("BitNet: tokenizer metrics not found in CLI stderr — tokens_used omitted (no estimates)");
                }
                let (tokens_used, prompt_tokens) = match &metrics {
                    Some(m) => (Some(m.completion_tokens), Some(m.prompt_tokens)),
                    None => (None, None),
                };
                // Real generation throughput — llama.cpp's own perf counter,
                // not derived from wall-clock (which would include model
                // load time and badly skew the figure for short generations).
                if let Some(m) = &metrics {
                    if let Some(tps) = m.eval_tokens_per_sec {
                        eprintln!(
                            "BitNet generation throughput: {:.2} tokens/sec (prompt eval: {:?} tok/s, load time: {:?} ms)",
                            tps, m.prompt_eval_tokens_per_sec, m.load_time_ms
                        );
                    }
                }

                Ok(PromptOutput {
                    response: response.trim().to_string(),
                    model_used: format!("bitnet:{}", model_path),
                    tokens_used,
                    finish_reason: Some("stop".to_string()),
                    prompt_tokens,
                    context_truncated: None,
                    eval_tokens_per_sec: metrics.as_ref().and_then(|m| m.eval_tokens_per_sec),
                    prompt_eval_tokens_per_sec: metrics.as_ref().and_then(|m| m.prompt_eval_tokens_per_sec),
                    load_time_ms: metrics.as_ref().and_then(|m| m.load_time_ms),
                    total_time_ms: metrics.as_ref().and_then(|m| m.total_time_ms),
                    ..Default::default()
                })
            } else {
                let error = String::from_utf8_lossy(&result.stderr);
                Err(format!("BitNet inference failed: {}", error))
            }
        }
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                Err(format!(
                    "BitNet CLI not found. Set models.bitnet_cli_path or BITNET_CLI_PATH (e.g. BitNet/build/bin/llama-cli). Model path: {}",
                    model_path
                ))
            } else {
                Err(format!("Failed to execute BitNet model: {}", e))
            }
        }
    }
}

/// Build prompt string from input, including aggregated context
/// S11 (2026-12-01): BitNet's CLI spawn takes a RAW completion prompt, so it must be written in the model's OWN chat template, the one the
/// GGUF carries (`tokenizer.chat_template` of ggml-model-i2_s.gguf: `{bos}Human: {content}\n\nBITNETAssistant: ` … `{eos}`). Sent as the
/// generic "System: … User: …" it never reached an assistant turn, so it never emitted `<|end_of_text|>`: it generated to the window limit
/// (~2,048 tokens, ~4.5 min per vote) with the answer buried in prose the vote parser could not read (every voice confirmation failed; register S10/S11).
/// In its own template the same vote stopped by itself after 13 tokens (21 s) with `{"answer": "YES"}` (probe: target/build_logs/bitnet_probe).
/// The keep-warm server path sends chat messages and the server applies this template itself.
/// S11b: the end-of-turn markers llama-cli leaves in BitNet's stdout (the `<|im_sep|>` reverse prompt it stopped at, llama.cpp's own
/// ` [end of text]` EOS notice) are not part of the answer. Only TRAILING markers are removed; the text itself is untouched.
fn strip_bitnet_turn_markers(raw: &str) -> String {
    let mut s = raw.trim_end().to_string();
    loop {
        let before = s.len();
        for m in ["<|im_sep|>", "[end of text]"] {
            if let Some(rest) = s.strip_suffix(m) {
                s = rest.trim_end().to_string();
            }
        }
        if s.len() == before {
            break;
        }
    }
    s
}

fn build_bitnet_chat_prompt(input: &PromptInput) -> String {
    // the template has no system role: the system text leads the human turn, as the generic prompt's sections did
    let mut content = build_prompt(input);
    if let Some(rest) = content.strip_prefix("System: ") {
        content = rest.to_string();
    }
    let content = content.replacen("\n\nUser: ", "\n\n", 1);
    let content = content.strip_prefix("User: ").map(str::to_string).unwrap_or(content);
    format!("Human: {content}\n\nBITNETAssistant: ")
}

fn build_prompt(input: &PromptInput) -> String {
    let mut prompt = String::new();
    
    if let Some(system) = &input.system_prompt {
        prompt.push_str(&format!("System: {}\n\n", system));
    }
    
    // Include pre-aggregated context if provided (preferred)
    if let Some(ref aggregated) = input.aggregated_context {
        if !aggregated.is_empty() {
            prompt.push_str(&format!("Context:\n{}\n\n", aggregated));
        }
    } else if let Some(context_ids) = &input.context {
        // Fallback: context IDs that would need to be resolved
        // In practice, context_aggregation pipeline should resolve these first
        if !context_ids.is_empty() {
            prompt.push_str(&format!("Context IDs (unresolved): {:?}\n\n", context_ids));
        }
    }
    
    prompt.push_str(&format!("User: {}", input.prompt));
    prompt
}

// ============================================================================
// CLI entry point for standalone execution
// ============================================================================

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

/// Model config from OZONE_MODEL_* env (bootstrap + serve mode share it).
fn load_model_config_from_env() -> ModelConfig {
    ModelConfig {
        model_type: env::var("OZONE_MODEL_TYPE").unwrap_or_else(|_| "api".into()),
        api_endpoint: env::var("OZONE_API_ENDPOINT").ok(),
        api_key_env: Some(env::var("OZONE_API_KEY_ENV").unwrap_or_else(|_| "ANTHROPIC_API_KEY".into())),
        api_key: None,
        api_model: env::var("OZONE_API_MODEL").ok(),
        local_model_path: env::var("OZONE_LOCAL_MODEL_PATH").ok(),
        context_length: env::var("OZONE_CONTEXT_LENGTH")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(200000),
        gpu_layers: env::var("OZONE_GPU_LAYERS")
            .ok()
            .and_then(|s| s.parse().ok()),
        bitnet_cli_path: env::var("BITNET_CLI_PATH").ok(),
        wire_protocol: env::var("OZONE_WIRE_PROTOCOL").ok(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // SERVE MODE — connect-model: persistent model-call service registered
    // with the host. Model config comes from OZONE_MODEL_* env (same as
    // one-shot path; set at bootstrap from config::ModelConfig).
    if let Some(opts) = ozone_serve::serve_mode() {
        // 2026-11-30 (M2): serve mode is the HOST's model-call service — its calls are host calls and run directly (never re-routed to
        // /model/call, which would loop host → serve → host).
        std::env::set_var("OZONE_PROMPT_DIRECT", "1");
        let handler = std::sync::Arc::new(move |action_payload: serde_json::Value| {
            // 2026-11-30: an unreadable payload ran an EMPTY prompt (a silent default); now it is a failed call, said
            let input: PromptInput = match serde_json::from_value(action_payload) {
                Ok(i) => i,
                Err(e) => return serde_json::json!({"success": false, "error": format!("prompt serve: unreadable input ({e}) — nothing was sent to a model")}),
            };
            let config = load_model_config_from_env();
            let rt = tokio::runtime::Runtime::new().expect("serve runtime");
            match rt.block_on(execute(input, &config)) {
                Ok(output) => serde_json::to_value(&output)
                    .unwrap_or(serde_json::json!({"success": false})),
                Err(e) => serde_json::json!({"success": false, "error": e}),
            }
        });
        let pipeline_id: u64 = 9;
        ozone_serve::serve(
            opts,
            pipeline_id,
            "prompt".to_string(),
            vec!["model".to_string()],
            handler,
        );
    }

    let mut input_json = String::new();
    let mut task_id = 0u64;
    
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => {
                i += 1;
                if i < args.len() {
                    // `@path` = the host staged an oversize input in a file
                    // (a single argv string is capped at 128 KiB).
                    input_json = match args[i].strip_prefix('@') {
                        Some(path) => std::fs::read_to_string(path).unwrap_or_else(|e| {
                            eprintln!("Failed to read staged input {}: {}", path, e);
                            std::process::exit(1);
                        }),
                        None => args[i].clone(),
                    };
                }
            }
            "--task-id" => {
                i += 1;
                if i < args.len() {
                    task_id = args[i].parse().unwrap_or(0);
                }
            }
            _ => {}
        }
        i += 1;
    }
    
    // Parse input — the host passes the full PipelineInput envelope
    // {data, context}; serve mode receives `data` unwrapped, one-shot gets
    // the whole thing. Unwrap `data` when present (bare PromptInput also
    // works for direct CLI use).
    let parsed_value: serde_json::Value = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Failed to parse input: {}", e);
            std::process::exit(1);
        }
    };
    let data_json = match parsed_value.get("data") {
        Some(d) => serde_json::to_string(d).unwrap_or_else(|_| input_json.clone()),
        None => input_json.clone(),
    };
    let input: PromptInput = match serde_json::from_str(&data_json) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("Failed to parse input: {}", e);
            std::process::exit(1);
        }
    };
    
    let config = load_model_config_from_env();
    
    // Execute
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(execute(input, &config));
    
    // Output result as JSON
    match result {
        Ok(output) => {
            println!("{}", serde_json::to_string(&output).unwrap());
        }
        Err(e) => {
            let error_output = serde_json::json!({
                "error": e,
                "success": false
            });
            println!("{}", error_output);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests_2026_12_01 {
    use super::*;

    #[test]
    fn a_failed_pinned_model_is_left_out_when_the_call_goes_down_the_chain() {
        let pinned: PromptInput = serde_json::from_value(serde_json::json!({
            "prompt": "x", "exclude_models": ["bitnet-i2_s"], "model_override_config": {"model_identifier": "claude-code"}
        })).unwrap();
        let out = input_for_chain_after(pinned, "claude-code");
        assert!(out.model_override_config.is_none(), "the pin is lifted, so the chain decides");
        assert_eq!(out.exclude_models, Some(vec!["bitnet-i2_s".to_string(), "claude-code".to_string()]));
        let plain: PromptInput = serde_json::from_value(serde_json::json!({"prompt": "x"})).unwrap();
        assert!(input_for_chain_after(plain, "").exclude_models.is_none());
    }

    #[test]
    fn exclude_models_survives_the_trip_to_the_host() {
        // T5b / S19: the field was missing, so serde dropped it and /model/call never saw an exclusion
        let input: PromptInput = serde_json::from_value(serde_json::json!({
            "prompt": "Is this the next paragraph?", "call_site": "text_yes_no_vote", "exclude_models": ["mcp:agent:claude-code"]
        })).unwrap();
        let out = serde_json::to_value(&input).unwrap();
        assert_eq!(out["exclude_models"], serde_json::json!(["mcp:agent:claude-code"]));
        assert_eq!(out["call_site"], "text_yes_no_vote");
        // absent stays absent (not null)
        let plain: PromptInput = serde_json::from_value(serde_json::json!({"prompt": "x"})).unwrap();
        assert!(serde_json::to_value(&plain).unwrap().get("exclude_models").is_none());
    }

    #[test]
    fn bitnet_prompt_uses_the_models_own_chat_template() {
        // S11: the GGUF's template is `Human: {content}\n\nBITNETAssistant: `
        let input: PromptInput = serde_json::from_value(serde_json::json!({"prompt": "Q?", "system_prompt": "Answer YES or NO."})).unwrap();
        let p = build_bitnet_chat_prompt(&input);
        assert!(p.starts_with("Human: "), "{p}");
        assert!(p.ends_with("\n\nBITNETAssistant: "), "{p}");
        assert!(p.contains("Answer YES or NO.") && p.contains("Q?"));
        assert!(!p.contains("System: ") && !p.contains("User: "), "the generic labels are gone: {p}");
    }

    #[test]
    fn only_trailing_turn_markers_are_trimmed() {
        // S11b: real outputs seen 2026-12-01
        assert_eq!(strip_bitnet_turn_markers("{\"answer\": \"YES\"}<|im_sep|>"), "{\"answer\": \"YES\"}");
        assert_eq!(strip_bitnet_turn_markers("```json\n{\n    \"answer\": \"YES\"\n}\n``` [end of text]\n"), "```json\n{\n    \"answer\": \"YES\"\n}\n```");
        // a marker inside the text is the model's text and stays
        assert_eq!(strip_bitnet_turn_markers("a <|im_sep|> b"), "a <|im_sep|> b");
    }
}
