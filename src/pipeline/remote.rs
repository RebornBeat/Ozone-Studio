//! Remote pipeline registration + dispatch — the connect-model layer.
//!
//! Pipelines are independent units that spawn on their own, connect to the
//! host, and REGISTER themselves (id, name, execute URL). The host dispatches
//! `execute` to whoever serves that id over the SAME JSON envelope contract
//! the spawn path uses (PipelineInput in, one JSON object out). Spawning from
//! the host remains a configured fallback convention — never per-pipeline
//! host code. Transport (HTTP today) is an implementation detail behind this
//! module; swapping it must not touch the executor or the pipelines.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

/// One live, self-registered pipeline connection.
#[derive(Debug)]
pub struct RemotePipeline {
    pub pipeline_id: u64,
    pub name: String,
    /// Endpoint that accepts POST <PipelineInput JSON> and responds with one
    /// JSON output object (same contract as the spawn path's stdout).
    pub execute_url: String,
    pub registered_at: u64,
    pub call_count: AtomicU64,
    /// What this connection serves: "agent" (tasks), "model" (pipeline-9
    /// model calls), "observer" (monitor-only). Empty = "agent".
    pub roles: Vec<String>,
}

/// Dispatch table of live remote pipelines.
#[derive(Default)]
pub struct RemotePipelines {
    map: RwLock<HashMap<u64, Arc<RemotePipeline>>>,
    client: once_cell_lazy_client::Client,
    /// Per-pipeline CALL TOKEN a serve-mode pipeline handed over at registration (assets/pipelines/shared/ozone_serve.rs, EDIT #509).
    /// Sent as `x-oz-call` on every dispatch so the pipeline can refuse any other caller. Memory only — re-sent on every heartbeat.
    call_tokens: RwLock<HashMap<u64, String>>,
}

// A tiny holder so RemotePipelines stays Default without a Clone dance.
mod once_cell_lazy_client {
    use std::sync::OnceLock;

    #[derive(Default)]
    pub struct Client;

    impl Client {
        pub fn get(&self) -> &'static reqwest::Client {
            // Bounded like the prompt pipeline's clients (120 s). Without a
            // timeout a silent remote pipeline held its caller until the
            // caller's own watchdog dropped the future.
            static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
            CLIENT.get_or_init(|| {
                reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(120))
                    .build()
                    .expect("reqwest client with a fixed timeout must build")
            })
        }
    }
}

impl RemotePipelines {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record (or clear, `None`) the call token a pipeline registered with. Latest registration wins, like the connection itself.
    pub async fn set_call_token(&self, pipeline_id: u64, token: Option<String>) {
        let mut m = self.call_tokens.write().await;
        match token.filter(|t| !t.is_empty()) {
            Some(t) => {
                m.insert(pipeline_id, t);
            }
            None => {
                m.remove(&pipeline_id);
            }
        }
    }

    /// Register (or re-register — latest wins) a live pipeline connection.
    /// Re-registration is the heartbeat: it refreshes `registered_at`, which
    /// the dashboard reads as "last seen".
    pub async fn register(
        &self,
        pipeline_id: u64,
        name: String,
        execute_url: String,
        roles: Vec<String>,
    ) -> Arc<RemotePipeline> {
        let entry = Arc::new(RemotePipeline {
            pipeline_id,
            name,
            execute_url,
            registered_at: now_secs(),
            call_count: AtomicU64::new(0),
            roles,
        });
        self.map.write().await.insert(pipeline_id, entry.clone());
        entry
    }

    /// Whether `pipeline_id` is a built-in the host ships (any id the pipeline
    /// registry knows: the compile-time 1-55 table plus every runtime index
    /// entry, e.g. 9 prompt, 39 decision gate, 56 web search, 100+ modalities).
    /// A remote registered over one of these WINS dispatch (see
    /// `executor::execute_inner`), so registering one is a deliberate,
    /// privileged act: it reroutes that pipeline's traffic — prompts and
    /// context included — to the registrant.
    pub fn is_reserved_builtin(pipeline_id: u64) -> bool {
        crate::pipeline::registry::get_pipeline_info(pipeline_id).is_some()
    }

    /// `register`, with the reserved-id guard. A built-in id is refused unless
    /// `allow_builtin_override` is true — which the caller may pass only after
    /// it has authenticated the registrant (the "agent serves as the model"
    /// connect-model feature on id 9 stays available, just no longer to an
    /// anonymous caller). Ids outside the built-in set (custom pipelines, the
    /// 200-299 bridge range, 9xxx agent ids) register exactly as before.
    pub async fn register_guarded(
        &self,
        pipeline_id: u64,
        name: String,
        execute_url: String,
        roles: Vec<String>,
        allow_builtin_override: bool,
    ) -> Result<Arc<RemotePipeline>, String> {
        if Self::is_reserved_builtin(pipeline_id) && !allow_builtin_override {
            return Err(format!(
                "pipeline id {} is a built-in; a remote registration would shadow it and receive its traffic. \
                 Registering over a built-in id requires an authenticated operator override.",
                pipeline_id
            ));
        }
        Ok(self.register(pipeline_id, name, execute_url, roles).await)
    }

    pub async fn deregister(&self, pipeline_id: u64) -> bool {
        self.map.write().await.remove(&pipeline_id).is_some()
    }

