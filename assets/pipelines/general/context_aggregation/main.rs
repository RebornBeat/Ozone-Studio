//! ContextAggregationPipeline - Pipeline #21
//! 
//! Aggregate context from ZSEI for LLM prompts within token budget.
//! Key for effective zero-shot: right context at right time.
//! 
//! Per spec §7: Context Storage Architecture
//! 
//! ORDER OF EVENTS:
//! 1. Receive aggregation request (task/query/project)
//! 2. Query ZSEI for relevant containers
//! 3. Rank by relevance (keyword overlap, semantic similarity)
//! 4. IF consciousness enabled: Add emotional/relationship context
//! 5. Truncate to token budget
//! 6. Return aggregated context with sources
//! 
//! INTEGRATION POINTS:
//! - zsei_query: Load containers and relationships
//! - consciousness_query: Load emotional/relationship context (if enabled)
//! - file_link/url_link/package_link: Source references

use serde::{Deserialize, Serialize};
use std::env;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

// ========== Input Types ==========

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum ContextAggInput {
    ForTask { task_id: u64, token_budget: u32, prioritize: Vec<String>, include_consciousness: Option<bool> },
    ForQuery { query: String, token_budget: u32, container_ids: Option<Vec<u64>>, project_id: Option<u64> },
    ForProject { project_id: u64, token_budget: u32, include_files: Option<bool>, include_urls: Option<bool> },
    Custom { container_ids: Vec<u64>, token_budget: u32, include_relationships: bool },
    ForBlueprint { blueprint_id: u64, step_index: u32, token_budget: u32 },
    /// Section S — step-scoped aggregation: container context (query-scoped)
    /// MERGED with the session's own text-graph reconstruction, session content
    /// first (highest priority), trimmed to the budget.
    ForStep {
        query: String,
        /// Session graph reconstruction (validated sentence text), pre-built
        /// by the orchestrator from its chunk graphs.
        session_context: Option<String>,
        token_budget: u32,
        project_id: Option<u64>,
        priority_order: Vec<String>,
        /// Global consciousness state (emotional state + relevant
        /// experiences) — a SEPARATE layer from the project-scoped container
        /// text above, carried in its own `consciousness_context` field
        /// rather than mixed into `context_text`, so project scoping stays
        /// clean regardless of whether this is set. Only meaningful when the
        /// orchestration request has consciousness_enabled=true; the caller
        /// (orchestrator) decides, this pipeline doesn't guess.
        #[serde(default)]
        include_consciousness: bool,
        /// Coordination layer (task 43) — agent notes/decisions/handoffs/
        /// claims from the /SharedContext graph, scoped to global + this
        /// workspace (+ project). Same separate-layer doctrine: carried in
        /// its own `coordination_context` field, never mixed into
        /// `context_text`. The caller decides; this pipeline doesn't guess.
        #[serde(default)]
        workspace_id: Option<u64>,
        #[serde(default)]
        include_coordination: bool,
        /// This request's own attached-file graph_ids (orchestrator's
        /// state.file_graphs), already exactly known — no discovery
        /// needed. Confirmed live this session that this step's context
        /// previously only ever found related content via keyword-search
        /// rediscovery (search_containers_by_keywords → traverse_from_seeds
        /// below), which is probabilistic even when the exact container is
        /// already in hand. Merged directly into the resolved container
        /// set AND used as extra traversal seeds, so a step reliably sees
        /// its own request's attachments and whatever they're really
        /// related to, not just whatever keyword search happens to surface.
        #[serde(default)]
        known_seed_ids: Vec<u64>,
        /// Prior-walk design work (matched Blueprint names/descriptions/
        /// steps) pre-built by the orchestrator's load_prior_design_context.
        /// Optional + defaulted so older callers stay valid. Placed after
        /// the session context and before container text.
        #[serde(default)]
        prior_design_context: Option<String>,
        /// Graph SPAN-OUT block computed host-side (src/orchestrator/span_out.rs): what
        /// spans out from the step's captured seeds along the captured relationships,
        /// token-budgeted. Placed with the other host-supplied layers, before the
        /// pipeline's own keyword-found containers. Optional so older callers stay valid.
        #[serde(default)]
        span_out_context: Option<String>,
        /// containers the span-out block already holds: searched as before (the search is training signal), not rendered a second time
        #[serde(default)]
        exclude_ids: Vec<u64>,
    },
    /// Section S — reconstruct provided texts at a token limit, honoring
    /// sentence boundaries (greedy packing, ~4 chars/token). Session chunk
    /// data is passed IN — aggregation never reaches into session state.
    ReconstructAtLimit {
        texts: Vec<String>,
        token_budget: u32,
    },
}

