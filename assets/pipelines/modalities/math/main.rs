//! OZONE Studio - Pipeline 105: Math Analysis
//!
//! Modality pipeline for mathematical content processing and structural graph creation.
//! This is a KEY PIPELINE for demonstrating AGI-level consistency over long-form work.
//!
//! Analyzes mathematical expressions, proofs, and theorems to create traversable graphs
//! where each step maintains explicit connections to prerequisites, variables, and assumptions.
//!
//! # The AGI Insight
//! Traditional LLMs lose consistency after ~50 steps in complex proofs because they rely
//! on statistical regeneration. This pipeline enables 1000+ step verification by:
//! - Creating explicit graph nodes for each proof step
//! - Tracking variable scopes through a scope tree
//! - Maintaining edges to prerequisites and consequences
//! - Enabling independent verification of ANY step via graph traversal
//!
//! # Actions
//! - `ParseExpression`: Parse mathematical expressions (LaTeX, MathML, etc.)
//! - `AnalyzeProof`: Break down proof into verifiable steps
//! - `VerifyStep`: Verify individual proof step
//! - `BuildScopeTree`: Build variable scope tracking
//! - `CreateGraph`: Build structural graph from analysis
//! - `QueryGraph`: Query for variables, dependencies, etc.
//! - `TriggerSemanticHook`: Trigger ZSEI hooks for semantic enrichment
//!
//! # Graph Structure
//! - Nodes: Expression, ProofStep, Variable, Axiom, Theorem, Assumption, Definition
//! - Edges: Uses, Derives, Requires, Implies, Defines, AssumesIn, DischargesIn

mod units; // 2026-12-16: dimensional consistency from stated `[x] = unit` declarations
mod structure; // 2026-12-15: LaTeX / ASCII structure (calculus, sums, limits, matrices, piecewise, quantifiers, sets)
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::env;

#[path = "../../shared/not_stated.rs"]
mod not_stated;
#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

/// Pipeline-side model-call capture (C6-minimal, shared — single source).
/// Currently covers the one pipeline-9 call site (E7's
/// resolve_implicit_step_references, dead code until wired) so capture is
/// already in place the moment that call goes live.
#[path = "../../shared/capture.rs"]
mod capture;
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations; // 2026-12-19: the whole graph's semantic relations, proposed, validated, voted (what every executor-template crate has as HOOK 2; this crate never had)
#[path = "../../shared/llm_review.rs"]
mod llm_review; // 2026-11-27: a model reply that cannot be read is captured for review (the JSON extractor of the relation proposals)
#[path = "../../shared/stored_edges.rs"]
mod stored_edges; // 2026-12-30 (C2): the semantic hook appends its confirmed edges to the stored graph file as JSON (read again at the write; every other key kept)
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph

// Same real-ZSEI-over-HTTP pattern as text modality (100) and code modality
// (101) — this pipeline had never actually been built/exercised before (see
// the CLI entry point and persist_graph_container below for the two bugs
// that made it a no-op regardless: wrong CLI contract, and no real ZSEI
// persistence at all — get_graph explicitly returned a hardcoded empty stub
// with a "// In production, load from ZSEI" comment).
fn ozone_host() -> String {
    env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string())
}

/// Process-wide HTTP client for host calls — keep-alive connection reuse.
/// Measured (link_metrics, 2026-09-20): a fresh Client per zsei_query call
/// costs a TCP connect every time; the shared client removes that from the
/// per-edge linking cost without capping or batching anything.
fn shared_http_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let client = shared_http_client();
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

/// Real structural keyword/topic extraction — no LLM call needed, same
/// reasoning as code modality (101): a math graph's own nodes already carry
/// real, meaningful terms (variable names, proof technique, domain,
/// referenced axioms/theorems/definitions). Mirrors the bug this exact
/// pattern fixed in text modality — every ProcessedChunk there was
/// constructed with `keywords: Vec::new()` unconditionally, which silently
/// broke methodology/context search for the whole session before being
/// found — so this must never return empty when the graph has real content.
fn derive_math_keywords(graph: &MathGraph, analysis: &MathAnalysisResult) -> (Vec<String>, Vec<String>) {
    let mut keywords: Vec<String> = Vec::new();
    // P4 supplement (math isolation fix): the raw content's real words come
    // FIRST — for prose-heavy inputs they are the meaningful terms, while
    // ParseExpression's per-token variables are the noise. Zero real
    // overlap with sibling text/code graphs was the entire reason math
    // graphs stayed isolated (live root-caused 2026-09-21/22).
    if let Some(parse_result) = &analysis.parse_result {
        for kw in &parse_result.content_keywords {
            if !keywords.contains(kw) {
                keywords.push(kw.clone());
            }
        }
    }
    for node in &graph.nodes {
        match node.node_type {
            MathGraphNodeType::Variable => keywords.push(node.label.to_lowercase()),
            MathGraphNodeType::Axiom | MathGraphNodeType::Theorem | MathGraphNodeType::Definition => {
                keywords.push(node.label.to_lowercase());
            }
            _ => {}
        }
    }
    let mut topics: Vec<String> = vec![format!("{:?}", analysis.analysis_type).to_lowercase()];
    if let Some(proof) = &analysis.proof_analysis {
        topics.push(format!("{:?}", proof.proof_technique).to_lowercase());
        for kw in &proof.content_keywords {
            if !keywords.contains(kw) {
                keywords.push(kw.clone());
            }
        }
        for axiom in &proof.axioms_used {
            keywords.push(axiom.name.to_lowercase());
        }
        for theorem in &proof.theorems_used {
            keywords.push(theorem.name.to_lowercase());
        }
        for def in &proof.definitions_used {
            keywords.push(def.name.to_lowercase());
        }
    }
    if let Some(parse) = &analysis.parse_result {
        topics.push(format!("{:?}", parse.expression_type).to_lowercase());
        if let Some(domain) = &parse.domain {
            keywords.push(domain.description.to_lowercase());
        }
    }
    keywords.push("mathematics".to_string());
    keywords.sort();
    keywords.dedup();
    (keywords, topics)
}

/// Persist a math graph as a real ZSEI container. Mirrors code modality
/// (101)'s persist_graph_container exactly — same container shape, same
/// parent_id=project_id convention (0 keeps the root-parented default;
/// create_container degrades gracefully if project_id isn't a real
/// container), same graphs/ on-disk convention for the full node/edge
/// content. code_context/text_context stay None for the same honesty
/// reason they do there — there's no ContainerType field shaped for
/// MathGraph's richer content without fabricating a mapping.
async fn persist_graph_container(
    graph: &MathGraph,
    analysis: &MathAnalysisResult,
    local_graph_id: u64,
    project_id: u64,
) -> Result<(u64, Vec<String>, Vec<String>), String> {
    let now = chrono::Utc::now().timestamp() as u64;
    let (keywords, topics) = derive_math_keywords(graph, analysis);
    let name = format!(
        "{:?} math graph ({} nodes, {} edges, {} proof steps)",
        analysis.analysis_type, graph.nodes.len(), graph.edges.len(), graph.metadata.proof_steps
    );
    let object_store_path = format!("graphs/math_{}.json", local_graph_id);

    let container = serde_json::json!({
        "global_state": {
            "container_id": 0,
            "child_count": 0,
            "version": 1,
            "parent_id": 0,
            "child_ids": []
        },
        "local_state": {
            "metadata": {
                // Real bug found live: the shared `Modality` enum (src/types/
                // container.rs) has no `Math` variant at all — it predates
                // math/chemistry/dna/etc as distinct pipeline modalities and
                // only has Unknown/Text/Code/Image/Audio/Video/Graph/
                // TimeSeries/Structured/External/Multimodal. "Structured" is
                // the most honest real fit for formal symbolic/proof content
                // (not prose, not executable code, not raw media) — an
                // approximation using a real valid category, not a
                // fabricated one. The pipeline's own `modality: "math"` field
                // on MathGraph itself (a different, pipeline-local type) still
                // says "math" accurately; only this ZSEI-enum-constrained
                // field is coarsened.
                "container_type": "ModalityGraph",
                "modality": "Structured",
                "created_at": now,
                "updated_at": now,
                "provenance": "pipeline:105",
                "permissions": 0,
                "owner_id": 0,
                "name": name,
                "materialized_path": null
            },
            "context": {
                "categories": [],
                "methodologies": [],
                "keywords": keywords,
                "topics": topics,
                "relationships": [],
                "learned_associations": [],
                "embedding": null
            },
            "storage": {
                "db_shard_id": null,
                "vector_index_ref": null,
                "object_store_path": object_store_path,
                "compression_type": "None"
            },
            "hints": {
                "access_frequency": 0,
                "hotness_score": 0.0,
                "last_accessed": 0,
                "centroid": null,
                "ml_prediction_weight": 0.0
            },
            "integrity": {
                "content_hash": vec![0u8; 32],
                "semantic_fingerprint": [],
                "last_verified": now,
                "integrity_score": 1.0,
                "version_history": []
            },
            "file_context": null,
            "code_context": null,
            "text_context": null,
            "external_ref": null
        }
    });

    let result = zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": project_id, "container": container }
    }))
    .await?;

    let container_id = result
        .get("ContainerID")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "CreateContainer did not return a ContainerID".to_string())?;

    // Bake the REAL container_id into the persisted file's own graph_id
    // field, not the local placeholder — confirmed live: writing the file
    // before this point left the file's graph_id mismatched with the id a
    // caller would actually query by (the container_id), even though
    // retrieval-by-container_id itself worked fine (object_store_path is
    // read from the container, not derived from the file's own content).
    // Cosmetic but real: a caller trusting the returned graph_id field for
    // a follow-up call would get the wrong number.
    let mut graph_json = serde_json::to_value(graph).map_err(|e| e.to_string())?;
    if let Some(obj) = graph_json.as_object_mut() {
        obj.insert("graph_id".to_string(), serde_json::json!(container_id));
    }
    write_graph_json_file(local_graph_id, &graph_json)?;

    // Keywords/topics returned alongside so the caller (create_graph) can
    // run cross-relationship linking without re-deriving them — same shape
    // code modality's persist_graph_container returns.
    Ok((container_id, keywords, topics))
}

fn write_graph_json_file(local_graph_id: u64, graph_json: &serde_json::Value) -> Result<(), String> {
    let data_dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let graphs_dir = format!("{}/graphs", data_dir);
    std::fs::create_dir_all(&graphs_dir).map_err(|e| e.to_string())?;
    let graph_path = format!("{}/math_{}.json", graphs_dir, local_graph_id);
    let json = serde_json::to_string_pretty(graph_json).map_err(|e| e.to_string())?;
    std::fs::write(&graph_path, json).map_err(|e| e.to_string())
}

/// Real retrieval — the piece neither text nor code modality actually has
/// working yet (both route GetGraph through an in-process HashMap cache
/// that's empty on every invocation, since each CLI call is a fresh, short-
/// lived process; confirmed by reading both their current source). This
/// reads the real container's own `object_store_path` (set at persist time
/// above) and the real JSON file it points to, so a graph created by one
/// process invocation is actually findable by a later one — worth applying
/// the same fix to text/code modality's GetGraph separately, not in scope
/// here.
async fn get_container_object_store_path(container_id: u64) -> Result<String, String> {
    let result = zsei_query(serde_json::json!({
        "GetContainer": { "container_id": container_id }
    }))
    .await?;

    result
        .get("Container")
        .and_then(|c| c.get("local_state"))
        .and_then(|l| l.get("storage"))
        .and_then(|s| s.get("object_store_path"))
        .and_then(|p| p.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("Container {} has no object_store_path (not a graph container?)", container_id))
}

async fn read_graph_container(graph_id: u64) -> Result<MathGraph, String> {
    let object_store_path = get_container_object_store_path(graph_id).await?;
    let data_dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    // 4th real occurrence of tonight's absolute-path garbage-join bug class
    // (amt_loop.rs, jurisdiction.rs, amt.rs already fixed) — found while
    // building code modality's dependency-graph retrieval on this exact
    // pattern. Latent here too: math's own object_store_path is always
    // relative ("graphs/math_{id}.json") today, so never yet observed live.
    let full_path = if std::path::Path::new(&object_store_path).is_absolute() {
        object_store_path.clone()
    } else {
        format!("{}/{}", data_dir, object_store_path)
    };
    let content = std::fs::read_to_string(&full_path)
        .map_err(|e| format!("Failed to read graph file {}: {}", full_path, e))?;
    serde_json::from_str(&content).map_err(|e| format!("Failed to parse graph file {}: {}", full_path, e))
}

// ============================================================================
// PIPELINE METADATA
// ============================================================================

pub const PIPELINE_ID: u64 = 105;
pub const PIPELINE_NAME: &str = "math_analysis";
pub const PIPELINE_VERSION: &str = "0.4.0";
pub const MODALITY: &str = "math";