    pub async fn get(&self, pipeline_id: u64) -> Option<Arc<RemotePipeline>> {
        self.map.read().await.get(&pipeline_id).cloned()
    }

    pub async fn list(&self) -> Vec<RemotePipelineInfo> {
        self.map
            .read()
            .await
            .values()
            .map(|p| RemotePipelineInfo {
                pipeline_id: p.pipeline_id,
                name: p.name.clone(),
                execute_url: p.execute_url.clone(),
                registered_at: p.registered_at,
                call_count: p.call_count.load(Ordering::Relaxed),
                roles: p.roles.clone(),
            })
            .collect()
    }

    pub async fn len(&self) -> usize {
        self.map.read().await.len()
    }

    pub async fn is_empty(&self) -> bool {
        self.map.read().await.is_empty()
    }

    /// Execute on a registered remote pipeline: POST the same PipelineInput
    /// JSON the spawn path would pass as --input, parse the same one-JSON-
    /// object response. Failure to reach a remote is an Err — the caller
    /// (executor) decides whether to fall back to spawning.
    pub async fn execute(
        &self,
        pipeline_id: u64,
        input: &crate::types::pipeline::PipelineInput,
        execution_id: crate::types::pipeline::ExecutionID,
        task_id: Option<crate::types::TaskID>,
    ) -> Result<crate::types::pipeline::PipelineOutput, String> {
        let remote = self
            .get(pipeline_id)
            .await
            .ok_or_else(|| format!("No remote pipeline registered for id {}", pipeline_id))?;

        // JURISDICTION OUTBOUND GATE (phase 3): a self-registered remote pipeline is a DESTINATION of its own. The adapter's mark cleared the
        // MODEL endpoint, not this hop, so the remote's `execute_url` is judged against the instance policy (a localhost remote classifies
        // `local`). A call that cannot be cleared is HELD (Err, paced) — never sent, and the executor does NOT fall back to a spawn that
        // would bypass the decision (the held reason carries AWAITING_OPERATOR).
        {
            let json_in = crate::orchestrator::jurisdiction::policy::input_to_json(&input.data);
            let verdict = crate::orchestrator::jurisdiction::policy::check_outbound_to_endpoint(&remote.execute_url, &json_in, None).await;
            if !verdict.allow {
                crate::orchestrator::jurisdiction::policy::held_backoff(verdict.await_id.as_deref().unwrap_or(&verdict.reason)).await;
                return Err(verdict.reason);
            }
        }

        let mut body = serde_json::to_value(input).map_err(|e| e.to_string())?;

        // TRACE SPINE: a remote runs in another process we don't spawn, so
        // the env-var route is unavailable — carry the ids in the envelope's
        // `context.metadata` (the same place the spawn path stamps them).
        if let Some(ctx) = crate::trace::current_trace() {
            if let Some(md) = body
                .get_mut("context")
                .and_then(|c| c.get_mut("metadata"))
                .and_then(|m| m.as_object_mut())
            {
                md.entry("trace_id".to_string())
                    .or_insert_with(|| serde_json::Value::String(ctx.trace_id.clone()));
                md.entry("span_id".to_string())
                    .or_insert_with(|| serde_json::Value::String(ctx.span_id.clone()));
                if let Some(p) = ctx.parent_span.as_ref() {
                    md.entry("parent_span".to_string())
                        .or_insert_with(|| serde_json::Value::String(p.clone()));
                }
            }
        }

        let call_token = self.call_tokens.read().await.get(&pipeline_id).cloned();
        let mut request = self.client.get().post(&remote.execute_url).json(&body);
        if let Some(t) = call_token {
            request = request.header("x-oz-call", t);
        }
        let resp = request
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    format!("Remote pipeline {} timed out after 120s: {}", pipeline_id, e)
                } else {
                    format!("Remote pipeline {} unreachable: {}", pipeline_id, e)
                }
            })?;

        if !resp.status().is_success() {
            return Err(format!(
                "Remote pipeline {} returned HTTP {}",
                pipeline_id,
                resp.status()
            ));
        }

        let output_json: serde_json::Value = resp.json().await.map_err(|e| {
            if e.is_timeout() {
                format!("Remote pipeline {} timed out reading its response: {}", pipeline_id, e)
            } else {
                e.to_string()
            }
        })?;
        remote.call_count.fetch_add(1, Ordering::Relaxed);

        // Same output contract as invoke_pipeline: one JSON object → data map.
        let data = match output_json {
            serde_json::Value::Object(m) => m
                .into_iter()
                .collect::<HashMap<String, serde_json::Value>>(),
            other => {
                let mut m = HashMap::new();
                m.insert("raw_output".to_string(), other);
                m
            }
        };

        Ok(crate::types::pipeline::PipelineOutput {
            data,
            execution_id,
            task_id,
            success: true,
            error: None,
        })
    }
}

/// Serializable view for API responses (dashboard / monitoring).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RemotePipelineInfo {
    pub pipeline_id: u64,
    pub name: String,
    pub execute_url: String,
    pub registered_at: u64,
    pub call_count: u64,
    /// "agent" | "model" | "observer" — see RemotePipeline::roles.
    #[serde(default)]
    pub roles: Vec<String>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