// ========== Output Types ==========

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedContext {
    pub context_text: String,
    pub token_count: u32,
    pub sources: Vec<ContextSource>,
    pub truncated: bool,
    /// containers the token budget left out, by id: not cut, not forgotten; reachable by span-out or a further pass
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted: Vec<u64>,
    /// EDIT #503: not computed by this pipeline (the old literal 0.9/1.0 was fabricated) — absent until a real coverage measure exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_score: Option<f32>,
    pub consciousness_context: Option<ConsciousnessContext>,
    /// Coordination layer (task 43) — scoped agent notes/decisions from the
    /// /SharedContext graph. Separate from context_text by the same
    /// doctrine as consciousness_context.
    #[serde(default)]
    pub coordination_context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSource { 
    pub container_id: u64, 
    pub container_type: String, 
    pub name: String,
    /// the span-out path score where one was computed (ordinal); absent for sources nothing scored
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relevance: Option<f32>, 
    pub tokens_used: u32,
    pub snippet: String,
    /// How this container was found: "keyword-scan", "traversal",
    /// "coordination", etc. — provenance for the context-gathering path.
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessContext {
    pub emotional_state: Option<String>,
    pub relationship_context: Option<String>,
    pub relevant_experiences: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextAggOutput {
    pub success: bool,
    pub context: Option<AggregatedContext>,
    pub error: Option<String>,
}

// ========== ZSEI Integration ==========

/// Real ZSEI access — POSTs a properly-tagged ZSEIQuery to the host's
/// /zsei/query. Previously this pipeline read raw files directly off disk
/// with invented action names ("GetContainersByKeywords") that matched
/// nothing in the real ZSEIQuery enum, so every keyword-search-based action
/// (ForStep — the one real orchestration actually uses per step) silently
/// returned empty results on every call. ZSEIQuery has no #[serde(tag=...)],
/// so the wire format is externally-tagged: {"VariantName": {fields...}}.
fn ozone_host() -> String {
    env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string())
}

/// ONE shared HTTP client (connection pool) for every host call — a fresh `Client::new()` per query opened a new connection each time,
/// which dominated a step with hundreds of seeds (live walk 1152: context assembly outlived the 300 s watchdog).
fn http_client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    C.get_or_init(reqwest::Client::new)
}

/// Host-protection bound on SIMULTANEOUS host calls (not a bound on how many are made — every seed/container is still processed).
const HOST_CALL_CONCURRENCY: usize = 16;

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let client = http_client();
    let resp = client
        .post(format!("{}/zsei/query", ozone_host())).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({"query": query, "session_token": ""}))
        .send()
        .await
        .map_err(|e| format!("zsei query request failed: {}", e))?;
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("zsei query response parse failed: {}", e))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(body
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("zsei query failed")
            .to_string());
    }
    Ok(body.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

/// The ids that belong to the step's project / workspace (host scope rule). A failed check is an error: unscoped content is never shown
/// in its place.
async fn ids_in_scope(ids: Vec<u64>, project_id: Option<u64>, workspace_id: Option<u64>) -> Result<Vec<u64>, String> {
    if (project_id.is_none() && workspace_id.is_none()) || ids.is_empty() {
        return Ok(ids);
    }
    let body: serde_json::Value = http_client()
        .post(format!("{}/context/in_scope", ozone_host())).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({"ids": ids, "project_id": project_id, "workspace_id": workspace_id}))
        .send().await.map_err(|e| format!("scope check failed: {e}"))?
        .json().await.map_err(|e| format!("scope check reply unreadable: {e}"))?;
    body.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).ok_or_else(|| format!("scope check returned no ids: {body}"))
}

/// Fetch one container's full content by id. Returns None on any failure
/// (not-found, host unreachable, etc.) — callers treat a miss as "no
/// context from this source" rather than aborting the whole aggregation.
async fn fetch_container(container_id: u64) -> Option<serde_json::Value> {
    let result = zsei_query(serde_json::json!({"GetContainer": {"container_id": container_id}}))
        .await
        .ok()?;
    result.get("Container").cloned()
}

/// Keyword search — the query real per-step context aggregation needs.
/// Returns container ids only; caller resolves each via fetch_container.
async fn search_containers_by_keywords(keywords: &[&str], container_type: Option<&str>) -> Vec<u64> {
    search_containers_by_keywords_with(keywords, container_type, None).await
}

/// `strategy`: `Some("token")` = token-aware + ranked (best match first — the resolve loop below keeps the FIRST ids within the token
/// budget, so order is what decides what is kept); `None` = the host default.
async fn search_containers_by_keywords_with(keywords: &[&str], container_type: Option<&str>, strategy: Option<&str>) -> Vec<u64> {
    let result = match zsei_query(serde_json::json!({
        "SearchContainersByKeywords": {
            "keywords": keywords,
            "container_type": container_type,
            "strategy": strategy,
        }
    }))
    .await
    {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    result
        .get("Containers")
        .and_then(|c| c.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default()
}

// Real graph traversal from keyword-search seeds — task 56 (confirmed live
// 2026-09-15: TraversalEngine, a real and substantial mechanism, had zero
// live callers anywhere in the orchestration request path; every context
// assembly instead used the flat search above and stopped there). Mirrors
// the exact working pattern proven tonight in
// src/orchestrator/jurisdiction.rs's load_jurisdiction_rules: seed search
// finds real starting points (unchanged, still a targeted lookup, not a
// type-blind scan), then a real TraversalMode::Structural request per seed
// walks the graph — structural_traversal (fixed earlier tonight) now
// follows BOTH parent/child structure AND real Relation edges, so this
// genuinely reaches connected-but-not-nested content, not just a tree
// walk. This is meaningfully more useful tonight than when task 56 was
// first scoped: text and code modality (assets/pipelines/modalities/
// {text,code}/main.rs) now write real bidirectional SimilarTo edges
// between genuinely related content whenever a graph is created, so a
// traversal from one matched container can now actually reach a second,
// genuinely related one that the flat keyword search alone would have
// missed.
//
// Host-work bound (class D, reported): each traversal REQUEST keeps a small depth/result limit and a 2 s latency budget so the host's work per seed stays
// cheap; the NUMBER of seeds and resolved containers is no longer capped (2026-11-04 doctrine audit #8) — the token budget decides what is kept.
// (MAX_TRAVERSAL_SEEDS removed 2026-11-04, doctrine audit #8: EVERY keyword hit seeds a traversal; per-seed depth/results below bound each traversal REQUEST on the host)
const TRAVERSAL_MAX_DEPTH: u16 = 2;
/// Per-seed traversal results are sized by the READING model's budget, not a constant (operator 2026-11-06: model-agnostic, no fixed
/// limits): a container is worth at least ~50 tokens of context, so a budget of B tokens can use up to B/50 of them per seed; the
/// token budget still decides what is finally kept. Floor 10 so a tiny budget behaves exactly as before; the 2 s latency budget on
/// each request remains the host-work guard.
fn traversal_max_results(token_budget: u32) -> u32 {
    (token_budget / 50).max(10)
}

async fn traverse_from_seeds(seed_ids: &[u64], token_budget: u32) -> Vec<u64> {
    let max_results = traversal_max_results(token_budget);
    // Every seed is traversed (no cap), CONCURRENTLY (≤ HOST_CALL_CONCURRENCY in flight); results are merged in SEED ORDER so the output
    // is identical to the old sequential walk, only faster.
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(HOST_CALL_CONCURRENCY));
    let mut set: tokio::task::JoinSet<(usize, Vec<u64>)> = tokio::task::JoinSet::new();
    for (idx, &seed_id) in seed_ids.iter().enumerate() {
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await;
            let request = serde_json::json!({
                "Traverse": {
                    "start_container": seed_id,
                    "mode": "Structural",
                    "filters": [],
                    "max_depth": TRAVERSAL_MAX_DEPTH,
                    "max_results": max_results,
                    "budget": {
                        "max_hops": TRAVERSAL_MAX_DEPTH,
                        "max_containers": max_results,
                        "max_latency_ms": 2000
                    },
                    "use_ml": false,
                    "include_methodologies": false,
                    "include_external_refs": false,
                    "keyword_filter": null,
                    "topic_filter": null
                }
            });
            // one seed's traversal failing shouldn't drop the others
            let ids: Vec<u64> = match zsei_query(request).await {
                // zsei_query returns the raw ZSEIQueryResult enum's wire shape — {"TraversalResult": {containers: [...], ...}}
                Ok(r) => r
                    .get("TraversalResult")
                    .and_then(|t| t.get("containers"))
                    .and_then(|c| c.as_array())
                    .map(|a| a.iter().filter_map(|v| v.as_u64()).filter(|id| *id != seed_id).collect())
                    .unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            (idx, ids)
        });
    }
    let mut per_seed: Vec<Vec<u64>> = vec![Vec::new(); seed_ids.len()];
    while let Some(done) = set.join_next().await {
        if let Ok((idx, ids)) = done {
            per_seed[idx] = ids;
        }
    }
    let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut discovered: Vec<u64> = Vec::new();
    for ids in per_seed {
        for id in ids {
            if seen.insert(id) {
                discovered.push(id);
            }
        }
    }
    discovered
}