// ============================================================================
// INPUT/OUTPUT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct MathModalityInput {
    pub action: MathAction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MathAction {
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE per-line expression study for the math graph (replaces sympy in graph-mcp mathdoc.py): each line parsed (equation `lhs = rhs` or expression), simplified with the rule log, identifiers, the full tree, exact LINEAR solutions per symbol, and for each `diffs` request the symbolic derivative plus which earlier equations it is equivalent to (symbolic / numeric-evidence / different / undecided).
    ExprStudy { lines: Vec<String>, #[serde(default)] diffs: Vec<(String, String)> },
    /// Parse mathematical expression
    ParseExpression {
        expression: String,
        format: MathFormat,
        #[serde(default)]
        extract_variables: bool,
        #[serde(default)]
        simplify: bool,
        /// judge the fragments the structure parser did not read (strength-N yes/no per nominated reading); the host sets it. Absent = they are kept and marked "not judged".
        #[serde(default)]
        judge: bool,
    },

    /// 2026-12-26 (master prompt 0.14, W1.3e): the analysis of raw content — what the host sends a math file or a math span as. The host sent a whole document as ONE
    /// `ParseExpression` and no proof analysis, so a proof's steps, assumptions, variables and scopes (which the graph build has drawn since 2026-12-16) could never be
    /// reached from it. The content is read both ways it can be read, and nothing of it is dropped: as one expression (`ParseExpression`: its tree, its variables, the
    /// gaps kept for review) and, when it holds more than one line, as a proof (`AnalyzeProof`: each line a step, with what each step's own text states, each step
    /// verified, the completeness checked). `judge` asks the judge at both. The output's `analysis` carries both readings.
    AnalyzeContent {
        #[serde(alias = "expression", alias = "text")]
        content: String,
        #[serde(default)]
        format: MathFormat,
        #[serde(default)]
        judge: bool,
        #[serde(default)]
        goal: Option<String>,
    },

    /// Analyze complete mathematical proof
    AnalyzeProof {
        proof: String,
        #[serde(default)]
        format: MathFormat,
        /// 2026-12-26 (master prompt 0.14, W1.3e): verify each step with what this crate has (`verify_step`: that each cited step exists, that an assumption's stated range
        /// covers the step, that a discharged assumption is active, and, with the judge, whether each assumption is properly introduced). Before, `verify` was an error
        /// ("this pipeline has no proof verifier") while `verify_step` sat in the file with one caller, the `VerifyStep` action.
        #[serde(default)]
        verify: bool,
        /// 2026-12-26: run the completeness check (`check_completeness`: the undischarged assumptions, and whether the final step establishes the goal). The flag only
        /// named it before; the analysis dropped it.
        #[serde(default)]
        check_completeness: bool,
        /// judge each claim a rule derived about this proof (the justification and the type of each step, the technique, the statement proved, each variable a step
        /// introduces and its stated type, each assumption a step states, whether the final step establishes the goal); the host sets it. Absent = each claim stays as
        /// the rule read it, and the result says how many were not judged.
        #[serde(default)]
        judge: bool,
        /// what the proof is to establish, when the caller knows it; the completeness check measures against it
        #[serde(default)]
        goal: Option<String>,
    },

    /// Verify individual proof step
    VerifyStep {
        step: ProofStep,
        context: ProofContext,
        #[serde(default)]
        allowed_rules: Option<Vec<String>>,
        /// 2026-12-26: whether the assumption-introduction site (`math:assumption_introduction`) is put to the judge. It was asked on every call; the host's seam sets the
        /// flag for its own calls, so they judge as before. Absent = not asked, and the result says so for each assumption it would have asked about.
        #[serde(default)]
        judge: bool,
    },

    /// Build variable scope tree
    BuildScopeTree {
        proof_steps: Vec<ProofStep>,
        #[serde(default)]
        track_quantifiers: bool,
    },

    /// Evaluate expression with variable bindings
    Evaluate {
        expression: String,
        variables: HashMap<String, MathValue>,
        #[serde(default)]
        precision: Option<u32>,
    },

    /// Simplify expression
    Simplify {
        expression: String,
        #[serde(default)]
        rules: Vec<SimplificationRule>,
    },

    /// Create graph from analysis
    CreateGraph {
        analysis: MathAnalysisResult,
        project_id: u64,
        #[serde(default)]
        graph_name: Option<String>,
        /// Cross-relationship linking (task 57) — when true, the freshly
        /// persisted graph container gets real SimilarTo edges to existing
        /// containers sharing >= 2 keywords/topics. Serde-defaulted so
        /// callers that predate the flag keep working unchanged.
        #[serde(default)]
        link_to_existing: bool,
        /// 2026-12-03: judge Derives / Implies / Generalizes / Specializes / Contradicts / SimilarTo between nominated steps (strength-N yes/no); the host sets it
        #[serde(default)]
        judge: bool,
    },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass builds the graph again
    /// with the judge on and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
        #[serde(default)]
        judge: bool,
    },

    /// Update existing graph
    UpdateGraph {
        graph_id: u64,
        updates: MathGraphUpdate,
    },

    /// Query math graph
    QueryGraph {
        graph_id: u64,
        query: MathQuery,
    },

    /// Get graph
    GetGraph {
        graph_id: u64,
    },

    /// Check proof completeness
    CheckCompleteness {
        proof_steps: Vec<ProofStep>,
        goal: String,
        /// 2026-12-26 (master prompt 0.14, W1.3e): ask whether the final step establishes the goal (`math:goal_reached`). Absent = the rule's reading only (one of the two
        /// texts contains the other), and the result says it was not judged.
        #[serde(default)]
        judge: bool,
    },

    /// Find all uses of a variable
    FindVariableUses {
        graph_id: u64,
        variable_name: String,
    },

    /// Trace derivation path
    TraceDerivation {
        graph_id: u64,
        from_step: u64,
        to_step: u64,
    },

    /// Link to another modality (e.g., code implementation)
    LinkToModality {
        math_graph_id: u64,
        target_graph_id: u64,
        target_modality: String,
        relationship: CrossModalityRelation,
    },

    /// Trigger ZSEI semantic hook
    TriggerSemanticHook {
        graph_id: u64,
        hook_type: ZSEIHookType,
        #[serde(default)]
        options: HookOptions,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MathModalityOutput {
    pub success: bool,
    pub action: String,
    pub result: MathResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub metadata: OutputMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MathResult {
    Parse(ParseResult),
    Proof(ProofAnalysis),
    /// 2026-12-26: the `AnalyzeContent` result — the content read as an expression and as a proof
    Analysis(MathAnalysisResult),
    Verification(VerificationResult),
    ScopeTree(ScopeTree),
    Evaluation(EvaluationResult),
    Simplification(SimplificationResult),
    Graph(MathGraph),
    Query(QueryResult),
    Completeness(CompletenessResult),
    VariableUses(VariableUsesResult),
    Derivation(DerivationPath),
    Link(LinkResult),
    Hook(HookResult),
    Empty,
    /// 2026-11-25: native expression study (catch-all value kept LAST in this untagged enum)
    Json(serde_json::Value),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputMetadata {
    pub pipeline_id: u64,
    pub pipeline_version: String,
    pub processing_time_ms: u64,
    pub timestamp: String,
}

// ============================================================================
// CORE DATA TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum MathFormat {
    #[default]
    LaTeX,
    MathML,
    AsciiMath,
    Unicode,
    Plain,
    Mathematica,
    Maple,
    Lean,
    Coq,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum MathValue {
    Integer(i64),
    Rational(i64, i64),
    Real(f64),
    Complex(f64, f64),
    Boolean(bool),
    Set(Vec<MathValue>),
    Vector(Vec<MathValue>),
    Matrix(Vec<Vec<MathValue>>),
    Symbol(String),
    Undefined,
}

impl MathValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            MathValue::Integer(_) => "integer",
            MathValue::Rational(_, _) => "rational",
            MathValue::Real(_) => "real",
            MathValue::Complex(_, _) => "complex",
            MathValue::Boolean(_) => "boolean",
            MathValue::Set(_) => "set",
            MathValue::Vector(_) => "vector",
            MathValue::Matrix(_) => "matrix",
            MathValue::Symbol(_) => "symbol",
            MathValue::Undefined => "undefined",
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ParseResult {
    /// Parsed abstract syntax tree
    pub ast: MathNode,
    /// Detected expression type
    pub expression_type: ExpressionType,
    /// Variables found
    pub variables: Vec<Variable>,
    /// Operations/functions used
    pub operations: Vec<MathOperation>,
    /// Recognized constants
    pub constants: Vec<Constant>,
    /// Domain constraints (if inferrable)
    pub domain: Option<Domain>,
    /// Range constraints (if inferrable)
    pub range: Option<Range>,
    /// Mathematical properties
    pub properties: Vec<MathProperty>,
    /// Normalized form
    pub normalized: Option<String>,
    /// Text-style content keywords extracted from the RAW input string
    /// (P4, math isolation fix): ParseExpression character-tokenizes
    /// formulas, so prose-heavy inputs (a .tex file that is mostly
    /// English) yield garbage single-letter Variables and
    /// derive_math_keywords finds no real terms. The raw string's real
    /// words — extracted here, at the only place the raw content exists —
    /// supplement the graph-derived keywords so prose+math documents can
    /// cross-link with text/code graphs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_keywords: Vec<String>,
    /// 2026-12-26 (master prompt 0.14, W1.3e): every verdict the judge gave on a fragment of this expression or on a variable's stated type — the site, the node's
    /// path in the tree, the fragment, the question, the verdict and its strength. The verdict was written to the judgement samples and dropped, so the caller saw a
    /// node's annotation and never what was asked. Empty when nothing was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judgements: Vec<serde_json::Value>,
    /// What the rule derived and no judge was asked about, and why (this call did not ask for the judge, or the fragment was empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_judged: Option<serde_json::Value>,
    /// 2026-12-26: the text this expression was read from, kept with the result. It existed only inside the parse, so a later question about the expression — the
    /// graph build asking whether a variable's stated type is right — had none of it.
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ExpressionType {
    Equation,
    Inequality,
    Function,
    Integral,
    Derivative,
    Sum,
    Product,
    Limit,
    Matrix,
    Vector,
    Set,
    Logic,
    Relation,
    Definition,
    Statement,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathNode {
    /// Node type
    pub node_type: MathNodeType,
    /// Node value (for terminals)
    pub value: Option<String>,
    /// Child nodes
    pub children: Vec<MathNode>,
    /// Position in source
    pub position: Option<SourcePosition>,
    /// Type annotation
    pub type_annotation: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum MathNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    // Atoms
    Number,
    Variable,
    Constant,
    Symbol,
    // Operators
    BinaryOp,
    UnaryOp,
    Function,
    // Structures
    Parenthesis,
    Fraction,
    Power,
    Root,
    Subscript,
    Superscript,
    // Calculus
    Integral,
    Derivative,
    Limit,
    Sum,
    Product,
    // Linear Algebra
    Matrix,
    Vector,
    Determinant,
    // Logic
    Quantifier,
    Connective,
    Relation,
    // Sets
    SetBuilder,
    SetOp,
    // Special
    Piecewise,
    Undefined,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SourcePosition {
    pub start: usize,
    pub end: usize,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Variable {
    /// Variable name
    pub name: String,
    /// Variable type
    pub var_type: VariableType,
    /// Type constraints
    pub constraints: Vec<String>,
    /// Scope (where defined/bound)
    pub scope: Option<String>,
    /// Quantifier binding (forall, exists)
    pub quantifier: Option<Quantifier>,
    /// Initial value (if known)
    pub initial_value: Option<MathValue>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum VariableType {
    #[default]
    Unknown,
    Real,
    Integer,
    Complex,
    Natural,
    Rational,
    Boolean,
    Set,
    Function,
    Vector,
    Matrix,
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum Quantifier {
    ForAll,
    Exists,
    ExistsUnique,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Constant {
    pub name: String,
    pub symbol: String,
    pub value: Option<MathValue>,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathOperation {
    /// Operation name
    pub name: String,
    /// Operation symbol
    pub symbol: String,
    /// Operand types
    pub operand_types: Vec<String>,
    /// Result type
    pub result_type: String,
    /// Associativity
    pub associativity: Option<Associativity>,
    /// Precedence level
    pub precedence: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum Associativity {
    Left,
    Right,
    None,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Domain {
    /// Domain description
    pub description: String,
    /// Explicit constraints
    pub constraints: Vec<String>,
    /// Base set
    pub base_set: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Range {
    /// Range description
    pub description: String,
    /// Explicit bounds
    pub bounds: Option<(String, String)>,
    /// Base set
    pub base_set: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathProperty {
    /// Property name
    pub property: String,
    /// Whether it holds
    pub holds: bool,
    /// Proof/justification
    pub justification: Option<String>,
}

// ============================================================================
// PROOF TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProofAnalysis {
    /// Proof title/name
    pub title: Option<String>,
    /// The theorem/statement being proved
    pub statement: String,
    /// Proof steps
    pub steps: Vec<ProofStep>,
    /// Axioms used
    pub axioms_used: Vec<Axiom>,
    /// Theorems/lemmas used
    pub theorems_used: Vec<TheoremReference>,
    /// Definitions used
    pub definitions_used: Vec<Definition>,
    /// Is proof valid?
    pub is_valid: bool,
    /// Proof gaps (if any)
    pub gaps: Vec<ProofGap>,
    /// Proof technique
    pub proof_technique: ProofTechnique,
    /// Variable scope tree
    pub scope_tree: Option<ScopeTree>,
    /// Dependency graph
    pub dependencies: Vec<StepDependency>,
    /// Text-style content keywords extracted from the combined raw step
    /// statements (P4 extended to proofs): `extract_content_keywords`
    /// previously only ran inside `parse_expression`, so prose-heavy proofs
    /// (the exact ".tex mostly English" case P4 was built for) never
    /// benefited — `parse_result` is always `None` for a proof analysis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_keywords: Vec<String>,
    /// 2026-12-26 (master prompt 0.14, W1.3e): the verification of each step, in step order, when `verify` was asked. Empty when it was not; `is_valid` is then false,
    /// and `not_obtained` says verification was not asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_verifications: Vec<StepVerification>,
    /// 2026-12-26: the completeness check, when `check_completeness` was asked (the flag was read and dropped before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completeness: Option<CompletenessResult>,
    /// 2026-12-26: each claim a rule derived about this proof and the verdict on it, when the judge was asked. The claim stays as the rule read it whatever the verdict.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<serde_json::Value>,
    /// 2026-12-26: what was not obtained, and why: the claims left unjudged (counted by site), the checks the call did not ask for, a proposal call that gave no
    /// readable reply. Absent when everything asked for was obtained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_obtained: Option<serde_json::Value>,
}

/// 2026-12-26: one step's verification inside a proof analysis (`ProofAnalysis.step_verifications`).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StepVerification {
    pub step_number: usize,
    pub result: VerificationResult,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProofStep {
    /// Step number
    pub step_number: usize,
    /// Step statement
    pub statement: String,
    /// Justification/reason
    pub justification: Justification,
    /// Dependencies on previous steps
    pub dependencies: Vec<usize>,
    /// Variables introduced in this step
    pub introduced_variables: Vec<Variable>,
    /// Assumptions made in this step
    pub assumptions: Vec<Assumption>,
    /// Assumptions discharged
    pub discharged_assumptions: Vec<usize>,
    /// Step type
    pub step_type: StepType,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum StepType {
    /// Direct assertion/given
    Given,
    /// Assumption for contradiction/conditional
    Assumption,
    /// Application of axiom/theorem
    Application,
    /// Logical deduction
    Deduction,
    /// Substitution
    Substitution,
    /// Algebraic manipulation
    Algebraic,
    /// Case introduction
    CaseIntro,
    /// Case analysis
    CaseAnalysis,
    /// Induction base
    InductionBase,
    /// Induction hypothesis
    InductionHypothesis,
    /// Induction step
    InductionStep,
    /// Contradiction
    Contradiction,
    /// Conclusion
    Conclusion,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Justification {
    /// Justification type
    pub justification_type: JustificationType,
    /// Rule/theorem/axiom name
    pub rule_name: Option<String>,
    /// Explanation
    pub explanation: Option<String>,
    /// Referenced steps
    pub referenced_steps: Vec<usize>,
    /// 2026-12-26 (master prompt 0.14, W1.3e): what the step's own text showed for this justification when a rule read it (the steps it cites, the words that state an
    /// assumption or a discharge, its place in the proof). Absent when the caller stated the justification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// 2026-12-26: whether a judge confirmed this justification: absent = not judged (the rule's reading, or the caller's); true = confirmed; false = disputed.
    /// The type stays as it was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum JustificationType {
    Axiom,
    Theorem,
    Definition,
    LogicalRule,
    Algebraic,
    Substitution,
    Hypothesis,
    Given,
    PreviousResult,
    Contradiction,
    CaseExhaustion,
    Induction,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Assumption {
    /// Assumption ID
    pub assumption_id: usize,
    /// The assumption statement
    pub statement: String,
    /// Scope (where valid)
    pub scope_start: usize,
    /// Where discharged (if at all)
    pub scope_end: Option<usize>,
    /// Assumption type
    pub assumption_type: AssumptionType,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum AssumptionType {
    /// Assume for direct proof
    Direct,
    /// Assume for contradiction
    Contradiction,
    /// Case assumption
    Case,
    /// Induction assumption
    Induction,
    /// Arbitrary element
    Arbitrary,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Axiom {
    pub name: String,
    pub statement: String,
    pub system: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TheoremReference {
    pub name: String,
    pub statement: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Definition {
    pub name: String,
    pub symbol: String,
    pub meaning: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProofGap {
    /// Step number where gap occurs
    pub step_number: usize,
    /// Gap description
    pub description: String,
    /// Gap severity
    pub severity: GapSeverity,
    /// Suggested fix
    pub suggested_fix: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum GapSeverity {
    Minor,    // Can be easily filled
    Moderate, // Requires some work
    Major,    // Significant gap
    Critical, // Proof may be invalid
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ProofTechnique {
    Direct,
    Contradiction,
    Contrapositive,
    Induction,
    StrongInduction,
    StructuralInduction,
    CaseAnalysis,
    Constructive,
    NonConstructive,
    Combinatorial,
    Probabilistic,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StepDependency {
    pub from_step: usize,
    pub to_step: usize,
    pub dependency_type: DependencyType,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum DependencyType {
    Uses,           // Step uses result of another
    Requires,       // Step requires another to be valid
    Generalizes,    // Step generalizes another
    Specializes,    // Step specializes another
    Contradicts,    // Steps are contradictory
    DischargesFrom, // Discharges assumption from step
}

// ============================================================================
// SCOPE TREE
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScopeTree {
    /// Root scope
    pub root: Scope,
    /// All scopes by ID
    pub scopes: HashMap<String, Scope>,
    /// Variables by scope
    pub variables_by_scope: HashMap<String, Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Scope {
    /// Scope ID
    pub scope_id: String,
    /// Parent scope ID
    pub parent: Option<String>,
    /// Child scope IDs
    pub children: Vec<String>,
    /// Step range
    pub step_range: (usize, usize),
    /// Variables in this scope
    pub variables: Vec<Variable>,
    /// Assumptions active in this scope
    pub active_assumptions: Vec<usize>,
    /// Scope type
    pub scope_type: ScopeType,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ScopeType {
    Global,
    ProofBlock,
    CaseBlock,
    InductionBlock,
    SubproofBlock,
    LetBinding,
    ForAllIntro,
    ExistsElim,
}

// ============================================================================
// VERIFICATION & CONTEXT
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProofContext {
    /// Previous proof steps
    pub previous_steps: Vec<ProofStep>,
    /// Available axioms
    pub available_axioms: Vec<Axiom>,
    /// Available theorems
    pub available_theorems: Vec<TheoremReference>,
    /// Available definitions
    pub available_definitions: Vec<Definition>,
    /// Current scope
    pub current_scope: Option<Scope>,
    /// Active assumptions
    pub active_assumptions: Vec<Assumption>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VerificationResult {
    /// Is step valid?
    pub is_valid: bool,
    /// Validation details
    pub details: Vec<ValidationDetail>,
    /// Errors found
    pub errors: Vec<ValidationError>,
    /// Warnings
    pub warnings: Vec<String>,
    /// Applied rules
    pub applied_rules: Vec<String>,
    /// 2026-12-26 (master prompt 0.14, W1.3e): every verdict record of this verification (the site, the assumption, the question, the verdict and its strength), kept
    /// beside the result. The record was written to the judgement samples and dropped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judgements: Vec<serde_json::Value>,
    /// What was not asked and why (this call did not ask for the judge).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_judged: Option<serde_json::Value>,
    /// 2026-12-26: the step's state taken from its details — Valid (no error and no detail uncertain or invalid), Invalid (an error), Uncertain (no error, but an
    /// assumption not confirmed as properly introduced, or not judged). `is_valid` keeps its meaning: no structural error was found.
    pub status: ValidationStatus,
    /// What this verification is: structural checks only, and not a formal logical verification of the step.
    pub scope: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ValidationDetail {
    pub aspect: String,
    pub status: ValidationStatus,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ValidationStatus {
    Valid,
    Invalid,
    Uncertain,
    NotApplicable,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ValidationError {
    pub error_type: String,
    pub message: String,
    pub location: Option<usize>,
    pub suggestion: Option<String>,
}

// ============================================================================
// EVALUATION & SIMPLIFICATION
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EvaluationResult {
    pub value: MathValue,
    pub exact: bool,
    pub precision: Option<u32>,
    pub intermediate_steps: Vec<EvaluationStep>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EvaluationStep {
    pub expression: String,
    pub value: MathValue,
    pub rule_applied: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SimplificationResult {
    pub original: String,
    pub simplified: String,
    pub steps: Vec<SimplificationStep>,
    pub rules_applied: Vec<String>,
    pub is_canonical: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SimplificationStep {
    pub before: String,
    pub after: String,
    pub rule: String,
    pub explanation: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SimplificationRule {
    pub name: String,
    pub pattern: String,
    pub replacement: String,
    pub conditions: Vec<String>,
}

// ============================================================================
// ANALYSIS RESULT
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathAnalysisResult {
    /// Type of analysis performed
    pub analysis_type: MathAnalysisType,
    /// Parsed content
    pub parse_result: Option<ParseResult>,
    /// Proof analysis (if applicable)
    pub proof_analysis: Option<ProofAnalysis>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum MathAnalysisType {
    Expression,
    Proof,
    Definition,
    Theorem,
    Mixed,
}

// ============================================================================
// COMPLETENESS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CompletenessResult {
    pub is_complete: bool,
    pub goal_reached: bool,
    pub missing_steps: Vec<String>,
    pub undischarged_assumptions: Vec<Assumption>,
    pub unused_hypotheses: Vec<String>,
    pub suggestions: Vec<String>,
    /// 2026-12-26 (master prompt 0.14, W1.3e): the verdict on whether the final step establishes the goal (`math:goal_reached`), when the judge was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judgements: Vec<serde_json::Value>,
    /// 2026-12-26: how each part of this result was obtained and which part was not measured: the goal (when none was given, whether the final step reaches it is
    /// NOT measured), how `goal_reached` was read, and the two lists this check does not derive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VariableUsesResult {
    pub variable_name: String,
    pub uses: Vec<VariableUse>,
    pub definition: Option<VariableDefinition>,
    pub scope: Option<Scope>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VariableUse {
    pub step_number: usize,
    pub usage_type: VariableUsageType,
    pub context: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VariableUsageType {
    Definition,
    Reference,
    Assignment,
    Quantification,
    Substitution,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VariableDefinition {
    pub step_number: usize,
    pub definition: String,
    pub var_type: VariableType,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DerivationPath {
    pub from_step: u64,
    pub to_step: u64,
    pub path: Vec<u64>,
    pub path_length: usize,
    pub dependencies: Vec<StepDependency>,
}

// ============================================================================
// GRAPH TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathGraph {
    pub graph_id: u64,
    pub name: String,
    pub modality: String,
    pub project_id: u64,
    pub content_type: MathAnalysisType,
    pub nodes: Vec<MathGraphNode>,
    pub edges: Vec<MathGraphEdge>,
    pub scope_tree: Option<ScopeTree>,
    pub metadata: GraphMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathGraphNode {
    pub node_id: u64,
    pub node_type: MathGraphNodeType,
    pub label: String,
    pub content: String,
    pub step_number: Option<usize>,
    pub properties: HashMap<String, Value>,
    pub annotations: Vec<SemanticAnnotation>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum MathGraphNodeType {
    /// Root proof/expression node
    Root,
    /// Proof step
    ProofStep,
    /// Mathematical expression
    Expression,
    /// Variable
    Variable,
    /// Axiom
    Axiom,
    /// Theorem reference
    Theorem,
    /// Definition
    Definition,
    /// Assumption
    Assumption,
    /// Constant
    Constant,
    /// Scope block
    Scope,
    /// 2026-12-16: a gap the proof analysis found at a step (step number, severity, description, suggested fix as stated)
    ProofGap,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: MathEdgeType,
    pub weight: f32,
    pub properties: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum MathEdgeType {
    // Structural
    Contains,
    FollowsStep,    // Step i is presented after step i-1 (real, unconditional
                     // presentation order — distinct from Uses, which is a
                     // real cited content dependency and must never be
                     // defaulted to "the previous step" absent an actual
                     // citation in the step's own text)
    // Proof dependencies
    Uses,           // Step uses another step's result
    Derives,        // Step derives from another
    Requires,       // Step requires another
    Implies,        // Step implies another
    // Definitions
    Defines,        // Defines a variable/symbol
    References,     // References a definition
    // Assumptions
    AssumesIn,      // Step makes assumption
    DischargesIn,   // Step discharges assumption
    // Variables
    BindsVariable,  // Quantifier binds variable
    UsesVariable,   // Step uses variable
    // Semantic
    Generalizes,
    Specializes,
    Contradicts,
    SimilarTo,
    // Cross-modality
    ImplementedBy,
    RepresentedBy,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphMetadata {
    pub node_count: usize,
    pub edge_count: usize,
    pub proof_steps: usize,
    pub variables_count: usize,
    pub assumptions_count: usize,
    pub is_verified: bool,
    pub semantic_enriched: bool,
    pub cross_modal_links: usize,
    /// Real captured metrics from link_related_containers (present only
    /// when link_to_existing ran) — candidate counts, shared-term
    /// distribution, edges written, duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_metrics: Option<Value>,
    /// 2026-12-19 (master prompt 0.14, no fake success): a creation whose ZSEI persistence failed. The graph still returns, and the failure is recorded here (it was only printed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persist_error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathGraphUpdate {
    pub add_nodes: Vec<MathGraphNode>,
    pub update_nodes: Vec<MathGraphNode>,
    pub remove_nodes: Vec<u64>,
    pub add_edges: Vec<MathGraphEdge>,
    pub remove_edges: Vec<u64>,
    pub metadata_updates: Option<HashMap<String, Value>>,
}

// ============================================================================
// QUERY TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MathQuery {
    pub query_type: MathQueryType,
    pub parameters: HashMap<String, Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum MathQueryType {
    /// Find all variables
    FindVariables,
    /// Find all operations
    FindOperations,
    /// Check mathematical property
    CheckProperty { property: String },
    /// Get dependencies of a step
    GetDependencies { step_number: usize },
    /// Get steps that depend on given step
    GetDependents { step_number: usize },
    /// Trace derivation between steps
    TraceDerivation { from_step: usize, to_step: usize },
    /// Find assumptions
    FindAssumptions { active_only: bool },
    /// Find gaps in proof
    FindGaps,
    /// Get steps by type
    GetStepsByType { step_type: StepType },
    /// Get nodes by type
    GetNodesByType { node_type: MathGraphNodeType },
    /// Custom query
    Custom { query: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QueryResult {
    pub query_type: String,
    pub nodes: Vec<MathGraphNode>,
    pub edges: Vec<MathGraphEdge>,
    pub total_matches: usize,
    pub metadata: HashMap<String, Value>,
}

// ============================================================================
// CROSS-MODALITY & HOOKS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CrossModalityRelation {
    ImplementedBy, // Code implements this math
    RepresentedBy, // Diagram represents this math
    DescribedBy,   // Text describes this math
    ProvedUsing,   // Proved using external system
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LinkResult {
    pub link_id: u64,
    pub source_graph_id: u64,
    pub target_graph_id: u64,
    pub relationship: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ZSEIHookType {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct HookOptions {
    pub max_nodes: Option<usize>,
    pub async_processing: bool,
    pub parameters: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HookResult {
    pub hook_type: ZSEIHookType,
    pub success: bool,
    pub nodes_processed: usize,
    pub edges_added: usize,
    pub annotations_added: usize,
    pub processing_time_ms: u64,
    pub errors: Vec<String>,
}

// ============================================================================
// EXECUTION
// ============================================================================

/// Runs one action. 2026-12-03: typed results are ALSO placed in an `analysis` key (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: Value) -> Result<Value, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A successful ParseExpression / AnalyzeProof also carries `analysis` holding that one result unchanged, typed by the action that ran. No graph is created here.
/// 2026-12-26: an `AnalyzeContent` result already IS the analysis (the content read as an expression and, when it holds more than one line, as a proof); it is carried as it is.
fn results_as_analysis(mut out: Value) -> Value {
    if out["success"] != serde_json::json!(true) || out.get("analysis").is_some() { return out; }
    let result = out["result"].clone();
    let (kind, parse, proof) = match out["action"].as_str() {
        Some("AnalyzeContent") => { out["analysis"] = result; return out; }
        Some("ParseExpression") => (MathAnalysisType::Expression, result, Value::Null),
        Some("AnalyzeProof") => (MathAnalysisType::Proof, Value::Null, result),
        _ => return out,
    };
    out["analysis"] = serde_json::json!({ "analysis_type": kind, "parse_result": parse, "proof_analysis": proof });
    out
}

async fn execute_action(input: Value) -> Result<Value, String> {
    let start_time = std::time::Instant::now();

    let input: MathModalityInput =
        serde_json::from_value(input).map_err(|e| format!("Failed to parse input: {}", e))?;

    let result = match input.action {
        MathAction::ExprStudy { lines, diffs } => {
            let mut eqs: Vec<(usize, mexpr::Expr)> = Vec::new(); let mut rows = Vec::new();
            // 2026-12-16: unit declarations (`[v] = m/s`) are read first, wherever they stand; an equation then carries a dimension check. With no declaration in the input, no check is claimed.
            let declared: std::collections::HashMap<String, Result<units::Dim, String>> = lines.iter().filter_map(|l| units::declaration(l)).collect();
            for (k, line) in lines.iter().enumerate() {
                if let Some((symbol, dim)) = units::declaration(line) { rows.push(match dim { Ok(d) => serde_json::json!({"line": k, "text": line, "status": "unit_declaration", "symbol": symbol, "dimension": units::show(&d)}), Err(why) => serde_json::json!({"line": k, "text": line, "status": "unit_declaration_unread", "symbol": symbol, "error": why}) }); continue; }
                let (lhs_s, rhs_s) = match line.split_once('=') { Some((l, r)) if !r.starts_with('=') && !l.ends_with(['<', '>', '!']) => (l.trim(), Some(r.trim())), _ => (line.trim(), None) };
                let lhs = match mexpr::parse(lhs_s) { Ok(e) => e, Err(e) => { rows.push(serde_json::json!({"line": k, "text": line, "status": "unparsed", "error": e})); continue; } };
                let rhs = match rhs_s.map(mexpr::parse) { Some(Ok(e)) => Some(e), Some(Err(e)) => { rows.push(serde_json::json!({"line": k, "text": line, "status": "unparsed", "error": e})); continue; } None => None };
                let whole = match &rhs { Some(r) => mexpr::Expr::Bin('-', Box::new(lhs.clone()), Box::new(r.clone())), None => lhs.clone() };
                let mut lg = Vec::new(); let simp = mexpr::simplify(&whole, &mut lg);
                let mut ids = Vec::new(); mexpr::identifiers(&whole, &mut ids); ids.sort(); ids.dedup();
                let mut t = Vec::new(); mexpr::tree(&lhs, None, &mut t); if let Some(r) = &rhs { let root = t.len(); mexpr::tree(r, None, &mut t); let _ = root; }
                let sols: Vec<serde_json::Value> = match &rhs { Some(r) => ids.iter().map(|v| match mexpr::solve_linear(&lhs, r, v) { Some(x) => serde_json::json!({"symbol": v, "solution": mexpr::to_string(&x), "method": "exact linear"}), None => match mexpr::solve_polynomial(&lhs, r, v) { Ok(p) => serde_json::json!({"symbol": v, "solution": null, "polynomial": p, "method": "polynomial roots (numeric, residuals stated)"}), Err(why) => serde_json::json!({"symbol": v, "solution": null, "reason": format!("not linear in this symbol; {why}")}) } }).collect(), None => vec![] };
                rows.push(serde_json::json!({"line": k, "text": line, "status": "ok", "is_equation": rhs.is_some(), "lhs": mexpr::to_string(&lhs), "rhs": rhs.as_ref().map(mexpr::to_string), "simplified": mexpr::to_string(&simp), "simplify_log": lg, "symbols": ids, "tree": t.iter().map(|(i, p, l)| serde_json::json!({"i": i, "parent": p, "label": l})).collect::<Vec<_>>(), "solutions": sols}));
                if !declared.is_empty() { if let (Some(r), Some(row)) = (&rhs, rows.last_mut()) { row["dimension_check"] = units::check(&lhs, r, &declared); } }
                eqs.push((k, whole));
            }
            let dres: Vec<serde_json::Value> = diffs.iter().map(|(ex, var)| match mexpr::parse(ex) {
                Err(e) => serde_json::json!({"expr": ex, "wrt": var, "status": "unparsed", "error": e}),
                Ok(e) => match mexpr::diff(&e, var) { Err(er) => serde_json::json!({"expr": ex, "wrt": var, "status": "no rule", "error": er}), Ok(d) => { let mut lg = Vec::new(); let ds = mexpr::simplify(&d, &mut lg);
                    let same: Vec<serde_json::Value> = eqs.iter().map(|(k, w)| serde_json::json!({"line": k, "equivalence_to_source": mexpr::equivalent(&e, w)})).filter(|v| v["equivalence_to_source"] != "different").collect();
                    serde_json::json!({"expr": ex, "wrt": var, "status": "ok", "derivative": mexpr::to_string(&ds), "source_candidates": same}) } } }).collect();
            ("ExprStudy", MathResult::Json(serde_json::json!({"lines": rows, "diffs": dres, "engine": "native mexpr (parse, rule-logged simplify, symbolic diff, exact linear solve, equivalence: symbolic or numeric evidence)"})))
        }
        MathAction::ParseExpression {
            expression,
            format,
            extract_variables,
            simplify,
            judge,
        } => {
            let parse_result = parse_expression_judged(&expression, format, extract_variables, simplify, judge).await?;
            ("ParseExpression", MathResult::Parse(parse_result))
        }

        // 2026-12-26 (master prompt 0.14, W1.3e): the content read as one expression and, when it holds more than one line, as a proof (see the action)
        MathAction::AnalyzeContent { content, format, judge, goal } => {
            let parse_result = parse_expression_judged(&content, format.clone(), true, false, judge).await?; // cloned: `analyze_proof` below reads `format` again (MathFormat is Clone, not Copy)
            let holds_more_than_one_line = content.lines().map(str::trim).filter(|l| !l.is_empty()).count() > 1;
            let proof_analysis = if holds_more_than_one_line {
                Some(analyze_proof(&content, format, true, true, judge, goal.as_deref()).await?)
            } else {
                None
            };
            let analysis_type = if proof_analysis.is_some() { MathAnalysisType::Mixed } else { MathAnalysisType::Expression };
            ("AnalyzeContent", MathResult::Analysis(MathAnalysisResult { analysis_type, parse_result: Some(parse_result), proof_analysis }))
        }

        MathAction::AnalyzeProof {
            proof,
            format,
            verify,
            check_completeness,
            judge,
            goal,
        } => {
            let analysis = analyze_proof(&proof, format, verify, check_completeness, judge, goal.as_deref()).await?;
            ("AnalyzeProof", MathResult::Proof(analysis))
        }

        MathAction::VerifyStep {
            step,
            context,
            allowed_rules,
            judge,
        } => {
            let result = verify_step(&step, &context, allowed_rules.as_deref(), judge).await?;
            ("VerifyStep", MathResult::Verification(result))
        }

        MathAction::BuildScopeTree {
            proof_steps,
            track_quantifiers,
        } => {
            let tree = build_scope_tree(&proof_steps, track_quantifiers).await?;
            ("BuildScopeTree", MathResult::ScopeTree(tree))
        }

        MathAction::Evaluate {
            expression,
            variables,
            precision,
        } => {
            let result = evaluate_expression(&expression, &variables, precision).await?;
            ("Evaluate", MathResult::Evaluation(result))
        }

        MathAction::Simplify { expression, rules } => {
            let result = simplify_expression(&expression, &rules).await?;
            ("Simplify", MathResult::Simplification(result))
        }

        MathAction::CreateGraph {
            analysis,
            project_id,
            graph_name,
            link_to_existing,
            judge: run_judge,
        } => {
            let graph = create_graph(analysis, project_id, graph_name, link_to_existing, run_judge, None).await?;
            ("CreateGraph", MathResult::Graph(graph))
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        MathAction::EnrichGraph { graph_id, judge } => enrich_graph(graph_id, judge).await?,

        MathAction::UpdateGraph { graph_id, updates } => {
            let graph = update_graph(graph_id, updates).await?;
            ("UpdateGraph", MathResult::Graph(graph))
        }

        MathAction::QueryGraph { graph_id, query } => {
            let result = query_graph(graph_id, query).await?;
            ("QueryGraph", MathResult::Query(result))
        }

        MathAction::GetGraph { graph_id } => {
            let graph = get_graph(graph_id).await?;
            ("GetGraph", MathResult::Graph(graph))
        }

        MathAction::CheckCompleteness { proof_steps, goal, judge } => {
            let result = check_completeness(&proof_steps, &goal, judge).await?;
            ("CheckCompleteness", MathResult::Completeness(result))
        }

        MathAction::FindVariableUses {
            graph_id,
            variable_name,
        } => {
            let result = find_variable_uses(graph_id, &variable_name).await?;
            ("FindVariableUses", MathResult::VariableUses(result))
        }

        MathAction::TraceDerivation {
            graph_id,
            from_step,
            to_step,
        } => {
            let result = trace_derivation(graph_id, from_step, to_step).await?;
            ("TraceDerivation", MathResult::Derivation(result))
        }

        MathAction::LinkToModality {
            math_graph_id,
            target_graph_id,
            target_modality,
            relationship,
        } => {
            let link =
                link_to_modality(math_graph_id, target_graph_id, &target_modality, relationship)
                    .await?;
            ("LinkToModality", MathResult::Link(link))
        }

        MathAction::TriggerSemanticHook {
            graph_id,
            hook_type,
            options,
        } => {
            let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
            ("TriggerSemanticHook", MathResult::Hook(result))
        }
    };

    let output = MathModalityOutput {
        success: true,
        action: result.0.to_string(),
        result: result.1,
        error: None,
        metadata: OutputMetadata {
            pipeline_id: PIPELINE_ID,
            pipeline_version: PIPELINE_VERSION.to_string(),
            processing_time_ms: start_time.elapsed().as_millis() as u64,
            timestamp: chrono::Utc::now().to_rfc3339(),
        },
    };

    serde_json::to_value(output).map_err(|e| format!("Failed to serialize output: {}", e))
}

// ============================================================================
// ACTION IMPLEMENTATIONS
// ============================================================================

/// P4 (math isolation fix): text-style content keyword extraction over the
/// RAW input — the supplement that lets prose-heavy math documents (a .tex
/// file that is mostly English) contribute REAL terms ("gradient",
/// "learning_rate", "descent") alongside ParseExpression's per-token
/// variables, so derive_math_keywords produces keywords that actually
/// overlap text/code graphs. Lowercase, >=4 chars, small stopword set,
/// deduped, capped.
fn extract_content_keywords(raw: &str) -> Vec<String> {
    const STOPWORDS: [&str; 14] = [
        "this", "that", "with", "from", "have", "been", "were", "will",
        "would", "should", "could", "their", "there", "which",
    ];
    let mut out: Vec<String> = Vec::new();
    for word in raw.split(|c: char| !c.is_alphanumeric() && c != '_') {
        let w = word.to_lowercase();
        if w.len() >= 4 && !STOPWORDS.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

/// Real cross-step reference detection for proof steps. Previously
/// `analyze_proof` hardcoded every step's dependency to `vec![i]` (only the
/// immediately preceding step) regardless of what the step's own text
/// actually cites — a fabricated relationship presented as real (see the
/// 2026-09-22 graph/relationship audit). This scans the step's own statement
/// for genuine textual evidence of an earlier reference and returns ONLY
/// step numbers with that evidence — an empty result is honest when no
/// citation exists, never defaulted.
///
/// Two forms of evidence are accepted:
/// 1. Explicit numbered citations: "step 2", "equation 3", "(4)" (when not a
///    leading enumeration marker), "result 1", "assumption 2" — resolved
///    only against real earlier step numbers (1..current_step_number).
/// 2. Explicit textual back-reference phrases ("the previous step", "as
///    shown above") — these genuinely claim a reference to the immediately
///    preceding step in the step's own words, unlike the old unconditional
///    default, so mapping them to step (current-1) is grounded, not guessed.
/// (statement node, (cited statement node, its label)) pairs. A statement's own label is the one it STARTS with (`Theorem 2.` / `Lemma 1:`); citations are `<Kind> <number>` anywhere in a
/// later statement. Same kinds as the graph tool: Definition, Lemma, Theorem, Proposition, Corollary, Axiom. A label stated twice keeps its first statement.
fn labelled_requirements(steps: &[(u64, String)]) -> Vec<(u64, (u64, String))> {
    let (Ok(own), Ok(any)) = (
        Regex::new(r"(?i)^\W*(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\b"),
        Regex::new(r"(?i)\b(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\b"),
    ) else { return Vec::new() };
    let key = |c: &regex::Captures| format!("{} {}", c[1].to_lowercase(), &c[2]);
    let mut labels: HashMap<String, (u64, String)> = HashMap::new();
    let mut out: Vec<(u64, (u64, String))> = Vec::new();
    for (id, text) in steps {
        let mine = own.captures(text).map(|c| key(&c));
        for c in any.captures_iter(text) {
            let k = key(&c);
            if Some(&k) == mine.as_ref() { continue; }
            if let Some(target) = labels.get(&k) {
                if !out.iter().any(|o| o.0 == *id && (o.1).0 == target.0) { out.push((*id, target.clone())); }
            }
        }
        if let (Some(k), Some(c)) = (mine, own.captures(text)) {
            labels.entry(k).or_insert((*id, format!("{} {}", &c[1], &c[2])));
        }
    }
    out
}

/// (statement node, (cited statement node, its label)) for citations of a statement that is labelled LATER in the text: it is referenced, not required (2026-12-02).
fn forward_references(steps: &[(u64, String)]) -> Vec<(u64, (u64, String))> {
    let (Ok(own), Ok(any)) = (
        Regex::new(r"(?i)^\W*(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\b"),
        Regex::new(r"(?i)\b(Definition|Lemma|Theorem|Proposition|Corollary|Axiom)\s+(\d+)\b"),
    ) else { return Vec::new() };
    let key = |c: &regex::Captures| format!("{} {}", c[1].to_lowercase(), &c[2]);
    let mut labels: HashMap<String, (usize, u64, String)> = HashMap::new();
    for (at, (id, text)) in steps.iter().enumerate() {
        if let Some(c) = own.captures(text) { labels.entry(key(&c)).or_insert((at, *id, format!("{} {}", &c[1], &c[2]))); }
    }
    let mut out: Vec<(u64, (u64, String))> = Vec::new();
    for (at, (id, text)) in steps.iter().enumerate() {
        for c in any.captures_iter(text) {
            if let Some((target_at, target, label)) = labels.get(&key(&c)) {
                if *target_at > at && !out.iter().any(|o| o.0 == *id && (o.1).0 == *target) { out.push((*id, (*target, label.clone()))); }
            }
        }
    }
    out
}

#[cfg(test)]
mod requires_tests {
    use super::*;
    #[test]
    fn a_labelled_statement_requires_the_earlier_ones_it_cites() {
        let steps = vec![
            (1, "Definition 1. A group is a set with an operation.".to_string()),
            (2, "Lemma 1: the identity is unique, by Definition 1.".to_string()),
            (3, "Theorem 2. By Lemma 1 and lemma 1 and Theorem 9, inverses are unique.".to_string()),
        ];
        let r = labelled_requirements(&steps);
        assert_eq!(r.iter().map(|x| (x.0, (x.1).0)).collect::<Vec<_>>(), vec![(2, 1), (3, 2)], "once per pair; an absent Theorem 9 gives nothing");
        assert_eq!((r[1].1).1, "Lemma 1");
    }
    #[test]
    fn a_citation_of_a_later_statement_is_a_reference_not_a_requirement() {
        let steps = vec![
            (1, "Lemma 1. See Theorem 2 below.".to_string()),
            (2, "Theorem 2. By Lemma 1.".to_string()),
        ];
        assert_eq!(forward_references(&steps).iter().map(|x| (x.0, (x.1).0)).collect::<Vec<_>>(), vec![(1, 2)]);
        assert_eq!(labelled_requirements(&steps).iter().map(|x| (x.0, (x.1).0)).collect::<Vec<_>>(), vec![(2, 1)]);
    }
}

fn push_unique_earlier_ref(n: usize, current_step_number: usize, found: &mut Vec<usize>) {
    if n >= 1 && n < current_step_number && !found.contains(&n) {
        found.push(n);
    }
}

fn extract_step_references(statement: &str, current_step_number: usize) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();

    if let Ok(labeled) = Regex::new(r"(?i)\b(?:steps?|eqs?\.?|equations?|results?|assumptions?)\s*#?\s*(\d+)\b") {
        for cap in labeled.captures_iter(statement) {
            if let Some(n) = cap.get(1).and_then(|m| m.as_str().parse::<usize>().ok()) {
                push_unique_earlier_ref(n, current_step_number, &mut found);
            }
        }
    }

    if let Ok(paren) = Regex::new(r"\((\d+)\)") {
        for cap in paren.captures_iter(statement) {
            // A "(N)" at the very start of the (already-trimmed) statement
            // reads as an enumeration/list marker ("(1) First, ..."), not a
            // citation — skip it to avoid a false-positive reference.
            let is_leading = cap.get(0).map(|m| m.start()).unwrap_or(1) == 0;
            if is_leading {
                continue;
            }
            if let Some(n) = cap.get(1).and_then(|m| m.as_str().parse::<usize>().ok()) {
                push_unique_earlier_ref(n, current_step_number, &mut found);
            }
        }
    }

    if current_step_number > 1 {
        let lower = statement.to_lowercase();
        const IMPLICIT_MARKERS: [&str; 6] = [
            "the previous step", "as before", "as shown above",
            "from above", "the prior step", "as above",
        ];
        if IMPLICIT_MARKERS.iter().any(|m| lower.contains(m)) {
            push_unique_earlier_ref(current_step_number - 1, current_step_number, &mut found);
        }
    }

    found.sort_unstable();
    found
}

/// Real per-step assumption/variable-introduction detection (2026-09-22
/// graph audit follow-up, `GRAPH_RELATIONSHIP_REGISTRY.md` §2's
/// highest-value next item): `analyze_proof` used to hardcode
/// `introduced_variables`/`assumptions` empty for every step even though
/// the graph-construction code for `Defines`/`AssumesIn` edges already
/// existed and worked — this was purely a missing-source-data gap, not a
/// missing-consumer one. Same honest-evidence-only discipline as
/// `extract_step_references`: no textual evidence, no node.
/// 2026-12-16 (READ, not judged): the number set a variable is STATED to range over in the text: `x \in \mathbb{R}` / `x ∈ ℝ` / `x \in \mathbf{Z}`, or the prose `x is (a|an) real|integer|natural|rational|complex (number)`.
/// A variable the text does not constrain is None (Unknown): its type is never inferred from its name.
fn stated_variable_type(text: &str, name: &str) -> Option<VariableType> {
    let n = regex::escape(name);
    let lead = r"(?:^|[^A-Za-z0-9_\\])";
    let by_letter = |c: &str| match c { "R" => Some(VariableType::Real), "Z" => Some(VariableType::Integer), "N" => Some(VariableType::Natural), "Q" => Some(VariableType::Rational), "C" => Some(VariableType::Complex), _ => None };
    let set = Regex::new(&format!(r"{lead}{n}\s*(?:\\in|∈)\s*(?:\\math(?:bb|bf)\s*\{{\s*([RZNQC])\s*\}}|\\math(?:bb|bf)\s+([RZNQC])\b|([ℝℤℕℚℂ]))")).ok()?;
    if let Some(c) = set.captures(text) {
        if let Some(m) = c.get(1).or_else(|| c.get(2)) { return by_letter(m.as_str()); }
        if let Some(m) = c.get(3) { return match m.as_str() { "ℝ" => Some(VariableType::Real), "ℤ" => Some(VariableType::Integer), "ℕ" => Some(VariableType::Natural), "ℚ" => Some(VariableType::Rational), "ℂ" => Some(VariableType::Complex), _ => None }; }
    }
    // 2026-12-26: "an arbitrary real number", "a fixed integer" — the adjective between the article and the kind was not allowed, so the most common proof phrasing went unread
    let prose = Regex::new(&format!(r"(?i){lead}{n}\s+(?:is|be|are)\s+(?:an?\s+)?(?:(?:arbitrary|fixed)\s+)?(real|integer|natural|rational|complex)\b")).ok()?;
    prose.captures(text).and_then(|c| match c.get(1)?.as_str().to_lowercase().as_str() { "real" => Some(VariableType::Real), "integer" => Some(VariableType::Integer), "natural" => Some(VariableType::Natural), "rational" => Some(VariableType::Rational), "complex" => Some(VariableType::Complex), _ => None })
}

fn extract_variable_introduction(statement: &str) -> Option<Variable> {
    let re = Regex::new(r"(?i)\blet\s+([A-Za-z][A-Za-z0-9_]*)\s+be\b").ok()?;
    let cap = re.captures(statement)?;
    let name = cap.get(1)?.as_str().to_string();
    let var_type = stated_variable_type(statement, &name).unwrap_or(VariableType::Unknown);
    Some(Variable {
        name,
        var_type,
        constraints: vec![],
        scope: None,
        quantifier: None,
        initial_value: None,
    })
}

/// Real assumption-introduction detection ("assume X", "suppose X",
/// "for the sake of contradiction, assume X"). Returns the assumed clause
/// text plus a best-effort `AssumptionType` from the same statement's own
/// wording — never fabricated when the statement doesn't actually
/// introduce an assumption.
fn extract_assumption_introduction(statement: &str) -> Option<(String, AssumptionType)> {
    let re = Regex::new(r"(?i)\b(?:assume|suppose)\b\s*(?:that\s+)?(.+)").ok()?;
    let cap = re.captures(statement)?;
    let clause = cap.get(1)?.as_str().trim().trim_end_matches('.').to_string();
    if clause.is_empty() {
        return None;
    }
    let lower = statement.to_lowercase();
    let assumption_type = if lower.contains("contradiction") {
        AssumptionType::Contradiction
    } else if lower.contains("case") {
        AssumptionType::Case
    } else if lower.contains("induction") {
        AssumptionType::Induction
    } else {
        AssumptionType::Direct
    };
    Some((clause, assumption_type))
}

/// 2026-12-26: the words by which a step says a supposition is closed — it discharges one, or it states or reaches a contradiction. The detector's own list was
/// narrower ("discharg", "drop the assumption", "contradicts our/the assumption"), so "…, a contradiction" and "which contradicts step 2" closed nothing.
/// Whether anything IS closed is for the caller to measure: it discharges only an assumption that is in force at that step.
fn states_a_closed_supposition(lower: &str) -> bool {
    const CLOSING: [&str; 9] = ["discharg", "drop the assumption", "contradicts", "a contradiction", "this is a contradiction", "we have a contradiction", "reach a contradiction", "reaches a contradiction", "contradiction with"];
    CLOSING.iter().any(|word| lower.contains(word))
}

/// Real discharge-reference detection: which earlier STEP's assumption(s)
/// this step's own text says it is discharging/dropping/contradicting.
/// Returns real earlier step numbers only (resolved to actual assumption
/// ids by the caller, which tracks which assumption(s) each step
/// introduced) — a step with no discharge language returns empty, never
/// guessed. 2026-12-26: called (it never was), and a step with closing words
/// but no cited number returns empty too — the caller then closes what is in force.
fn extract_discharge_step_refs(statement: &str, current_step_number: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let lower = statement.to_lowercase();
    if !states_a_closed_supposition(&lower) {
        return found;
    }
    if let Ok(re) = Regex::new(r"(?i)\b(?:step|assumption)\s*#?\s*(\d+)\b") {
        for cap in re.captures_iter(statement) {
            if let Some(n) = cap.get(1).and_then(|m| m.as_str().parse::<usize>().ok()) {
                push_unique_earlier_ref(n, current_step_number, &mut found);
            }
        }
    }
    found
}

/// Balanced-scan, multi-candidate JSON extractor — same pattern already
/// proven this session in the orchestrator (decision_review.rs,
/// amt_loop.rs, meta_loop.rs) and text modality (extract_entities_from_text
/// et al.) to detect BitNet "confetti" (a single response containing
/// multiple conflicting JSON candidates). Ported here for E7 (math's first
/// real zero-shot call site — see `resolve_implicit_step_references`),
/// since this pipeline had no prior pipeline-9 exposure to inherit the
/// helper from. Returns every non-empty, individually-parseable candidate
/// in order; callers treat `len() > 1` as confetti (unusable, retry).
fn extract_all_json_candidates(s: &str, start_char: char, end_char: char) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut candidates = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != start_char {
            i += 1;
            continue;
        }
        let start = i;
        let mut depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        let mut j = i;
        while j < chars.len() {
            let c = chars[j];
            if in_string {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    in_string = false;
                }
            } else {
                if c == '"' {
                    in_string = true;
                } else if c == start_char {
                    depth += 1;
                } else if c == end_char {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(j);
                        break;
                    }
                }
            }
            j += 1;
        }
        match end {
            Some(e) => {
                let candidate: String = chars[start..=e].iter().collect();
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&candidate) {
                    let is_empty = match &parsed {
                        serde_json::Value::Object(o) => o.is_empty(),
                        serde_json::Value::Array(a) => a.is_empty(),
                        _ => true,
                    };
                    if !is_empty {
                        candidates.push(candidate);
                    }
                }
                i = e + 1;
            }
            None => break,
        }
    }
    candidates
}

/// Trait for executing other pipelines (injected by runtime) — mirrors
/// text/main.rs's identical trait verbatim. Separate compiled binaries,
/// no shared crate: each modality pipeline that needs a real zero-shot
/// call defines its own copy of this exact contract.
#[async_trait::async_trait]
pub trait PipelineExecutor: Send + Sync {
    async fn execute(
        &self,
        pipeline_id: u64,
        input: serde_json::Value,
    ) -> Result<serde_json::Value, String>;
}

/// Real executor: spawns the prompt pipeline (#9) as a subprocess, the same
/// mechanism text/main.rs's `SubprocessExecutor` uses — a modality pipeline
/// binary has no host auth to call pipeline 9 through the orchestrator
/// directly (this was tried and reverted earlier this session), so a direct
/// subprocess call to the real prompt binary is the correct, working
/// pattern, not a shortcut.
struct SubprocessExecutor;

#[async_trait::async_trait]
impl PipelineExecutor for SubprocessExecutor {
    async fn execute(
        &self,
        pipeline_id: u64,
        input: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        // LOUD failures (fixed 2026-09-27, same class as text's fix found
        // live by the pipeline capture layer): the old
        // Ok({"response": "[]"}) conversions fabricated successes out of
        // total model failures. Callers degrade gracefully on Err; capture
        // and retries now see the truth.
        if pipeline_id != 9 {
            return Err(format!(
                "math SubprocessExecutor: no internal executor for pipeline {} (only pipeline 9 is wired)",
                pipeline_id
            ));
        }
        let path = match std::env::var("OZONE_PROMPT_PIPELINE_PATH") {
            Ok(p) if !p.is_empty() && std::path::Path::new(&p).exists() => p,
            other => {
                eprintln!(
                    "SubprocessExecutor: OZONE_PROMPT_PIPELINE_PATH not set or binary \
                     missing (env={:?}) — internal LLM call unavailable this run",
                    other
                );
                return Err(
                    "math SubprocessExecutor: OZONE_PROMPT_PIPELINE_PATH not set or binary missing — internal LLM call unavailable".to_string(),
                );
            }
        };
        let input_json = serde_json::to_string(&input).map_err(|e| e.to_string())?;
        let execution_id = format!(
            "math-internal-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let output = tokio::task::spawn_blocking(move || {
            std::process::Command::new(&path)
                .arg("--input")
                .arg(&input_json)
                .arg("--execution-id")
                .arg(&execution_id)
                .output()
        })
        .await
        .map_err(|e| format!("internal prompt-pipeline task join failed: {}", e))?
        .map_err(|e| format!("failed to spawn internal prompt pipeline: {}", e))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            // The prompt binary reports an execution error as JSON on STDOUT ({"error": …, "success": false}) and exits 1 with an empty
            // stderr, so reading only stderr dropped the real cause ("exit Some(1): " with nothing after it — found live 2026-11-16 across
            // 90+ failed text calls). Carry the reported error along so the capture row and the retry loop can see why.
            let reported = serde_json::from_slice::<serde_json::Value>(&output.stdout)
                .ok()
                .and_then(|v| v.get("error").map(|e| e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())))
                .unwrap_or_default();
            eprintln!(
                "SubprocessExecutor: internal prompt pipeline exited non-zero: {} {}",
                stderr, reported
            );
            return Err(format!(
                "internal prompt pipeline failed (exit {:?}): {}{}",
                output.status.code(),
                stderr.trim(),
                if reported.is_empty() { String::new() } else { format!(" [prompt pipeline reported: {}]", reported) }
            ));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("failed to parse internal prompt pipeline output: {}", e))
    }
}

/// E7 (docs/ZERO_SHOT_EXPANSION_GUIDE.md): batched zero-shot resolution for
/// proof steps `extract_step_references`'s regex pass left with zero
/// citations — implicit references ("by the earlier bound we derived", no
/// explicit number) or named-theorem citations the regex pass structurally
/// cannot reach. Runs once per `AnalyzeProof` action, only over the
/// genuinely unresolved subset — never a duplicate of the regex pass, and
/// gated by the caller's own confidence threshold before any result is
/// trusted (see `analyze_proof`).
///
/// NOT YET WIRED into `analyze_proof` — this function is real and correct
/// (mirrors `extract_step_references`'s confetti-safe, non-fabricating
/// discipline) but has no caller yet. Interrupted mid-build by a session
/// rate limit (2026-09-22/23); wiring it in (identifying the unresolved
/// subset after the regex pass, merging results above a confidence floor)
/// is the real remaining work. Left as dead code (compiles clean, unused
/// function warning only) rather than force-wired without verification.
///
/// 2026-12-26 (master prompt 0.14, W1.3e): WIRED into `analyze_proof` with the judge on — it had no caller since the day above. It proposes and the caller
/// judges: each proposed reference and each named result is put to the strength-N yes/no (`math:implicit_step_reference`, `math:cited_result`) before it is
/// taken. A reply that gives no readable array is an Err with the reason (it returned an empty list, which read as "nothing to propose"); the call is still
/// captured by `capture_zero_shot_call`. The two attempts are kept, and the caller reports them. Each proposed result comes with its kind (theorem, lemma,
/// corollary, proposition, axiom, definition, other); a plain name under the earlier key `cited_theorems` is read as a theorem, as the key says.
async fn resolve_implicit_step_references(
    executor: &dyn PipelineExecutor,
    unresolved_steps: &[(usize, String)],
) -> Result<Vec<(usize, Vec<usize>, Vec<(String, String)>)>, String> {
    let steps_json: Vec<serde_json::Value> = unresolved_steps
        .iter()
        .map(|(n, statement)| serde_json::json!({"step_number": n, "statement": statement}))
        .collect();

    let prompt = format!(
        r#"These proof steps have no explicit numbered citation in their own text. For EACH step, decide whether it implicitly references an earlier step (e.g. "by the earlier bound we derived", "from our previous inequality") or names a specific theorem/axiom/definition being applied. Only report a reference when the step's own wording genuinely supports it — if a step is a true given/axiom with nothing to cite, report it with empty arrays, do not guess.

STEPS:
{}

Return ONLY a JSON array, one object per step, in this exact shape:
[{{"step_number": <int>, "cited_steps": [<int>, ...], "cited_results": [{{"name": "<name>", "kind": "theorem | lemma | corollary | proposition | axiom | definition | other"}}, ...]}}]

RESPOND ONLY WITH THE JSON ARRAY."#,
        serde_json::to_string_pretty(&steps_json).unwrap_or_default()
    );

    let input = serde_json::json!({
        "call_site": "math:resolve_implicit_step_references", // M2: captured under its real site by the host chain
        "prompt": prompt,
        "max_tokens": 600,
        "temperature": 0.2,
        "system_prompt": "Output only a valid JSON array. No explanation. No markdown code blocks. No preamble. Start directly with [."
    });

    const MAX_ATTEMPTS: u32 = 2;
    let mut attempt = 0;
    // the last call's own error, when a call failed (said with the reason when no reply can be read)
    let mut call_error: Option<String> = None;
    loop {
        attempt += 1;
        let result = executor.execute(9, input.clone()).await;
        if let Err(e) = &result { call_error = Some(e.clone()); }
        capture::capture_zero_shot_call(
            "math",
            "resolve_implicit_step_references",
            &prompt,
            &result,
        );
        let response_text = result
            .as_ref()
            .ok()
            .and_then(|r| r.get("response"))
            .and_then(|r| r.as_str())
            .unwrap_or("")
            .to_string();
        let candidates = extract_all_json_candidates(&response_text, '[', ']');
        if candidates.len() > 1 {
            if attempt < MAX_ATTEMPTS {
                eprintln!(
                    "resolve_implicit_step_references: {} conflicting JSON candidates (confetti), retrying (attempt {})",
                    candidates.len(),
                    attempt
                );
                continue;
            }
            eprintln!(
                "resolve_implicit_step_references: still confetti after {} attempts, giving up",
                attempt
            );
            return Err(format!("{} conflicting JSON candidates in one reply (confetti) after {attempt} attempts", candidates.len()));
        }
        let parsed = candidates
            .into_iter()
            .next()
            .and_then(|json_str| serde_json::from_str::<Vec<serde_json::Value>>(&json_str).ok());
        match parsed {
            Some(arr) => {
                return Ok(arr
                    .iter()
                    .filter_map(|v| {
                        let step_number = v.get("step_number")?.as_u64()? as usize;
                        let cited_steps = v
                            .get("cited_steps")
                            .and_then(|c| c.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
                            .unwrap_or_default();
                        // (2026-12-26) a named result with its kind, as proposed; a plain name under the earlier key `cited_theorems` is a theorem, as the key says
                        let cited_results: Vec<(String, String)> = v
                            .get("cited_results")
                            .and_then(|c| c.as_array())
                            .map(|a| a.iter().filter_map(|x| {
                                let name = x.get("name")?.as_str()?.trim().to_string();
                                if name.is_empty() { return None; }
                                let kind = x.get("kind").and_then(|k| k.as_str()).map(|k| k.trim().to_lowercase()).unwrap_or_else(|| "theorem".to_string());
                                Some((name, kind))
                            }).collect())
                            .unwrap_or_default();
                        let cited_theorems: Vec<(String, String)> = v
                            .get("cited_theorems")
                            .and_then(|c| c.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| (s.trim().to_string(), "theorem".to_string()))).filter(|(name, _)| !name.is_empty()).collect())
                            .unwrap_or_default();
                        let mut cited = cited_results;
                        for (name, kind) in cited_theorems {
                            if !cited.iter().any(|(n, _)| n == &name) { cited.push((name, kind)); }
                        }
                        Some((step_number, cited_steps, cited))
                    })
                    .collect());
            }
            None if attempt < MAX_ATTEMPTS => continue,
            None => {
                let why = call_error.clone().map(|e| format!("; the last call failed: {e}")).unwrap_or_default();
                return Err(format!("no JSON array could be read from the model's reply after {attempt} attempts{why}"));
            }
        }
    }
}


// ─────────────────────────────────────────────────────────────────────────────
// mexpr — a small REAL arithmetic parser / evaluator / simplifier (fork G honesty pass,
// 2026-10-31). Replaces the earlier "returns 0.0 / returns the input unchanged" stand-ins.
// Grammar: + - * / ^ (right-assoc), unary minus, parentheses, function calls, constants pi/e.
// Anything outside it (LaTeX, calculus, sets) is NOT parsed: callers get an honest error or a
// low-confidence heuristic marker, never an invented value. compiles since 2026-12-14 (built locally; was marked pending the EU build gate).
// ─────────────────────────────────────────────────────────────────────────────
mod mexpr {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Expr {
        Num(f64),
        Var(String),
        Neg(Box<Expr>),
        Bin(char, Box<Expr>, Box<Expr>),
        Call(String, Vec<Expr>),
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Tok { Num(f64), Id(String), Op(char), LP, RP, Comma }

    fn lex(src: &str) -> Result<Vec<Tok>, String> {
        let cs: Vec<char> = src.chars().collect();
        let mut i = 0usize;
        let mut out = Vec::new();
        while i < cs.len() {
            let c = cs[i];
            if c.is_whitespace() { i += 1; continue; }
            if c.is_ascii_digit() || (c == '.' && i + 1 < cs.len() && cs[i + 1].is_ascii_digit()) {
                let st = i;
                while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') { i += 1; }
                if i < cs.len() && (cs[i] == 'e' || cs[i] == 'E') {
                    let mut j = i + 1;
                    if j < cs.len() && (cs[j] == '+' || cs[j] == '-') { j += 1; }
                    if j < cs.len() && cs[j].is_ascii_digit() {
                        while j < cs.len() && cs[j].is_ascii_digit() { j += 1; }
                        i = j;
                    }
                }
                let t: String = cs[st..i].iter().collect();
                out.push(Tok::Num(t.parse::<f64>().map_err(|_| format!("bad number '{}'", t))?));
            } else if c.is_alphabetic() || c == '_' {
                let st = i;
                while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') { i += 1; }
                out.push(Tok::Id(cs[st..i].iter().collect()));
            } else if "+-*/^".contains(c) {
                out.push(Tok::Op(c)); i += 1;
            } else if c == '·' || c == '×' { out.push(Tok::Op('*')); i += 1; }
            else if c == '÷' { out.push(Tok::Op('/')); i += 1; }
            else if c == '(' { out.push(Tok::LP); i += 1; }
            else if c == ')' { out.push(Tok::RP); i += 1; }
            else if c == ',' { out.push(Tok::Comma); i += 1; }
            else { return Err(format!("unsupported character '{}' (only plain arithmetic is parsed)", c)); }
        }
        Ok(out)
    }

    struct P { t: Vec<Tok>, i: usize }
    impl P {
        fn peek(&self) -> Option<&Tok> { self.t.get(self.i) }
        fn next(&mut self) -> Option<Tok> { let v = self.t.get(self.i).cloned(); self.i += 1; v }
        fn expr(&mut self) -> Result<Expr, String> {
            let mut l = self.term()?;
            while let Some(Tok::Op(o)) = self.peek().cloned() {
                if o == '+' || o == '-' { self.i += 1; let r = self.term()?; l = Expr::Bin(o, Box::new(l), Box::new(r)); } else { break; }
            }
            Ok(l)
        }
        fn term(&mut self) -> Result<Expr, String> {
            let mut l = self.unary()?;
            while let Some(Tok::Op(o)) = self.peek().cloned() {
                if o == '*' || o == '/' { self.i += 1; let r = self.unary()?; l = Expr::Bin(o, Box::new(l), Box::new(r)); } else { break; }
            }
            Ok(l)
        }
        fn unary(&mut self) -> Result<Expr, String> {
            match self.peek().cloned() {
                Some(Tok::Op('-')) => { self.i += 1; Ok(Expr::Neg(Box::new(self.unary()?))) }
                Some(Tok::Op('+')) => { self.i += 1; self.unary() }
                _ => self.power(),
            }
        }
        fn power(&mut self) -> Result<Expr, String> {
            let base = self.atom()?;
            if let Some(Tok::Op('^')) = self.peek().cloned() { self.i += 1; let e = self.unary()?; return Ok(Expr::Bin('^', Box::new(base), Box::new(e))); }
            Ok(base)
        }
        fn atom(&mut self) -> Result<Expr, String> {
            match self.next() {
                Some(Tok::Num(n)) => Ok(Expr::Num(n)),
                Some(Tok::Id(name)) => {
                    if let Some(Tok::LP) = self.peek() {
                        self.i += 1;
                        let mut args = Vec::new();
                        if let Some(Tok::RP) = self.peek() { self.i += 1; return Ok(Expr::Call(name, args)); }
                        loop {
                            args.push(self.expr()?);
                            match self.next() { Some(Tok::Comma) => continue, Some(Tok::RP) => break, _ => return Err("expected ',' or ')' in call".to_string()) }
                        }
                        Ok(Expr::Call(name, args))
                    } else { Ok(Expr::Var(name)) }
                }
                Some(Tok::LP) => { let e = self.expr()?; match self.next() { Some(Tok::RP) => Ok(e), _ => Err("missing ')'".to_string()) } }
                other => Err(format!("unexpected token {:?}", other)),
            }
        }
    }

    pub fn parse(src: &str) -> Result<Expr, String> {
        let t = lex(src)?;
        if t.is_empty() { return Err("empty expression".to_string()); }
        let mut p = P { t, i: 0 };
        let e = p.expr()?;
        if p.i != p.t.len() { return Err(format!("unexpected trailing input at token {}", p.i)); }
        Ok(e)
    }

    pub fn eval(e: &Expr, env: &dyn Fn(&str) -> Option<f64>) -> Result<f64, String> {
        let v = match e {
            Expr::Num(n) => *n,
            Expr::Var(n) => match env(n) {
                Some(v) => v,
                None => match n.as_str() {
                    "pi" => std::f64::consts::PI,
                    "e" => std::f64::consts::E,
                    _ => return Err(format!("unbound variable '{}'", n)),
                },
            },
            Expr::Neg(a) => -eval(a, env)?,
            Expr::Bin(o, a, b) => {
                let (x, y) = (eval(a, env)?, eval(b, env)?);
                match o {
                    '+' => x + y, '-' => x - y, '*' => x * y,
                    '/' => { if y == 0.0 { return Err("division by zero".to_string()); } x / y }
                    '^' => x.powf(y),
                    _ => return Err(format!("unknown operator '{}'", o)),
                }
            }
            Expr::Call(f, args) => {
                let a: Result<Vec<f64>, String> = args.iter().map(|x| eval(x, env)).collect();
                let a = a?;
                let one = |n: usize| -> Result<(), String> { if a.len() == n { Ok(()) } else { Err(format!("{}() takes {} argument(s)", f, n)) } };
                match f.as_str() {
                    "sin" => { one(1)?; a[0].sin() } "cos" => { one(1)?; a[0].cos() } "tan" => { one(1)?; a[0].tan() }
                    "asin" => { one(1)?; a[0].asin() } "acos" => { one(1)?; a[0].acos() } "atan" => { one(1)?; a[0].atan() }
                    "sinh" => { one(1)?; a[0].sinh() } "cosh" => { one(1)?; a[0].cosh() } "tanh" => { one(1)?; a[0].tanh() }
                    "sqrt" => { one(1)?; a[0].sqrt() } "exp" => { one(1)?; a[0].exp() }
                    "ln" => { one(1)?; a[0].ln() } "log" | "log10" => { one(1)?; a[0].log10() } "log2" => { one(1)?; a[0].log2() }
                    "abs" => { one(1)?; a[0].abs() } "floor" => { one(1)?; a[0].floor() } "ceil" => { one(1)?; a[0].ceil() }
                    _ => return Err(format!("unknown function '{}'", f)),
                }
            }
        };
        if v.is_finite() { Ok(v) } else { Err("result is not a finite real number (domain error or overflow)".to_string()) }
    }

    fn num_str(n: f64) -> String {
        if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{}", n) }
    }

    fn prec(o: char) -> u8 { match o { '+' | '-' => 1, '*' | '/' => 2, '^' => 4, _ => 0 } }

    pub fn to_string(e: &Expr) -> String { fmt(e, 0) }
    fn fmt(e: &Expr, ctx: u8) -> String {
        match e {
            Expr::Num(n) => if *n < 0.0 && ctx > 0 { format!("({})", num_str(*n)) } else { num_str(*n) },
            Expr::Var(n) => n.clone(),
            Expr::Neg(a) => { let s = format!("-{}", fmt(a, 3)); if ctx > 2 { format!("({})", s) } else { s } }
            Expr::Bin(o, a, b) => {
                let p = prec(*o);
                let (lc, rc) = if *o == '^' { (p + 1, p) } else if *o == '-' || *o == '/' { (p, p + 1) } else { (p, p) };
                let s = format!("{}{}{}", fmt(a, lc), o, fmt(b, rc));
                if p < ctx { format!("({})", s) } else { s }
            }
            Expr::Call(f, args) => format!("{}({})", f, args.iter().map(|x| fmt(x, 0)).collect::<Vec<_>>().join(",")),
        }
    }

    pub fn identifiers(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Var(n) => { if n != "pi" && n != "e" && !out.contains(n) { out.push(n.clone()); } }
            Expr::Neg(a) => identifiers(a, out),
            Expr::Bin(_, a, b) => { identifiers(a, out); identifiers(b, out); }
            Expr::Call(_, args) => for x in args { identifiers(x, out); },
            Expr::Num(_) => {}
        }
    }

    pub fn operators(e: &Expr, out: &mut Vec<char>) {
        match e {
            Expr::Neg(a) => operators(a, out),
            Expr::Bin(o, a, b) => { if !out.contains(o) { out.push(*o); } operators(a, out); operators(b, out); }
            Expr::Call(_, args) => for x in args { operators(x, out); },
            _ => {}
        }
    }

    /// True when the value is exactly representable: integer literals combined with + − × and ^ by a
    /// non-negative integer literal only.
    pub fn exact_integer(e: &Expr) -> bool {
        match e {
            Expr::Num(n) => n.fract() == 0.0 && n.abs() < 1e15,
            Expr::Neg(a) => exact_integer(a),
            Expr::Bin(o, a, b) => match o {
                '+' | '-' | '*' => exact_integer(a) && exact_integer(b),
                '^' => exact_integer(a) && matches!(**b, Expr::Num(n) if n >= 0.0 && n.fract() == 0.0 && n < 64.0),
                _ => false,
            },
            _ => false,
        }
    }

    /// (sub-expression text, value) for every operator/call node, children first, at most `max`.
    pub fn trace(e: &Expr, env: &dyn Fn(&str) -> Option<f64>, out: &mut Vec<(String, f64)>, max: usize) {
        if out.len() >= max { return; }
        match e {
            Expr::Neg(a) => trace(a, env, out, max),
            Expr::Bin(_, a, b) => { trace(a, env, out, max); trace(b, env, out, max); }
            Expr::Call(_, args) => for x in args { trace(x, env, out, max); },
            _ => return,
        }
        if let Ok(v) = eval(e, env) { if out.len() < max { out.push((to_string(e), v)); } }
    }

    /// Algebraic simplification by constant folding and identity removal. Each applied rewrite is
    /// recorded as (rule, before, after). Variables stay symbolic; nothing is evaluated numerically
    /// unless both operands are numeric literals.
    pub fn simplify(e: &Expr, log: &mut Vec<(String, String, String)>) -> Expr {
        let rec = |log: &mut Vec<(String, String, String)>, rule: &str, before: &Expr, after: &Expr| {
            log.push((rule.to_string(), to_string(before), to_string(after)));
        };
        match e {
            Expr::Num(_) | Expr::Var(_) => e.clone(),
            Expr::Neg(a) => {
                let a2 = simplify(a, log);
                let out = match a2 {
                    Expr::Num(n) => Expr::Num(-n),
                    Expr::Neg(inner) => *inner,
                    other => Expr::Neg(Box::new(other)),
                };
                if out != *e { rec(log, "negation", e, &out); }
                out
            }
            Expr::Call(f, args) => Expr::Call(f.clone(), args.iter().map(|x| simplify(x, log)).collect()),
            Expr::Bin(o, a, b) => {
                let (x, y) = (simplify(a, log), simplify(b, log));
                let before = Expr::Bin(*o, Box::new(x.clone()), Box::new(y.clone()));
                let is = |v: &Expr, k: f64| matches!(v, Expr::Num(n) if *n == k);
                let out = match (o, &x, &y) {
                    (_, Expr::Num(p), Expr::Num(q)) => match eval(&before, &|_| None) { Ok(v) => { let _ = (p, q); Expr::Num(v) } Err(_) => before.clone() },
                    ('+', _, _) if is(&y, 0.0) => x.clone(),
                    ('+', _, _) if is(&x, 0.0) => y.clone(),
                    ('-', _, _) if is(&y, 0.0) => x.clone(),
                    ('*', _, _) if is(&y, 1.0) => x.clone(),
                    ('*', _, _) if is(&x, 1.0) => y.clone(),
                    ('*', _, _) if is(&y, 0.0) || is(&x, 0.0) => Expr::Num(0.0),
                    ('/', _, _) if is(&y, 1.0) => x.clone(),
                    ('^', _, _) if is(&y, 1.0) => x.clone(),
                    ('^', _, _) if is(&y, 0.0) => Expr::Num(1.0),
                    _ => before.clone(),
                };
                if out != before {
                    let rule = match (o, &x, &y) {
                        (_, Expr::Num(_), Expr::Num(_)) => "constant folding",
                        ('+', _, _) | ('-', _, _) => "additive identity",
                        ('*', _, _) if is(&y, 0.0) || is(&x, 0.0) => "multiplication by zero",
                        ('*', _, _) | ('/', _, _) => "multiplicative identity",
                        _ => "power identity",
                    };
                    rec(log, rule, &before, &out);
                }
                out
            }
        }
    }

    // ===== 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): CALCULUS + SOLVING + EQUIVALENCE, native (the sympy path in graph-mcp extractors/mathdoc.py is removed) =====
    fn b(o: char, x: Expr, y: Expr) -> Expr { Expr::Bin(o, Box::new(x), Box::new(y)) }
    pub fn has_var(e: &Expr, v: &str) -> bool { let mut ids = Vec::new(); identifiers(e, &mut ids); ids.iter().any(|x| x == v) }
    pub fn subst(e: &Expr, v: &str, w: &Expr) -> Expr { match e { Expr::Var(x) if x == v => w.clone(), Expr::Neg(a) => Expr::Neg(Box::new(subst(a, v, w))), Expr::Bin(o, x, y) => b(*o, subst(x, v, w), subst(y, v, w)), Expr::Call(f, a) => Expr::Call(f.clone(), a.iter().map(|z| subst(z, v, w)).collect()), _ => e.clone() } }
    /// Symbolic derivative d e / d v (sum, product, quotient, power and chain rules; elementary functions sin cos tan exp ln/log sqrt). Unknown functions → Err (named).
    pub fn diff(e: &Expr, v: &str) -> Result<Expr, String> {
        Ok(match e {
            Expr::Num(_) => Expr::Num(0.0),
            Expr::Var(x) => Expr::Num(if x == v { 1.0 } else { 0.0 }),
            Expr::Neg(a) => Expr::Neg(Box::new(diff(a, v)?)),
            Expr::Bin('+', x, y) => b('+', diff(x, v)?, diff(y, v)?),
            Expr::Bin('-', x, y) => b('-', diff(x, v)?, diff(y, v)?),
            Expr::Bin('*', x, y) => b('+', b('*', diff(x, v)?, (**y).clone()), b('*', (**x).clone(), diff(y, v)?)),
            Expr::Bin('/', x, y) => b('/', b('-', b('*', diff(x, v)?, (**y).clone()), b('*', (**x).clone(), diff(y, v)?)), b('^', (**y).clone(), Expr::Num(2.0))),
            Expr::Bin('^', x, y) if !has_var(y, v) => b('*', b('*', (**y).clone(), b('^', (**x).clone(), b('-', (**y).clone(), Expr::Num(1.0)))), diff(x, v)?),
            Expr::Bin('^', x, y) => b('*', e.clone(), b('+', b('*', diff(y, v)?, Expr::Call("ln".into(), vec![(**x).clone()])), b('/', b('*', (**y).clone(), diff(x, v)?), (**x).clone()))),
            Expr::Bin(o, _, _) => return Err(format!("no derivative rule for operator '{o}'")),
            Expr::Call(f, a) if a.len() == 1 => { let u = &a[0]; let du = diff(u, v)?; let one = |n: &str| Expr::Call(n.into(), vec![u.clone()]);
                match f.as_str() { "sin" => b('*', one("cos"), du), "cos" => Expr::Neg(Box::new(b('*', one("sin"), du))), "tan" => b('/', du, b('^', one("cos"), Expr::Num(2.0))), "exp" => b('*', one("exp"), du), "ln" | "log" => b('/', du, u.clone()), "sqrt" => b('/', du, b('*', Expr::Num(2.0), one("sqrt"))), _ => return Err(format!("no derivative rule for function '{f}'")) } }
            Expr::Call(f, _) => return Err(format!("no derivative rule for multi-argument function '{f}'")),
        })
    }
    /// Solve lhs = rhs for v EXACTLY when the equation is LINEAR in v (f = lhs − rhs = a·v + c with a free of v and not identically 0): v = −c / a. Nonlinear → None (named by the caller as not native yet).
    pub fn solve_linear(lhs: &Expr, rhs: &Expr, v: &str) -> Option<Expr> {
        let f = b('-', lhs.clone(), rhs.clone()); let mut lg = Vec::new();
        let a = simplify(&diff(&f, v).ok()?, &mut lg); if has_var(&a, v) { return None; }
        if let Expr::Num(n) = a { if n == 0.0 { return None; } }
        let c = simplify(&subst(&f, v, &Expr::Num(0.0)), &mut lg);
        Some(simplify(&b('/', Expr::Neg(Box::new(c)), a), &mut lg))
    }
    /// NONLINEAR (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): lhs = rhs as a POLYNOMIAL in v with v the ONLY symbol. Structure check first (+ − × of polynomials, ^ by a
    /// non-negative integer constant, ÷ by a v-free constant); coefficients exactly from Taylor at 0 (a_k = f⁽ᵏ⁾(0)/k! via the symbolic derivative); ALL complex roots by
    /// Durand–Kerner, each polished by Newton; a root is reported REAL when its imaginary part is below 1e-9·max(1,|z|), with its residual |p(x)| (measured, so the reader
    /// sees how well it satisfies the equation). Err names why not: other symbols, a non-polynomial form (sin, exp, v in an exponent, v in a denominator), degree 0.
    pub fn solve_polynomial(lhs: &Expr, rhs: &Expr, v: &str) -> Result<serde_json::Value, String> {
        let f = b('-', lhs.clone(), rhs.clone());
        let mut ids = Vec::new(); identifiers(&f, &mut ids); ids.sort(); ids.dedup();
        if ids.iter().any(|x| x != v) { return Err(format!("other symbols {:?} — roots in closed form over several symbols are not native yet", ids.iter().filter(|x| *x != v).collect::<Vec<_>>())); }
        fn deg(e: &Expr, v: &str) -> Option<u32> { match e {
            Expr::Num(_) => Some(0), Expr::Var(x) => Some(if x == v { 1 } else { 0 }), Expr::Neg(a) => deg(a, v),
            Expr::Bin('+', x, y) | Expr::Bin('-', x, y) => Some(deg(x, v)?.max(deg(y, v)?)), Expr::Bin('*', x, y) => Some(deg(x, v)? + deg(y, v)?),
            Expr::Bin('/', x, y) => if has_var(y, v) { None } else { deg(x, v) },
            Expr::Bin('^', x, y) => match **y { Expr::Num(n) if n >= 0.0 && n.fract() == 0.0 && n <= 4096.0 => Some(deg(x, v)? * n as u32), _ => if has_var(x, v) || has_var(y, v) { None } else { Some(0) } },
            Expr::Bin(..) => None, Expr::Call(_, a) => if a.iter().any(|z| has_var(z, v)) { None } else { Some(0) } } }
        let n = deg(&f, v).ok_or("not a polynomial in the symbol (a function of it, the symbol in an exponent or a denominator) — numeric root-finding for general functions is not native yet")? as usize;
        let at0 = |e: &Expr| eval(e, &|name: &str| if name == v { Some(0.0) } else { None });
        let mut coef = Vec::with_capacity(n + 1); let mut d = f.clone(); let mut fact = 1.0f64; let mut lg = Vec::new();
        for k in 0..=n { if k > 0 { d = simplify(&diff(&d, v)?, &mut lg); fact *= k as f64; } coef.push(at0(&d)? / fact); }   // coef[k] = a_k
        while coef.len() > 1 && *coef.last().unwrap() == 0.0 { coef.pop(); }
        let n = coef.len() - 1;
        if n == 0 { return Ok(serde_json::json!({"degree": 0, "real_roots": [], "note": if coef[0] == 0.0 { "the equation holds for every value (identity)" } else { "no solution (a non-zero constant)" }})); }
        // Durand–Kerner on the monic polynomial
        let lead = coef[n]; let c: Vec<f64> = coef.iter().map(|x| x / lead).collect();
        type C = (f64, f64); let mul = |a: C, b: C| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0); let sub = |a: C, b: C| (a.0 - b.0, a.1 - b.1);
        let div = |a: C, b: C| { let d = b.0 * b.0 + b.1 * b.1; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) };
        let p = |z: C| -> C { let mut r: C = (1.0, 0.0); for k in (0..n).rev() { r = mul(r, z); r.0 += c[k]; } r };   // Horner, monic
        let radius = 1.0 + c[..n].iter().fold(0.0f64, |m, x| m.max(x.abs()));   // Cauchy bound
        let mut z: Vec<C> = (0..n).map(|k| { let t = 2.0 * std::f64::consts::PI * k as f64 / n as f64 + 0.4; (radius * t.cos(), radius * t.sin()) }).collect();
        let mut iters = 0;
        for it in 0..10_000 { iters = it + 1; let mut moved = 0.0f64;
            for i in 0..n { let mut den: C = (1.0, 0.0); for j in 0..n { if i != j { den = mul(den, sub(z[i], z[j])); } } if den == (0.0, 0.0) { continue; }
                let step = div(p(z[i]), den); z[i] = sub(z[i], step); moved = moved.max((step.0 * step.0 + step.1 * step.1).sqrt()); }
            if moved <= 1e-14 * radius { break; } }
        let pr = |x: f64| coef.iter().rev().fold(0.0, |acc, a| acc * x + a);   // original (non-monic) polynomial, Horner
        let dpr = |x: f64| { let mut r = 0.0; for k in (1..=n).rev() { r = r * x + k as f64 * coef[k]; } r };
        let mut real: Vec<serde_json::Value> = Vec::new(); let mut complex = 0usize;
        for &(re, im) in &z {
            if im.abs() <= 1e-9 * (re * re + im * im).sqrt().max(1.0) { let mut x = re; for _ in 0..50 { let dd = dpr(x); if dd == 0.0 { break; } let nx = x - pr(x) / dd; if (nx - x).abs() <= 1e-15 * x.abs().max(1.0) { x = nx; break; } x = nx; }
                real.push(serde_json::json!({"root": x, "residual": pr(x).abs()})); } else { complex += 1; } }
        real.sort_by(|a, b| a["root"].as_f64().partial_cmp(&b["root"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
        Ok(serde_json::json!({"degree": n, "coefficients_low_to_high": coef, "real_roots": real, "non_real_roots": complex, "iterations": iters, "method": "exact coefficients (Taylor at 0) → Durand–Kerner (all roots) → Newton polish; real = |Im| ≤ 1e-9·max(1,|z|); repeated roots converge slowly (see residuals)"}))
    }
    /// Are two expressions the same function? "symbolic" when simplify(a − b) is 0; else "numeric" when they agree (relative 1e-9) at 7 deterministic sample assignments
    /// of every identifier (evidence, NOT a proof — the label says which); "different" when any sample disagrees; "undecided" when no sample could be evaluated.
    pub fn equivalent(x: &Expr, y: &Expr) -> &'static str {
        let mut lg = Vec::new();
        if let Expr::Num(n) = simplify(&b('-', x.clone(), y.clone()), &mut lg) { if n == 0.0 { return "symbolic"; } }
        let mut ids = Vec::new(); identifiers(x, &mut ids); identifiers(y, &mut ids); ids.sort(); ids.dedup();
        let pts = [0.37, 1.13, 2.71, -0.59, 3.3, 0.83, 1.97]; let mut ok = 0;
        for (k, p) in pts.iter().enumerate() {
            let env = |name: &str| ids.iter().position(|i| i == name).map(|j| p + 0.11 * j as f64 + 0.01 * k as f64);
            match (eval(x, &env), eval(y, &env)) { (Ok(a), Ok(c)) if a.is_finite() && c.is_finite() => { if (a - c).abs() > 1e-9 * a.abs().max(c.abs()).max(1.0) { return "different"; } ok += 1; } _ => {} }
        }
        if ok == 0 { "undecided" } else { "numeric" }
    }
    /// The full expression tree as (node index, parent, label) rows — every node, no depth cap.
    pub fn tree(e: &Expr, parent: Option<usize>, out: &mut Vec<(usize, Option<usize>, String)>) {
        let id = out.len(); let label = match e { Expr::Num(n) => num_str(*n), Expr::Var(v) => v.clone(), Expr::Neg(_) => "neg".into(), Expr::Bin(o, _, _) => o.to_string(), Expr::Call(f, _) => f.clone() };
        out.push((id, parent, label));
        match e { Expr::Neg(a) => tree(a, Some(id), out), Expr::Bin(_, x, y) => { tree(x, Some(id), out); tree(y, Some(id), out); } Expr::Call(_, a) => for z in a { tree(z, Some(id), out) }, _ => {} }
    }
}

async fn parse_expression(
    expression: &str,
    format: MathFormat,
    extract_variables: bool,
    _simplify: bool,
) -> Result<ParseResult, String> {
    // REAL parse for plain arithmetic (mexpr). Anything else (LaTeX, calculus, sets) falls through to the
    // keyword heuristic below, whose confidence is honestly LOW and which builds no real AST.
    if let Ok(ex) = mexpr::parse(expression) {
        fn to_node(e: &mexpr::Expr) -> MathNode {
            let mk = |t: MathNodeType, v: Option<String>, c: Vec<MathNode>| MathNode { node_type: t, value: v, children: c, position: None, type_annotation: None };
            match e {
                mexpr::Expr::Num(_) => mk(MathNodeType::Number, Some(mexpr::to_string(e)), vec![]),
                mexpr::Expr::Var(n) => mk(if n == "pi" || n == "e" { MathNodeType::Constant } else { MathNodeType::Variable }, Some(n.clone()), vec![]),
                mexpr::Expr::Neg(a) => mk(MathNodeType::UnaryOp, Some("-".to_string()), vec![to_node(a)]),
                mexpr::Expr::Bin(o, a, b) => mk(if *o == '^' { MathNodeType::Power } else { MathNodeType::BinaryOp }, Some(o.to_string()), if *o == '^' { vec![to_node(a), mk(MathNodeType::Superscript, Some("^".to_string()), vec![to_node(b)])] } else { vec![to_node(a), to_node(b)] }),
                mexpr::Expr::Call(f, args) => mk(MathNodeType::Function, Some(f.clone()), args.iter().map(to_node).collect()),
            }
        }
        let mut ids = Vec::new();
        mexpr::identifiers(&ex, &mut ids);
        let mut fn_names: Vec<String> = Vec::new();
        fn calls(e: &mexpr::Expr, out: &mut Vec<String>) {
            match e {
                mexpr::Expr::Call(f, a) => { if !out.contains(f) { out.push(f.clone()); } for x in a { calls(x, out); } }
                mexpr::Expr::Neg(a) => calls(a, out),
                mexpr::Expr::Bin(_, a, b) => { calls(a, out); calls(b, out); }
                _ => {}
            }
        }
        calls(&ex, &mut fn_names);
        let variables: Vec<Variable> = if extract_variables {
            ids.into_iter().map(|name| { let var_type = stated_variable_type(expression, &name).unwrap_or(VariableType::Unknown); Variable { name, var_type, constraints: vec![], scope: None, quantifier: None, initial_value: None } }).collect()
        } else { vec![] };
        let mut ops_found = Vec::new();
        mexpr::operators(&ex, &mut ops_found);
        let mut operations: Vec<MathOperation> = ops_found.into_iter().map(|o| {
            let (name, prec_, assoc) = match o {
                '+' => ("addition", 1, Associativity::Left), '-' => ("subtraction", 1, Associativity::Left),
                '*' => ("multiplication", 2, Associativity::Left), '/' => ("division", 2, Associativity::Left),
                _ => ("exponentiation", 4, Associativity::Right),
            };
            MathOperation { name: name.to_string(), symbol: o.to_string(), operand_types: vec!["number".to_string(), "number".to_string()], result_type: "number".to_string(), associativity: Some(assoc), precedence: Some(prec_) }
        }).collect();
        for f in fn_names {
            operations.push(MathOperation { name: f.clone(), symbol: f, operand_types: vec!["number".to_string()], result_type: "number".to_string(), associativity: None, precedence: None });
        }
        return Ok(ParseResult {
            ast: to_node(&ex),
            expression_type: ExpressionType::Statement,
            variables,
            operations,
            content_keywords: extract_content_keywords(expression),
            constants: vec![],
            domain: None,
            range: None,
            properties: vec![],
            normalized: Some(mexpr::to_string(&ex)),
            judgements: vec![],
            not_judged: None,
            source: expression.to_string(),
        });
    }

    // STRUCTURE (2026-12-15): the text states calculus, a sum, a limit, a matrix, a set, a quantifier ...: read it as the tree it is. Nothing is refused: what the
    // parser does not know stays in the tree (an `Undefined` node holding the text, or a node carrying an unknown command and its arguments) and is listed as a gap.
    {
        let (ast, gaps) = structure::parse(expression);
        fn walk(n: &MathNode, vars: &mut Vec<String>, ops: &mut Vec<(String, String)>) {
            if n.node_type == MathNodeType::Variable { if let Some(v) = &n.value { if !vars.contains(v) { vars.push(v.clone()); } } }
            if !matches!(n.node_type, MathNodeType::Number | MathNodeType::Variable | MathNodeType::Constant | MathNodeType::Symbol | MathNodeType::Parenthesis | MathNodeType::Undefined) {
                let key = (format!("{:?}", n.node_type), n.value.clone().unwrap_or_default()); if !ops.contains(&key) { ops.push(key); }
            }
            for c in &n.children { walk(c, vars, ops); }
        }
        let (mut vars, mut ops) = (Vec::new(), Vec::new());
        walk(&ast, &mut vars, &mut ops);
        let expression_type = match (&ast.node_type, ast.value.as_deref()) {
            (MathNodeType::Relation, Some("=")) => ExpressionType::Equation,
            (MathNodeType::Relation, Some("<" | ">" | "le" | "leq" | "ge" | "geq" | "ne" | "neq")) => ExpressionType::Inequality,
            (MathNodeType::Relation, _) => ExpressionType::Relation,
            (MathNodeType::Integral, _) => ExpressionType::Integral, (MathNodeType::Derivative, _) => ExpressionType::Derivative,
            (MathNodeType::Sum, _) => ExpressionType::Sum, (MathNodeType::Product, _) => ExpressionType::Product, (MathNodeType::Limit, _) => ExpressionType::Limit,
            (MathNodeType::Matrix | MathNodeType::Determinant, _) => ExpressionType::Matrix, (MathNodeType::Vector, _) => ExpressionType::Vector,
            (MathNodeType::SetOp | MathNodeType::SetBuilder, _) => ExpressionType::Set,
            (MathNodeType::Quantifier | MathNodeType::Connective, _) => ExpressionType::Logic,
            (MathNodeType::Function, _) => ExpressionType::Function,
            _ => ExpressionType::Statement,
        };
        let variables: Vec<Variable> = if extract_variables { vars.into_iter().map(|name| { let var_type = stated_variable_type(expression, &name).unwrap_or(VariableType::Unknown); Variable { name, var_type, constraints: vec![], scope: None, quantifier: None, initial_value: None } }).collect() } else { vec![] };
        let operations: Vec<MathOperation> = ops.into_iter().map(|(kind, sym)| MathOperation { name: kind, symbol: sym, operand_types: vec![], result_type: String::new(), associativity: None, precedence: None }).collect();
        let normalized = if gaps.is_empty() { expression.to_string() } else { format!("{expression} [{} gap(s) kept for review: {}]", gaps.len(), gaps.join("; ")) };
        return Ok(ParseResult { ast, expression_type, variables, operations, content_keywords: extract_content_keywords(expression), constants: vec![], domain: None, range: None, properties: vec![], normalized: Some(normalized), judgements: vec![], not_judged: None, source: expression.to_string() });
    }
    #[allow(unreachable_code)]
    let mut variables = Vec::new();
    #[allow(unreachable_code)]
    let mut operations = Vec::new();

    if extract_variables {
        // Simple variable extraction (in production, parse the AST properly)
        // Heuristic only: single-letter identifiers; multi-letter runs (function names) and \\commands are skipped.
        let cs: Vec<char> = expression.chars().collect();
        for (idx, &c) in cs.iter().enumerate() {
            let prev_alpha = idx > 0 && (cs[idx - 1].is_alphabetic() || cs[idx - 1] == '\\');
            let next_alpha = idx + 1 < cs.len() && cs[idx + 1].is_alphabetic();
            if c.is_ascii_lowercase() && c != 'e' && c != 'i' && !prev_alpha && !next_alpha {
                let var_name = c.to_string();
                if !variables.iter().any(|v: &Variable| v.name == var_name) {
                    variables.push(Variable {
                        name: var_name,
                        var_type: VariableType::Unknown,
                        constraints: vec![],
                        scope: None,
                        quantifier: None,
                        initial_value: None,
                    });
                }
            }
        }
    }

    // Detect operations
    if expression.contains('+') {
        operations.push(MathOperation {
            name: "addition".to_string(),
            symbol: "+".to_string(),
            operand_types: vec!["number".to_string(), "number".to_string()],
            result_type: "number".to_string(),
            associativity: Some(Associativity::Left),
            precedence: Some(1),
        });
    }
    if expression.contains('-') {
        operations.push(MathOperation {
            name: "subtraction".to_string(),
            symbol: "-".to_string(),
            operand_types: vec!["number".to_string(), "number".to_string()],
            result_type: "number".to_string(),
            associativity: Some(Associativity::Left),
            precedence: Some(1),
        });
    }
    if expression.contains('*') || expression.contains("\\cdot") {
        operations.push(MathOperation {
            name: "multiplication".to_string(),
            symbol: "*".to_string(),
            operand_types: vec!["number".to_string(), "number".to_string()],
            result_type: "number".to_string(),
            associativity: Some(Associativity::Left),
            precedence: Some(2),
        });
    }

    // Determine expression type
    let expression_type = if expression.contains('=') && !expression.contains("!=") && !expression.contains("<=") && !expression.contains(">=") {
        ExpressionType::Equation
    } else if expression.contains('<') || expression.contains('>') || expression.contains("\\leq") || expression.contains("\\geq") {
        ExpressionType::Inequality
    } else if expression.contains("\\int") {
        ExpressionType::Integral
    } else if expression.contains("\\frac{d") || expression.contains("'") {
        ExpressionType::Derivative
    } else if expression.contains("\\sum") {
        ExpressionType::Sum
    } else if expression.contains("\\lim") {
        ExpressionType::Limit
    } else {
        ExpressionType::Statement
    };

    Ok(ParseResult {
        ast: MathNode {
            node_type: MathNodeType::Symbol,
            value: Some(expression.to_string()),
            children: vec![],
            position: Some(SourcePosition {
                start: 0,
                end: expression.len(),
                line: Some(1),
                column: Some(1),
            }),
            type_annotation: None,
        },
        expression_type,
        variables,
        operations,
        content_keywords: extract_content_keywords(expression),
        constants: vec![],
        domain: None,
        range: None,
        properties: vec![],
        normalized: Some(expression.to_string()),
        judgements: vec![],
        not_judged: None,
        source: expression.to_string(),
    })
}

/// FRAGMENTS THE RULE DID NOT READ (2026-12-15): the structure parser keeps them (an `Undefined` node with the text, or a node carrying an unknown command and its arguments).
/// Here the rule NOMINATES the readings that fit the fragment's shape and, when judging is asked, each is put to the yes/no strength-N judge in turn: "is this a
/// function applied to ...", "is this a relation sign", "is this an operator". The first confirmed reading becomes the node's type; none confirmed leaves the fragment as
/// it was, marked. Every verdict is recorded as a labelled hit. Nothing is refused or dropped.
/// 2026-12-26 (master prompt 0.14, W1.3e): the verdict records are RETURNED, to be kept beside the result (`ParseResult.judgements`), each with the node's path and the
/// fragment it was asked about; the second item says what was not asked and why. The record was written to the samples and dropped, so the caller never saw the question.
async fn judge_fragments(executor: &dyn PipelineExecutor, ast: &mut MathNode, expression: &str, judge_on: bool) -> (Vec<serde_json::Value>, Option<serde_json::Value>) {
    fn collect(n: &MathNode, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        let unknown_command = matches!(n.node_type, MathNodeType::Function | MathNodeType::Symbol) && n.value.as_deref().map_or(false, |v| v.starts_with('\\')) && n.type_annotation.is_none();
        let ambiguous = n.type_annotation.as_deref().map_or(false, |a| a.starts_with("ambiguous:"));
        if n.node_type == MathNodeType::Undefined || unknown_command || ambiguous { out.push(path.clone()); }
        for (i, c) in n.children.iter().enumerate() { path.push(i); collect(c, path, out); path.pop(); }
    }
    fn at_mut<'a>(n: &'a mut MathNode, path: &[usize]) -> &'a mut MathNode { match path.split_first() { None => n, Some((i, rest)) => at_mut(&mut n.children[*i], rest) } }
    let mut paths = Vec::new();
    collect(ast, &mut Vec::new(), &mut paths);
    let mut judgements: Vec<serde_json::Value> = Vec::new();
    // what was not put to the judge: an ambiguous reading kept as the rule read it, a fragment kept unread, a fragment with no text to ask about
    let (mut ambiguous_kept, mut unread_kept, mut empty) = (0usize, 0usize, 0usize);
    for path in paths {
        // an AMBIGUOUS reading (call site 168): the rule chose one; the judge confirms it, else the other reading is taken. Never refused, always marked.
        let ambiguity = at_mut(ast, &path).type_annotation.clone().filter(|a| a.starts_with("ambiguous:"));
        if let Some(kind) = ambiguity {
            let (arrow, shown) = (kind.ends_with("arrow"), { let n = at_mut(ast, &path); n.value.clone().unwrap_or_default() });
            if !judge_on { at_mut(ast, &path).type_annotation = Some(format!("{kind}; the rule's reading kept; not judged")); ambiguous_kept += 1; continue; }
            let q = if arrow { format!("In the mathematical expression `{expression}`, the arrow `\\{shown}` joins two parts. Is it a LOGICAL IMPLICATION between two statements (and not a function arrow, a map, or a limit's 'tends to')?") }
                else { format!("In the mathematical expression `{expression}`, a single bar `|` joins two parts. Does it mean DIVIDES (a | b), and not the bar of an absolute value or a set-builder?") };
            let yes = judge::confirm(move |p: String| async move {
                let input = serde_json::json!({ "call_site": "math:ambiguous_reading", "prompt": p, "max_tokens": 20, "temperature": 0.0 });
                executor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
            }, &q, true).await;
            let mut record = judge::verdict_record("math:ambiguous_reading", "the parser read the symbol one way", &q, yes);
            record["path"] = serde_json::json!(path.as_slice());
            record["fragment"] = serde_json::Value::from(shown);
            record["reading_taken"] = serde_json::Value::from(if yes { "the rule's reading" } else { "the other reading" });
            judgements.push(record);
            let n = at_mut(ast, &path);
            if !yes && arrow { n.node_type = MathNodeType::Relation; n.value = Some("→".into()); }
            n.type_annotation = Some(format!("{kind}; judged {} (strength {})", if yes { "as the rule read it" } else { "the other reading" }, k_validation::configured_strength()));
            continue;
        }
        let (fragment, args) = { let n = at_mut(ast, &path); (n.value.clone().unwrap_or_default(), n.children.len()) };
        if fragment.is_empty() { at_mut(ast, &path).type_annotation = Some("empty fragment (the text ends where a value was expected)".into()); empty += 1; continue; }
        if !judge_on { at_mut(ast, &path).type_annotation = Some("not read by the rule; kept; not judged".into()); unread_kept += 1; continue; }
        // the readings that fit the shape, most specific first
        let candidates: Vec<(MathNodeType, &str)> = if args > 0 {
            vec![(MathNodeType::Function, "a function or operator applied to its braced arguments"), (MathNodeType::UnaryOp, "a decoration (accent, style or mark) on its argument")]
        } else {
            vec![(MathNodeType::Symbol, "a named constant, set or symbol"), (MathNodeType::Relation, "a relation sign between two expressions"), (MathNodeType::BinaryOp, "a binary operator between two expressions"), (MathNodeType::Function, "a function name applied to what follows")]
        };
        let mut chosen: Option<(MathNodeType, &str)> = None;
        for (kind, meaning) in candidates {
            let q = format!("In the mathematical expression `{expression}`, a parser did not recognise the fragment `{fragment}`. Is it {meaning}?");
            let yes = judge::confirm(move |p: String| async move {
                let input = serde_json::json!({ "call_site": "math:unread_fragment", "prompt": p, "max_tokens": 20, "temperature": 0.0 });
                executor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
            }, &q, true).await;
            let mut record = judge::verdict_record("math:unread_fragment", "the parser kept the fragment unread", &q, yes);
            record["path"] = serde_json::json!(path.as_slice());
            record["fragment"] = serde_json::Value::from(fragment.clone());
            record["reading"] = serde_json::Value::from(meaning);
            judgements.push(record);
            if yes { chosen = Some((kind, meaning)); break; }
        }
        let n = at_mut(ast, &path);
        match chosen {
            Some((kind, meaning)) => { n.node_type = kind; n.type_annotation = Some(format!("judged: {meaning} (strength {})", k_validation::configured_strength())); }
            None => n.type_annotation = Some("not read by the rule; no nominated reading confirmed; kept".into()),
        }
    }
    let not_judged = if judge_on {
        (empty > 0).then(|| serde_json::json!({ "empty_fragment": empty, "why": "the text ends where a value was expected: there is no fragment to put to the judge" }))
    } else {
        Some(serde_json::json!({ "ambiguous_reading": ambiguous_kept, "unread_fragment": unread_kept, "empty_fragment": empty, "why": JUDGE_NOT_ASKED }))
    };
    (judgements, not_judged)
}

/// 2026-12-26: said with a result whose rule-derived claims no judge was asked about.
const JUDGE_NOT_ASKED: &str = "this call did not ask for the judge: each claim stays as the rule read it";

/// 2026-12-26: the crate's own model call for a judged nomination, under the site's name it is given (the shared judge hands the site as a borrowed str; it owns
/// what it captures, so a vote can run as its own task). The same call `ask_math` makes for a site named in the code.
fn ask_math_at(site: &str, p: String) -> impl std::future::Future<Output = Result<String, String>> + Send + 'static {
    let site = site.to_string();
    async move {
        let input = serde_json::json!({ "call_site": site, "prompt": p, "max_tokens": 20, "temperature": 0.0 });
        SubprocessExecutor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
    }
}

/// 2026-12-26: put one entry into a "not judged / not obtained" object, making the object when it is absent.
fn note_not(obtained: &mut Option<serde_json::Value>, key: &str, value: serde_json::Value) {
    let entry = obtained.get_or_insert_with(|| serde_json::json!({}));
    if let serde_json::Value::Object(o) = entry { o.insert(key.to_string(), value); }
}

/// What a variable type means in words, for the question that asks about it.
fn variable_type_meaning(t: &VariableType) -> String {
    match t {
        VariableType::Real => "real number".to_string(),
        VariableType::Integer => "integer".to_string(),
        VariableType::Natural => "natural number".to_string(),
        VariableType::Rational => "rational number".to_string(),
        VariableType::Complex => "complex number".to_string(),
        VariableType::Boolean => "Boolean (a truth value)".to_string(),
        VariableType::Set => "set".to_string(),
        VariableType::Function => "function".to_string(),
        VariableType::Vector => "vector".to_string(),
        VariableType::Matrix => "matrix".to_string(),
        VariableType::Unknown => "variable of unstated type".to_string(),
        VariableType::Custom(named) => named.clone(),
    }
}

/// 2026-12-26 (master prompt 0.14, W1.3e): the type a variable is read as from the text's own statement (`stated_variable_type`: `x \in \mathbb{R}`, "let x be an
/// integer") is a rule's claim. With the judge on each is asked at `math:variable_type`, with the text beside it; without it each is counted. A variable the text
/// does not constrain claims nothing and is not asked. Returns the records and how many stated types were not judged.
async fn judge_variable_types(text: &str, variables: &[Variable], judge: bool) -> (Vec<serde_json::Value>, usize) {
    let stated: Vec<&Variable> = variables.iter().filter(|v| not_stated::is_stated(&v.var_type)).collect();
    if stated.is_empty() { return (Vec::new(), 0); }
    if !judge { return (Vec::new(), stated.len()); }
    let asks: Vec<judge::Nomination> = stated.iter().enumerate().map(|(i, v)| judge::Nomination {
        id: i as u64,
        site: "math:variable_type",
        nominated_by: "the text states the set the variable ranges over, or calls it a kind of number".to_string(),
        question: format!("In the mathematical text:\n{text}\n\nThe type of the variable {} is read as {:?}. Is {} a {} in this text?", v.name, v.var_type, v.name, variable_type_meaning(&v.var_type)),
    }).collect();
    let mut out = Vec::new();
    for (i, mut record, _yes) in judge::judge_nominations(&asks, |site: &str, p: String| ask_math_at(site, p)).await {
        let Some(v) = stated.get(i as usize) else { continue };
        record["variable"] = serde_json::Value::from(v.name.clone());
        record["as_read"] = serde_json::Value::from(format!("{:?}", v.var_type));
        // named as every kept record is, so the graph build finds it instead of asking again
        record["claim"] = serde_json::Value::from("variable_type");
        record["step"] = serde_json::Value::from(0u64);
        record["subject"] = serde_json::Value::from(v.name.clone());
        out.push(record);
    }
    // a vote whose task did not finish leaves its nomination without a record (the review store has the row)
    let without_record = stated.len() - out.len(); // counted before `out` is moved into the tuple
    (out, without_record)
}

/// 2026-12-26 (master prompt 0.14, W1.3e): `parse_expression`, then what the judge says about what the rule derived — each fragment the rule did not read
/// (`judge_fragments`) and the stated type of each variable the text constrains (`judge_variable_types`). Every verdict is kept on the result. With the judge off
/// nothing is asked, and the result says what was not.
async fn parse_expression_judged(expression: &str, format: MathFormat, extract_variables: bool, simplify: bool, judge: bool) -> Result<ParseResult, String> {
    let mut parse = parse_expression(expression, format, extract_variables, simplify).await?;
    let (judgements, not_judged) = judge_fragments(&SubprocessExecutor, &mut parse.ast, expression, judge).await;
    parse.judgements = judgements;
    parse.not_judged = not_judged;
    let (types, types_not_judged) = judge_variable_types(expression, &parse.variables, judge).await;
    parse.judgements.extend(types);
    if types_not_judged > 0 {
        note_not(&mut parse.not_judged, "variable_type", serde_json::json!(types_not_judged));
        if !judge { note_not(&mut parse.not_judged, "why", serde_json::Value::from(JUDGE_NOT_ASKED)); }
    }
    Ok(parse)
}

/// 2026-12-26: a step in the context of its proof — how many steps there are, the step's own text, its place and the step before it — as every question about a
/// step states it. `at` is the step's place in the list.
fn step_context(steps: &[ProofStep], at: usize) -> String {
    let count = steps.len();
    let place = if at == 0 { "It is the first step of the proof.".to_string() } else if at + 1 == count { "It is the last step of the proof.".to_string() } else { format!("It is step {} of {count}.", steps[at].step_number) };
    let before = if at > 0 { format!(" The step before it states: {}", steps[at - 1].statement) } else { String::new() };
    format!("A proof has {count} steps. Step {} states: {}\n{place}{before}", steps[at].step_number, steps[at].statement)
}

/// 2026-12-26: the question that asks what a step of a proof is — its type — with what the reading rests on.
fn step_type_question(context: &str, k: usize, step_type: &StepType, basis: &str) -> String {
    format!("{context}\n\nThe step's type is read as {step_type:?}, because {basis}. Is step {k} a {step_type:?} of this proof ({})?", step_type_meaning(step_type))
}

/// 2026-12-26: the question that asks why a step of a proof holds — its justification — with what the reading rests on.
fn justification_question(context: &str, k: usize, justification: &JustificationType, rests_on: &str) -> String {
    format!("{context}\n\nThe justification of step {k} is read as {}: that {}. This reading rests on this: {rests_on}. Is that the justification of this step?", justification.to_string(), justification_meaning(justification))
}

/// 2026-12-26: the verdict record an analysis kept for one claim, by the claim's name, the step it is about (0: the whole proof or expression) and what it is about
/// inside it (`claim`, `step`, `subject` on every record). The graph build writes it where the claim is drawn instead of asking again.
fn kept_judgement<'a>(records: &'a [serde_json::Value], claim: &str, step: usize, subject: &str) -> Option<&'a serde_json::Value> {
    records.iter().find(|r| r["claim"] == claim && r["step"].as_u64() == Some(step as u64) && r["subject"] == subject)
}

/// 2026-12-26: the words a line of a proof text begins with when it states what is to be proved.
const STATEMENT_OPENERS: [&str; 14] = ["theorem", "proposition", "lemma", "corollary", "claim", "conjecture", "prove that", "prove:", "prove ", "show that", "we prove", "we show", "to show", "goal"];

/// 2026-12-26: what each step type means, for the question that asks about it.
fn step_type_meaning(t: &StepType) -> &'static str {
    match t {
        StepType::Given => "a given premise, not derived in the proof",
        StepType::Assumption => "an assumption made for the sake of the argument",
        StepType::Application => "the application of a known result (an axiom, a theorem, a definition)",
        StepType::Deduction => "a deduction from the steps before it",
        StepType::Substitution => "a substitution",
        StepType::Algebraic => "an algebraic manipulation",
        StepType::CaseIntro => "the introduction of a case",
        StepType::CaseAnalysis => "the analysis of cases",
        StepType::InductionBase => "the base case of an induction",
        StepType::InductionHypothesis => "the induction hypothesis",
        StepType::InductionStep => "the induction step",
        StepType::Contradiction => "the point where a contradiction is reached",
        StepType::Conclusion => "the conclusion of the proof",
    }
}

/// 2026-12-26: what each justification means, for the question that asks about it.
fn justification_meaning(t: &JustificationType) -> &'static str {
    match t {
        JustificationType::Axiom => "it rests on an axiom",
        JustificationType::Theorem => "it rests on a theorem",
        JustificationType::Definition => "it rests on a definition",
        JustificationType::LogicalRule => "it follows from the steps before it by a logical rule, with no axiom, theorem or definition named",
        JustificationType::Algebraic => "it is an algebraic manipulation",
        JustificationType::Substitution => "it is a substitution",
        JustificationType::Hypothesis => "it is a hypothesis introduced for the sake of the argument, to be discharged later",
        JustificationType::Given => "it is given (a premise of the argument, not derived here)",
        JustificationType::PreviousResult => "it follows from the result of an earlier step",
        JustificationType::Contradiction => "it derives a contradiction",
        JustificationType::CaseExhaustion => "it closes a case analysis",
        JustificationType::Induction => "it is an induction step",
    }
}

/// 2026-12-26: what an assumption is made for, for the question that asks about it.
fn assumption_type_meaning(t: &AssumptionType) -> &'static str {
    match t {
        AssumptionType::Direct => "a direct argument: none of the other kinds",
        AssumptionType::Contradiction => "a proof by contradiction",
        AssumptionType::Case => "a case in a case analysis",
        AssumptionType::Induction => "an induction argument (its premise or hypothesis)",
        AssumptionType::Arbitrary => "an arbitrary element, to prove something of every element",
    }
}

/// 2026-12-26: what a proof technique means, for the question that asks about it.
fn technique_meaning(t: &ProofTechnique) -> String {
    match t {
        ProofTechnique::Contradiction => "contradiction (an assumption is made and shown to be impossible)".to_string(),
        ProofTechnique::Induction => "mathematical induction".to_string(),
        ProofTechnique::CaseAnalysis => "case analysis (the claim is shown separately in cases)".to_string(),
        ProofTechnique::Direct => "direct deduction from the premises to the conclusion".to_string(),
        other => format!("{other:?}"),
    }
}

/// 2026-12-26 (master prompt 0.14, W1.3e) — what this analysis does now, and did not before:
/// - each step's variables, assumptions and discharges are read from the step's OWN text by this file's detectors (`extract_variable_introduction`,
///   `extract_assumption_introduction`, `extract_discharge_step_refs`): they were written on 2026-09-22 and never called, so every step came back with the three
///   lists empty, and the assumption judge, the completeness check and every scope but the global one could only see what a caller typed in;
/// - `verify` runs `verify_step` on each step, with the steps before it as its context (it was an error: "this pipeline has no proof verifier");
/// - `check_completeness` runs the completeness check (the flag was read and dropped);
/// - the scope tree is built from what the steps state (`build_scope_tree`; it was None);
/// - with `judge`, each claim a rule derived is put to the strength-N yes/no with its context, and every verdict is kept (`claim_judgements`): the justification
///   and the type of each step, the technique, the statement proved, each variable a step introduces and its stated type, each assumption a step states and its
///   kind, whether the final step establishes the goal. The claim stays as the rule read it whatever the verdict;
/// - with `judge`, the steps that cite nothing by number are asked for an implicit reference or a named result (`resolve_implicit_step_references`, which had
///   no caller), and each proposal is judged before it is taken;
/// - what was not judged, not asked for or not obtained is said (`not_obtained`), never left as an empty list that reads as "none found".
async fn analyze_proof(
    proof: &str,
    _format: MathFormat,
    verify: bool,
    check_completeness: bool,
    judge: bool,
    goal: Option<&str>,
) -> Result<ProofAnalysis, String> {
    // Line-based step analysis with real per-step reference detection (no formal proof parser).

    // Split proof into steps (simplified)
    let lines: Vec<&str> = proof.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let mut steps = Vec::new();
    let mut axioms_used: Vec<Axiom> = Vec::new(); // typed (2026-12-30): the first `.iter().any(|a| &a.name == …)` below needs the element type before the first push
    let mut theorems_used: Vec<TheoremReference> = Vec::new();
    let mut definitions_used: Vec<Definition> = Vec::new();
    let mut gaps = Vec::new();
    // (2026-12-26) what this analysis could not obtain, said with the result; and the proposal calls it made
    let mut not_obtained: serde_json::Value = serde_json::json!({});
    let mut proposal_calls: Vec<serde_json::Value> = Vec::new();
    // (2026-12-26) per step: what its type rests on, and the earlier steps whose assumptions its text says it discharges
    let mut step_evidence: Vec<String> = Vec::new();
    let mut discharge_refs: Vec<(usize, Vec<usize>)> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        // Real per-step reference detection (fixes the fabricated-dependency
        // bug from the 2026-09-22 graph audit): only steps whose own text
        // actually cites an earlier step/equation/result get a dependency —
        // no default to "always the previous step".
        let real_refs = extract_step_references(line, i + 1);
        // (2026-12-26) what the step's own text states: a variable it introduces, an assumption it makes, the earlier steps whose assumptions it says it discharges.
        // Each is the rule's reading, kept with what it rests on, and (with the judge) put to the judge below.
        let introduced = extract_variable_introduction(line).into_iter().collect::<Vec<_>>();
        let assumption = extract_assumption_introduction(line).map(|(clause, assumption_type)| Assumption {
            // the detector returns at most one assumption per step, so the step's number names it
            assumption_id: i + 1,
            statement: clause,
            scope_start: i + 1,
            // closed below at the first later step that says it discharges this step's assumption; open to the end of the proof when none does
            scope_end: None,
            assumption_type,
        });
        // a step that states an assumption is not read as closing one, whatever its words ("for the sake of a contradiction")
        let lower_line = line.to_lowercase();
        let closes_a_supposition = states_a_closed_supposition(&lower_line) && assumption.is_none();
        let cited_for_discharge = if closes_a_supposition { extract_discharge_step_refs(line, i + 1) } else { Vec::new() };
        if closes_a_supposition { discharge_refs.push((i + 1, cited_for_discharge)); }
        let speaks_of_contradiction = lower_line.contains("contradict");
        let first = i == 0;
        let last = i + 1 == lines.len();
        let (justification_type, evidence) = if let Some(Assumption { statement: clause, .. }) = &assumption {
            (JustificationType::Hypothesis, format!("the step's own text states an assumption: \"{clause}\""))
        } else if closes_a_supposition && speaks_of_contradiction {
            (JustificationType::Contradiction, "the step's own text states a contradiction (it closes the supposition in force)".to_string())
        } else if first {
            (JustificationType::Given, "it is the first step of the proof".to_string())
        } else if !real_refs.is_empty() {
            // where the step's own text cites a step, it rests on that step's result (no citation in the text gives no reference — see extract_step_references)
            (JustificationType::PreviousResult, format!("its own text cites step(s) {}", real_refs.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")))
        } else {
            // it names no step and states no assumption: the reading is that it follows by a logical rule, and with the judge it is asked as such
            (JustificationType::LogicalRule, "it is not the first step, cites no step by number and states no assumption; no rule here reads a named axiom, theorem or definition".to_string())
        };
        let (step_type, step_basis) = if let Some(Assumption { assumption_type: kind, .. }) = &assumption {
            (match kind { AssumptionType::Case => StepType::CaseIntro, AssumptionType::Induction => StepType::InductionHypothesis, AssumptionType::Contradiction | AssumptionType::Direct | AssumptionType::Arbitrary => StepType::Assumption },
                format!("its own text states an assumption, read as {kind:?} from its wording"))
        } else if closes_a_supposition && speaks_of_contradiction {
            (StepType::Contradiction, "the step's own text states a contradiction (it closes the supposition in force)".to_string())
        } else if first {
            (StepType::Given, "it is the first step of the proof".to_string())
        } else if last {
            (StepType::Conclusion, "it is the last step of the proof".to_string())
        } else {
            (StepType::Deduction, "it is neither the first nor the last step, and its own text states no assumption".to_string())
        };
        step_evidence.push(step_basis);
        let step = ProofStep {
            step_number: i + 1,
            statement: line.to_string(),
            justification: Justification {
                justification_type,
                rule_name: None,
                explanation: None,
                referenced_steps: real_refs.clone(),
                evidence: Some(evidence),
                judged: None,
            },
            dependencies: real_refs,
            introduced_variables: introduced,
            assumptions: assumption.into_iter().collect(),
            discharged_assumptions: vec![],
            step_type,
        };
        steps.push(step);
    }

    // (2026-12-26) a step that states an assumption is not read as closing one. A step with closing words discharges the assumption of a step it names; when it
    // names none, or the step it names states no assumption, it closes every assumption still in force at it (a contradiction ends the supposition it was made
    // under). With none in force nothing is closed, and the words are kept as a note: nothing is invented to fill them.
    let mut discharge_notes: Vec<String> = Vec::new();
    // record that step `step_number` discharges assumption `id`, and close the assumption's stated range there (at the FIRST step that discharges it)
    let discharge = |steps: &mut Vec<ProofStep>, step_number: usize, id: usize| {
        if let Some(step) = steps.iter_mut().find(|s| s.step_number == step_number) {
            if !step.discharged_assumptions.contains(&id) { step.discharged_assumptions.push(id); }
        }
        for s in steps.iter_mut() {
            for a in s.assumptions.iter_mut() {
                if a.assumption_id == id && a.scope_end.map_or(true, |end| step_number < end) { a.scope_end = Some(step_number); }
            }
        }
    };
    for (step_number, refs) in &discharge_refs {
        // the assumptions in force at this step: stated before it, and not closed before it
        let mut in_force: Vec<usize> = Vec::new();
        if let Some(at) = steps.iter().position(|s| s.step_number == *step_number) {
            for earlier in &steps[..at] {
                for a in &earlier.assumptions { if !in_force.contains(&a.assumption_id) { in_force.push(a.assumption_id); } }
                for gone in &earlier.discharged_assumptions { in_force.retain(|id| id != gone); }
            }
        }
        let (mut named, mut named_none) = (0usize, 0usize);
        for cited in refs {
            match steps.iter().find(|s| s.step_number == *cited).and_then(|s| s.assumptions.first()).map(|a| a.assumption_id) {
                Some(id) => { discharge(&mut steps, *step_number, id); named += 1; }
                None => named_none += 1,
            }
        }
        if !refs.is_empty() && named_none == 0 { continue; }
        // no step named, or a named step that states no assumption: the step closes the supposition in force
        if in_force.is_empty() {
            discharge_notes.push(if refs.is_empty() {
                format!("step {step_number} speaks of closing a supposition, and no assumption is in force at it")
            } else {
                format!("step {step_number} speaks of closing a supposition and cites step(s) that state no assumption, and no assumption is in force at it")
            });
            continue;
        }
        for id in in_force { discharge(&mut steps, *step_number, id); }
        if named_none > 0 {
            discharge_notes.push(format!("step {step_number} cites {} step that states no assumption; the assumptions in force at it are taken as closed instead", named_none));
        }
    }

    // Determine proof technique from the proof's own words. A technique no word of the text names is Unknown (2026-12-26: `Direct` was returned for every
    // proof without a keyword, a reading nothing in the text supported). "contradiction" and "induction" are read in any case, as a sentence may begin with them.
    let lower_proof = proof.to_lowercase();
    let (proof_technique, technique_evidence) = if lower_proof.contains("contradiction") || lower_proof.contains("suppose not") {
        (ProofTechnique::Contradiction, "the text speaks of a contradiction, or says 'suppose not'")
    } else if lower_proof.contains("induction") || lower_proof.contains("base case") {
        (ProofTechnique::Induction, "the text speaks of induction, or of a base case")
    } else if proof.contains("case 1") || proof.contains("Case ") {
        (ProofTechnique::CaseAnalysis, "the text has 'case 1', or 'Case '")
    } else {
        (ProofTechnique::Unknown, "no word of the text names a technique")
    };

    // The statement the proof sets out to prove (2026-12-26: it was the last line for every proof): the line that states it — one beginning with a theorem,
    // proposition, lemma, corollary, claim, or "prove / show that"; when no line does, the last line, by its position. Either reading is put to the judge as such.
    let stated = lines.iter().enumerate().find(|(_, l)| STATEMENT_OPENERS.iter().any(|word| l.to_lowercase().starts_with(word)));
    let (statement, statement_evidence) = match stated {
        Some((_, line)) => (line.to_string(), "a line of the text states what is to be proved (it begins with a theorem, proposition, lemma, corollary, claim, or 'prove / show that')".to_string()),
        None => (lines.last().map(|s| s.to_string()).unwrap_or_default(), "no line of the text states what is to be proved; the last line is taken, by its position".to_string()),
    };

    // EDIT #313: there is NO proof verifier in this pipeline (`gaps` is never filled, `check_completeness` is never read, `verify_step`
    // is not wired). The old `is_valid = verify && gaps.is_empty()` therefore returned VALID for any text analysed with `verify: true`,
    // with a literal 0.90/0.60 "confidence". Now: asking for verification is an honest failure; without it `is_valid` is false and means
    // "NOT verified" (not "invalid"), and `confidence` is 0.0 = not computed (same convention as the keyword-heuristic parse above).
    // (2026-12-26) The refusal that stood here is withdrawn: `verify` runs `verify_step` on each step and `check_completeness` runs the completeness check
    // (see the function's doc). `is_valid` is true only when every step was verified and none is invalid or uncertain.

    // (2026-12-26) EACH CLAIM A RULE DERIVED, with its context: put to the judge in one call when `judge` is asked, else counted as not judged. `step` is 0
    // for a claim about the whole proof; `subject` names what the claim is about inside the step.
    struct Claim { site: &'static str, claim: &'static str, step: usize, subject: String, nominated_by: String, question: String }
    let mut claims: Vec<Claim> = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let context = step_context(&steps, at);
        claims.push(Claim { site: "math:step_type", claim: "step_type", step: step.step_number, subject: format!("{:?}", step.step_type), nominated_by: step_evidence[at].clone(), question: step_type_question(&context, step.step_number, &step.step_type, &step_evidence[at]) });
        claims.push(Claim { site: "math:justification", claim: "justification", step: step.step_number, subject: step.justification.justification_type.to_string(), nominated_by: step.justification.evidence.clone().unwrap_or_default(),
            question: justification_question(&context, step.step_number, &step.justification.justification_type, &step.justification.evidence.clone().unwrap_or_default()) });
        for var in &step.introduced_variables {
            claims.push(Claim { site: "math:variable_introduced", claim: "variable_introduced", step: step.step_number, subject: var.name.clone(), nominated_by: "the step's text says \"let <name> be\"".to_string(),
                question: format!("{context}\n\nDoes step {} introduce (fix, choose or define) the variable {}?", step.step_number, var.name) });
            if not_stated::is_stated(&var.var_type) {
                claims.push(Claim { site: "math:variable_type", claim: "variable_type", step: step.step_number, subject: var.name.clone(), nominated_by: "the step's text states the set the variable ranges over, or calls it a kind of number".to_string(),
                    question: format!("{context}\n\nThe type of the variable {} is read as {:?}. Is {} a {} here?", var.name, var.var_type, var.name, variable_type_meaning(&var.var_type)) });
            }
        }
        for assumption in &step.assumptions {
            claims.push(Claim { site: "math:assumption_stated", claim: "assumption_stated", step: step.step_number, subject: assumption.statement.clone(), nominated_by: "the step's text says \"assume\" or \"suppose\"".to_string(),
                question: format!("{context}\n\nDoes step {} state an ASSUMPTION for the sake of the argument (something supposed, to be discharged later, and not asserted as proven), namely: {}?", step.step_number, assumption.statement) });
            claims.push(Claim { site: "math:assumption_type", claim: "assumption_type", step: step.step_number, subject: format!("{:?}", assumption.assumption_type), nominated_by: "the step's wording (contradiction, case, induction)".to_string(),
                question: format!("{context}\n\nStep {} states the assumption: {}\nIt is read as made for a {:?}. Is that what it is made for ({})?", step.step_number, assumption.statement, assumption.assumption_type, assumption_type_meaning(&assumption.assumption_type)) });
        }
    }
    if !matches!(proof_technique, ProofTechnique::Unknown) {
        claims.push(Claim { site: "math:proof_technique", claim: "proof_technique", step: 0, subject: format!("{proof_technique:?}"), nominated_by: technique_evidence.to_string(),
            question: format!("The text of a proof:\n{proof}\n\nIts technique is read as {proof_technique:?}, because {technique_evidence}. Is this proof a proof by {}?", technique_meaning(&proof_technique)) });
    }
    claims.push(Claim { site: "math:statement_proved", claim: "statement_proved", step: 0, subject: statement.clone(), nominated_by: statement_evidence.clone(),
        question: format!("The text of a proof:\n{proof}\n\nIs the statement this proof sets out to prove the following one?\n{}", statement) });

    // (2026-12-26) with the judge: the steps after the first that cite no step by number are asked, in one call, whether each implicitly refers to an earlier step or
    // names a result. Each proposal is one more claim, judged with the rest before anything is taken.
    let mut proposals_unusable: Vec<String> = Vec::new();
    if judge {
        let unresolved: Vec<(usize, String)> = steps.iter().filter(|s| s.step_number > 1 && s.dependencies.is_empty()).map(|s| (s.step_number, s.statement.clone())).collect();
        if unresolved.is_empty() {
            proposal_calls.push(serde_json::json!({ "site": "math:resolve_implicit_step_references", "status": "not called", "why": "every step after the first cites an earlier step by number" }));
        } else {
            match resolve_implicit_step_references(&SubprocessExecutor, &unresolved).await {
                Ok(rows) => {
                    proposal_calls.push(serde_json::json!({ "site": "math:resolve_implicit_step_references", "status": "a readable reply", "steps_asked_about": unresolved.len(), "steps_answered_about": rows.len(),
                        "proposed_references": rows.iter().map(|row| row.1.len()).sum::<usize>(), "proposed_results": rows.iter().map(|row| row.2.len()).sum::<usize>() }));
                    for (step_number, cited_steps, cited) in &rows {
                        let Some(at) = steps.iter().position(|s| s.step_number == *step_number) else {
                            proposals_unusable.push(format!("the reply names step {step_number}, which this proof does not have"));
                            continue;
                        };
                        for cited_step in cited_steps {
                            if *cited_step < 1 || *cited_step >= *step_number {
                                proposals_unusable.push(format!("a proposed reference from step {step_number} to step {cited_step}, which is not an earlier step of this proof"));
                                continue;
                            }
                            claims.push(Claim { site: "math:implicit_step_reference", claim: "implicit_step_reference", step: *step_number, subject: cited_step.to_string(),
                                nominated_by: "a model read the step as referring to that earlier step, though its text cites no number".to_string(),
                                question: format!("Step {step_number} of a proof states: {}\nAn earlier step, step {cited_step}, states: {}\nDoes step {step_number} refer to (use the result of) step {cited_step}, though its text names no step number?", steps[at].statement, steps[*cited_step - 1].statement) });
                        }
                        for (name, kind) in cited {
                            claims.push(Claim { site: "math:cited_result", claim: "cited_result", step: *step_number, subject: format!("{kind}:{name}"),
                                nominated_by: "a model read the step as naming that result".to_string(),
                                question: format!("Step {step_number} of a proof states: {}\nDoes this step apply or invoke the {kind} named \"{name}\"?", steps[at].statement) });
                        }
                    }
                }
                Err(why) => proposal_calls.push(serde_json::json!({ "site": "math:resolve_implicit_step_references", "status": "no readable reply", "steps_asked_about": unresolved.len(), "why": why })),
            }
        }
    }

    let mut claim_judgements: Vec<serde_json::Value> = Vec::new();
    let mut claims_not_judged: Option<serde_json::Value> = None;
    // (step, claim, subject) → the verdict, for what the verdicts change below
    let mut verdicts: HashMap<(usize, &'static str, String), bool> = HashMap::new();
    if judge && !claims.is_empty() {
        let asks: Vec<judge::Nomination> = claims.iter().enumerate().map(|(i, c)| judge::Nomination { id: i as u64, site: c.site, nominated_by: c.nominated_by.clone(), question: c.question.clone() }).collect();
        let obtained = judge::judge_nominations(&asks, |site: &str, p: String| ask_math_at(site, p)).await;
        let without = claims.len() - obtained.len();
        for (i, mut record, yes) in obtained {
            let Some(c) = claims.get(i as usize) else { continue };
            record["claim"] = serde_json::Value::from(c.claim);
            record["step"] = serde_json::Value::from(c.step);
            record["subject"] = serde_json::Value::from(c.subject.clone());
            verdicts.insert((c.step, c.claim, c.subject.clone()), yes);
            claim_judgements.push(record);
        }
        if without > 0 {
            not_obtained["claims_without_a_verdict"] = serde_json::json!({ "count": without, "why": "the judgement task did not finish for these; each is written to the review store, and the claim keeps the rule's reading" });
        }
    } else if !claims.is_empty() {
        let mut by_site: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for c in &claims { *by_site.entry(c.site).or_insert(0) += 1; }
        claims_not_judged = Some(serde_json::json!({ "by_site": by_site, "total": claims.len(), "why": JUDGE_NOT_ASKED }));
    }

    // (2026-12-26) WHAT THE VERDICTS CHANGE. A claim the rule read stays as it was read whatever the verdict (the verdict is on its record, and a justification
    // carries its `judged` mark); what a PROPOSAL named is taken only on a YES, and a refused proposal goes to the review store.
    let mut confirmed_references: Vec<(usize, usize)> = Vec::new();
    for ((step_number, claim, subject), yes) in &verdicts {
        if *claim == "implicit_step_reference" && *yes {
            if let Ok(cited) = subject.parse::<usize>() { confirmed_references.push((*step_number, cited)); }
        }
        if !*yes && matches!(*claim, "implicit_step_reference" | "cited_result") {
            if let Some(c) = claims.iter().find(|c| c.step == *step_number && c.claim == *claim && c.subject == *subject) {
                judge::record_unresolved(c.site, &format!("step {step_number}: {} {subject}", c.claim), &c.question);
            }
        }
    }
    for step in steps.iter_mut() {
        let cited: Vec<usize> = confirmed_references.iter().filter(|(from, _)| *from == step.step_number).map(|(_, to)| *to).collect();
        if !cited.is_empty() {
            for to in &cited {
                if !step.dependencies.contains(to) { step.dependencies.push(*to); }
                if !step.justification.referenced_steps.contains(to) { step.justification.referenced_steps.push(*to); }
            }
            step.justification.justification_type = JustificationType::PreviousResult;
            step.justification.evidence = Some(format!("its text names no step number; a model read it as referring to step(s) {}, and the judge confirmed each", cited.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")));
            step.justification.judged = Some(true);
        } else if let Some(yes) = verdicts.get(&(step.step_number, "justification", step.justification.justification_type.to_string())) {
            step.justification.judged = Some(*yes);
        }
    }
    let mut results_of_other_kind: Vec<String> = Vec::new();
    for ((step_number, claim, subject), yes) in &verdicts {
        if *claim != "cited_result" || !*yes { continue; }
        let Some((kind, name)) = subject.split_once(':') else { continue };
        let named = format!("named in step {step_number} of this proof (read by a model, confirmed by the judge)");
        match kind {
            "axiom" => { if !axioms_used.iter().any(|a| &a.name == name) { axioms_used.push(Axiom { name: name.to_string(), statement: format!("(its statement is not given in this proof; step {step_number} names it)"), system: None }); } }
            "definition" => { if !definitions_used.iter().any(|d| &d.name == name) { definitions_used.push(Definition { name: name.to_string(), symbol: String::new(), meaning: format!("(its meaning is not given in this proof; step {step_number} names it)") }); } }
            "theorem" | "lemma" | "corollary" | "proposition" => { if !theorems_used.iter().any(|t| &t.name == name) { theorems_used.push(TheoremReference { name: name.to_string(), statement: None, source: Some(named) }); } }
            other => results_of_other_kind.push(format!("step {step_number}: {other} \"{name}\"")),
        }
    }

    // Build dependencies from real per-step citations only (was: an unconditional i-1 chain regardless of content — see extract_step_references).
    let dependencies: Vec<StepDependency> = steps.iter()
        .flat_map(|s| s.dependencies.iter().map(move |&dep| StepDependency {
            from_step: dep,
            to_step: s.step_number,
            dependency_type: DependencyType::Uses,
        }))
        .collect();

    // (2026-12-26) the scope tree from what the steps state (it was None for every proof, though `build_scope_tree` reads these lists)
    let scope_tree = Some(build_scope_tree(&steps, true).await?);

    // (2026-12-26) each step verified with the steps before it as its context: what the earlier steps state and discharge is what is active at this step
    let mut step_verifications: Vec<StepVerification> = Vec::new();
    if verify {
        for (at, step) in steps.iter().enumerate() {
            let mut active_assumptions: Vec<Assumption> = Vec::new();
            for earlier in &steps[..at] {
                for assumption in &earlier.assumptions {
                    if !active_assumptions.iter().any(|a| a.assumption_id == assumption.assumption_id) { active_assumptions.push(assumption.clone()); }
                }
                for discharged in &earlier.discharged_assumptions { active_assumptions.retain(|a| a.assumption_id != *discharged); }
            }
            let context = ProofContext { previous_steps: steps[..at].to_vec(), available_axioms: axioms_used.clone(), available_theorems: theorems_used.clone(), available_definitions: definitions_used.clone(), current_scope: None, active_assumptions };
            step_verifications.push(StepVerification { step_number: step.step_number, result: verify_step(step, &context, None, judge).await? });
        }
    }
    // true only when every step was verified and none is invalid or uncertain; false when verification was not asked for (it then means "not verified", which
    // `not_obtained` says) or when a step has an error or an assumption unresolved
    let is_valid = verify && step_verifications.iter().all(|v| matches!(&v.result.status, ValidationStatus::Valid));

    // (2026-12-26) the completeness check, against the goal the caller gave, else the line of the text that states what is to be proved; with neither, whether the
    // final step reaches the goal is not measured (the check says so)
    let goal_used = goal.map(|g| g.trim()).filter(|g| !g.is_empty()).map(str::to_string).or_else(|| stated.map(|(_, line)| line.to_string())).unwrap_or_default();
    let mut completeness: Option<CompletenessResult> = None;
    if check_completeness {
        completeness = Some(crate::check_completeness(&steps, &goal_used, judge).await?); // by path: the parameter of the same name (a bool) shadows the function
    }

    // (2026-12-26) the gaps this analysis can see: each verification error at its step, and (when the completeness check ran) each assumption left undischarged
    for v in &step_verifications {
        for error in &v.result.errors {
            gaps.push(ProofGap { step_number: error.location.unwrap_or(v.step_number), description: format!("{}: {}", error.error_type, error.message), severity: GapSeverity::Major, suggested_fix: error.suggestion.clone() });
        }
    }
    if let Some(found) = &completeness {
        for assumption in &found.undischarged_assumptions {
            gaps.push(ProofGap { step_number: assumption.scope_start, description: format!("Assumption {} (\"{}\") is never discharged", assumption.assumption_id, assumption.statement), severity: GapSeverity::Moderate,
                suggested_fix: Some("discharge the assumption (close the case, end the induction, or derive the contradiction)".to_string()) });
        }
    }

    // (2026-12-26) what was not obtained, said with the result
    if let Some(counted) = claims_not_judged { not_obtained["claims_not_judged"] = counted; }
    if !verify { not_obtained["verification"] = serde_json::json!("not asked for (verify was false): no step was verified, and no gap was looked for among the steps"); }
    if !check_completeness { not_obtained["completeness"] = serde_json::json!("not asked for (check_completeness was false)"); }
    if !gaps.is_empty() {
        not_obtained["gaps"] = serde_json::json!("each gap is a verification error at its step, or an assumption the completeness check found undischarged; its severity is by the kind of finding (a step that cites a step that does not exist, or uses an assumption outside its stated range: Major; an assumption never discharged: Moderate) and was not put to the judge");
    }
    let results_basis = if !judge {
        "not looked for: the judge was not asked, and no step is read for a named axiom, theorem or definition without it".to_string()
    } else if axioms_used.is_empty() && theorems_used.is_empty() && definitions_used.is_empty() {
        if proposal_calls.iter().any(|p| p["status"] == "no readable reply") { "not obtained: the call that reads a step for a named result gave no readable reply (see proposal_calls)".to_string() }
        else { "none was confirmed: no step's reading produced a named axiom, theorem or definition that the judge confirmed".to_string() }
    } else {
        "each entry was read from a step's text by a model and confirmed by the judge (math:cited_result); a statement, meaning or source the proof does not give is said to be not given".to_string()
    };
    for key in ["axioms_used", "theorems_used", "definitions_used"] { not_obtained[key] = serde_json::Value::from(results_basis.clone()); }
    not_obtained["statement_basis"] = serde_json::Value::from(statement_evidence.clone());
    not_obtained["proof_technique_basis"] = serde_json::json!({ "technique": format!("{proof_technique:?}"), "rests_on": technique_evidence });
    not_obtained["title"] = serde_json::json!("not read: this analysis takes no title from the text");
    not_obtained["judged_at_the_graph_build"] = serde_json::json!("three readings of the steps are judged where the graph draws them, not here: that a step uses a step it cites by number (math:uses_cited_step), that it discharges an assumption (math:discharges), that it uses a variable its text names (math:uses_variable)");
    if !discharge_notes.is_empty() { not_obtained["discharge_references_to_no_assumption"] = serde_json::json!(discharge_notes); }
    if !proposals_unusable.is_empty() { not_obtained["proposals_not_taken"] = serde_json::json!(proposals_unusable); }
    if !results_of_other_kind.is_empty() { not_obtained["cited_results_of_a_kind_this_result_has_no_list_for"] = serde_json::json!(results_of_other_kind); }
    if !proposal_calls.is_empty() { not_obtained["proposal_calls"] = serde_json::json!(proposal_calls); }
    let not_obtained = if not_obtained.as_object().map_or(false, |o| !o.is_empty()) { Some(not_obtained) } else { None };

    // P4 extended to proofs: parse_result is always None here, so the
    // existing P4 supplement in derive_math_keywords never fired for proof
    // analysis. Combined step text gives derive_math_keywords real prose
    // terms for proof-heavy content the same way it already does for bare
    // expression parses.
    let combined_step_text = steps.iter()
        .map(|s| s.statement.as_str())
        .collect::<Vec<_>>()
        .join(". ");
    let content_keywords = extract_content_keywords(&combined_step_text);

    Ok(ProofAnalysis {
        title: None,
        statement,
        steps,
        axioms_used,
        theorems_used,
        definitions_used,
        is_valid,
        gaps,
        proof_technique,
        scope_tree,
        dependencies,
        content_keywords,
        step_verifications,
        completeness,
        claim_judgements,
        not_obtained,
    })
}

/// 2026-12-26: what a verification by `verify_step` is, said on every result.
const VERIFY_SCOPE: &str = "structural checks only: that each step this one cites exists before it, that an assumption's stated range covers this step, that an assumption it discharges is active, and, when the judge was asked, whether each assumption is properly introduced; not a formal logical verification of the step";

/// 2026-12-26 (master prompt 0.14, W1.3e): `judge_on` says whether the assumption-introduction site is put to the judge (it was asked on every call). Every verdict
/// record is kept on the result (`VerificationResult.judgements`); it was written to the judgement samples and dropped. What was not asked is counted.
async fn verify_step(
    step: &ProofStep,
    context: &ProofContext,
    _allowed_rules: Option<&[String]>,
    judge_on: bool,
) -> Result<VerificationResult, String> {
    // Structural checks only (dependency existence, scope); NOT a formal logical verification.

    let mut details = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut applied_rules = Vec::new();
    let mut judgements: Vec<serde_json::Value> = Vec::new();
    let mut not_judged = 0usize;

    // Check that dependencies exist
    for dep in &step.dependencies {
        if context.previous_steps.iter().any(|s| s.step_number == *dep) {
            details.push(ValidationDetail {
                aspect: format!("Dependency on step {}", dep),
                status: ValidationStatus::Valid,
                message: "Referenced step exists".to_string(),
            });
        } else {
            errors.push(ValidationError {
                error_type: "MissingDependency".to_string(),
                message: format!("Step {} references non-existent step {}", step.step_number, dep),
                location: Some(step.step_number),
                suggestion: Some("Ensure all referenced steps are defined before use".to_string()),
            });
        }
    }

    // Check assumptions (2026-12-13; was "Valid" for every one). Whether its stated range covers this step is a measurement; whether it
    // is properly introduced is a judgement: call site `math:assumption_introduction`, strength-N yes/no. Not confirmed = Uncertain (a
    // "no" and a call that failed are not told apart by the vote, so neither is reported as Invalid).
    let executor = SubprocessExecutor;
    for assumption in &step.assumptions {
        let aspect = format!("Assumption {}", assumption.assumption_id);
        if assumption.scope_start > step.step_number || assumption.scope_end.map(|end| end < step.step_number).unwrap_or(false) {
            let message = format!("its stated range (steps {} to {}) does not cover step {}", assumption.scope_start, assumption.scope_end.map(|e| e.to_string()).unwrap_or_else(|| "the end".into()), step.step_number);
            errors.push(ValidationError {
                error_type: "AssumptionOutOfScope".to_string(),
                message: format!("{aspect}: {message}"),
                location: Some(step.step_number),
                suggestion: None,
            });
            details.push(ValidationDetail { aspect, status: ValidationStatus::Invalid, message });
            continue;
        }
        let before = context.previous_steps.iter().map(|s| format!("{}. {}", s.step_number, s.statement)).collect::<Vec<_>>().join("\n");
        let q = format!("Earlier proof steps:\n{}\n\nStep {} states: {}\nIt relies on the assumption: {}\n\nQUESTION: is this assumption properly introduced here (as a hypothesis, a case, an induction premise or a supposition to be discharged), and not asserted as something already proven?",
            if before.is_empty() { "(none)".to_string() } else { before }, step.step_number, step.statement, assumption.statement);
        if !judge_on {
            not_judged += 1;
            details.push(ValidationDetail { aspect, status: ValidationStatus::Uncertain, message: "not judged: this call did not ask for the judge, so whether the assumption is properly introduced was not put to it (its stated range covers this step)".to_string() });
            continue;
        }
        let ex = &executor;
        let yes = judge::confirm(move |p: String| async move {
            let input = serde_json::json!({ "call_site": "math:assumption_introduction", "prompt": p, "max_tokens": 20, "temperature": 0.0 });
            ex.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
        }, &q, true).await;
        let mut record = judge::verdict_record("math:assumption_introduction", "the step states the assumption", &q, yes);
        record["step"] = serde_json::Value::from(step.step_number);
        record["assumption"] = serde_json::Value::from(assumption.assumption_id);
        judgements.push(record);
        details.push(ValidationDetail {
            aspect,
            status: if yes { ValidationStatus::Valid } else { ValidationStatus::Uncertain },
            message: if yes { "confirmed properly introduced".to_string() } else { "not confirmed as properly introduced".to_string() },
        });
    }

    // Check discharged assumptions
    for discharged in &step.discharged_assumptions {
        if context.active_assumptions.iter().any(|a| a.assumption_id == *discharged) {
            details.push(ValidationDetail {
                aspect: format!("Discharge assumption {}", discharged),
                status: ValidationStatus::Valid,
                message: "Assumption properly discharged".to_string(),
            });
        } else {
            warnings.push(format!("Assumption {} not found in active assumptions", discharged));
        }
    }

    applied_rules.push(step.justification.justification_type.clone().to_string());

    let is_valid = errors.is_empty();
    // (2026-12-26) the state of the step as a whole: an error is Invalid; no error but an assumption not confirmed, or not judged, is Uncertain; else Valid
    let status = if !errors.is_empty() {
        ValidationStatus::Invalid
    } else if details.iter().any(|d| matches!(&d.status, ValidationStatus::Invalid | ValidationStatus::Uncertain)) {
        ValidationStatus::Uncertain
    } else {
        ValidationStatus::Valid
    };
    let not_judged = (not_judged > 0).then(|| serde_json::json!({ "assumption_introduction": not_judged, "why": JUDGE_NOT_ASKED }));

    Ok(VerificationResult {
        is_valid,
        details,
        errors,
        warnings,
        applied_rules,
        judgements,
        not_judged,
        status,
        scope: VERIFY_SCOPE.to_string(),
    })
}

impl ToString for JustificationType {
    fn to_string(&self) -> String {
        match self {
            JustificationType::Axiom => "Axiom".to_string(),
            JustificationType::Theorem => "Theorem".to_string(),
            JustificationType::Definition => "Definition".to_string(),
            JustificationType::LogicalRule => "LogicalRule".to_string(),
            JustificationType::Algebraic => "Algebraic".to_string(),
            JustificationType::Substitution => "Substitution".to_string(),
            JustificationType::Hypothesis => "Hypothesis".to_string(),
            JustificationType::Given => "Given".to_string(),
            JustificationType::PreviousResult => "PreviousResult".to_string(),
            JustificationType::Contradiction => "Contradiction".to_string(),
            JustificationType::CaseExhaustion => "CaseExhaustion".to_string(),
            JustificationType::Induction => "Induction".to_string(),
        }
    }
}

async fn build_scope_tree(
    proof_steps: &[ProofStep],
    track_quantifiers: bool,
) -> Result<ScopeTree, String> {
    // 2026-12-06 (register: an ignored input and a dropped structure). `track_quantifiers` was never read, the assumption ranges and the
    // discharges the steps carry were left unused, and every variable was put in ONE global scope. The steps state their own structure,
    // so the tree is built from it:
    // - one scope per assumption stated in the proof, over the steps it holds for (`scope_start` to `scope_end`: open to the end of the
    //   proof when no end is stated, closed at the step that discharges it when one does), typed by the step that states it (a case
    //   introduction or a case analysis makes a CaseBlock, an induction step an InductionBlock, anything else a ProofBlock);
    // - nested by containment: a scope's parent is the narrowest stated range that holds it, or the global scope when none does;
    // - a variable goes to the scope it names when it names one of the tree's, else the innermost scope covering the step that
    //   introduces it, else the global scope; with `track_quantifiers` every quantified binding is a scope of its own at that step
    //   (ForAllIntro for a universal quantifier, ExistsElim for an existential one) holding that one variable;
    // - the assumptions active inside a scope are its own and every enclosing scope's.
    // Steps are numbered by their place in the list, from 1, as the global scope's range always was.
    let last_step = proof_steps.len().max(1);
    // (assumption id, first step, last step, scope type): one row per assumption id stated anywhere in the proof
    let mut stated: Vec<(usize, usize, usize, ScopeType)> = Vec::new();
    for (at, step) in proof_steps.iter().enumerate() {
        let here = at + 1;
        for discharged in &step.discharged_assumptions {
            // a discharge closes the range of the assumption it names, wherever that assumption was stated — never before it opens
            for row in stated.iter_mut() {
                if row.0 == *discharged && row.2 > here.max(row.1) {
                    row.2 = here.max(row.1);
                }
            }
        }
        for assumption in &step.assumptions {
            if stated.iter().any(|row| row.0 == assumption.assumption_id) {
                continue;
            }
            let start = assumption.scope_start.max(1);
            let end = assumption.scope_end.unwrap_or(last_step).max(start);
            let scope_type = match &step.step_type {
                StepType::CaseIntro | StepType::CaseAnalysis => ScopeType::CaseBlock,
                StepType::InductionBase
                | StepType::InductionHypothesis
                | StepType::InductionStep => ScopeType::InductionBlock,
                _ => ScopeType::ProofBlock,
            };
            stated.push((assumption.assumption_id, start, end, scope_type));
        }
    }

    let mut scopes: HashMap<String, Scope> = HashMap::new();
    scopes.insert(
        "global".to_string(),
        Scope {
            scope_id: "global".to_string(),
            parent: None,
            children: vec![],
            step_range: (1, last_step),
            variables: vec![],
            active_assumptions: vec![],
            scope_type: ScopeType::Global,
        },
    );
    let mut variables_by_scope: HashMap<String, Vec<String>> = HashMap::new();
    variables_by_scope.insert("global".to_string(), vec![]);

    // the narrowest ranges first, so the first placed scope that holds a new one is its parent
    stated.sort_by_key(|row| (row.2.saturating_sub(row.1), row.1));
    // (scope id, first step, last step) of every scope placed so far, the narrowest first
    let mut placed: Vec<(String, usize, usize)> = Vec::new();
    for row in &stated {
        let sid = format!("assumption-{}", row.0);
        let parent = placed
            .iter()
            .find(|p| p.1 <= row.1 && row.2 <= p.2)
            .map(|p| p.0.clone())
            .unwrap_or_else(|| "global".to_string());
        placed.push((sid.clone(), row.1, row.2));
        if let Some(p) = scopes.get_mut(&parent) {
            p.children.push(sid.clone());
        }
        scopes.insert(
            sid,
            Scope {
                scope_id: format!("assumption-{}", row.0),
                parent: Some(parent),
                children: vec![],
                step_range: (row.1, row.2),
                variables: vec![],
                active_assumptions: vec![row.0],
                scope_type: row.3.clone(),
            },
        );
    }

    // the assumptions active inside a scope: its own, then those of each enclosing scope, the nearest first
    let own: HashMap<String, usize> = placed
        .iter()
        .map(|p| {
            let id = scopes
                .get(&p.0)
                .and_then(|s| s.active_assumptions.first().copied())
                .unwrap_or(0);
            (p.0.clone(), id)
        })
        .collect();
    for sid in placed.iter().map(|p| p.0.clone()) {
        let mut inherited: Vec<usize> = Vec::new();
        let mut cur = scopes.get(&sid).and_then(|s| s.parent.clone());
        while let Some(p) = cur {
            match scopes.get(&p) {
                Some(s) => {
                    if let Some(id) = own.get(&p) {
                        inherited.push(*id);
                    }
                    cur = s.parent.clone();
                }
                None => break,
            }
        }
        if let Some(s) = scopes.get_mut(&sid) {
            s.active_assumptions.extend(inherited);
        }
    }

    // the innermost placed scope covering a step, when one does
    let covering = |at: usize| -> Option<String> {
        placed
            .iter()
            .filter(|p| p.1 <= at && at <= p.2)
            .min_by_key(|p| p.2.saturating_sub(p.1))
            .map(|p| p.0.clone())
    };
    for (at, step) in proof_steps.iter().enumerate() {
        let here = at + 1;
        for var in &step.introduced_variables {
            // the scope the variable names itself when it names one of the tree's, else the innermost scope covering this step
            let home = var
                .scope
                .as_ref()
                .filter(|s| scopes.contains_key(s.as_str()))
                .cloned()
                .or_else(|| covering(here))
                .unwrap_or_else(|| "global".to_string());
            if track_quantifiers {
                if let Some(quantifier) = &var.quantifier {
                    let bsid = format!("binding-step{here}-{}", var.name);
                    let scope_type = if matches!(quantifier, Quantifier::ForAll) {
                        ScopeType::ForAllIntro
                    } else {
                        ScopeType::ExistsElim
                    };
                    let active = scopes
                        .get(&home)
                        .map(|s| s.active_assumptions.clone())
                        .unwrap_or_default();
                    if let Some(p) = scopes.get_mut(&home) {
                        p.children.push(bsid.clone());
                    }
                    scopes.insert(
                        bsid.clone(),
                        Scope {
                            scope_id: bsid.clone(),
                            parent: Some(home.clone()),
                            children: vec![],
                            step_range: (here, here),
                            variables: vec![var.clone()],
                            active_assumptions: active,
                            scope_type,
                        },
                    );
                    variables_by_scope
                        .entry(bsid)
                        .or_default()
                        .push(var.name.clone());
                    continue;
                }
            }
            if let Some(scope) = scopes.get_mut(&home) {
                if !scope.variables.iter().any(|v| v.name == var.name) {
                    scope.variables.push(var.clone());
                }
            }
            let names = variables_by_scope.entry(home.clone()).or_default();
            if !names.contains(&var.name) {
                names.push(var.name.clone());
            }
        }
    }

    let root = scopes
        .get("global")
        .cloned()
        .ok_or_else(|| "the global scope is missing".to_string())?;
    Ok(ScopeTree {
        root,
        scopes,
        variables_by_scope,
    })
}

async fn evaluate_expression(
    expression: &str,
    variables: &HashMap<String, MathValue>,
    _precision: Option<u32>,
) -> Result<EvaluationResult, String> {
    // Real evaluation of plain arithmetic (mexpr). Unparseable or unbound input is an ERROR, not 0.0.
    let ex = mexpr::parse(expression).map_err(|e| format!("cannot evaluate '{}': {}", expression, e))?;
    let lookup = |name: &str| -> Option<f64> {
        match variables.get(name)? {
            MathValue::Integer(i) => Some(*i as f64),
            MathValue::Real(r) => Some(*r),
            MathValue::Rational(n, d) if *d != 0 => Some(*n as f64 / *d as f64),
            _ => None,
        }
    };
    let value = mexpr::eval(&ex, &lookup).map_err(|e| format!("cannot evaluate '{}': {}", expression, e))?;
    let mut tr = Vec::new();
    mexpr::trace(&ex, &lookup, &mut tr, 40);
    let intermediate_steps: Vec<EvaluationStep> = tr.into_iter().map(|(text, v)| EvaluationStep { expression: text, value: MathValue::Real(v), rule_applied: "evaluate subexpression".to_string() }).collect();
    let exact = mexpr::exact_integer(&ex) && value.fract() == 0.0 && value.abs() < 9.0e15;
    Ok(EvaluationResult {
        value: if exact { MathValue::Integer(value as i64) } else { MathValue::Real(value) },
        exact,
        precision: if exact { None } else { Some(15) },
        intermediate_steps,
    })
}

async fn simplify_expression(
    expression: &str,
    _rules: &[SimplificationRule],
) -> Result<SimplificationResult, String> {
    // Real rewriting (constant folding + identities) for plain arithmetic; custom `rules` are not applied.
    let ex = mexpr::parse(expression).map_err(|e| format!("cannot simplify '{}': {}", expression, e))?;
    let mut log = Vec::new();
    let out = mexpr::simplify(&ex, &mut log);
    let steps: Vec<SimplificationStep> = log.iter().map(|(rule, before, after)| SimplificationStep { before: before.clone(), after: after.clone(), rule: rule.clone(), explanation: None }).collect();
    let mut rules_applied: Vec<String> = Vec::new();
    for (r, _, _) in &log { if !rules_applied.contains(r) { rules_applied.push(r.clone()); } }
    Ok(SimplificationResult {
        original: expression.to_string(),
        simplified: mexpr::to_string(&out),
        steps,
        rules_applied,
        is_canonical: log.is_empty(), // fixed point of THESE rules only (not a canonical form in the CAS sense)
    })
}

/// 2026-12-26: write a kept verdict beside a node's own property (`<property>_judged`, `<property>_judgement`), as the judged pass writes a verdict it asked for.
fn mark_property(nodes: &mut [MathGraphNode], node_id: u64, property: &str, record: &serde_json::Value) {
    if let Some(node) = nodes.iter_mut().find(|n| n.node_id == node_id) {
        node.properties.insert(format!("{property}_judged").to_string(), Value::from(record["verdict"] == "yes"));
        node.properties.insert(format!("{property}_judgement").to_string(), record.clone());
    }
}

/// 2026-12-26: write a kept verdict on an edge the analysis already judged (`judged`, `judgement`), as the judged pass does.
fn mark_edge(edges: &mut [MathGraphEdge], edge_id: u64, record: &serde_json::Value) {
    if let Some(e) = edges.iter_mut().find(|e| e.edge_id == edge_id) {
        e.properties.insert("judged".to_string(), Value::from(record["verdict"] == "yes"));
        e.properties.insert("judgement".to_string(), record.clone());
    }
}

/// 2026-12-18 (master prompt 0.13 B): a structural creation (the judge off) keeps its own input beside the stored graph for its judged pass. This crate's graph file is named
/// by the id the build minted (`file_id`), while the host knows the container's id, so the file id travels inside the kept input.
fn keep_for_judged_pass(container_id: u64, file_id: u64) {
    let Some(mut input) = graph_enrich::creation_input() else {
        eprintln!("graph_enrich (math): graph {container_id} was built without the judge and its input was not handed over (the creation did not enter through main), so its judged pass is not queued");
        return;
    };
    input["file_id"] = serde_json::json!(file_id);
    if let Some(e) = graph_enrich::keep_pending("math", container_id, &input) {
        eprintln!("graph_enrich: {e}; the judged pass stays owed");
    }
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored math graph. The structural `CreateGraph` committed the graph without its judged step relations and kept
/// its own input beside the graph (shared/graph_enrich.rs). This pass reads that input, builds the graph again with the judge on (nothing committed, no container created,
/// no cross-container linking repeated), and merges it into the stored one under the same id. The kept input leaves only when the pass was written. With `judge: false`
/// the stored graph is returned as it is.
async fn enrich_graph(graph_id: u64, judge: bool) -> Result<(&'static str, MathResult), String> {
    let pending = graph_enrich::read_pending("math", graph_id)?;
    if !judge {
        return Ok(("EnrichGraph", MathResult::Graph(get_graph(graph_id).await?)));
    }
    let file_id = pending["input"]["file_id"].as_u64().unwrap_or(graph_id);
    let MathAction::CreateGraph { analysis, project_id, graph_name, .. } = serde_json::from_value::<MathAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a MathAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let built = create_graph(analysis, project_id, graph_name, false, true, Some((graph_id, file_id))).await;
    graph_enrich::set_replaying(false);
    let graph = built?;
    if let Err(e) = graph_enrich::drop_pending("math", graph_id) {
        eprintln!("graph_enrich: {e}");
    }
    Ok(("EnrichGraph", MathResult::Graph(graph)))
}

async fn create_graph(
    analysis: MathAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
    link_to_existing: bool,
    run_judge: bool,
    // 2026-12-18: `Some((the id the host knows, the id the stored file is named by))` on the judged pass of a stored graph; `None` for a creation. (A plain comment: a `///` on a parameter does not parse.)
    into_graph_id: Option<(u64, u64)>,
) -> Result<MathGraph, String> {
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let supplied = supplied_records::records(&analysis, &["dependencies", "scope_tree", "steps", "title"]);
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;

    // Create root node
    let root_node_id = node_id_counter;
    nodes.push(MathGraphNode {
        node_id: root_node_id,
        node_type: MathGraphNodeType::Root,
        label: "Mathematical Content".to_string(),
        content: format!("{:?} analysis", analysis.analysis_type),
        step_number: None,
        properties: HashMap::new(),
        annotations: vec![],
    });
    node_id_counter += 1;

    let mut proof_steps_count = 0;
    let mut variables_count = 0;
    let mut assumptions_count = 0;
    // ── NOMINATIONS (2026-12-19; operator: the judge is not for the step relations only, and nothing a rule derived is written as settled without saying whether it was judged) ──
    // A rule NOMINATES; a strength-N yes/no that sees the evidence decides. Each nomination is collected in BOTH passes, so the two builds line up: the structural pass writes
    // it on the node it comes from as pending (`pending_judgements`), the judged pass asks it and writes the verdict. `edge_type` Some: a relation the rules do not write,
    // made on a YES (a generalisation is written with its inverse). None: the rule already wrote the edges in `edges`; they stay whatever the verdict, which is written beside them.
    struct Nom { from: u64, to: u64, edge_type: Option<MathEdgeType>, site: &'static str, by: String, question: String, edges: Vec<u64>, property: Option<&'static str> }
    // (2026-12-26) `property`: the claim is about a NODE's own property (a step's type or justification, the proof's technique, a variable's or an assumption's type). The
    // verdict is then written beside that property on the node the claim is about (`to`), whatever it is; `edges` is empty for such a claim.
    let mut nominations: Vec<Nom> = Vec::new();
    let said = |nodes: &[MathGraphNode], id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| n.content.clone()).unwrap_or_default();

    // If we have proof analysis, create step nodes
    if let Some(proof) = &analysis.proof_analysis {
        // 2026-12-16: the proof's own stated facts that had no node: the technique and content keywords on the root; every axiom, theorem and definition it names as a node of its own
        // (those node types were declared and only matched on). A step is linked to one only where the step's OWN text names it (case-insensitive): stated evidence, never a guess.
        if let Some(rn) = nodes.iter_mut().find(|n| n.node_id == root_node_id) {
            rn.properties.insert("proof_technique".to_string(), serde_json::to_value(&proof.proof_technique).unwrap_or(Value::Null));
            rn.properties.insert("content_keywords".to_string(), serde_json::to_value(&proof.content_keywords).unwrap_or(Value::Null));
        }
        // (2026-12-26) the technique is the analysis's reading of the proof's own words (Unknown when none names one). An analysis that judged it carries the verdict;
        // otherwise THIS build nominates it, and the verdict is written beside the property.
        let technique = format!("{:?}", proof.proof_technique);
        if !matches!(proof.proof_technique, ProofTechnique::Unknown) {
            let shown = proof.steps.iter().map(|s| s.statement.as_str()).collect::<Vec<_>>().join("\n");
            match kept_judgement(&proof.claim_judgements, "proof_technique", 0, &technique) {
                Some(record) => mark_property(&mut nodes, root_node_id, "proof_technique", record),
                None => nominations.push(Nom { from: root_node_id, to: root_node_id, edge_type: None, site: "math:proof_technique", by: "the proof's own words name the technique".to_string(), question: format!("The steps of a proof, in order:\n{shown}\n\nIts technique is read as {technique}. Is this proof a proof by {}?", technique_meaning(&proof.proof_technique)), edges: vec![], property: Some("proof_technique") }),
            }
        }
        let mut cited: Vec<(u64, String)> = Vec::new();
        for ax in &proof.axioms_used {
            let id = node_id_counter; node_id_counter += 1;
            nodes.push(MathGraphNode { node_id: id, node_type: MathGraphNodeType::Axiom, label: ax.name.clone(), content: ax.statement.clone(), step_number: None, properties: HashMap::from([("system".to_string(), serde_json::to_value(&ax.system).unwrap_or(Value::Null))]), annotations: vec![] });
            edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: root_node_id, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
            cited.push((id, ax.name.clone()));
        }
        for th in &proof.theorems_used {
            let id = node_id_counter; node_id_counter += 1;
            nodes.push(MathGraphNode { node_id: id, node_type: MathGraphNodeType::Theorem, label: th.name.clone(), content: th.statement.clone().unwrap_or_else(|| th.name.clone()), step_number: None, properties: HashMap::from([("source".to_string(), serde_json::to_value(&th.source).unwrap_or(Value::Null)), ("statement_stated".to_string(), Value::from(th.statement.is_some()))]), annotations: vec![] });
            edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: root_node_id, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
            cited.push((id, th.name.clone()));
        }
        for df in &proof.definitions_used {
            let id = node_id_counter; node_id_counter += 1;
            nodes.push(MathGraphNode { node_id: id, node_type: MathGraphNodeType::Definition, label: df.name.clone(), content: df.meaning.clone(), step_number: None, properties: HashMap::from([("symbol".to_string(), Value::from(df.symbol.clone()))]), annotations: vec![] });
            edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: root_node_id, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
            cited.push((id, df.name.clone()));
        }
        for (at, step) in proof.steps.iter().enumerate() {
            let step_node_id = node_id_counter;   // 2026-11-30: ids from ONE counter (assumptions were counter + 1000 — the SAME id for every assumption of a step; variables counter + 2000 + n)
            node_id_counter += 1;
            nodes.push(MathGraphNode {
                node_id: step_node_id,
                node_type: MathGraphNodeType::ProofStep,
                label: format!("Step {}", step.step_number),
                content: step.statement.clone(),
                step_number: Some(step.step_number),
                properties: {
                    let mut props = HashMap::new();
                    props.insert("step_type".to_string(), serde_json::to_value(&step.step_type).unwrap_or(Value::Null));
                    props.insert("justification".to_string(), serde_json::to_value(&step.justification.justification_type.to_string()).unwrap_or(Value::Null));
                    props
                },
                annotations: vec![],
            });
            // (2026-12-26, master prompt 0.14, W1.3e) the step's type and justification are claims a rule derived (the step's place in the proof and its own wording), and
            // were written here as settled. An analysis that judged them carries the verdict (`claim_judgements`): it is written beside them. Otherwise THIS build
            // nominates them — listed as pending in the structural pass, asked in the judged pass — and the verdict is written beside the property.
            for (key, as_read) in [("step_type", format!("{:?}", step.step_type)), ("justification", step.justification.justification_type.to_string())] {
                let (site, question) = if key == "step_type" {
                    ("math:step_type", step_type_question(&step_context(&proof.steps, at), step.step_number, &step.step_type, "its place in the proof, and its own wording"))
                } else {
                    ("math:justification", justification_question(&step_context(&proof.steps, at), step.step_number, &step.justification.justification_type, &step.justification.evidence.clone().unwrap_or_else(|| "the caller stated it".to_string())))
                };
                match kept_judgement(&proof.claim_judgements, key, step.step_number, &as_read) {
                    Some(record) => mark_property(&mut nodes, step_node_id, key, record),
                    None => nominations.push(Nom { from: step_node_id, to: step_node_id, edge_type: None, site, by: "the analysis's rule: the step's place in the proof, and its own wording".to_string(), question, edges: vec![], property: Some(key) }),
                }
            }
            // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
            // first real producer). Fire-and-forget, detached, never slows
            // real graph construction. Uses this file's own shared static
            // client rather than a fresh one, matching its established
            // convention.
            {
                let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
                let ev_project_id = project_id;
                let ev_graph_id = graph_id;
                let ev_node_id = step_node_id;
                tokio::spawn(async move {
                    let client = shared_http_client();
                    if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                        .json(&serde_json::json!({
                            "project_id": ev_project_id,
                            "modality": "math",
                            "graph_id": ev_graph_id,
                            "node_id": ev_node_id,
                            "related_node_id": serde_json::Value::Null,
                            "node_type": "ProofStep",
                            "operation": "node_created",
                        }))
                        .timeout(std::time::Duration::from_secs(2))
                        .send().await;
                });
            }

            // the step's own text names an axiom / theorem / definition of the proof: References (stated evidence: the name occurs in the statement)
            for (cid, cname) in &cited {
                if !cname.trim().is_empty() && step.statement.to_lowercase().contains(&cname.to_lowercase()) {
                    let eid = edges.len() as u64 + 1;
                    edges.push(MathGraphEdge { edge_id: eid, from_node: step_node_id, to_node: *cid, edge_type: MathEdgeType::References, weight: 1.0, properties: HashMap::from([("basis".to_string(), Value::from("the step's statement names it"))]) });
                    // (2026-12-19) a name occurring in the step's text is the rule's NOMINATION (a substring match: "Lemma 1" also occurs in "Lemma 10"): it is judged
                    nominations.push(Nom { from: step_node_id, to: *cid, edge_type: None, site: "math:references_named", by: "the step's statement contains the name".to_string(), question: format!("A step of a proof states: {}\nThe proof names a result \"{}\", whose statement is: {}\nDoes this step refer to THAT result (it uses it, invokes it, or discusses it), and not merely a similar name?", step.statement, cname, said(&nodes, *cid)), edges: vec![eid], property: None });
                }
            }

            // Edge from root to step
            edges.push(MathGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: root_node_id,
                to_node: step_node_id,
                edge_type: MathEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });

            // Real, unconditional presentation-order edge — honest structural
            // fact, kept separate from Uses (a real cited content
            // dependency) so the two are never conflated again.
            if step.step_number > 1 {
                if let Some(prev_node) = nodes.iter().find(|n| {
                    n.node_type == MathGraphNodeType::ProofStep && n.step_number == Some(step.step_number - 1)
                }) {
                    edges.push(MathGraphEdge {
                        edge_id: edges.len() as u64 + 1,
                        from_node: step_node_id,
                        to_node: prev_node.node_id,
                        edge_type: MathEdgeType::FollowsStep,
                        weight: 1.0,
                        properties: HashMap::new(),
                    });
                }
            }

            // Edges to real cited dependencies (empty when the step's own
            // text has no citation evidence — see extract_step_references)
            for dep in &step.dependencies {
                if let Some(dep_node) = nodes.iter().find(|n| n.step_number == Some(*dep)) {
                    let eid = edges.len() as u64 + 1;
                    edges.push(MathGraphEdge {
                        edge_id: eid,
                        from_node: step_node_id,
                        to_node: dep_node.node_id,
                        edge_type: MathEdgeType::Uses,
                        weight: 1.0,
                        properties: HashMap::new(),
                    });
                    // (2026-12-19) a cited step number is the rule's nomination that the step USES that step's result: it is judged
                    nominations.push(Nom { from: step_node_id, to: dep_node.node_id, edge_type: None, site: "math:uses_cited_step", by: "the step's text cites that step number".to_string(), question: format!("Step {} of a proof states: {}\nA later step, step {}, states: {}\nThe later step's text cites step {}. Does the later step USE the result of step {}?", dep, said(&nodes, dep_node.node_id), step.step_number, step.statement, dep, dep), edges: vec![eid], property: None });
                }
            }

            // Create assumption nodes
            for assumption in &step.assumptions {
                let assumption_node_id = node_id_counter; node_id_counter += 1;
                nodes.push(MathGraphNode {
                    node_id: assumption_node_id,
                    node_type: MathGraphNodeType::Assumption,
                    label: format!("Assumption {}", assumption.assumption_id),
                    content: assumption.statement.clone(),
                    step_number: Some(step.step_number),
                    properties: HashMap::new(),
                    annotations: vec![],
                });

                let assumes_id = edges.len() as u64 + 1;
                edges.push(MathGraphEdge { edge_id: assumes_id, from_node: step_node_id, to_node: assumption_node_id, edge_type: MathEdgeType::AssumesIn, weight: 1.0, properties: HashMap::new() });
                // (2026-12-26) that the step states this assumption is the analysis's reading of its own text ("assume", "suppose"), and its kind a reading of its wording.
                // An analysis that judged them carries the verdicts; otherwise THIS build nominates them.
                match kept_judgement(&proof.claim_judgements, "assumption_stated", step.step_number, &assumption.statement) {
                    Some(record) => mark_edge(&mut edges, assumes_id, record),
                    None => nominations.push(Nom { from: step_node_id, to: assumption_node_id, edge_type: None, site: "math:assumption_stated", by: "the step's text says \"assume\" or \"suppose\"".to_string(), question: format!("{}\n\nDoes step {} state an ASSUMPTION for the sake of the argument (something supposed, to be discharged later, and not asserted as proven), namely: {}?", step_context(&proof.steps, at), step.step_number, assumption.statement), edges: vec![assumes_id], property: None }),
                }
                let kind = format!("{:?}", assumption.assumption_type);
                match kept_judgement(&proof.claim_judgements, "assumption_type", step.step_number, &kind) {
                    Some(record) => mark_property(&mut nodes, assumption_node_id, "type", record),
                    None => nominations.push(Nom { from: step_node_id, to: assumption_node_id, edge_type: None, site: "math:assumption_type", by: "the step's wording (contradiction, case, induction)".to_string(), question: format!("{}\n\nStep {} states the assumption: {}\nIt is read as made for a {:?}. Is that what it is made for ({})?", step_context(&proof.steps, at), step.step_number, assumption.statement, assumption.assumption_type, assumption_type_meaning(&assumption.assumption_type)), edges: vec![], property: Some("type") }),
                }

                assumptions_count += 1;
            }

            // Create variable nodes for introduced variables
            for var in &step.introduced_variables {
                let var_node_id = node_id_counter; node_id_counter += 1;
                nodes.push(MathGraphNode {
                    node_id: var_node_id,
                    node_type: MathGraphNodeType::Variable,
                    label: var.name.clone(),
                    content: if not_stated::is_stated(&var.var_type) { format!("{} : {:?}", var.name, var.var_type) } else { format!("{} (type not stated)", var.name) },
                    step_number: Some(step.step_number),
                    properties: HashMap::new(),
                    annotations: vec![],
                });

                let defines_id = edges.len() as u64 + 1;
                edges.push(MathGraphEdge { edge_id: defines_id, from_node: step_node_id, to_node: var_node_id, edge_type: MathEdgeType::Defines, weight: 1.0, properties: HashMap::new() });
                // (2026-12-26) that the step introduces this variable is the analysis's reading of its own text ("let x be"); the type, when the text states one, is a
                // reading of the text too. An analysis that judged them carries the verdicts; otherwise THIS build nominates them.
                match kept_judgement(&proof.claim_judgements, "variable_introduced", step.step_number, &var.name) {
                    Some(record) => mark_edge(&mut edges, defines_id, record),
                    None => nominations.push(Nom { from: step_node_id, to: var_node_id, edge_type: None, site: "math:variable_introduced", by: "the step's text says \"let <name> be\"".to_string(), question: format!("{}\n\nDoes step {} introduce (fix, choose or define) the variable {}?", step_context(&proof.steps, at), step.step_number, var.name), edges: vec![defines_id], property: None }),
                }
                if not_stated::is_stated(&var.var_type) {
                    match kept_judgement(&proof.claim_judgements, "variable_type", step.step_number, &var.name) {
                        Some(record) => mark_property(&mut nodes, var_node_id, "type", record),
                        None => nominations.push(Nom { from: step_node_id, to: var_node_id, edge_type: None, site: "math:variable_type", by: "the step's text states the set the variable ranges over, or calls it a kind of number".to_string(), question: format!("{}\n\nThe type of the variable {} is read as {:?}. Is {} a {} here?", step_context(&proof.steps, at), var.name, var.var_type, var.name, variable_type_meaning(&var.var_type)), edges: vec![], property: Some("type") }),
                    }
                }
                // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): a variable introduced WITH a quantifier (forall / exists) is BOUND by the step that introduces it
                if var.quantifier.is_some() {
                    edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: step_node_id, to_node: var_node_id, edge_type: MathEdgeType::BindsVariable, weight: 1.0, properties: { let mut p = HashMap::new(); p.insert("quantifier".to_string(), serde_json::json!(format!("{:?}", var.quantifier))); p } });
                }

                variables_count += 1;
            }

            proof_steps_count += 1;
            // (the step's id was taken at the top of the loop)
        }

        // 2026-12-16: every proof gap is a ProofGap node (it was kept only as a generic supplied record) with its stated step number, severity, description and suggested fix, linked to the step it is at.
        // A gap whose step number matches no step is kept as a node with no link (the number is still on it): nothing is dropped.
        for gap in &proof.gaps {
            let id = node_id_counter; node_id_counter += 1;
            nodes.push(MathGraphNode { node_id: id, node_type: MathGraphNodeType::ProofGap, label: format!("Gap at step {}", gap.step_number), content: gap.description.clone(), step_number: Some(gap.step_number),
                properties: HashMap::from([("severity".to_string(), Value::String(format!("{:?}", gap.severity))), ("suggested_fix".to_string(), gap.suggested_fix.clone().map(Value::String).unwrap_or(Value::Null))]), annotations: vec![] });
            edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: root_node_id, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
            if let Some(step_nid) = nodes.iter().find(|n| n.node_type == MathGraphNodeType::ProofStep && n.step_number == Some(gap.step_number)).map(|n| n.node_id) {
                edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: id, to_node: step_nid, edge_type: MathEdgeType::References, weight: 1.0, properties: HashMap::from([("basis".to_string(), Value::String("the gap states this step number".to_string()))]) });
            }
        }

        // 2026-12-17: every scope of the stated scope tree is a Scope node, inside its parent scope, holding the proof steps in its stated step range
        if let Some(tree) = &proof.scope_tree {
            let mut scopes: std::collections::BTreeMap<String, &Scope> = std::collections::BTreeMap::new();
            scopes.insert(tree.root.scope_id.clone(), &tree.root);
            for s in tree.scopes.values() { scopes.insert(s.scope_id.clone(), s); }
            let mut ids: HashMap<String, u64> = HashMap::new();
            for (key, s) in &scopes {
                let id = node_id_counter; node_id_counter += 1;
                nodes.push(MathGraphNode { node_id: id, node_type: MathGraphNodeType::Scope, label: format!("{:?} {}", s.scope_type, key), content: format!("{:?}, steps {} to {}", s.scope_type, s.step_range.0, s.step_range.1), step_number: None,
                    properties: HashMap::from([("scope_id".to_string(), Value::from(key.clone())), ("active_assumptions".to_string(), serde_json::to_value(&s.active_assumptions).unwrap_or(Value::Null)), ("variables".to_string(), serde_json::to_value(&s.variables).unwrap_or(Value::Null))]), annotations: vec![] });
                ids.insert(key.clone(), id);
            }
            for (key, s) in &scopes {
                let Some(&id) = ids.get(key) else { continue };
                let parent = s.parent.as_ref().and_then(|p| ids.get(p)).copied().filter(|p| *p != id).unwrap_or(root_node_id);
                edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: parent, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
                let inside: Vec<u64> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::ProofStep && n.step_number.map_or(false, |k| k >= s.step_range.0 && k <= s.step_range.1)).map(|n| n.node_id).collect();
                for step_id in inside {
                    edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: id, to_node: step_id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: HashMap::from([("basis".to_string(), Value::String("the step number is in the scope's stated range".to_string()))]) });
                }
            }
        }

        // Add edges for discharged assumptions
        for step in &proof.steps {
            if let Some(step_node) = nodes.iter().find(|n| n.step_number == Some(step.step_number)) {
                for discharged_id in &step.discharged_assumptions {
                    if let Some(assumption_node) = nodes.iter().find(|n| {
                        n.node_type == MathGraphNodeType::Assumption &&
                        n.label == format!("Assumption {}", discharged_id)
                    }) {
                        let eid = edges.len() as u64 + 1;
                        edges.push(MathGraphEdge {
                            edge_id: eid,
                            from_node: step_node.node_id,
                            to_node: assumption_node.node_id,
                            edge_type: MathEdgeType::DischargesIn,
                            weight: 1.0,
                            properties: HashMap::new(),
                        });
                        // (2026-12-19) the analysis's list of discharged assumptions is the rule's nomination: it is judged
                        nominations.push(Nom { from: step_node.node_id, to: assumption_node.node_id, edge_type: None, site: "math:discharges", by: "the proof analysis lists that assumption as discharged at this step".to_string(), question: format!("A step of a proof states: {}\nAn assumption made earlier states: {}\nDoes this step DISCHARGE that assumption (close it: end the part of the argument in which it may be used)?", step.statement, assumption_node.content), edges: vec![eid], property: None });
                    }
                }
            }
        }
    }

    // If we have parse result, create expression nodes
    if let Some(parse) = &analysis.parse_result {
        for var in &parse.variables {
            let var_node_id = node_id_counter;
            nodes.push(MathGraphNode {
                node_id: var_node_id,
                node_type: MathGraphNodeType::Variable,
                label: var.name.clone(),
                content: if not_stated::is_stated(&var.var_type) { format!("{} : {:?}", var.name, var.var_type) } else { format!("{} (type not stated)", var.name) },
                step_number: None,
                properties: HashMap::new(),
                annotations: vec![],
            });

            edges.push(MathGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: root_node_id,
                to_node: var_node_id,
                edge_type: MathEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });
            // (2026-12-26) a type the text states for this variable is a rule's reading of the text: judged in the analysis when the judge was asked there (the record is
            // kept on the parse result), else nominated here, with the expression's own text beside the question
            if not_stated::is_stated(&var.var_type) {
                match kept_judgement(&parse.judgements, "variable_type", 0, &var.name) {
                    Some(record) => mark_property(&mut nodes, var_node_id, "type", record),
                    None => nominations.push(Nom { from: root_node_id, to: var_node_id, edge_type: None, site: "math:variable_type", by: "the text states the set the variable ranges over, or calls it a kind of number".to_string(), question: format!("In the mathematical text:\n{}\n\nThe type of the variable {} is read as {:?}. Is {} a {} in this text?", parse.source, var.name, var.var_type, var.name, variable_type_meaning(&var.var_type)), edges: vec![], property: Some("type") }),
                }
            }

            variables_count += 1;
            node_id_counter += 1;
        }
        // THE TREE ITSELF (2026-12-15): every node of the parsed expression is a graph node, every operand an edge from the node it belongs to, a variable
        // occurrence an edge to its variable node, a quantifier's bound variable a BindsVariable edge. A query such as "every integral" or "what does this sum
        // range over" is then a traversal. Nodes the parser kept unread carry their annotation.
        fn add_tree(nodes: &mut Vec<MathGraphNode>, edges: &mut Vec<MathGraphEdge>, counter: &mut u64, n: &MathNode, parent: u64, vars: &HashMap<String, u64>, role: usize) {
            let kind = format!("{:?}", n.node_type);
            if n.node_type == MathNodeType::Variable {
                if let Some(&vid) = n.value.as_ref().and_then(|v| vars.get(v)) {
                    let mut p = HashMap::new(); p.insert("role".to_string(), Value::from(role));
                    edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: parent, to_node: vid, edge_type: MathEdgeType::UsesVariable, weight: 1.0, properties: p });
                    return;
                }
            }
            let id = *counter; *counter += 1;
            let mut props = HashMap::new();
            props.insert("structure".to_string(), Value::from(kind.clone()));
            if let Some(v) = &n.value { props.insert("value".to_string(), Value::from(v.clone())); }
            if let Some(a) = &n.type_annotation { props.insert("annotation".to_string(), Value::from(a.clone())); }
            nodes.push(MathGraphNode { node_id: id, node_type: if n.node_type == MathNodeType::Constant { MathGraphNodeType::Constant } else { MathGraphNodeType::Expression }, label: format!("{kind} {}", n.value.clone().unwrap_or_default()).trim().to_string(), content: format!("{kind} {}", n.value.clone().unwrap_or_default()).trim().to_string(), step_number: None, properties: props, annotations: vec![] });
            let mut p = HashMap::new(); p.insert("role".to_string(), Value::from(role));
            edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: parent, to_node: id, edge_type: MathEdgeType::Contains, weight: 1.0, properties: p });
            for (i, c) in n.children.iter().enumerate() {
                add_tree(nodes, edges, counter, c, id, vars, i);
                // a quantifier binds the variables of its bound expressions: every child but the body (the last)
                if n.node_type == MathNodeType::Quantifier && i + 1 < n.children.len() {
                    fn first_var(m: &MathNode) -> Option<String> { if m.node_type == MathNodeType::Variable { return m.value.clone(); } m.children.iter().find_map(first_var) }
                    if let Some(name) = first_var(c) { if let Some(&vid) = vars.get(&name) { edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: id, to_node: vid, edge_type: MathEdgeType::BindsVariable, weight: 1.0, properties: HashMap::new() }); } }
                }
            }
        }
        let var_ids: HashMap<String, u64> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::Variable && n.step_number.is_none()).map(|n| (n.label.clone(), n.node_id)).collect();
        add_tree(&mut nodes, &mut edges, &mut node_id_counter, &parse.ast, root_node_id, &var_ids, 0);
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `UsesVariable` step → variable when the step's STATEMENT contains the variable's name as a whole identifier token (exact token match on the formal statement; the defining step is excluded — it already `Defines` it). Token = maximal run of letters / digits / `_` / `'`.
    {
        let vars: Vec<(u64, String, Option<usize>)> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::Variable).map(|n| (n.node_id, n.label.clone(), n.step_number)).collect();
        let steps: Vec<(u64, usize, std::collections::HashSet<String>)> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::ProofStep).filter_map(|n| n.step_number.map(|k| (n.node_id, k, n.content.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\'')).filter(|t| !t.is_empty()).map(String::from).collect()))).collect();
        for (vid, name, def_step) in &vars { for (sid, k, toks) in &steps {
            if Some(*k) == *def_step { continue; }
            if toks.contains(name) {
                let eid = edges.len() as u64 + 1;
                edges.push(MathGraphEdge { edge_id: eid, from_node: *sid, to_node: *vid, edge_type: MathEdgeType::UsesVariable, weight: 1.0, properties: HashMap::new() });
                // (2026-12-19) a token match is the rule's nomination that the step uses the variable: it is judged
                nominations.push(Nom { from: *sid, to: *vid, edge_type: None, site: "math:uses_variable", by: "the step's statement contains the variable's name as a token".to_string(), question: format!("A step of a proof states: {}\nDoes this step use the variable {} (and not merely a word, or another name, that contains those letters)?", said(&nodes, *sid), name), edges: vec![eid], property: None });
            }
        } }
    }

    // `Requires` (2026-12-02; the rule the graph tool's math extractor applies to documents, now in the pipeline): a statement labelled "Theorem 2" / "Lemma 1" … Requires each EARLIER
    // labelled statement it cites by kind and number. The cited label must exist among the steps — a citation of something not in the text gives no edge.
    {
        let steps: Vec<(u64, String)> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::ProofStep).map(|n| (n.node_id, n.content.clone())).collect();
        for (from, cited) in labelled_requirements(&steps) {
            let mut properties = HashMap::new();
            properties.insert("cited".to_string(), serde_json::json!(cited.1));
            let eid = edges.len() as u64 + 1;
            edges.push(MathGraphEdge { edge_id: eid, from_node: from, to_node: cited.0, edge_type: MathEdgeType::Requires, weight: 1.0, properties });
            // (2026-12-19) a citation by label is stated evidence; that it makes the statement REQUIRE the cited one is the rule's nomination: it is judged
            nominations.push(Nom { from, to: cited.0, edge_type: None, site: "math:requires_labelled", by: "the statement cites that earlier labelled statement".to_string(), question: format!("Statement A: {}\nStatement B: {}\nA cites B by its label (\"{}\"). Does A REQUIRE B: does its argument use B's result?", said(&nodes, from), said(&nodes, cited.0), cited.1), edges: vec![eid], property: None });
        }
        // `References`: a citation of a statement labelled later in the text
        for (from, cited) in forward_references(&steps) {
            let mut properties = HashMap::new();
            properties.insert("cited".to_string(), serde_json::json!(cited.1));
            let eid = edges.len() as u64 + 1;
            edges.push(MathGraphEdge { edge_id: eid, from_node: from, to_node: cited.0, edge_type: MathEdgeType::References, weight: 1.0, properties });
            nominations.push(Nom { from, to: cited.0, edge_type: None, site: "math:references_forward", by: "the statement cites a statement labelled later in the text".to_string(), question: format!("Statement A: {}\nStatement B: {}\nA cites B by its label (\"{}\"), though B is stated later in the text. Does A REFER to that statement B?", said(&nodes, from), said(&nodes, cited.0), cited.1), edges: vec![eid], property: None });
        }
    }

    // JUDGED STEP RELATIONS (2026-12-03; widened 2026-12-19). Derives and Implies were nominated between CONSECUTIVE steps only, so a step that uses a result stated three lines
    // earlier could never be found: every ordered pair of steps is nominated for both now. Generalizes (+ its inverse Specializes), Contradicts and SimilarTo: every pair of steps
    // that use a common variable, as before. Each nomination goes through the nominations list below; nothing is written here.
    {
        let steps: Vec<(u64, String)> = nodes.iter().filter(|n| n.node_type == MathGraphNodeType::ProofStep).map(|n| (n.node_id, n.content.clone())).collect();
        let uses: std::collections::HashSet<(u64, u64)> = edges.iter().filter(|e| matches!(e.edge_type, MathEdgeType::UsesVariable | MathEdgeType::Defines | MathEdgeType::BindsVariable)).map(|e| (e.from_node, e.to_node)).collect();
        let shares = |a: u64, b: u64| uses.iter().any(|&(x, v)| x == a && uses.contains(&(b, v)));
        for (i, (a, ta)) in steps.iter().enumerate() {
            for (b, tb) in steps.iter().skip(i + 1) {
                nominations.push(Nom { from: *b, to: *a, edge_type: Some(MathEdgeType::Derives), site: "math:derives", by: "an earlier and a later step of one proof".to_string(), question: format!("Earlier step A: {ta}\nLater step B: {tb}\nIs step B derived from step A (does its argument use A's result)?"), edges: vec![], property: None });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Implies), site: "math:implies", by: "two statements of one proof".to_string(), question: format!("Statement A: {ta}\nStatement B: {tb}\nDoes statement A logically imply statement B?"), edges: vec![], property: None });
                if !shares(*a, *b) { continue; }
                let both = |question: &str| format!("Statement A: {ta}\nStatement B: {tb}\n{question}");
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Generalizes), site: "math:generalizes", by: "a common variable".to_string(), question: both("Is statement A a strictly more general form of statement B?"), edges: vec![], property: None });
                nominations.push(Nom { from: *b, to: *a, edge_type: Some(MathEdgeType::Generalizes), site: "math:generalizes", by: "a common variable".to_string(), question: both("Is statement B a strictly more general form of statement A?"), edges: vec![], property: None });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Contradicts), site: "math:contradicts", by: "a common variable".to_string(), question: both("Do statements A and B contradict each other (both cannot hold)?"), edges: vec![], property: None });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::SimilarTo), site: "math:similar", by: "a common variable".to_string(), question: both("Do statements A and B assert essentially the same thing?"), edges: vec![], property: None });
            }
        }
    }

    // (2026-12-19) What becomes of each nomination. The structural pass lists every one on the node it comes from as pending. The judged pass asks every one (independent votes
    // wait side by side, shared/judge.rs) and writes the verdict: a YES makes the relation the rules do not write; a NO keeps what the rule wrote, with the verdict beside it.
    // Each site is sent under its own name (every vote was logged under the one label `math:step_relation`, so the sites could not be told apart).
    let asks: Vec<judge::Nomination> = nominations.iter().enumerate().map(|(i, n)| judge::Nomination { id: i as u64, site: n.site, nominated_by: n.by.clone(), question: n.question.clone() }).collect();
    if !run_judge {
        for n in &nominations {
            let Some(node) = nodes.iter_mut().find(|x| x.node_id == n.from) else { continue };
            let list = node.properties.entry("pending_judgements".to_string()).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(items) = list { items.push(serde_json::json!({ "judgement_site": n.site, "nominated_by": n.by, "question": n.question, "to_node": n.to, "property": n.property })); }
        }
    } else {
        let ask = |site: &str, p: String| {
            let site = site.to_string();
            async move {
                let input = serde_json::json!({ "call_site": site, "prompt": p, "max_tokens": 20, "temperature": 0.0 });
                SubprocessExecutor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
            }
        };
        let mut refused: HashMap<u64, Vec<Value>> = HashMap::new();
        for (i, record, yes) in judge::judge_nominations(&asks, ask).await {
            let Some(n) = nominations.get(i as usize) else { continue };
            // (2026-12-26) a claim about a NODE's own property (a step's type or justification, the proof's technique, a variable's or an assumption's type): the verdict
            // goes beside that property on the node the claim is about, whatever it is
            if let Some(key) = n.property { mark_property(&mut nodes, n.to, key, &record); }
            if !yes {
                judge::record_unresolved(n.site, &format!("{} -> {} ({})", n.from, n.to, n.by), &n.question);
                refused.entry(n.from).or_default().push(record.clone());
                for id in &n.edges { if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *id) { e.properties.insert("judged".to_string(), Value::from(false)); e.properties.insert("judgement".to_string(), record.clone()); } }
                continue;
            }
            let marked = |record: &Value| { let mut p = HashMap::new(); p.insert("judged".to_string(), Value::from(true)); p.insert("judgement".to_string(), record.clone()); p };
            match n.edge_type.clone() { // cloned: `n` is behind a reference, and `n.edge_type` is compared again below
                Some(edge_type) => {
                    edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: n.from, to_node: n.to, edge_type, weight: 1.0, properties: marked(&record) });
                    // a generalisation is also written as its inverse
                    if n.edge_type == Some(MathEdgeType::Generalizes) { edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: n.to, to_node: n.from, edge_type: MathEdgeType::Specializes, weight: 1.0, properties: marked(&record) }); }
                }
                None => { for id in &n.edges { if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *id) { e.properties.insert("judged".to_string(), Value::from(true)); e.properties.insert("judgement".to_string(), record.clone()); } } }
            }
        }
        for (from, list) in refused { if let Some(node) = nodes.iter_mut().find(|x| x.node_id == from) { node.properties.insert("refused_judgements".to_string(), Value::Array(list)); } }
    }

    // 2026-12-19: THE WHOLE GRAPH'S SEMANTIC RELATIONS. Every executor-template crate asks the model for typed relations over its nodes and votes each one (HOOK 2).
    // This crate never had it: no model ever saw this graph whole, and only the relations the rules write existed. Now every node is shown (in windows sized to
    // the reading model), each proposal is checked against the node ids and voted, a refused or untypable one is kept for review, and a confirmed one is an
    // edge with its evidence. Structural pass: none are asked.
    let mut proposed: Vec<(u64, u64, MathEdgeType, String)> = Vec::new();
    if run_judge { proposed = infer_semantic_relationships_validated(&nodes).await; }
    for (from, to, edge_type, evidence) in proposed {
        if edges.iter().any(|e| e.from_node == from && e.to_node == to && e.edge_type == edge_type) {
            judge::record_unresolved("math:proposed_relation", &format!("{from} -> {to} {edge_type:?} (a rule already wrote it)"), &evidence);
            continue;
        }
        let mut properties = HashMap::new();
        properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (math:proposed_relation)"));
        properties.insert("judged".to_string(), Value::from(true));
        properties.insert("evidence".to_string(), Value::from(evidence));
        edges.push(MathGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, properties });
    }

    let scope_tree = analysis.proof_analysis.as_ref().and_then(|p| p.scope_tree.clone());
    let is_verified = analysis.proof_analysis.as_ref().map(|p| p.is_valid).unwrap_or(false);

    let mut graph = MathGraph {
        graph_id,
        name: graph_name.unwrap_or_else(|| format!("Math Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id,
        content_type: analysis.analysis_type.clone(),
        nodes,
        edges,
        scope_tree,
        metadata: GraphMetadata {
            node_count: 0, // filled in below, after node_count is known
            edge_count: 0,
            proof_steps: proof_steps_count,
            variables_count,
            assumptions_count,
            is_verified,
            // 2026-12-19 (master prompt 0.13 B): true only of a build that judged (the structural pass says of itself that no judgement was asked; the judged pass's merge writes its value)
            semantic_enriched: run_judge,
            cross_modal_links: 0,
            link_metrics: None,
            persist_error: None,
        },
        created_at: now.clone(),
        updated_at: now,
    };
    if let Err(e) = supplied_records::draw(&mut graph.nodes, &mut graph.edges, None, &supplied) {
        eprintln!("math create_graph: supplied records not drawn: {e}");
    }
    graph.metadata.node_count = graph.nodes.len();
    graph.metadata.edge_count = graph.edges.len();

    // Real ZSEI persistence — this pipeline had never been built or run
    // before (see zsei_query's doc comment above); without this, graph_id
    // was a local nanosecond timestamp backed by nothing once this one-shot
    // subprocess exited, and any later GetGraph/QueryGraph/LinkToModality
    // call referenced an id with no real data behind it. On persistence
    // failure, fall back to the local id (still usable for this one
    // in-process run) rather than failing the whole analysis — same
    // graceful-degradation posture as code modality's identical call.
    let mut link_metrics: Option<Value> = None;
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build above committed nothing; the rebuilt graph is merged into the stored one under
    // the id the host knows (shared/graph_enrich.rs), no container is created and no cross-container linking is repeated, and this returns.
    if let Some((existing, file_id)) = into_graph_id {
        let rebuilt = serde_json::to_value(&graph).map_err(|e| e.to_string())?;
        graph_enrich::finish_at(&graph_enrich::graph_path("math", file_id), existing, None, &rebuilt, |q| async move { zsei_query(q).await }).await?;
        // 2026-12-19: what this pass returns is the STORED graph after the merge (it returned the rebuilt graph wearing the stored id, so no caller saw what was written)
        return match get_graph(existing).await {
            Ok(stored) => Ok(stored),
            Err(e) => Err(format!("the judged pass of graph {existing} was written, and the stored graph could not be read back: {e}")),
        };
    }
    match persist_graph_container(&graph, &analysis, graph.graph_id, project_id).await {
        Ok((container_id, keywords, topics)) => {
            let file_id = graph.graph_id;
            graph.graph_id = container_id;
            // 2026-12-18 (master prompt 0.13 B): a structural creation (the judge off) keeps its own input beside the stored graph for its judged pass
            if !run_judge {
                keep_for_judged_pass(container_id, file_id);
            }
            // Cross-relationship linking (task 57) — same gate and same
            // helper shape text/code use; linking failure never fails the
            // graph creation itself (non-fatal by design inside the helper).
            if link_to_existing {
                let (wired, metrics) = link_related_containers(container_id, project_id, &keywords, &topics).await;
                eprintln!(
                    "link_related_containers: wired {} edge(s) for container {}, metrics: {}",
                    wired, container_id, metrics
                );
                link_metrics = Some(metrics);
            }
        }
        Err(e) => {
            eprintln!("Failed to persist math graph to ZSEI (using local id only): {}", e);
            // 2026-12-19 (master prompt 0.14, no fake success): the failure reaches the graph that still returns (it was only printed, so the creation reported no error)
            graph.metadata.persist_error = Some(format!("ZSEI persistence failed: {e}"));
        }
    }

    graph.metadata.link_metrics = link_metrics;
    Ok(graph)
}

/// (2026-12-19) One call to this crate's own pipeline 9, under the site's own name.
async fn ask_math(site: &'static str, prompt: String, max_tokens: usize) -> Result<String, String> {
    let input = serde_json::json!({ "call_site": site, "prompt": prompt, "max_tokens": max_tokens, "temperature": 0.0 });
    SubprocessExecutor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
}

/// The edge types the model may name for a proposed relation, by the names the graph stores; any other name is no edge (the proposal is kept for review).
fn map_math_edge_str(s: &str) -> Option<MathEdgeType> {
    Some(match s.trim() {
        "Contains" => MathEdgeType::Contains,
        "FollowsStep" => MathEdgeType::FollowsStep,
        "Uses" => MathEdgeType::Uses,
        "Derives" => MathEdgeType::Derives,
        "Requires" => MathEdgeType::Requires,
        "Implies" => MathEdgeType::Implies,
        "Defines" => MathEdgeType::Defines,
        "References" => MathEdgeType::References,
        "AssumesIn" => MathEdgeType::AssumesIn,
        "DischargesIn" => MathEdgeType::DischargesIn,
        "BindsVariable" => MathEdgeType::BindsVariable,
        "UsesVariable" => MathEdgeType::UsesVariable,
        "Generalizes" => MathEdgeType::Generalizes,
        "Specializes" => MathEdgeType::Specializes,
        "Contradicts" => MathEdgeType::Contradicts,
        "SimilarTo" => MathEdgeType::SimilarTo,
        "ImplementedBy" => MathEdgeType::ImplementedBy,
        "RepresentedBy" => MathEdgeType::RepresentedBy,
        _ => return None,
    })
}

/// (2026-12-19) One window of the graph: the model proposes typed relations among the nodes shown; each is checked against the ids of THAT window (`from`, `to` must be
/// ids shown, never invented), the relation against the ZSEI names and the edge type against this graph's. Every proposal is either an edge to vote on or a row for review.
async fn infer_semantic_relationships_window(nodes: &[MathGraphNode]) -> Vec<(u64, u64, MathEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({ "node_id": n.node_id, "type": format!("{:?}", n.node_type), "label": n.label, "content": n.content, "step_number": n.step_number })).collect();
    let prompt = format!(r#"Identify the semantic relationships between these nodes of a mathematical graph (a proof with its steps, assumptions, variables, the axioms, theorems and definitions it names, its scopes and gaps; the variables and the expression tree of a parsed expression; supplied records kept as nodes).

Nodes: {}

Edge types this graph holds: Contains, FollowsStep, Uses, Derives, Requires, Implies, Defines, References, AssumesIn, DischargesIn, BindsVariable, UsesVariable, Generalizes, Specializes, Contradicts, SimilarTo, ImplementedBy, RepresentedBy

Give each item "edge_type" (one of those names), "relation" (one of: {}), "reason" (a short reason) and "evidence" (what in the two nodes' own content states it). Propose a relationship only where the nodes' own content supports it, and prefer one the rules cannot write from position, labels or name matches: a step that is the key idea of the proof, a step two statements both lean on, a definition an expression makes use of, a gap a step is responsible for.

Return ONLY a valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "short reason"}}]"#,
        serde_json::to_string_pretty(&node_list).unwrap_or_default(),
        semantic_relations::ZSEI_RELATIONS.join(", "));
    let raw = match ask_math("math:proposed_relation", prompt, semantic_relations::reply_budget_tokens()).await {
        Ok(raw) => raw,
        Err(e) => { eprintln!("math semantic relations: the proposal call failed, so this window proposed nothing: {e}"); return vec![]; }
    };
    let items: Vec<serde_json::Value> = serde_json::from_str(&llm_review::extract_reviewed(&raw, '[', ']', "[]", env!("CARGO_PKG_NAME"))).unwrap_or_default();
    let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
    let proposal = serde_json::json!({ "relations": items.iter().map(|v| serde_json::json!({
        "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "relation": v["relation"].as_str().unwrap_or(""),
        "evidence": v["evidence"].as_str().unwrap_or(""),
    })).collect::<Vec<_>>() });
    let validated = semantic_relations::validate_structural(&proposal, &ids);
    let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect();
    let mut edges: Vec<(u64, u64, MathEdgeType, String)> = Vec::new();
    for v in &items {
        let shown = v.to_string();
        let (Some(from), Some(to)) = (v["from_node_id"].as_u64(), v["to_node_id"].as_u64()) else {
            judge::record_unresolved("math:proposed_relation", &shown, "a node id that is not a number, so no node of this window");
            continue;
        };
        let label = v["relation"].as_str().unwrap_or("").trim().to_string();
        if !accepted.contains(&(from.to_string(), to.to_string(), label)) {
            judge::record_unresolved("math:proposed_relation", &shown, "not accepted by the structural check: a node id not shown in this window, a pair of one node with itself, or a relation name with no ZSEI mapping");
            continue;
        }
        match map_math_edge_str(v["edge_type"].as_str().unwrap_or("")) {
            Some(edge_type) => edges.push((from, to, edge_type, v["reason"].as_str().unwrap_or("").to_string())),
            None => judge::record_unresolved("math:proposed_relation", &shown, "an edge_type this graph does not hold"),
        }
    }
    edges
}