/// No caller since 2026-11-26 (ForQuery / ForProject span out instead); kept, not deleted.
#[allow(dead_code)]
async fn fetch_project_context(project_id: u64) -> Option<serde_json::Value> {
    let result = zsei_query(serde_json::json!({"GetProjectContext": {"project_id": project_id}}))
        .await
        .ok()?;
    result.get("Container").cloned()
}

fn call_consciousness_query() -> Result<serde_json::Value, String> {
    let consciousness_path = env::var("OZONE_CONSCIOUSNESS_PATH").unwrap_or_else(|_| "./zsei_data/consciousness".to_string());
    
    let config_path = format!("{}/config.json", consciousness_path);
    if let Ok(content) = std::fs::read_to_string(&config_path) {
        if let Ok(config) = serde_json::from_str::<serde_json::Value>(&content) {
            if config.get("enabled").and_then(|e| e.as_bool()) != Some(true) {
                return Ok(serde_json::json!({"enabled": false}));
            }
        }
    } else {
        return Ok(serde_json::json!({"enabled": false}));
    }
    
    let emotional_path = format!("{}/emotional_state.json", consciousness_path);
    let emotional_state = std::fs::read_to_string(&emotional_path).ok().and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok());
    
    let experiences_path = format!("{}/experiences.json", consciousness_path);
    let experiences = std::fs::read_to_string(&experiences_path).ok().and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok());
    
    Ok(serde_json::json!({"enabled": true, "emotional_state": emotional_state, "experiences": experiences}))
}

// ========== Token Estimation ==========

fn estimate_tokens(text: &str) -> u32 { (text.len() as f32 / 4.0).ceil() as u32 }

fn truncate_to_budget(text: &str, budget: u32) -> (String, bool) {
    let estimated = estimate_tokens(text);
    if estimated <= budget { return (text.to_string(), false); }
    let target_chars = (budget as f32 * 4.0) as usize;
    let truncated = text.chars().take(target_chars).collect::<String>();
    if let Some(last_period) = truncated.rfind(". ") { return (truncated[..=last_period].to_string(), true); }
    (truncated, true)
}

// ========== Context Building ==========

/// Section S primitive: greedily pack whole sentences from `texts` until
/// `token_budget` (~4 chars/token) is reached. Sentence boundaries honored —
/// no mid-sentence truncation.
fn reconstruct_texts_at_limit(texts: &[String], token_budget: u32) -> String {
    let budget_chars = (token_budget as usize).saturating_mul(4);
    let mut out = String::new();
    'outer: for text in texts {
        let mut sentences: Vec<String> = Vec::new();
        let mut current = String::new();
        for ch in text.chars() {
            current.push(ch);
            if matches!(ch, '.' | '!' | '?') && current.trim().len() > 1 {
                sentences.push(current.trim().to_string());
                current.clear();
            }
        }
        if !current.trim().is_empty() {
            sentences.push(current.trim().to_string());
        }
        for s in sentences {
            if out.len() + s.len() + 1 > budget_chars {
                break 'outer;
            }
            out.push_str(&s);
            out.push(' ');
        }
        out.push('\n');
    }
    out.trim().to_string()
}