/// (2026-12-19) The whole graph, in windows that each fit the reading model (every node is in at least one); each proposal is then voted, and a refused one is kept for
/// review in the store the host's meta loop reads. Returns the confirmed ones `(from, to, edge type, reason)`.
async fn infer_semantic_relationships_validated(nodes: &[MathGraphNode]) -> Vec<(u64, u64, MathEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let mut all: Vec<(u64, u64, MathEdgeType, String)> = Vec::new();
    for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
        for e in infer_semantic_relationships_window(&nodes[a..b]).await {
            if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1 && x.2 == e.2) { all.push(e); }
        }
    }
    let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {} ({})", n.node_type, n.label, n.content));
    let (kept, refused) = judge::vote_relations("math:proposed_relation", all, describe, |p: String| async move { ask_math("math:proposed_relation", p, 20).await }).await;
    for (what, why) in refused { judge::record_unresolved("math:proposed_relation", &what, &why); }
    kept
}

/// Cross-relationship linking — ported verbatim from code modality pipeline
/// 101's `link_related_containers` (which mirrors text pipeline 100's), the
/// one honest difference being this modality's own `discovered_via`
/// provenance, "MathAnalysis". Type-blind search + client-side
/// infrastructure-type filter, >= 2 shared keyword/topic terms, real
/// bidirectional SimilarTo edges written via UpdateContainer.
/// The live relevance policy from OZONE_RELEVANCE_POLICY (exported at boot
/// by the host from the KAlgorithms registry's current preset). Falls back
/// to the graph-first defaults when absent (older host binary).
/// (graph_max_depth, neighborhood_shared_floor, seed_shared_floor, preset)
fn relevance_policy() -> (u32, usize, usize, String) {
    if let Ok(raw) = std::env::var("OZONE_RELEVANCE_POLICY") {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            return (
                v.get("graph_max_depth").and_then(|x| x.as_u64()).unwrap_or(2) as u32,
                v.get("neighborhood_shared_floor").and_then(|x| x.as_u64()).unwrap_or(1) as usize,
                v.get("seed_shared_floor").and_then(|x| x.as_u64()).unwrap_or(2) as usize,
                v.get("preset").and_then(|x| x.as_str()).unwrap_or("graph-first").to_string(),
            );
        }
    }
    (2, 1, 2, "graph-first".to_string())
}