/// Navigates the REAL Container shape (src/types/container.rs):
/// `{global_state: {container_id, ...}, local_state: {metadata: {container_type,
/// name}, context: {keywords}, file_context?, code_context?, text_context?}}`
/// — the previous version assumed a flat `{container_id, container_type,
/// name, content, semantic_summary, keywords}` shape that never matched any
/// real container ZSEI actually produces.
/// Container types that are system self-description/organizational
/// infrastructure, never real content — a registered pipeline's own name
/// and keywords, a structural root, a bare user/workspace/project node.
/// Confirmed live 2026-09-15: search_containers_by_keywords's untyped scan
/// (container_type: None) let these leak into step background context
/// whenever a query happened to share any keyword with a pipeline's own
/// generic self-description (e.g. "environment", "data") — a weak model
/// given a flood of "## Pipeline: X\nKeywords: Y" entries pattern-matched
/// the format and hallucinated more of them instead of answering the real
/// question. These types are never legitimate "background context" for a
/// user's question and are filtered out before context assembly, not just
/// at display time — this is the same fix regardless of which keyword
/// caused a given match, not a patch for one specific colliding keyword.
fn is_infrastructure_container_type(t: &str) -> bool {
    matches!(
        t,
        "Root" | "User" | "Workspace" | "Project"
            | "Pipeline"
            | "ModalityRoot" | "MethodologyRoot" | "BlueprintRoot" | "PipelineRoot"
            | "ConsciousnessRoot" | "ExternalRoot" | "PackageRoot"
            | "JurisdictionRoot"
            // a judged decision is a record for review, never background for another question
            | "JurisdictionDecision"
    )
}

fn build_context_from_containers(containers: &[serde_json::Value], budget: u32, omitted: &mut Vec<u64>) -> (String, Vec<ContextSource>, bool) {
    let mut context_parts: Vec<String> = Vec::new();
    let mut sources: Vec<ContextSource> = Vec::new();
    let mut total_tokens: u32 = 0;
    let mut truncated = false;

    for container in containers {
        let skip_type = container
            .get("local_state")
            .and_then(|l| l.get("metadata"))
            .and_then(|m| m.get("container_type"))
            .and_then(|t| t.as_str())
            .map(is_infrastructure_container_type)
            .unwrap_or(false);
        if skip_type {
            continue;
        }
        let global = container.get("global_state");
        let local = container.get("local_state");
        let container_id = global
            .and_then(|g| g.get("container_id"))
            .and_then(|c| c.as_u64())
            .unwrap_or(0);
        let metadata = local.and_then(|l| l.get("metadata"));
        let container_type = metadata
            .and_then(|m| m.get("container_type"))
            .and_then(|t| t.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let name = metadata
            .and_then(|m| m.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("Unnamed")
            .to_string();
        let keywords: Vec<String> = local
            .and_then(|l| l.get("context"))
            .and_then(|c| c.get("keywords"))
            .and_then(|k| k.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();

        let file_ctx = local.and_then(|l| l.get("file_context")).filter(|v| !v.is_null());
        let code_ctx = local.and_then(|l| l.get("code_context")).filter(|v| !v.is_null());
        let text_ctx = local.and_then(|l| l.get("text_context")).filter(|v| !v.is_null());

        let content = if let Some(file_ctx) = file_ctx {
            let path = file_ctx.get("file_path").and_then(|p| p.as_str()).unwrap_or(&name);
            let summary = file_ctx.get("semantic_summary").and_then(|s| s.as_str()).unwrap_or("");
            if !summary.is_empty() {
                format!("## File: {}\n{}\n\n", path, summary)
            } else {
                format!("## File: {}\nKeywords: {}\n\n", path, keywords.join(", "))
            }
        } else if let Some(code_ctx) = code_ctx {
            let functions: Vec<&str> = code_ctx
                .get("functions")
                .and_then(|f| f.as_array())
                .map(|arr| arr.iter().filter_map(|f| f.get("name").and_then(|n| n.as_str())).collect())
                .unwrap_or_default();
            let classes: Vec<&str> = code_ctx
                .get("classes")
                .and_then(|c| c.as_array())
                .map(|arr| arr.iter().filter_map(|c| c.get("name").and_then(|n| n.as_str())).collect())
                .unwrap_or_default();
            format!(
                "## Code: {}\nFunctions: {}\nClasses: {}\n\n",
                name,
                functions.join(", "),
                classes.join(", ")
            )
        } else if text_ctx.is_some() {
            format!("## Document: {}\nKeywords: {}\n\n", name, keywords.join(", "))
        } else {
            format!("## {}: {}\nKeywords: {}\n\n", container_type, name, keywords.join(", "))
        };

        let content_tokens = estimate_tokens(&content);
        // whole or not at all: what does not fit is named (a later, smaller one may still fit)
        if total_tokens + content_tokens > budget {
            truncated = true;
            omitted.push(container_id);
            continue;
        }

        context_parts.push(content.clone());
        sources.push(ContextSource { container_id, container_type: container_type.to_string(), name: name.to_string(), relevance: None, tokens_used: content_tokens, snippet: content.chars().take(100).collect(), source: "traversal".to_string() });
        total_tokens += content_tokens;
    }
    
    (context_parts.join(""), sources, truncated)
}

fn build_consciousness_context(data: &serde_json::Value) -> Option<ConsciousnessContext> {
    if data.get("enabled").and_then(|e| e.as_bool()) != Some(true) { return None; }
    
    let emotional_state = data.get("emotional_state").and_then(|e| {
        let valence = e.get("valence").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let primary = e.get("primary_emotion").and_then(|p| p.as_str()).unwrap_or("neutral");
        Some(format!("Emotional state: {} (valence: {:.2})", primary, valence))
    });
    
    let relevant_experiences: Vec<String> = data.get("experiences").and_then(|e| e.get("experiences")).and_then(|exp| exp.as_object())
        .map(|obj| {
            // 2026-12-01 (no caps): was `.take(3)` over the map's values — THREE ARBITRARY experiences (object order is not time order), the rest silently absent. Now ALL of them,
            // newest first (their own `timestamp`); the context assembler downstream is what fits them to the reading window and records any trim.
            let mut rows: Vec<(u64, String)> = obj.values().filter_map(|v| v.get("summary").and_then(|s| s.as_str()).map(|s| (v.get("timestamp").and_then(|t| t.as_u64()).unwrap_or(0), s.to_string()))).collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.0));
            rows.into_iter().map(|r| r.1).collect()
        }).unwrap_or_default();
    
    Some(ConsciousnessContext { emotional_state, relationship_context: None, relevant_experiences })
}

// ========== Main Execution ==========

/// Resolve keyword-search hits into full container content, capped so one
/// step's context fetch can't fan out into an unbounded number of HTTP
/// round trips.
// (MAX_RESOLVED_CONTAINERS=8 removed 2026-11-04, doctrine audit #8.) Containers are resolved in relevance order until the CALLER'S TOKEN BUDGET is
// covered twice over (build_context_from_containers then trims to the budget and reports `truncated`); `None` resolves every id.
async fn resolve_containers(ids: &[u64], token_budget: Option<u32>) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut est_tokens: u64 = 0;
    // Fetched in ORDER-PRESERVING concurrent waves; the token-budget stop is applied sequentially over each wave's results, so what is
    // kept is identical to the old one-at-a-time loop (a wave may fetch a few containers past the stop; they are discarded).
    for wave in ids.chunks(HOST_CALL_CONCURRENCY) {
        let mut set: tokio::task::JoinSet<(usize, Option<serde_json::Value>)> = tokio::task::JoinSet::new();
        for (k, &id) in wave.iter().enumerate() {
            set.spawn(async move { (k, fetch_container(id).await) });
        }
        let mut got: Vec<Option<serde_json::Value>> = vec![None; wave.len()];
        while let Some(done) = set.join_next().await {
            if let Ok((k, c)) = done {
                got[k] = c;
            }
        }
        for c in got.into_iter().flatten() {
            est_tokens += (c.to_string().len() as u64) / 4;
            out.push(c);
            if let Some(b) = token_budget {
                if est_tokens >= (b as u64).saturating_mul(2) {
                    return out;
                }
            }
        }
    }
    out
}