async fn link_related_containers(container_id: u64, project_id: u64, own_keywords: &[String], own_topics: &[String]) -> (usize, serde_json::Value) {
    fn is_infrastructure_container_type(t: &str) -> bool {
        matches!(
            t,
            "Root" | "User" | "Workspace" | "Project"
                | "Pipeline"
                | "ModalityRoot" | "MethodologyRoot" | "BlueprintRoot" | "PipelineRoot"
                | "ConsciousnessRoot" | "ExternalRoot" | "PackageRoot"
                | "JurisdictionRoot"
        )
    }

    let mut search_terms: Vec<String> = own_keywords.to_vec();
    search_terms.extend(own_topics.iter().map(|t| t.to_lowercase()));
    search_terms.sort();
    search_terms.dedup();
    if search_terms.is_empty() {
        return (0, serde_json::json!({"skipped": "no search terms"}));
    }

    let search_result = match zsei_query(serde_json::json!({
        "SearchContainersByKeywords": {
            "keywords": search_terms,
            "container_type": Value::Null,
            "strategy": "token" // token-aware + ranked (2026-11-08): no substring flood, best match first
        }
    }))
    .await
    {
        Ok(v) => v,
        Err(e) => {
            eprintln!("link_related_containers: search failed (non-fatal): {}", e);
            return (0, serde_json::json!({"skipped": "keyword search failed", "error": e}));
        }
    };

    let candidate_ids: Vec<u64> = search_result
        .get("Containers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();

    let own_set: HashSet<String> = search_terms.iter().cloned().collect();
    let started = std::time::Instant::now();
    let (walk_depth, nb_floor, seed_floor, preset_name) = relevance_policy();

    // ── Candidate source 1: the relationship neighborhood ──
    // ONE structural Traverse from the project container — real graph edges
    // (parent/child AND explicit Context.relationships, walked by the
    // store's traversal engine). UNCAPPED per user directive: the walk
    // depth is the only bound; max_results is set to an effectively
    // unlimited value and the REAL returned count lands in the metrics so
    // tuning decisions come from measured numbers, never preemptive caps.
    let mut neighborhood: HashMap<u64, u32> = HashMap::new();
    let mut traverse_returned = 0usize;
    if walk_depth > 0 && project_id != 0 {
        match zsei_query(serde_json::json!({
            "Traverse": {
                "start_container": project_id,
                "mode": "Structural",
                "filters": [],
                "max_depth": walk_depth,
                "max_results": 10_000_000u64,
                "budget": { "max_hops": walk_depth, "max_containers": 10_000_000u64, "max_latency_ms": 3_600_000u64 },
                "use_ml": false,
                "include_methodologies": false,
                "include_external_refs": false,
            }
        }))
        .await
        {
            Ok(result) => {
                if let Some(tr) = result.get("TraversalResult") {
                    let containers = tr.get("containers").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let paths = tr.get("paths").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    traverse_returned = containers.len();
                    for (cid, path) in containers.iter().zip(paths.iter()) {
                        if let (Some(id), Some(hops)) = (
                            cid.as_u64(),
                            path.get("hops").and_then(|h| h.as_array()),
                        ) {
                            neighborhood.insert(id, hops.len().saturating_sub(1) as u32);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!(
                    "link_related_containers: relationship walk failed (non-fatal, keyword seeds only): {}",
                    e
                );
            }
        }
    }

    // candidate_ids (keyword seeds, computed above) — source 2: they catch
    // genuinely related containers with NO graph path yet; without them
    // nothing would ever receive its FIRST relationship edge.

    // ── Score: hop-aware, floors from the relevance policy, NO CAPS ──
    // Neighborhood candidates ordered by hop distance first, keyword seeds
    // after; every unique candidate is fetched and scored. Nothing is
    // truncated — the write phase touches every candidate that clears its
    // floor, however many that is.
    // (candidate_id, container_json, context, shared_terms, hops)
    let mut scored: Vec<(u64, serde_json::Value, serde_json::Value, usize, Option<u32>)> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    let mut ordered: Vec<(u64, Option<u32>)> = {
        let mut v: Vec<(u64, Option<u32>)> =
            neighborhood.iter().map(|(id, h)| (*id, Some(*h))).collect();
        v.sort_by_key(|(_, h)| *h);
        v
    };
    for id in &candidate_ids {
        ordered.push((*id, None));
    }

    let mut fetch_failures = 0usize;
    for (candidate_id, hops) in ordered {
        if candidate_id == container_id || !seen.insert(candidate_id) {
            continue;
        }
        let candidate = match zsei_query(serde_json::json!({
            "GetContainer": { "container_id": candidate_id }
        }))
        .await
        {
            Ok(v) => v,
            Err(_) => {
                fetch_failures += 1;
                continue;
            }
        };
        let container_json = candidate.get("Container").cloned().unwrap_or(candidate);

        let candidate_type = container_json
            .pointer("/local_state/metadata/container_type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_infrastructure_container_type(candidate_type) {
            continue;
        }

        let candidate_context = match container_json.pointer("/local_state/context") {
            Some(c) => c.clone(),
            None => continue,
        };
        let candidate_terms: HashSet<String> = candidate_context
            .get("keywords")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .chain(candidate_context.get("topics").and_then(|v| v.as_array()).into_iter().flatten())
            .filter_map(|v| v.as_str())
            .map(|s| s.to_lowercase())
            .collect();

        let shared_count = own_set.intersection(&candidate_terms).count();
        let floor = if hops.is_some() { nb_floor } else { seed_floor };
        if shared_count < floor {
            continue;
        }

        scored.push((candidate_id, container_json, candidate_context, shared_count, hops));
    }

    // Most graph-adjacent first, then strongest overlap.
    scored.sort_by(|a, b| {
        let ha = a.4.unwrap_or(u32::MAX);
        let hb = b.4.unwrap_or(u32::MAX);
        ha.cmp(&hb).then(b.3.cmp(&a.3))
    });

    // Stats captured BEFORE the write loop consumes `scored` — every value
    // counted from what this run actually did.
    let qualified_total = scored.len();
    let qualified_neighborhood = scored.iter().filter(|c| c.4.is_some()).count();
    let shared_max = scored.iter().map(|c| c.3).max().unwrap_or(0);
    let shared_total: usize = scored.iter().map(|c| c.3).sum();

    // ── Write phase: real bidirectional edges, one candidate at a time ──
    let mut wired = 0usize;
    let mut already_linked_skipped = 0usize;
    let mut write_failures = 0usize;
    for (candidate_id, _container_json, candidate_context, shared_count, hops) in scored {
        let mut relationships: Vec<serde_json::Value> = candidate_context
            .get("relationships")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let already_linked = relationships.iter().any(|r| {
            r.get("target_id").and_then(|v| v.as_u64()) == Some(container_id)
        });
        if already_linked {
            already_linked_skipped += 1;
            continue;
        }

        // 2026-11-27: the invented `confidence = (0.3 + 0.15 * shared_count).min(0.9)` is removed (the host retired Relation.confidence; a relation is present or absent)
        // TWO distinct edges: the candidate points at the new graph, the
        // new graph points at the candidate. (Found live: reusing ONE edge
        // object for both sides wrote target_id=container_id into the new
        // graph's OWN relationships — 7 self-loops.)
        let mut new_edge = serde_json::json!({
            "target_id": container_id,
            "relation_type": "SimilarTo",
            "discovered_via": "MathAnalysis"
        });
        let mut reverse_edge = serde_json::json!({
            "target_id": candidate_id,
            "relation_type": "SimilarTo",
            "discovered_via": "MathAnalysis"
        });
        if let Some(h) = hops {
            new_edge["graph_hops"] = serde_json::json!(h);
            reverse_edge["graph_hops"] = serde_json::json!(h);
        }

        // Candidate -> this new container
        relationships.push(new_edge);
        let mut candidate_context_updated = candidate_context.clone();
        candidate_context_updated["relationships"] = serde_json::Value::Array(relationships);
        let update_a = zsei_query(serde_json::json!({
            "UpdateContainer": {
                "container_id": candidate_id,
                "updates": { "metadata": null, "context": candidate_context_updated, "storage": null, "hints": null }
            }
        }))
        .await;

        // This new container -> candidate (bidirectional)
        let own_container = match zsei_query(serde_json::json!({
            "GetContainer": { "container_id": container_id }
        }))
        .await
        {
            Ok(v) => v,
            Err(_) => {
                write_failures += 1;
                continue;
            }
        };
        let own_container_json = own_container.get("Container").cloned().unwrap_or(own_container);
        let own_context = match own_container_json.pointer("/local_state/context") {
            Some(c) => c.clone(),
            None => {
                write_failures += 1;
                continue;
            }
        };
        let mut own_relationships: Vec<serde_json::Value> = own_context
            .get("relationships")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        own_relationships.push(reverse_edge);
        let mut own_context_updated = own_context.clone();
        own_context_updated["relationships"] = serde_json::Value::Array(own_relationships);
        let update_b = zsei_query(serde_json::json!({
            "UpdateContainer": {
                "container_id": container_id,
                "updates": { "metadata": null, "context": own_context_updated, "storage": null, "hints": null }
            }
        }))
        .await;

        if update_a.is_ok() && update_b.is_ok() {
            wired += 1;
        } else {
            write_failures += 1;
            eprintln!(
                "link_related_containers: partial/failed write for {} <-> {} (non-fatal)",
                container_id, candidate_id
            );
        }
    }

    // ── Real captured metrics (user directive: optimize from measured
    // numbers, never preemptive caps) — every value counted from what this
    // run actually did. ──
    let metrics = serde_json::json!({
        "policy_preset": preset_name,
        "graph_max_depth": walk_depth,
        "neighborhood_shared_floor": nb_floor,
        "seed_shared_floor": seed_floor,
        "traverse_containers_returned": traverse_returned,
        "neighborhood_candidates": neighborhood.len(),
        "seed_candidates": candidate_ids.len(),
        "unique_candidates": seen.len(),
        "fetch_failures": fetch_failures,
        "qualified": qualified_total + already_linked_skipped,
        "qualified_neighborhood": qualified_neighborhood,
        "qualified_seeds": qualified_total - qualified_neighborhood + already_linked_skipped,
        "shared_terms_max": shared_max,
        "shared_terms_total": shared_total,
        "already_linked_skipped": already_linked_skipped,
        "edges_written": wired,
        "write_failures": write_failures,
        "duration_ms": started.elapsed().as_millis() as u64,
    });
    (wired, metrics)
}

async fn update_graph(graph_id: u64, updates: MathGraphUpdate) -> Result<MathGraph, String> {
    let mut graph = get_graph(graph_id).await?;
    let now = chrono::Utc::now().to_rfc3339();

    for node in updates.add_nodes {
        graph.nodes.push(node);
    }

    for update_node in updates.update_nodes {
        if let Some(existing) = graph.nodes.iter_mut().find(|n| n.node_id == update_node.node_id) {
            *existing = update_node;
        }
    }

    graph.nodes.retain(|n| !updates.remove_nodes.contains(&n.node_id));

    for edge in updates.add_edges {
        graph.edges.push(edge);
    }

    graph.edges.retain(|e| !updates.remove_edges.contains(&e.edge_id));

    graph.metadata.node_count = graph.nodes.len();
    graph.metadata.edge_count = graph.edges.len();
    graph.updated_at = now;

    // Re-persist so the update is visible to a later invocation — get_graph
    // reads a real file now (see read_graph_container), so an update that
    // only lived in this process's memory would be invisible to the very
    // next CLI call, same class of bug this whole pipeline had before.
    // object_store_path is keyed by the container's ORIGINAL local graph id,
    // not graph_id (which may already be the persisted container id) — look
    // it up rather than assume, since the two only coincide when persistence
    // never happened.
    match get_container_object_store_path(graph_id).await {
        Ok(object_store_path) => {
            let data_dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
            // 5th real occurrence (write side this time) — same fix.
            let full_path = if std::path::Path::new(&object_store_path).is_absolute() {
                object_store_path.clone()
            } else {
                format!("{}/{}", data_dir, object_store_path)
            };
            if let Ok(json) = serde_json::to_string_pretty(&graph) {
                if let Err(e) = std::fs::write(&full_path, json) {
                    eprintln!("Failed to re-persist updated math graph to {}: {}", full_path, e);
                }
            }
        }
        Err(e) => {
            eprintln!("UpdateGraph: could not resolve container {} to re-persist ({}) — update only applied in-memory for this response", graph_id, e);
        }
    }

    Ok(graph)
}

async fn query_graph(graph_id: u64, query: MathQuery) -> Result<QueryResult, String> {
    let graph = get_graph(graph_id).await?;
    let limit = query.limit.unwrap_or(usize::MAX);   // 2026-11-27: no default cap (was 100); a caller states a limit when it wants one

    let (nodes, edges) = match query.query_type {
        MathQueryType::FindVariables => {
            let matching_nodes: Vec<_> = graph.nodes.iter()
                .filter(|n| n.node_type == MathGraphNodeType::Variable)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        MathQueryType::FindAssumptions { active_only } => {
            let matching_nodes: Vec<_> = graph.nodes.iter()
                .filter(|n| n.node_type == MathGraphNodeType::Assumption)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        MathQueryType::GetDependencies { step_number } => {
            if let Some(step_node) = graph.nodes.iter().find(|n| n.step_number == Some(step_number)) {
                let dep_edges: Vec<_> = graph.edges.iter()
                    .filter(|e| e.from_node == step_node.node_id && e.edge_type == MathEdgeType::Uses)
                    .cloned()
                    .collect();

                let dep_node_ids: Vec<_> = dep_edges.iter().map(|e| e.to_node).collect();
                let dep_nodes: Vec<_> = graph.nodes.iter()
                    .filter(|n| dep_node_ids.contains(&n.node_id))
                    .cloned()
                    .collect();

                (dep_nodes, dep_edges)
            } else {
                (vec![], vec![])
            }
        }

        MathQueryType::GetNodesByType { ref node_type } => {
            let matching_nodes: Vec<_> = graph.nodes.iter()
                .filter(|n| n.node_type == *node_type)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        MathQueryType::GetStepsByType { ref step_type } => {
            let matching_nodes: Vec<_> = graph.nodes.iter()
                .filter(|n| {
                    n.node_type == MathGraphNodeType::ProofStep &&
                    n.properties.get("step_type")
                        .and_then(|v| serde_json::from_value::<StepType>(v.clone()).ok())
                        .map(|st| std::mem::discriminant(&st) == std::mem::discriminant(step_type))
                        .unwrap_or(false)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        // 2026-11-27: an unimplemented query type returned ZERO matches as a success (indistinguishable from "nothing matched"); now an error
        ref other => return Err(format!("query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched", other)),
    };

    Ok(QueryResult {
        query_type: format!("{:?}", query.query_type),
        total_matches: nodes.len(),
        nodes,
        edges,
        metadata: HashMap::new(),
    })
}

async fn get_graph(graph_id: u64) -> Result<MathGraph, String> {
    read_graph_container(graph_id).await
}

/// 2026-12-26 (master prompt 0.14, W1.3e): `goal` is what the proof is to establish. An empty goal is NO goal: whether the final step reaches it is then not measured
/// (the rule that one of the two texts contains the other read an empty goal as reached by every proof). With the judge on, whether the final step establishes the
/// goal is asked at `math:goal_reached` with both texts; the rule's reading is kept on the record. `basis` says how each part was obtained and which was not.
async fn check_completeness(
    proof_steps: &[ProofStep],
    goal: &str,
    judge: bool,
) -> Result<CompletenessResult, String> {
    let mut undischarged: Vec<Assumption> = Vec::new();
    let mut active_assumptions: HashSet<usize> = HashSet::new();

    for step in proof_steps {
        // Track assumptions
        for assumption in &step.assumptions {
            active_assumptions.insert(assumption.assumption_id);
        }
        // Track discharges
        for discharged in &step.discharged_assumptions {
            active_assumptions.remove(discharged);
        }
    }

    // Find all undischarged assumptions
    for step in proof_steps {
        for assumption in &step.assumptions {
            if active_assumptions.contains(&assumption.assumption_id) {
                undischarged.push(assumption.clone());
            }
        }
    }

    // Check if the last step establishes the goal. An empty goal, or an empty final step, measures nothing: the containment rule reads an empty text as held by
    // every text, so it is not taken for them.
    let goal_given = !goal.trim().is_empty();
    let last = proof_steps.last().map(|s| s.statement.as_str()).unwrap_or("");
    let rule_says_reached = goal_given && !last.is_empty() && (last.contains(goal) || goal.contains(last));
    let mut judgements: Vec<serde_json::Value> = Vec::new();
    let mut verdict: Option<bool> = None;
    if goal_given && !last.is_empty() && judge {
        let asks = [judge::Nomination {
            id: 0,
            site: "math:goal_reached",
            nominated_by: if rule_says_reached { "one of the final step and the goal contains the other".to_string() } else { "the completeness check of a proof against its goal".to_string() },
            question: format!("The goal a proof is to establish:\n{}\n\nThe final step of the proof states:\n{}\n\nDoes this final step establish the goal?", goal.trim(), last),
        }];
        for (_i, mut record, yes) in judge::judge_nominations(&asks, |site: &str, p: String| ask_math_at(site, p)).await {
            record["goal"] = serde_json::Value::from(goal.trim());
            record["final_step"] = serde_json::Value::from(last);
            record["rule_read"] = serde_json::Value::from(if rule_says_reached { "reached" } else { "not reached" });
            judgements.push(record);
            verdict = Some(yes);
        }
    }

    // whether the goal is established: the judge's verdict where there is one, else the rule's reading; with no goal, not measured
    let goal_reached = if goal_given { verdict.unwrap_or(rule_says_reached) } else { false };

    let is_complete = goal_given && goal_reached && undischarged.is_empty();

    let mut suggestions = Vec::new();
    if !goal_given {
        suggestions.push("No goal was given, so whether the final step establishes it was not measured".to_string());
    } else if verdict == Some(false) {
        suggestions.push("The judge did not confirm that the final step establishes the goal".to_string());
    } else if verdict.is_none() && !rule_says_reached {
        suggestions.push("The final step does not appear to establish the goal (read by text containment; not judged)".to_string());
    }
    for assumption in &undischarged {
        suggestions.push(format!("Assumption {} needs to be discharged", assumption.assumption_id));
    }

    let goal_reached_by = if !goal_given {
        "not measured: no goal was given"
    } else if verdict.is_some() {
        "judge (math:goal_reached): the final step and the goal put to the strength-N yes/no; the rule's own reading is kept on the record"
    } else {
        "rule: one of the final step and the goal contains the other; not judged"
    };
    let basis = serde_json::json!({
        "goal": if goal_given { serde_json::Value::from(goal.trim()) } else { serde_json::Value::Null },
        "goal_reached_by": goal_reached_by,
        "goal_reached_by_the_rule": if goal_given { serde_json::Value::from(rule_says_reached) } else { serde_json::Value::Null },
        "undischarged_assumptions_by": "the assumptions the steps state, less those a later step lists as discharged",
        "missing_steps": "not derived: this check names no missing step",
        "unused_hypotheses": "not looked for",
    });

    Ok(CompletenessResult {
        is_complete,
        goal_reached,
        missing_steps: vec![],
        undischarged_assumptions: undischarged,
        unused_hypotheses: vec![],
        suggestions,
        judgements,
        basis: Some(basis),
    })
}

async fn find_variable_uses(graph_id: u64, variable_name: &str) -> Result<VariableUsesResult, String> {
    let graph = get_graph(graph_id).await?;

    let uses: Vec<VariableUse> = graph.nodes.iter()
        .filter(|n| n.content.contains(variable_name))
        .filter_map(|n| {
            n.step_number.map(|step| VariableUse {
                step_number: step,
                usage_type: if n.node_type == MathGraphNodeType::Variable {
                    VariableUsageType::Definition
                } else {
                    VariableUsageType::Reference
                },
                context: n.content.clone(),
            })
        })
        .collect();

    let definition = graph.nodes.iter()
        .find(|n| n.node_type == MathGraphNodeType::Variable && n.label == variable_name)
        .and_then(|n| {
            n.step_number.map(|step| VariableDefinition {
                step_number: step,
                definition: n.content.clone(),
                var_type: VariableType::Unknown,
            })
        });

    Ok(VariableUsesResult {
        variable_name: variable_name.to_string(),
        uses,
        definition,
        scope: None,
    })
}

async fn trace_derivation(graph_id: u64, from_step: u64, to_step: u64) -> Result<DerivationPath, String> {
    let graph = get_graph(graph_id).await?;

    // Simple BFS to find path
    let mut visited = HashSet::new();
    let mut queue = vec![(to_step, vec![to_step])];
    let mut result_path = Vec::new();

    while let Some((current, path)) = queue.pop() {
        if current == from_step {
            result_path = path;
            break;
        }

        if visited.contains(&current) {
            continue;
        }
        visited.insert(current);

        // Find edges leading to current
        for edge in &graph.edges {
            if edge.to_node == current && edge.edge_type == MathEdgeType::Uses {
                let mut new_path = path.clone();
                new_path.push(edge.from_node);
                queue.push((edge.from_node, new_path));
            }
        }
    }

    result_path.reverse();

    Ok(DerivationPath {
        from_step,
        to_step,
        path_length: result_path.len(),
        path: result_path,
        dependencies: vec![],
    })
}

/// Append one real ZSEI Relation (RelatedTo, discovered_via Manual — this is
/// an explicit LinkToModality call, not something inferred) to a container's
/// existing `context.relationships`, preserving every other context field
/// exactly (ContainerUpdate.context is a full replace, not a merge, so the
/// current context has to be read back first). Real RelationType has no
/// variant granular enough for CrossModalityRelation's specific labels
/// (ImplementedBy/DescribedBy/etc) — LinkResult still reports the real,
/// specific label in its own response; only the stored ZSEI relation is the
/// coarser RelatedTo.
async fn add_relationship(container_id: u64, target_id: u64) -> Result<(), String> {
    let existing = zsei_query(serde_json::json!({
        "GetContainer": { "container_id": container_id }
    }))
    .await?;
    let mut context = existing
        .get("Container")
        .and_then(|c| c.get("local_state"))
        .and_then(|l| l.get("context"))
        .cloned()
        .ok_or_else(|| format!("Container {} has no local_state.context", container_id))?;

    let relationships = context
        .get_mut("relationships")
        .and_then(|r| r.as_array_mut())
        .ok_or_else(|| format!("Container {} context.relationships is not an array", container_id))?;

    // Idempotency guard: a repeated walk must not keep appending the same
    // edge. Identity is (target_id, relation_type, discovered_via) — the
    // exact triple this function always writes — so a genuinely different
    // relation to the same target (a different relation_type/discovered_via)
    // is still free to coexist.
    let already_present = relationships.iter().any(|r| {
        r.get("target_id").and_then(|v| v.as_u64()) == Some(target_id)
            && r.get("relation_type").and_then(|v| v.as_str()) == Some("RelatedTo")
            && r.get("discovered_via").and_then(|v| v.as_str()) == Some("Manual")
    });
    if already_present {
        return Ok(());
    }

    relationships.push(serde_json::json!({
        "target_id": target_id,
        "relation_type": "RelatedTo",
        "discovered_via": "Manual"
    }));

    zsei_query(serde_json::json!({
        "UpdateContainer": {
            "container_id": container_id,
            "updates": { "context": context }
        }
    }))
    .await?;
    Ok(())
}

async fn link_to_modality(
    math_graph_id: u64,
    target_graph_id: u64,
    _target_modality: &str,
    relationship: CrossModalityRelation,
) -> Result<LinkResult, String> {
    // Real, bidirectional ZSEI relationship — both containers must actually
    // exist; this used to unconditionally fabricate a "success" LinkResult
    // for any graph_id, real or not, with nothing behind it. An honest
    // error here (e.g. target_graph_id from a different modality that was
    // never persisted) is correct behavior, not a regression.
    add_relationship(math_graph_id, target_graph_id).await?;
    add_relationship(target_graph_id, math_graph_id).await?;

    Ok(LinkResult {
        link_id: generate_graph_id(),
        source_graph_id: math_graph_id,
        target_graph_id,
        relationship: format!("{:?}", relationship),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// 2026-12-30 (C2, ZCode's plan of 2026-12-12 "7 gen-1 honest zeros made real"): the semantic hook, built. It had answered "not built" since 2026-11-27 (and before that it returned
/// invented counts). `OnGraphCreated` and `OnInferRelationships` run the voted inference this crate's graph build already has (`infer_semantic_relationships_validated`: every node,
/// in windows sized to the reading model, each proposal checked against the node ids and voted, a refused one kept for review) over the STORED graph and append the confirmed edges
/// to the file; a repeat adds nothing twice. `OnEdgeCompletion` drops the edges whose ends are no nodes. `OnCrossModalityLink` carries no target graph in this crate's hook, so there
/// is nothing for it to write (`LinkToModality`, which names both graphs, writes the link): it says so and succeeds at nothing. Never a success with no work. The graph's file is the
/// one the container names (`object_store_path`), as `read_graph_container` finds it.
async fn trigger_semantic_hook(
    graph_id: u64,
    hook_type: ZSEIHookType,
    _options: HookOptions,
) -> Result<HookResult, String> {
    let start_time = std::time::Instant::now();

    let graph = get_graph(graph_id).await?;
    let nodes_processed = graph.nodes.len();
    let object_store_path = get_container_object_store_path(graph_id).await?;
    let data_dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = if std::path::Path::new(&object_store_path).is_absolute() { std::path::PathBuf::from(&object_store_path) } else { std::path::Path::new(&data_dir).join(&object_store_path) };
    let mut edges_added = 0usize;
    let mut errors: Vec<String> = Vec::new();
    match hook_type {
        ZSEIHookType::OnGraphCreated | ZSEIHookType::OnInferRelationships => {
            // the long step (every node, in windows, each proposal voted): nothing is written while it runs
            let confirmed = infer_semantic_relationships_validated(&graph.nodes).await;
            let new_edges: Vec<stored_edges::NewEdge> = confirmed
                .into_iter()
                .map(|(from, to, edge_type, evidence)| {
                    let mut properties = serde_json::Map::new();
                    properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (math:proposed_relation), by the hook OnInferRelationships"));
                    properties.insert("judged".to_string(), Value::from(true));
                    properties.insert("evidence".to_string(), Value::from(evidence));
                    stored_edges::NewEdge { from, to, edge_type: serde_json::to_value(&edge_type).unwrap_or(Value::Null), properties }
                })
                .collect();
            // the file is read again at the write: a judged pass or an update that wrote it while the votes ran is kept
            match stored_edges::append_edges(&path, new_edges, true) {
                Ok(n) => edges_added = n,
                Err(e) => errors.push(e),
            }
        }
        ZSEIHookType::OnEdgeCompletion => {
            if let Err(e) = stored_edges::drop_dangling_edges(&path) {
                errors.push(e);
            }
        }
        ZSEIHookType::OnCrossModalityLink => {
            errors.push("OnCrossModalityLink names no target graph in this crate's hook: the link is written by LinkToModality, which names both graphs (nothing was done here)".to_string());
        }
    }

    Ok(HookResult {
        hook_type,
        success: errors.is_empty(),
        nodes_processed,
        edges_added,
        annotations_added: 0,
        processing_time_ms: start_time.elapsed().as_millis() as u64,
        errors,
    })
}

fn generate_graph_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    duration.as_nanos() as u64 % 1_000_000_000
}

// ============================================================================
// CLI ENTRY POINT
// ============================================================================

/// The host invokes every pipeline binary with `--input <json> --execution-id
/// ...` (see PipelineExecutor::invoke_pipeline) — never a bare positional
/// arg. This pipeline previously read `args[1]` directly, so any real
/// invocation from the host got the literal string "--input" as its "JSON"
/// and failed instantly — confirmed live: this pipeline had never actually
/// been built or run before (same starting state code modality was in
/// before this exact bug class was found and fixed there). The host also
/// wraps the action payload in a {"data": ..., "context": ...} envelope
/// before serializing it to --input, so that needs unwrapping too — see
/// code/text modality's identical parse_cli_input. A bare positional JSON
/// arg is kept as a fallback for standalone/manual testing.
fn parse_cli_input() -> Result<Value, String> {
    let args: Vec<String> = env::args().collect();
    let mut input_json: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = Some(args[i + 1].strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| args[i + 1].clone()) /* `@path`: an input over 100 KB is staged in a file by the host */);
            i += 2;
        } else {
            i += 1;
        }
    }
    let raw = match input_json {
        Some(s) => s,
        None => match args.get(1).cloned() {
            Some(p) => p,
            None => {
                // 2026-11-30 (test pass): no --input and no positional arg → read the action from STDIN (the graph-mcp extractors call this way;
                // every other pipeline got this fallback 2026-11-26 — math was missed and printed usage with exit 0, which the caller read as no JSON)
                use std::io::Read;
                let mut buf = String::new();
                std::io::stdin().read_to_string(&mut buf).map_err(|e| format!("stdin unreadable: {e}"))?;
                if buf.trim().is_empty() {
                    return Err(format!("Usage: {} --input <json> --execution-id <id>  (or JSON on stdin, or a bare positional JSON arg)", args.get(0).cloned().unwrap_or_else(|| "math_analysis".to_string())));
                }
                buf
            }
        },
    };
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("Failed to parse input JSON: {}", e))?;
    Ok(v.get("data").cloned().unwrap_or(v))
}

#[tokio::main]
async fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("math", source_graph::record_starts, judge::confirm_blocking) {
        return;
    }
    let input: Value = match parse_cli_input() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            eprintln!("Pipeline: {} v{}", PIPELINE_NAME, PIPELINE_VERSION);
            std::process::exit(1);
        }
    };
    graph_enrich::remember_input(&input.to_string()); // 2026-12-18: the creation's own input is kept for the judged pass of its graph

    match execute(input).await {
        Ok(output) => {
            println!("{}", serde_json::to_string_pretty(&output).unwrap());
        }
        Err(e) => {
            let error_output = serde_json::json!({
                "success": false,
                "action": "unknown",
                "result": null,
                "error": e,
                "metadata": {
                    "pipeline_id": PIPELINE_ID,
                    "pipeline_version": PIPELINE_VERSION,
                    "processing_time_ms": 0,
                    "timestamp": chrono::Utc::now().to_rfc3339()
                }
            });
            println!("{}", serde_json::to_string_pretty(&error_output).unwrap());
            std::process::exit(1);
        }
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {

    #[test]
    fn mexpr_evaluates_real_arithmetic_and_rejects_the_rest() {
        let ex = mexpr::parse("2+3*4^2").unwrap();
        assert_eq!(mexpr::eval(&ex, &|_| None).unwrap(), 50.0);
        assert!(mexpr::exact_integer(&ex));
        let ex = mexpr::parse("-2^2").unwrap(); // unary minus binds looser than ^ here: -(2^2)
        assert_eq!(mexpr::eval(&ex, &|_| None).unwrap(), -4.0);
        let ex = mexpr::parse("sqrt(x)+pi*0").unwrap();
        assert!((mexpr::eval(&ex, &|n| if n == "x" { Some(9.0) } else { None }).unwrap() - 3.0).abs() < 1e-12);
        assert!(mexpr::eval(&mexpr::parse("1/0").unwrap(), &|_| None).is_err());
        assert!(mexpr::eval(&mexpr::parse("y+1").unwrap(), &|_| None).is_err()); // unbound, never silently 0
        assert!(mexpr::parse("\\frac{1}{2}").is_err()); // LaTeX is not plain arithmetic
    }

    #[test]
    fn mexpr_simplifies_identities_and_folds_constants() {
        let mut log = Vec::new();
        let out = mexpr::simplify(&mexpr::parse("x*1+0*y+2*3").unwrap(), &mut log);
        assert_eq!(mexpr::to_string(&out), "x+6");
        assert!(!log.is_empty());
        let mut none = Vec::new();
        let same = mexpr::simplify(&mexpr::parse("x+y").unwrap(), &mut none);
        assert_eq!(mexpr::to_string(&same), "x+y");
        assert!(none.is_empty());
    }

    #[test]
    fn mexpr_identifiers_exclude_functions_and_constants() {
        let ex = mexpr::parse("sin(x)+pi*y").unwrap();
        let mut ids = Vec::new();
        mexpr::identifiers(&ex, &mut ids);
        assert_eq!(ids, vec!["x".to_string(), "y".to_string()]);
    }
    use super::*;

    #[tokio::test]
    async fn test_parse_expression() {
        let input = serde_json::json!({
            "action": {
                "type": "ParseExpression",
                "expression": "x^2 + 2*x + 1 = 0",
                "format": "LaTeX",
                "extract_variables": true,
                "simplify": false
            }
        });

        let result = execute(input).await;
        assert!(result.is_ok());

        let output: MathModalityOutput = serde_json::from_value(result.unwrap()).unwrap();
        assert!(output.success);
        assert_eq!(output.action, "ParseExpression");
    }

    #[tokio::test]
    async fn test_analyze_proof() {
        let proof = r#"
            Let x be an arbitrary real number.
            Assume x > 0.
            Then x^2 > 0.
            Therefore, for all x > 0, x^2 > 0.
        "#;

        let input = serde_json::json!({
            "action": {
                "type": "AnalyzeProof",
                "proof": proof,
                "format": "Plain",
                "verify": false,
                "check_completeness": true
            }
        });

        let result = execute(input).await;
        assert!(result.is_ok());

        let output: MathModalityOutput = serde_json::from_value(result.unwrap()).unwrap();
        assert!(output.success);
        assert_eq!(output.action, "AnalyzeProof");
    }

    /// 2026-09-22 graph audit regression test: `extract_step_references` must
    /// never fabricate a citation the step's own text doesn't actually contain.
    #[test]
    fn test_extract_step_references_no_fabrication() {
        // No citation anywhere in the text -> empty, NOT defaulted to i-1.
        assert_eq!(extract_step_references("Then x^2 > 0.", 3), Vec::<usize>::new());

        // Explicit numbered citation to a non-adjacent earlier step resolves
        // to that real step, not to the immediately preceding one.
        assert_eq!(extract_step_references("Using step 1, we get x^2 > 0.", 4), vec![1]);

        // Bare "(N)" mid-statement citation.
        assert_eq!(extract_step_references("Substituting from (2) gives the result.", 5), vec![2]);

        // A leading "(N)" reads as an enumeration marker, not a citation.
        assert_eq!(extract_step_references("(1) First we assume x > 0.", 3), Vec::<usize>::new());

        // Implicit back-reference phrase resolves to the immediately
        // preceding step — grounded in real text, unlike the old default.
        assert_eq!(extract_step_references("As shown above, the result follows.", 4), vec![3]);

        // A citation to a step number >= the current step isn't a valid
        // earlier reference and must not be returned.
        assert_eq!(extract_step_references("See step 5 for details.", 3), Vec::<usize>::new());
    }

    /// 2026-09-22 graph audit regression test: the worst finding — every
    /// proof step's dependency was hardcoded to the immediately preceding
    /// step regardless of content. Proves a non-adjacent citation resolves
    /// correctly and an uncited step stays honestly empty.
    #[tokio::test]
    async fn test_analyze_proof_does_not_fabricate_dependencies() {
        let proof = "Let x be an integer.\nLet y be an integer.\nUsing step 1, x is real.";
        let analysis = analyze_proof(proof, MathFormat::Plain, false, false, false, None).await.unwrap();

        assert_eq!(analysis.steps.len(), 3);
        assert_eq!(analysis.steps[0].dependencies, Vec::<usize>::new());
        // Step 2 has no citation in its own text -> must stay empty, not [1]
        // (the old bug would have fabricated a dependency on step 1 here).
        assert_eq!(analysis.steps[1].dependencies, Vec::<usize>::new());
        // Step 3 cites step 1 explicitly -> must resolve to [1], not the old
        // fabricated [2] (blind immediately-preceding-step default).
        assert_eq!(analysis.steps[2].dependencies, vec![1]);

        // Structural presentation order must still be recoverable via the
        // graph (FollowsStep), independent of and in addition to real
        // content citations (Uses) — the two facts stay separate.
        let graph_analysis = MathAnalysisResult {
            analysis_type: MathAnalysisType::Proof,
            parse_result: None,
            proof_analysis: Some(analysis),
        };
        let graph = create_graph(graph_analysis, 1, None, false, false, None).await.unwrap();
        let follows_count = graph.edges.iter().filter(|e| e.edge_type == MathEdgeType::FollowsStep).count();
        let uses_count = graph.edges.iter().filter(|e| e.edge_type == MathEdgeType::Uses).count();
        assert_eq!(follows_count, 2); // step2->step1, step3->step2 (unconditional order)
        assert_eq!(uses_count, 1);    // only step3->step1 (real cited content dependency)
    }

    #[tokio::test]
    async fn test_create_graph_from_proof() {
        let analysis = MathAnalysisResult {
            analysis_type: MathAnalysisType::Proof,
            parse_result: None,
            proof_analysis: Some(ProofAnalysis {
                title: Some("Test Proof".to_string()),
                statement: "x > 0 implies x^2 > 0".to_string(),
                steps: vec![
                    ProofStep {
                        step_number: 1,
                        statement: "Let x > 0".to_string(),
                        justification: Justification {
                            justification_type: JustificationType::Given,
                            rule_name: None,
                            explanation: None,
                            referenced_steps: vec![],
                            evidence: None,
                            judged: None,
                        },
                        dependencies: vec![],
                        introduced_variables: vec![Variable {
                            name: "x".to_string(),
                            var_type: VariableType::Real,
                            constraints: vec!["x > 0".to_string()],
                            scope: None,
                            quantifier: None,
                            initial_value: None,
                        }],
                        assumptions: vec![],
                        discharged_assumptions: vec![],
                        step_type: StepType::Given,
                    },
                    ProofStep {
                        step_number: 2,
                        statement: "x^2 > 0".to_string(),
                        justification: Justification {
                            justification_type: JustificationType::Algebraic,
                            rule_name: Some("positive_square".to_string()),
                            explanation: Some("Product of positive numbers is positive".to_string()),
                            referenced_steps: vec![1],
                            evidence: None,
                            judged: None,
                        },
                        dependencies: vec![1],
                        introduced_variables: vec![],
                        assumptions: vec![],
                        discharged_assumptions: vec![],
                        step_type: StepType::Conclusion,
                    },
                ],
                axioms_used: vec![],
                theorems_used: vec![],
                definitions_used: vec![],
                is_valid: true,
                gaps: vec![],
                proof_technique: ProofTechnique::Direct,
                scope_tree: None,
                dependencies: vec![StepDependency {
                    from_step: 1,
                    to_step: 2,
                    dependency_type: DependencyType::Uses,
                }],
                content_keywords: vec![],
                step_verifications: vec![],
                completeness: None,
                claim_judgements: vec![],
                not_obtained: None,
            }),
        };

        let graph = create_graph(analysis, 1, Some("Test".to_string()), false, false, None).await.unwrap();

        assert!(!graph.nodes.is_empty());
        assert!(!graph.edges.is_empty());
        assert_eq!(graph.metadata.proof_steps, 2);
        assert_eq!(graph.metadata.variables_count, 1);
    }

    /// T-M2 (GRAPH_TEST_PLAN §5) — cross-process retrieval, durable half of
    /// the reference implementation all other modalities copy: the persisted
    /// file bakes the REAL container id into its own graph_id (not the local
    /// placeholder) and round-trips intact from disk in a fresh data dir.
    /// The HTTP half (GetContainer -> object_store_path -> read) was proven
    /// live 2026-09-19 with container 30392 (real keywords, real parentage);
    /// what a unit test can honestly pin is this file contract.
    #[test]
    fn t_m2_persisted_file_bakes_container_id_and_round_trips() {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        let dir = std::env::temp_dir().join(format!(
            "ozone_t_m2_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::env::set_var("OZONE_ZSEI_DATA_DIR", &dir);

        let local_id: u64 = 1789819000000000001;
        let container_id: u64 = 778003;
        let mut graph_json = serde_json::json!({
            "graph_id": local_id,
            "name": "t-m2 round trip",
            "nodes": [],
            "edges": [],
            "metadata": { "node_count": 0, "edge_count": 0, "proof_steps": 0, "variables_count": 0 },
            "created_at": "2026-09-19T00:00:00+00:00",
            "updated_at": "2026-09-19T00:00:00+00:00",
            "semantic_enriched": false,
            "cross_modal_links": 0,
        });

        // The reference pattern under test (persist_graph_container's own
        // sequence): bake the real container id BEFORE writing the file.
        if let Some(obj) = graph_json.as_object_mut() {
            obj.insert("graph_id".to_string(), serde_json::json!(container_id));
        }
        write_graph_json_file(local_id, &graph_json).expect("write must succeed");

        // "Fresh process": read the file back by path and verify the baked id.
        let path = dir.join(format!("graphs/math_{}.json", local_id));
        let raw = std::fs::read_to_string(&path).expect("persisted file must exist");
        let read_back: serde_json::Value = serde_json::from_str(&raw).expect("must parse");
        assert_eq!(
            read_back.get("graph_id").and_then(|v| v.as_u64()),
            Some(container_id),
            "file must carry the real container id, not the local placeholder"
        );

        std::env::remove_var("OZONE_ZSEI_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let out = results_as_analysis(serde_json::json!({ "success": true, "action": "AnalyzeProof", "result": { "is_valid": true } }));
        assert_eq!(out["analysis"], serde_json::json!({ "analysis_type": "Proof", "parse_result": null, "proof_analysis": { "is_valid": true } }));
        assert!(results_as_analysis(serde_json::json!({ "success": true, "action": "Evaluate", "result": {} })).get("analysis").is_none());
    }

    /// 2026-12-26: an `AnalyzeContent` result already is the analysis; it is carried as it is
    #[test]
    fn an_analyzed_content_result_is_carried_as_the_analysis() {
        let out = results_as_analysis(serde_json::json!({ "success": true, "action": "AnalyzeContent", "result": { "analysis_type": "Mixed", "parse_result": {"k": 1}, "proof_analysis": {"is_valid": false} } }));
        assert_eq!(out["analysis"]["analysis_type"], "Mixed");
        assert_eq!(out["analysis"]["parse_result"]["k"], 1);
        assert_eq!(out["analysis"]["proof_analysis"]["is_valid"], false);
    }
}

#[cfg(test)]
mod stated_variable_type_tests {
    use super::*;
    #[test] fn a_stated_number_set_is_read_and_an_unconstrained_variable_is_not_typed() {
        assert!(matches!(stated_variable_type("x \\in \\mathbb{R}, y > 0", "x"), Some(VariableType::Real)));
        assert!(matches!(stated_variable_type("for n ∈ ℕ", "n"), Some(VariableType::Natural)));
        assert!(matches!(stated_variable_type("Let z be a complex number", "z"), Some(VariableType::Complex)));
        // 2026-12-26: the adjective between the article and the kind
        assert!(matches!(stated_variable_type("Let x be an arbitrary real number", "x"), Some(VariableType::Real)));
        assert!(matches!(stated_variable_type("let n be a fixed integer", "n"), Some(VariableType::Integer)));
        assert!(stated_variable_type("x + y = 2", "x").is_none());
        assert!(stated_variable_type("ax \\in \\mathbb{R}", "x").is_none());
    }
}

/// 2026-12-26 (master prompt 0.14, W1.3e): the proof analysis reads what the steps state, runs what the flags name, and says what it did not obtain.
/// None of these asks a model: they run with the judge off and read the rule's readings, the counts and the kept records.
#[cfg(test)]
mod proof_analysis_tests {
    use super::*;

    fn given_step(number: usize, statement: &str) -> ProofStep {
        ProofStep { step_number: number, statement: statement.to_string(), justification: Justification { justification_type: JustificationType::Given, rule_name: None, explanation: None, referenced_steps: vec![], evidence: None, judged: None }, dependencies: vec![], introduced_variables: vec![], assumptions: vec![], discharged_assumptions: vec![], step_type: StepType::Given }
    }

    /// The three detectors are called (every step came back with its three lists empty): a variable, an assumption, and the assumption a contradiction closes.
    #[tokio::test]
    async fn a_step_states_its_variable_and_its_assumption_and_a_contradiction_closes_it() {
        let proof = "Theorem: If x is real then x^2 >= 0.\nLet x be an arbitrary real number.\nAssume, for contradiction, that x^2 < 0.\nThen x is not real, which contradicts step 2.\nHence x^2 >= 0.";
        let analysis = analyze_proof(proof, MathFormat::Plain, false, false, false, None).await.unwrap();
        assert_eq!(analysis.steps.len(), 5);
        assert_eq!(analysis.statement, "Theorem: If x is real then x^2 >= 0.");
        assert!(matches!(analysis.proof_technique, ProofTechnique::Contradiction));
        // step 2: a variable, typed from its own words
        assert_eq!(analysis.steps[1].introduced_variables.len(), 1);
        assert_eq!(analysis.steps[1].introduced_variables[0].name, "x");
        assert!(matches!(analysis.steps[1].introduced_variables[0].var_type, VariableType::Real));
        // step 3: an assumption made for a contradiction. Its own words ("for contradiction") do not make it a step that closes one.
        assert_eq!(analysis.steps[2].assumptions.len(), 1);
        assert_eq!(analysis.steps[2].assumptions[0].assumption_id, 3);
        assert!(matches!(analysis.steps[2].assumptions[0].assumption_type, AssumptionType::Contradiction));
        assert!(matches!(analysis.steps[2].step_type, StepType::Assumption));
        assert!(matches!(analysis.steps[2].justification.justification_type, JustificationType::Hypothesis));
        assert!(analysis.steps[2].discharged_assumptions.is_empty());
        // step 4 states a contradiction: it closes the assumption in force, though the step it cites states none, and the assumption's range ends there
        assert!(matches!(analysis.steps[3].step_type, StepType::Contradiction));
        assert_eq!(analysis.steps[3].discharged_assumptions, vec![3]);
        assert_eq!(analysis.steps[2].assumptions[0].scope_end, Some(4));
        assert!(analysis.steps[3].justification.evidence.as_deref().unwrap().contains("contradiction"));
        // the scope tree is built from it
        let tree = analysis.scope_tree.as_ref().expect("the scope tree is built from what the steps state");
        let scope = tree.scopes.get("assumption-3").expect("the assumption has a scope");
        assert_eq!(scope.step_range, (3, 4));
        // nothing was judged: each claim is counted by site, and the two checks the call did not ask for are named
        assert!(analysis.claim_judgements.is_empty());
        let not_obtained = analysis.not_obtained.as_ref().unwrap();
        let by_site = not_obtained["claims_not_judged"]["by_site"].as_object().unwrap();
        for (site, count) in [("math:step_type", 5), ("math:justification", 5), ("math:variable_introduced", 1), ("math:variable_type", 1), ("math:assumption_stated", 1), ("math:assumption_type", 1), ("math:proof_technique", 1), ("math:statement_proved", 1)] {
            assert_eq!(by_site.get(site).and_then(|n| n.as_u64()), Some(count), "{site}");
        }
        assert!(not_obtained.get("verification").is_some());
        assert!(not_obtained.get("completeness").is_some());
    }

    /// A technique no word of the text names is Unknown: `Direct` was returned for every proof without a keyword.
    #[tokio::test]
    async fn a_technique_no_word_names_is_unknown() {
        let analysis = analyze_proof("Let x be 1.\nThen x is 1.", MathFormat::Plain, false, false, false, None).await.unwrap();
        assert!(matches!(analysis.proof_technique, ProofTechnique::Unknown));
        let not_obtained = analysis.not_obtained.as_ref().unwrap();
        assert_eq!(not_obtained["claims_not_judged"]["by_site"].get("math:proof_technique"), None);
        assert_eq!(not_obtained["proof_technique_basis"]["rests_on"], "no word of the text names a technique");
    }

    /// `verify` and `check_completeness` run what the crate has (they were an error and a dropped flag). Without the judge each assumption says it was not judged.
    #[tokio::test]
    async fn verification_and_completeness_run_when_asked() {
        let proof = "Let n be a natural number.\nAssume n is even.\nThen 2 divides n, by step 2.\nTherefore 2 divides n.";
        let analysis = analyze_proof(proof, MathFormat::Plain, true, true, false, Some("2 divides n")).await.unwrap();
        assert_eq!(analysis.step_verifications.len(), analysis.steps.len());
        // no step has an error: each cites only steps that exist
        assert!(analysis.step_verifications.iter().all(|v| v.result.errors.is_empty()));
        // the step that states an assumption: its detail says the judge was not asked, and the step is Uncertain for it
        assert!(matches!(analysis.step_verifications[1].result.status, ValidationStatus::Uncertain));
        assert!(analysis.step_verifications[1].result.details.iter().any(|d| d.message.starts_with("not judged")));
        assert!(analysis.step_verifications[1].result.judgements.is_empty());
        assert!(analysis.step_verifications[1].result.not_judged.is_some());
        assert!(analysis.step_verifications[0].result.is_valid);
        // the proof is not valid: one step is not Valid
        assert!(!analysis.is_valid);
        assert!(analysis.not_obtained.as_ref().unwrap().get("verification").is_none());
        // the completeness check ran against the goal: reached by the rule (not judged), and one assumption is never discharged
        let completeness = analysis.completeness.as_ref().expect("the completeness check was asked for");
        assert!(completeness.goal_reached);
        assert!(!completeness.is_complete);
        assert_eq!(completeness.undischarged_assumptions.len(), 1);
        assert!(completeness.judgements.is_empty());
        assert_eq!(completeness.basis.as_ref().unwrap()["goal_reached_by_the_rule"], serde_json::json!(true));
        // that assumption is a gap
        assert_eq!(analysis.gaps.len(), 1);
        assert_eq!(analysis.gaps[0].step_number, 2);
    }

    /// An empty goal is no goal: the rule (one text contains the other) read it as reached by every proof.
    #[tokio::test]
    async fn an_empty_goal_is_not_a_reached_goal() {
        let steps = vec![given_step(1, "x > 0")];
        let none = check_completeness(&steps, "   ", false).await.unwrap();
        assert!(!none.goal_reached);
        assert!(!none.is_complete);
        assert!(none.suggestions.iter().any(|s| s.contains("No goal was given")));
        assert_eq!(none.basis.as_ref().unwrap()["goal"], serde_json::Value::Null);
        let read = check_completeness(&steps, "x > 0", false).await.unwrap();
        assert!(read.goal_reached);
        assert!(read.judgements.is_empty());
    }

    /// `VerifyStep` without the judge says so for the assumption it would have asked about, and keeps the step's state beside `is_valid`.
    #[tokio::test]
    async fn a_verification_without_the_judge_says_what_it_did_not_ask() {
        let mut step = given_step(2, "Assume n is even.");
        step.assumptions.push(Assumption { assumption_id: 2, statement: "n is even".to_string(), scope_start: 2, scope_end: None, assumption_type: AssumptionType::Direct });
        let context = ProofContext { previous_steps: vec![given_step(1, "n is a natural number.")], available_axioms: vec![], available_theorems: vec![], available_definitions: vec![], current_scope: None, active_assumptions: vec![] };
        let result = verify_step(&step, &context, None, false).await.unwrap();
        assert!(result.is_valid);
        assert!(matches!(result.status, ValidationStatus::Uncertain));
        assert!(result.judgements.is_empty());
        assert_eq!(result.not_judged.as_ref().unwrap()["assumption_introduction"], serde_json::json!(1));
        assert_eq!(result.scope, VERIFY_SCOPE);
    }

    /// What was not judged is said: a fragment the rule did not read is counted, and the text it was read from stays on the result.
    #[tokio::test]
    async fn a_fragment_left_unjudged_is_counted() {
        let out = execute(serde_json::json!({ "action": { "type": "ParseExpression", "expression": "x \\foo{3} + y", "format": "LaTeX", "extract_variables": true, "simplify": false } })).await.unwrap();
        assert_eq!(out["success"], serde_json::json!(true));
        let parse: ParseResult = serde_json::from_value(out["result"].clone()).unwrap();
        assert!(parse.judgements.is_empty());
        assert!(parse.not_judged.as_ref().expect("a fragment was left unjudged")["unread_fragment"].as_u64().unwrap() >= 1);
        assert_eq!(parse.source, "x \\foo{3} + y");
        // the result is also carried as the analysis the graph build reads
        assert_eq!(out["analysis"]["analysis_type"], "Expression");
    }

    /// The host's action: a document is read as one expression AND as a proof; one line is one expression only.
    #[tokio::test]
    async fn analyze_content_reads_a_document_both_ways() {
        let content = "Theorem: x + 0 = x.\nLet x be a real number.\nBy the identity property, x + 0 = x.\nHence x + 0 = x.";
        let out = execute(serde_json::json!({ "action": { "type": "AnalyzeContent", "content": content, "format": "Plain" } })).await.unwrap();
        assert_eq!(out["action"], "AnalyzeContent");
        let analysis: MathAnalysisResult = serde_json::from_value(out["analysis"].clone()).unwrap();
        assert!(matches!(analysis.analysis_type, MathAnalysisType::Mixed));
        assert_eq!(analysis.parse_result.as_ref().unwrap().source, content);
        let proof = analysis.proof_analysis.expect("more than one line is read as a proof");
        assert_eq!(proof.steps.len(), 4);
        assert_eq!(out["analysis"]["proof_analysis"]["steps"].as_array().unwrap().len(), 4);
        let one = execute(serde_json::json!({ "action": { "type": "AnalyzeContent", "expression": "x + 1 = 2", "format": "Plain" } })).await.unwrap();
        let analysis: MathAnalysisResult = serde_json::from_value(one["analysis"].clone()).unwrap();
        assert!(matches!(analysis.analysis_type, MathAnalysisType::Expression));
        assert!(analysis.proof_analysis.is_none());
    }

    /// A structural build lists a step's type and justification (and the variable it introduces) as pending — they were written as settled — and a verdict the
    /// analysis already kept is written beside them instead of being asked for again.
    #[tokio::test]
    async fn a_step_type_is_pending_in_a_structural_build_and_kept_when_already_judged() {
        let proof = analyze_proof("Let x be 1.\nThen x is 1.", MathFormat::Plain, false, false, false, None).await.unwrap();
        let build = |proof: ProofAnalysis| async move {
            create_graph(MathAnalysisResult { analysis_type: MathAnalysisType::Proof, parse_result: None, proof_analysis: Some(proof) }, 1, None, false, false, None).await.unwrap()
        };
        let step_one = |graph: &MathGraph| graph.nodes.iter().find(|n| n.node_type == MathGraphNodeType::ProofStep && n.step_number == Some(1)).cloned().unwrap();
        let graph = build(proof.clone()).await;
        let step = step_one(&graph);
        let pending = step.properties["pending_judgements"].as_array().unwrap().clone();
        assert!(pending.iter().any(|p| p["judgement_site"] == "math:step_type" && p["property"] == "step_type"));
        assert!(pending.iter().any(|p| p["judgement_site"] == "math:justification" && p["property"] == "justification"));
        assert!(pending.iter().any(|p| p["judgement_site"] == "math:variable_introduced" && p["property"].is_null()));
        assert!(step.properties.get("step_type_judged").is_none());
        let defines = graph.edges.iter().find(|e| e.edge_type == MathEdgeType::Defines).expect("step 1 introduces x");
        assert!(defines.properties.get("judged").is_none());
        // a verdict the analysis kept: written beside the claim, and that claim is not listed again
        let mut judged = proof;
        judged.claim_judgements.push(serde_json::json!({ "judgement_site": "math:step_type", "claim": "step_type", "step": 1, "subject": "Given", "nominated_by": "it is the first step of the proof", "question": "(asked in the analysis)", "verdict": "no", "strength": 3 }));
        let step = step_one(&build(judged).await);
        assert_eq!(step.properties["step_type_judged"], serde_json::json!(false));
        assert_eq!(step.properties["step_type_judgement"]["verdict"], "no");
        let pending = step.properties["pending_judgements"].as_array().unwrap();
        assert!(!pending.iter().any(|p| p["judgement_site"] == "math:step_type"));
        assert!(pending.iter().any(|p| p["judgement_site"] == "math:justification"));
    }
}