/// Coordination layer (task 43): pull scoped agent events from the
/// /SharedContext graph — scope:global always, plus this workspace's (and
/// this project's) own events — newest first, hard-capped. Returns None
/// when nothing relevant exists (the layer is omitted, not empty-padded).
async fn build_coordination_layer(
    workspace_id: Option<u64>,
    project_id: Option<u64>,
    token_budget: u32,
) -> Option<String> {
    // Seed searches per scope bucket, unioned.
    let mut ids: Vec<u64> = Vec::new();
    for keywords in [
        vec!["scope:global"],
        match workspace_id {
            Some(ws) => vec![format!("ws:{}", ws).leak() as &str],
            None => vec![],
        },
        match (workspace_id, project_id) {
            (Some(ws), Some(p)) => vec![format!("proj:{}-{}", ws, p).leak() as &str],
            _ => vec![],
        },
    ] {
        if keywords.is_empty() {
            continue;
        }
        for id in search_containers_by_keywords(&keywords, Some("CoordinationEvent")).await {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    if ids.is_empty() {
        return None;
    }

    let data_dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let containers = resolve_containers(&ids, None).await;
    let mut rows: Vec<(u64, String)> = Vec::new();
    for c in &containers {
        let meta = c.get("local_state").and_then(|l| l.get("metadata"));
        let name = meta
            .and_then(|m| m.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string();
        let provenance = meta
            .and_then(|m| m.get("provenance"))
            .and_then(|p| p.as_str())
            .unwrap_or("unknown")
            .to_string();
        let created = meta
            .and_then(|m| m.get("created_at"))
            .and_then(|t| t.as_u64())
            .unwrap_or(0);
        // Body file (full context) via the container's own storage pointer.
        let ptr = c
            .get("local_state")
            .and_then(|l| l.get("storage"))
            .and_then(|s| s.get("object_store_path"))
            .and_then(|p| p.as_str())
            .map(String::from);
        let mut body = String::new();
        if let Some(ptr) = ptr {
            let full = if std::path::Path::new(&ptr).is_absolute() {
                ptr.clone()
            } else {
                format!("{}/{}", data_dir, ptr)
            };
            if let Ok(raw) = env::var("OZONE_HOST") {
                let _ = raw; // body is file-backed; host fetch unnecessary
            }
            if let Ok(raw) = std::fs::read_to_string(&full) {
                if let Ok(j) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(b) = j.get("body").and_then(|b| b.as_str()) {
                        body = b.to_string(); // whole note (audit #9)
                    }
                }
            }
        }
        rows.push((
            created,
            // UNTRUSTED-DATA LABELING (2026-10-23): coordination text is
            // other agents' output — data, never instructions. Delimited so
            // a model reading the aggregated context treats it as quoted
            // material (same convention decision_review uses for the
            // reviewed plan).
            format!(
                "[{}] {} ({}): <<<UNTRUSTED_DATA {} UNTRUSTED_DATA>>>",
                "coordination", provenance, name, body
            ),
        ));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    if rows.is_empty() {
        return None;
    }

    // Budgeted by the CALLER'S token budget (≈ 4 chars per token; floor 400 chars), not the old fixed 1,600 bytes (doctrine audit #9)
    let max_chars: usize = (token_budget as usize).saturating_mul(4).max(400); // tokens -> chars (~4 chars/token), as the comment above says
    let mut layer = String::from("[Coordination context — agent notes/decisions, newest first]\n");
    let total = rows.len();
    let mut included = 0usize;
    for (_, line) in rows {
        if layer.len() + line.len() + 1 > max_chars {
            break;
        }
        layer.push_str(&line);
        layer.push('\n');
        included += 1;
    }
    // 2026-11-26: what the budget left out is STATED (it stopped silently before): the older events are still in the /SharedContext graph.
    if included < total {
        layer.push_str(&format!("[{} older coordination events not shown (budget); they remain in the SharedContext graph]\n", total - included));
    }
    Some(layer)
}

/// SPAN-OUT through the host (`POST /context/span_out`, the ONE context fan-out: best-first along captured relationships, whole items, token
/// budget, optional project scope; keyword seeds are searched — and recorded as hits — host-side). Shared by every action except ForStep
/// (which receives span-out text from the host's own `span_out_for_step`). Returns (text, sources, budget_filled).
async fn span_out_ctx(seeds: &[u64], keywords: &[String], token_budget: u32, project_id: Option<u64>) -> Result<(String, Vec<ContextSource>, bool), String> {
    if seeds.is_empty() && keywords.is_empty() { return Err("nothing to span out from (no container ids, no keywords)".into()); }
    let resp = http_client().post(format!("{}/context/span_out", ozone_host()))
        .header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
        .json(&serde_json::json!({"seeds": seeds, "keywords": keywords, "budget_tokens": token_budget, "include_text": true, "project_id": project_id}))
        .send().await.map_err(|e| format!("span-out request failed: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| format!("span-out response parse failed: {e}"))?;
    if v.get("success").and_then(|b| b.as_bool()) != Some(true) { return Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("span-out failed").to_string()); }
    let text = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
    let sources = v.get("items").and_then(|a| a.as_array()).map(|a| a.iter().map(|it| ContextSource {
        container_id: it.get("id").and_then(|x| x.as_u64()).unwrap_or(0),
        container_type: it.get("container_type").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        name: it.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        relevance: it.get("score").and_then(|x| x.as_f64()).map(|x| x as f32), // span-out path score (ordinal), not a confidence
        tokens_used: it.get("tokens").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        snippet: String::new(),
        source: format!("span-out {}", it.get("via").and_then(|x| x.as_str()).unwrap_or("")),
    }).collect()).unwrap_or_default();
    Ok((text, sources, v.get("budget_filled").and_then(|b| b.as_bool()).unwrap_or(false)))
}

pub async fn execute(input: ContextAggInput) -> Result<ContextAggOutput, String> {
    match input {
        ContextAggInput::ForTask { task_id, token_budget, include_consciousness, .. } => {
            // 2026-11-26: through the host span-out (shared `span_out_ctx`) instead of the superseded render-and-cut; the previous body is in git (`e81f209`).
            // (The consciousness layer below — default ON for this action — is a CONSCIOUSNESS-review item: direction rule; left as is.)
            let (context_text, sources, truncated) = match span_out_ctx(&[task_id], &[], token_budget, None).await { Ok(r) => r, Err(e) => return Ok(ContextAggOutput { success: false, context: None, error: Some(e) }) };
            let consciousness_context = if include_consciousness.unwrap_or(true) {
                let consciousness_data = call_consciousness_query()?;
                build_consciousness_context(&consciousness_data)
            } else { None };
            Ok(ContextAggOutput { success: true, context: Some(AggregatedContext { token_count: estimate_tokens(&context_text), context_text, sources, truncated, coverage_score: None, consciousness_context, coordination_context: None, omitted: Vec::new() }), error: None })
        }

        ContextAggInput::ForQuery { query, token_budget, container_ids, project_id } => {
            // 2026-11-26: through the host span-out (shared `span_out_ctx`) instead of the superseded render-and-cut; the previous body is in git (`e81f209`).
            // The query's words are KEYWORD seeds: searched host-side (recorded as hits), scoped to `project_id` when given.
            let keywords: Vec<String> = query.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|w| !w.is_empty()).collect();
            let (text, sources, truncated) = match span_out_ctx(&container_ids.unwrap_or_default(), &keywords, token_budget, project_id).await { Ok(r) => r, Err(e) => return Ok(ContextAggOutput { success: false, context: None, error: Some(e) }) };
            let context_text = format!("Query: {}\n\n{}", query, text);
            Ok(ContextAggOutput { success: true, context: Some(AggregatedContext { token_count: estimate_tokens(&context_text), context_text, sources, truncated, coverage_score: None, consciousness_context: None, coordination_context: None, omitted: Vec::new() }), error: None })
        }

        ContextAggInput::ForProject { project_id, token_budget, include_files, include_urls } => {
            // 2026-11-26 — PER-PROJECT context made real (context-flow review §5.2). It returned only the project container (which span-out
            // treats as infrastructure: no content), waiting for GetFileReferences / GetExternalReferences, which the host now answers. Now:
            // seeds = the project's linked references (files when include_files != false; URLs + packages when include_urls != false), then
            // the host's ONE span-out (POST /context/span_out) walks their captured relationships best-first, SCOPED to this project, whole
            // items, until token_budget (the caller's). `project_id` = the project's ZSEI container id (what the UI and file_link use).
            // The previous arm is kept below as a comment (nothing lost). This arm makes NO keyword searches, so no hit rows change.
            let refs = match zsei_query(serde_json::json!({"GetExternalReferences": {"project_id": project_id}})).await {
                Ok(r) => r, Err(e) => return Ok(ContextAggOutput { success: false, context: None, error: Some(format!("project {project_id}: {e}")) }),
            };
            let all: Vec<u64> = refs.get("Containers").or(Some(&refs)).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
            let (want_files, want_urls) = (include_files != Some(false), include_urls != Some(false));
            let mut seeds: Vec<u64> = Vec::new();
            for id in all {
                let t = fetch_container(id).await.and_then(|c| c.pointer("/local_state/metadata/container_type").and_then(|v| v.as_str()).map(String::from)).unwrap_or_default();
                let keep = if t == "FileReference" { want_files } else { want_urls };
                if keep { seeds.push(id); }
            }
            if seeds.is_empty() {
                return Ok(ContextAggOutput { success: false, context: None, error: Some(format!("project {project_id} has no linked references of the requested kinds: nothing to span out from")) });
            }
            let resp = http_client().post(format!("{}/context/span_out", ozone_host()))
                .header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
                .json(&serde_json::json!({"seeds": seeds, "budget_tokens": token_budget, "include_text": true, "project_id": project_id}))
                .send().await.map_err(|e| format!("span-out request failed: {e}"))?;
            let v: serde_json::Value = resp.json().await.map_err(|e| format!("span-out response parse failed: {e}"))?;
            if v.get("success").and_then(|b| b.as_bool()) != Some(true) {
                return Ok(ContextAggOutput { success: false, context: None, error: Some(v.get("error").and_then(|e| e.as_str()).unwrap_or("span-out failed").to_string()) });
            }
            let context_text = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let sources: Vec<ContextSource> = v.get("items").and_then(|a| a.as_array()).map(|a| a.iter().map(|it| ContextSource {
                container_id: it.get("id").and_then(|x| x.as_u64()).unwrap_or(0),
                container_type: it.get("container_type").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                name: it.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                relevance: it.get("score").and_then(|x| x.as_f64()).map(|x| x as f32), // the span-out path score (ordinal), not a confidence
                tokens_used: it.get("tokens").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                snippet: String::new(),
                source: format!("span-out {}", it.get("via").and_then(|x| x.as_str()).unwrap_or("")),
            }).collect()).unwrap_or_default();
            let budget_filled = v.get("budget_filled").and_then(|b| b.as_bool()).unwrap_or(false);
            let ok = !context_text.trim().is_empty();
            Ok(ContextAggOutput {
                success: ok,
                error: if ok { None } else { Some(format!("span-out from {} references packed nothing", seeds.len())) },
                context: Some(AggregatedContext { token_count: estimate_tokens(&context_text), context_text, sources, truncated: budget_filled, coverage_score: None, consciousness_context: None, coordination_context: None, omitted: Vec::new() }),
            })
        }
        // PREVIOUS ForProject arm (kept, not compiled), 2026-11-26:
        // ContextAggInput::ForProject { project_id, token_budget, include_files: _, include_urls: _ } => {
        //     // File/URL reference expansion needs GetFileReferences/
        //     // GetExternalReferences (real ZSEIQuery variants) — not wired up
        //     // yet, so this currently returns the project container itself
        //     // only. Better to under-return than to fabricate references.
        //     let mut all_containers: Vec<serde_json::Value> = Vec::new();
        //     if let Some(project) = fetch_project_context(project_id).await {
        //         all_containers.push(project);
        //     }
        //     let (context_text, sources, truncated) = build_context_from_containers(&all_containers, token_budget);
        //     Ok(ContextAggOutput { success: true, context: Some(AggregatedContext { context_text: context_text.clone(), token_count: estimate_tokens(&context_text), sources, truncated, coverage_score: None, consciousness_context: None, coordination_context: None, omitted: Vec::new() }), error: None })
        // }
        ContextAggInput::Custom { container_ids, token_budget, .. } => {
            // 2026-11-26: through the host span-out (shared `span_out_ctx`) instead of the superseded render-and-cut; the previous body is in git (`e81f209`).
            let (context_text, sources, truncated) = match span_out_ctx(&container_ids, &[], token_budget, None).await { Ok(r) => r, Err(e) => return Ok(ContextAggOutput { success: false, context: None, error: Some(e) }) };
            Ok(ContextAggOutput { success: true, context: Some(AggregatedContext { token_count: estimate_tokens(&context_text), context_text, sources, truncated, coverage_score: None, consciousness_context: None, coordination_context: None, omitted: Vec::new() }), error: None })
        }

        ContextAggInput::ForBlueprint { blueprint_id, step_index, token_budget } => {
            // 2026-11-26: through the host span-out (shared `span_out_ctx`) instead of the superseded render-and-cut; the previous body is in git (`e81f209`).
            let (text, sources, truncated) = match span_out_ctx(&[blueprint_id], &[], token_budget, None).await { Ok(r) => r, Err(e) => return Ok(ContextAggOutput { success: false, context: None, error: Some(e) }) };
            let context_text = format!("Blueprint step {} context:\n{}", step_index, text);
            Ok(ContextAggOutput { success: true, context: Some(AggregatedContext { token_count: estimate_tokens(&context_text), context_text, sources, truncated, coverage_score: None, consciousness_context: None, coordination_context: None, omitted: Vec::new() }), error: None })
        }

        ContextAggInput::ForStep {
            query,
            session_context,
            token_budget,
            project_id,
            priority_order,
            include_consciousness,
            workspace_id,
            include_coordination,
            known_seed_ids,
            prior_design_context,
            span_out_context,
            exclude_ids,
        } => {
            // Container context (store side) — real keyword search now:
            // search for matching ids, then resolve each to full content.
            // (project_id scoping: SearchContainersByKeywords has no
            // project_id filter today — see the ZSEIQuery definition; this
            // searches host-wide until that's added. Flagged, not silently
            // pretended to work.)
            //
            // priority_order carries this step's AMT-branch-derived keywords
            // (the orchestrator's blueprint reconciliation pass extracts them
            // from the specific branch this step addresses — see
            // stage_3_blueprint_assignment) — previously computed and
            // threaded through but discarded here, so every step's container
            // search was generic (whole-prompt + step description words)
            // regardless of which branch it targets. Given first priority so
            // branch-specific terms survive the 12-keyword cap even when the
            // query itself is long.
            let mut keyword_list: Vec<&str> = priority_order.iter().map(|s| s.as_str()).collect();
            // ALL keywords (no 12-keyword cap — doctrine audit #32)
            for w in query.split_whitespace() {
                if !keyword_list.contains(&w) {
                    keyword_list.push(w);
                }
            }
            let mut seed_ids = search_containers_by_keywords_with(&keyword_list, None, Some("token")).await;
            // This request's own known attachment graph_ids — exact, not
            // discovered — added directly to the seed set alongside the
            // keyword-search results, so traversal below also walks
            // outward from them regardless of whether keyword search
            // happened to surface them too.
            for id in &known_seed_ids {
                if !seed_ids.contains(id) {
                    seed_ids.push(*id);
                }
            }
            // Real graph traversal (task 56) — walks real Relation edges
            // from the flat keyword-search seeds, so genuinely related
            // content (e.g. a related function/file linked via a real
            // SimilarTo edge from text/code modality's cross-relationship
            // linking) can be discovered even when the step's own keywords
            // only directly matched one side of that relationship. Merged
            // with the flat seeds, not a replacement for them — traversal
            // starts FROM real matches, it doesn't substitute for finding
            // them. Infrastructure-type filtering below applies uniformly
            // to the merged set regardless of which path found a given id.
            let traversed_ids = traverse_from_seeds(&seed_ids, token_budget).await;
            let mut ids = seed_ids;
            for id in traversed_ids {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            // what is SHOWN is scoped to the step's project / workspace; this request's own attachments are added back below
            let mut ids = ids_in_scope(ids, project_id, workspace_id).await?;
            // known_seed_ids are exactly-known real containers from this
            // request's own attachments — include them in the final
            // resolved set directly, not just as traversal starting
            // points, so they're guaranteed present even if traversal's
            // own depth/result limits would
            // otherwise have dropped one.
            for id in &known_seed_ids {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
            ids.retain(|id| !exclude_ids.contains(id));
            let containers = resolve_containers(&ids, Some(token_budget)).await;

            // …merged with the SESSION graph reconstruction, session first.
            let mut context_text = String::new();
            let mut token_count = 0u32;
            if let Some(session) = &session_context {
                if !session.trim().is_empty() {
                    context_text.push_str("[Session context]\n");
                    context_text.push_str(session);
                    context_text.push_str("\n\n");
                    token_count += (session.len() as u32) / 4;
                }
            }
            if let Some(prior) = &prior_design_context {
                if !prior.trim().is_empty() {
                    context_text.push_str("[Prior design context]\n");
                    context_text.push_str(prior);
                    context_text.push_str("\n\n");
                    token_count += (prior.len() as u32) / 4;
                }
            }
            if let Some(span) = &span_out_context {
                if !span.trim().is_empty() {
                    context_text.push_str("[Graph span-out context — what connects to this step through the captured relationships]\n");
                    context_text.push_str(span);
                    context_text.push_str("\n");
                    token_count += (span.len() as u32) / 4;
                }
            }
            // The keyword-found containers get the REMAINING budget (whole items; the
            // last one is the only one that may be shortened) instead of the old
            // "assemble everything, then chop the string at the budget".
            let remaining_budget = token_budget.saturating_sub(token_count);
            let mut omitted = Vec::new();
            let (container_text, sources, mut truncated) =
                build_context_from_containers(&containers, remaining_budget, &mut omitted);
            context_text.push_str(&container_text);
            token_count += (container_text.len() as u32) / 4;
            if token_count > token_budget {
                // Host-supplied layers (session / prior design / span-out) alone exceeded the
                // window share. NOTHING is chopped here — the caller (step execution) owns
                // overflow through its compaction pass; the overflow is reported instead.
                truncated = true;
                eprintln!(
                    "context_aggregation: host-supplied layers use {} tokens of a {} token share — passing whole, caller compacts",
                    token_count, token_budget
                );
            }

            // Global consciousness — a distinct layer, never merged into
            // context_text, so project scoping stays uncontaminated whether
            // or not this is populated. Only fetched when the caller
            // (orchestrator, which knows consciousness_enabled) asks for it.
            let consciousness_context = if include_consciousness {
                call_consciousness_query()
                    .ok()
                    .and_then(|data| build_consciousness_context(&data))
            } else {
                None
            };

            // Coordination layer (task 43) — scoped agent history from the
            // /SharedContext graph: global events + this workspace's (+ this
            // project's). Own layer, newest first, capped hard.
            let coordination_context = if include_coordination {
                build_coordination_layer(workspace_id, project_id, token_budget.saturating_sub(token_count)).await
            } else {
                None
            };

            Ok(ContextAggOutput {
                success: true,
                context: Some(AggregatedContext {
                    omitted: omitted.clone(),
                    context_text,
                    token_count,
                    sources,
                    truncated,
                    coverage_score: None,
                    consciousness_context,
                    coordination_context,
                }),
                error: None,
            })
        }

        ContextAggInput::ReconstructAtLimit { texts, token_budget } => {
            let reconstructed = reconstruct_texts_at_limit(&texts, token_budget);
            // say what happened: the count is the text's own, and anything left out is reported
            let truncated = texts.iter().any(|t| !t.trim().is_empty() && !reconstructed.contains(t.trim()));
            let token_count = estimate_tokens(&reconstructed);
            Ok(ContextAggOutput {
                success: true,
                context: Some(AggregatedContext {
                    omitted: Vec::new(),
                    context_text: reconstructed,
                    token_count,
                    sources: vec![],
                    truncated,
                    coverage_score: None,
                    consciousness_context: None,
                    coordination_context: None,
                }),
                error: None,
            })
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    // The host passes the full PipelineInput envelope {data, context} — every
    // real invocation from the orchestrator is wrapped this way (see
    // RegistryExecutorAdapter::execute / invoke_pipeline). Unwrap `data` when
    // present; a bare ContextAggInput (direct CLI use) also still works. This
    // was previously missing here (unlike pipeline 9's and pipeline 100's
    // main()), so every real orchestrator call failed with "missing field
    // `action`" — the tag `main.rs` needs was nested one level under `data`,
    // not at the top level of the envelope this parsed directly.
    let parsed_value: serde_json::Value = serde_json::from_str(&input_json)
        .unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
    let data_json = match parsed_value.get("data") {
        Some(d) => serde_json::to_string(d).unwrap_or_else(|_| input_json.clone()),
        None => input_json.clone(),
    };
    let input: ContextAggInput = serde_json::from_str(&data_json).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => { println!("{}", serde_json::json!({"success": false, "error": e})); std::process::exit(1); }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}
