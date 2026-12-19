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

    /// Analyze complete mathematical proof
    AnalyzeProof {
        proof: String,
        #[serde(default)]
        format: MathFormat,
        #[serde(default)]
        verify: bool,
        #[serde(default)]
        check_completeness: bool,
    },

    /// Verify individual proof step
    VerifyStep {
        step: ProofStep,
        context: ProofContext,
        #[serde(default)]
        allowed_rules: Option<Vec<String>>,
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
fn results_as_analysis(mut out: Value) -> Value {
    if out["success"] != serde_json::json!(true) || out.get("analysis").is_some() { return out; }
    let result = out["result"].clone();
    let (kind, parse, proof) = match out["action"].as_str() {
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
            let mut parse_result =
                parse_expression(&expression, format, extract_variables, simplify).await?;
            judge_fragments(&SubprocessExecutor, &mut parse_result.ast, &expression, judge).await;
            ("ParseExpression", MathResult::Parse(parse_result))
        }

        MathAction::AnalyzeProof {
            proof,
            format,
            verify,
            check_completeness,
        } => {
            let analysis = analyze_proof(&proof, format, verify, check_completeness).await?;
            ("AnalyzeProof", MathResult::Proof(analysis))
        }

        MathAction::VerifyStep {
            step,
            context,
            allowed_rules,
        } => {
            let result = verify_step(&step, &context, allowed_rules.as_deref()).await?;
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
        MathAction::EnrichGraph { graph_id, judge } => enrich_graph(graph_id, judge).await,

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

        MathAction::CheckCompleteness { proof_steps, goal } => {
            let result = check_completeness(&proof_steps, &goal).await?;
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
    let prose = Regex::new(&format!(r"(?i){lead}{n}\s+(?:is|be|are)\s+(?:an?\s+)?(real|integer|natural|rational|complex)\b")).ok()?;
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

/// Real discharge-reference detection: which earlier STEP's assumption(s)
/// this step's own text says it is discharging/dropping/contradicting.
/// Returns real earlier step numbers only (resolved to actual assumption
/// ids by the caller, which tracks which assumption(s) each step
/// introduced) — a step with no discharge language returns empty, never
/// guessed.
fn extract_discharge_step_refs(statement: &str, current_step_number: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let lower = statement.to_lowercase();
    let has_discharge_language = lower.contains("discharg")
        || lower.contains("drop the assumption")
        || lower.contains("contradicts our assumption")
        || lower.contains("contradicts the assumption");
    if !has_discharge_language {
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
#[allow(dead_code)]
async fn resolve_implicit_step_references(
    executor: &dyn PipelineExecutor,
    unresolved_steps: &[(usize, String)],
) -> Vec<(usize, Vec<usize>, Vec<String>)> {
    let steps_json: Vec<serde_json::Value> = unresolved_steps
        .iter()
        .map(|(n, statement)| serde_json::json!({"step_number": n, "statement": statement}))
        .collect();

    let prompt = format!(
        r#"These proof steps have no explicit numbered citation in their own text. For EACH step, decide whether it implicitly references an earlier step (e.g. "by the earlier bound we derived", "from our previous inequality") or names a specific theorem/axiom/definition being applied. Only report a reference when the step's own wording genuinely supports it — if a step is a true given/axiom with nothing to cite, report it with empty arrays, do not guess.

STEPS:
{}

Return ONLY a JSON array, one object per step, in this exact shape:
[{{"step_number": <int>, "cited_steps": [<int>, ...], "cited_theorems": ["<name>", ...]}}]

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
    loop {
        attempt += 1;
        let result = executor.execute(9, input.clone()).await;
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
            return Vec::new();
        }
        let parsed = candidates
            .into_iter()
            .next()
            .and_then(|json_str| serde_json::from_str::<Vec<serde_json::Value>>(&json_str).ok());
        match parsed {
            Some(arr) => {
                return arr
                    .iter()
                    .filter_map(|v| {
                        let step_number = v.get("step_number")?.as_u64()? as usize;
                        let cited_steps = v
                            .get("cited_steps")
                            .and_then(|c| c.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
                            .unwrap_or_default();
                        let cited_theorems = v
                            .get("cited_theorems")
                            .and_then(|c| c.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                            .unwrap_or_default();
                        Some((step_number, cited_steps, cited_theorems))
                    })
                    .collect();
            }
            None if attempt < MAX_ATTEMPTS => continue,
            None => return Vec::new(),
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
        return Ok(ParseResult { ast, expression_type, variables, operations, content_keywords: extract_content_keywords(expression), constants: vec![], domain: None, range: None, properties: vec![], normalized: Some(normalized) });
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
    })
}

/// FRAGMENTS THE RULE DID NOT READ (2026-12-15): the structure parser keeps them (an `Undefined` node with the text, or a node carrying an unknown command and its arguments).
/// Here the rule NOMINATES the readings that fit the fragment's shape and, when judging is asked, each is put to the yes/no strength-N judge in turn: "is this a
/// function applied to ...", "is this a relation sign", "is this an operator". The first confirmed reading becomes the node's type; none confirmed leaves the fragment as
/// it was, marked. Every verdict is recorded as a labelled hit. Nothing is refused or dropped.
async fn judge_fragments(executor: &dyn PipelineExecutor, ast: &mut MathNode, expression: &str, judge_on: bool) {
    fn collect(n: &MathNode, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        let unknown_command = matches!(n.node_type, MathNodeType::Function | MathNodeType::Symbol) && n.value.as_deref().map_or(false, |v| v.starts_with('\\')) && n.type_annotation.is_none();
        let ambiguous = n.type_annotation.as_deref().map_or(false, |a| a.starts_with("ambiguous:"));
        if n.node_type == MathNodeType::Undefined || unknown_command || ambiguous { out.push(path.clone()); }
        for (i, c) in n.children.iter().enumerate() { path.push(i); collect(c, path, out); path.pop(); }
    }
    fn at_mut<'a>(n: &'a mut MathNode, path: &[usize]) -> &'a mut MathNode { match path.split_first() { None => n, Some((i, rest)) => at_mut(&mut n.children[*i], rest) } }
    let mut paths = Vec::new();
    collect(ast, &mut Vec::new(), &mut paths);
    for path in paths {
        // an AMBIGUOUS reading (call site 168): the rule chose one; the judge confirms it, else the other reading is taken. Never refused, always marked.
        let ambiguity = at_mut(ast, &path).type_annotation.clone().filter(|a| a.starts_with("ambiguous:"));
        if let Some(kind) = ambiguity {
            let (arrow, shown) = (kind.ends_with("arrow"), { let n = at_mut(ast, &path); n.value.clone().unwrap_or_default() });
            if !judge_on { at_mut(ast, &path).type_annotation = Some(format!("{kind}; the rule's reading kept; not judged")); continue; }
            let q = if arrow { format!("In the mathematical expression `{expression}`, the arrow `\\{shown}` joins two parts. Is it a LOGICAL IMPLICATION between two statements (and not a function arrow, a map, or a limit's 'tends to')?") }
                else { format!("In the mathematical expression `{expression}`, a single bar `|` joins two parts. Does it mean DIVIDES (a | b), and not the bar of an absolute value or a set-builder?") };
            let yes = judge::confirm(move |p: String| async move {
                let input = serde_json::json!({ "call_site": "math:ambiguous_reading", "prompt": p, "max_tokens": 20, "temperature": 0.0 });
                executor.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
            }, &q, true).await;
            let _ = judge::verdict_record("math:ambiguous_reading", "the parser read the symbol one way", &q, yes);
            let n = at_mut(ast, &path);
            if !yes && arrow { n.node_type = MathNodeType::Relation; n.value = Some("→".into()); }
            n.type_annotation = Some(format!("{kind}; judged {} (strength {})", if yes { "as the rule read it" } else { "the other reading" }, k_validation::configured_strength()));
            continue;
        }
        let (fragment, args) = { let n = at_mut(ast, &path); (n.value.clone().unwrap_or_default(), n.children.len()) };
        if fragment.is_empty() { at_mut(ast, &path).type_annotation = Some("empty fragment (the text ends where a value was expected)".into()); continue; }
        if !judge_on { at_mut(ast, &path).type_annotation = Some("not read by the rule; kept; not judged".into()); continue; }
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
            let _ = judge::verdict_record("math:unread_fragment", "the parser kept the fragment unread", &q, yes);
            if yes { chosen = Some((kind, meaning)); break; }
        }
        let n = at_mut(ast, &path);
        match chosen {
            Some((kind, meaning)) => { n.node_type = kind; n.type_annotation = Some(format!("judged: {meaning} (strength {})", k_validation::configured_strength())); }
            None => n.type_annotation = Some("not read by the rule; no nominated reading confirmed; kept".into()),
        }
    }
}

async fn analyze_proof(
    proof: &str,
    _format: MathFormat,
    verify: bool,
    check_completeness: bool,
) -> Result<ProofAnalysis, String> {
    // Line-based step analysis with real per-step reference detection (no formal proof parser).

    // Split proof into steps (simplified)
    let lines: Vec<&str> = proof.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let mut steps = Vec::new();
    let mut axioms_used = Vec::new();
    let mut theorems_used = Vec::new();
    let mut definitions_used = Vec::new();
    let mut gaps = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        // Real per-step reference detection (fixes the fabricated-dependency
        // bug from the 2026-09-22 graph audit): only steps whose own text
        // actually cites an earlier step/equation/result get a dependency —
        // no default to "always the previous step".
        let real_refs = extract_step_references(line, i + 1);
        let step = ProofStep {
            step_number: i + 1,
            statement: line.to_string(),
            justification: Justification {
                justification_type: if i == 0 {
                    JustificationType::Given
                } else if !real_refs.is_empty() {
                    JustificationType::PreviousResult
                } else {
                    // Honest fallback: no citation evidence in the step's own
                    // text, so we don't claim a specific reference relationship.
                    JustificationType::LogicalRule
                },
                rule_name: None,
                explanation: None,
                referenced_steps: real_refs.clone(),
            },
            dependencies: real_refs,
            introduced_variables: vec![],
            assumptions: vec![],
            discharged_assumptions: vec![],
            step_type: if i == 0 {
                StepType::Given
            } else if i == lines.len() - 1 {
                StepType::Conclusion
            } else {
                StepType::Deduction
            },
        };
        steps.push(step);
    }

    // Determine proof technique
    let proof_technique = if proof.contains("contradiction") || proof.contains("suppose not") {
        ProofTechnique::Contradiction
    } else if proof.contains("induction") || proof.contains("base case") {
        ProofTechnique::Induction
    } else if proof.contains("case 1") || proof.contains("Case ") {
        ProofTechnique::CaseAnalysis
    } else {
        ProofTechnique::Direct
    };

    // Build dependencies from real per-step citations only (was: an
    // unconditional i-1 chain regardless of content — see extract_step_references).
    let dependencies: Vec<StepDependency> = steps.iter()
        .flat_map(|s| s.dependencies.iter().map(move |&dep| StepDependency {
            from_step: dep,
            to_step: s.step_number,
            dependency_type: DependencyType::Uses,
        }))
        .collect();

    // EDIT #313: there is NO proof verifier in this pipeline (`gaps` is never filled, `check_completeness` is never read, `verify_step`
    // is not wired). The old `is_valid = verify && gaps.is_empty()` therefore returned VALID for any text analysed with `verify: true`,
    // with a literal 0.90/0.60 "confidence". Now: asking for verification is an honest failure; without it `is_valid` is false and means
    // "NOT verified" (not "invalid"), and `confidence` is 0.0 = not computed (same convention as the keyword-heuristic parse above).
    if verify {
        return Err("proof verification was requested but this pipeline has no proof verifier (AnalyzeProof can only decompose a proof into steps); refusing to report a proof as valid".to_string());
    }
    let _ = check_completeness; // completeness checking is not implemented either; reported as not performed (gaps stays empty = unknown)
    let is_valid = false;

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
        statement: lines.last().map(|s| s.to_string()).unwrap_or_default(),
        steps,
        axioms_used,
        theorems_used,
        definitions_used,
        is_valid,
        gaps,
        proof_technique,
        scope_tree: None,
        dependencies,
        content_keywords,
    })
}

async fn verify_step(
    step: &ProofStep,
    context: &ProofContext,
    _allowed_rules: Option<&[String]>,
) -> Result<VerificationResult, String> {
    // Structural checks only (dependency existence, scope); NOT a formal logical verification.

    let mut details = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut applied_rules = Vec::new();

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
        let ex = &executor;
        let yes = judge::confirm(move |p: String| async move {
            let input = serde_json::json!({ "call_site": "math:assumption_introduction", "prompt": p, "max_tokens": 20, "temperature": 0.0 });
            ex.execute(9, input).await.and_then(|r| r.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string()))
        }, &q, true).await;
        let _ = judge::verdict_record("math:assumption_introduction", "the step states the assumption", &q, yes);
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

    Ok(VerificationResult {
        is_valid,
        details,
        errors,
        warnings,
        applied_rules,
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
    /// 2026-12-18: `Some((the id the host knows, the id the stored file is named by))` on the judged pass of a stored graph; `None` for a creation.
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
    struct Nom { from: u64, to: u64, edge_type: Option<MathEdgeType>, site: &'static str, by: String, question: String, edges: Vec<u64> }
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
        for step in &proof.steps {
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
                    nominations.push(Nom { from: step_node_id, to: *cid, edge_type: None, site: "math:references_named", by: "the step's statement contains the name".to_string(), question: format!("A step of a proof states: {}\nThe proof names a result \"{}\", whose statement is: {}\nDoes this step refer to THAT result (it uses it, invokes it, or discusses it), and not merely a similar name?", step.statement, cname, said(&nodes, *cid)), edges: vec![eid] });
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
                    nominations.push(Nom { from: step_node_id, to: dep_node.node_id, edge_type: None, site: "math:uses_cited_step", by: "the step's text cites that step number".to_string(), question: format!("Step {} of a proof states: {}\nA later step, step {}, states: {}\nThe later step's text cites step {}. Does the later step USE the result of step {}?", dep, said(&nodes, dep_node.node_id), step.step_number, step.statement, dep, dep), edges: vec![eid] });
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

                edges.push(MathGraphEdge {
                    edge_id: edges.len() as u64 + 1,
                    from_node: step_node_id,
                    to_node: assumption_node_id,
                    edge_type: MathEdgeType::AssumesIn,
                    weight: 1.0,
                    properties: HashMap::new(),
                });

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

                edges.push(MathGraphEdge {
                    edge_id: edges.len() as u64 + 1,
                    from_node: step_node_id,
                    to_node: var_node_id,
                    edge_type: MathEdgeType::Defines,
                    weight: 1.0,
                    properties: HashMap::new(),
                });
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
                        nominations.push(Nom { from: step_node.node_id, to: assumption_node.node_id, edge_type: None, site: "math:discharges", by: "the proof analysis lists that assumption as discharged at this step".to_string(), question: format!("A step of a proof states: {}\nAn assumption made earlier states: {}\nDoes this step DISCHARGE that assumption (close it: end the part of the argument in which it may be used)?", step.statement, assumption_node.content), edges: vec![eid] });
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
                nominations.push(Nom { from: *sid, to: *vid, edge_type: None, site: "math:uses_variable", by: "the step's statement contains the variable's name as a token".to_string(), question: format!("A step of a proof states: {}\nDoes this step use the variable {} (and not merely a word, or another name, that contains those letters)?", said(&nodes, *sid), name), edges: vec![eid] });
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
            nominations.push(Nom { from, to: cited.0, edge_type: None, site: "math:requires_labelled", by: "the statement cites that earlier labelled statement".to_string(), question: format!("Statement A: {}\nStatement B: {}\nA cites B by its label (\"{}\"). Does A REQUIRE B: does its argument use B's result?", said(&nodes, from), said(&nodes, cited.0), cited.1), edges: vec![eid] });
        }
        // `References`: a citation of a statement labelled later in the text
        for (from, cited) in forward_references(&steps) {
            let mut properties = HashMap::new();
            properties.insert("cited".to_string(), serde_json::json!(cited.1));
            let eid = edges.len() as u64 + 1;
            edges.push(MathGraphEdge { edge_id: eid, from_node: from, to_node: cited.0, edge_type: MathEdgeType::References, weight: 1.0, properties });
            nominations.push(Nom { from, to: cited.0, edge_type: None, site: "math:references_forward", by: "the statement cites a statement labelled later in the text".to_string(), question: format!("Statement A: {}\nStatement B: {}\nA cites B by its label (\"{}\"), though B is stated later in the text. Does A REFER to that statement B?", said(&nodes, from), said(&nodes, cited.0), cited.1), edges: vec![eid] });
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
                nominations.push(Nom { from: *b, to: *a, edge_type: Some(MathEdgeType::Derives), site: "math:derives", by: "an earlier and a later step of one proof".to_string(), question: format!("Earlier step A: {ta}\nLater step B: {tb}\nIs step B derived from step A (does its argument use A's result)?"), edges: vec![] });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Implies), site: "math:implies", by: "two statements of one proof".to_string(), question: format!("Statement A: {ta}\nStatement B: {tb}\nDoes statement A logically imply statement B?"), edges: vec![] });
                if !shares(*a, *b) { continue; }
                let both = |question: &str| format!("Statement A: {ta}\nStatement B: {tb}\n{question}");
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Generalizes), site: "math:generalizes", by: "a common variable".to_string(), question: both("Is statement A a strictly more general form of statement B?"), edges: vec![] });
                nominations.push(Nom { from: *b, to: *a, edge_type: Some(MathEdgeType::Generalizes), site: "math:generalizes", by: "a common variable".to_string(), question: both("Is statement B a strictly more general form of statement A?"), edges: vec![] });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::Contradicts), site: "math:contradicts", by: "a common variable".to_string(), question: both("Do statements A and B contradict each other (both cannot hold)?"), edges: vec![] });
                nominations.push(Nom { from: *a, to: *b, edge_type: Some(MathEdgeType::SimilarTo), site: "math:similar", by: "a common variable".to_string(), question: both("Do statements A and B assert essentially the same thing?"), edges: vec![] });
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
            if let Value::Array(items) = list { items.push(serde_json::json!({ "judgement_site": n.site, "nominated_by": n.by, "question": n.question, "to_node": n.to })); }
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
            if !yes {
                judge::record_unresolved(n.site, &format!("{} -> {} ({})", n.from, n.to, n.by), &n.question);
                refused.entry(n.from).or_default().push(record.clone());
                for id in &n.edges { if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *id) { e.properties.insert("judged".to_string(), Value::from(false)); e.properties.insert("judgement".to_string(), record.clone()); } }
                continue;
            }
            let marked = |record: &Value| { let mut p = HashMap::new(); p.insert("judged".to_string(), Value::from(true)); p.insert("judgement".to_string(), record.clone()); p };
            match n.edge_type {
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

async fn check_completeness(
    proof_steps: &[ProofStep],
    goal: &str,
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

    // Check if last step matches goal
    let goal_reached = proof_steps.last()
        .map(|s| s.statement.contains(goal) || goal.contains(&s.statement))
        .unwrap_or(false);

    let is_complete = goal_reached && undischarged.is_empty();

    let mut suggestions = Vec::new();
    if !goal_reached {
        suggestions.push("The final step does not appear to establish the goal".to_string());
    }
    for assumption in &undischarged {
        suggestions.push(format!("Assumption {} needs to be discharged", assumption.assumption_id));
    }

    Ok(CompletenessResult {
        is_complete,
        goal_reached,
        missing_steps: vec![],
        undischarged_assumptions: undischarged,
        unused_hypotheses: vec![],
        suggestions,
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

/// Real counts from the actual persisted graph — this previously returned
/// hardcoded `nodes_processed: 15, edges_added: 8, annotations_added: 20`
/// unconditionally, regardless of input (confirmed live in source: no
/// reference to graph_id or hook_type anywhere in the body). Full semantic
/// enrichment (real cross-node annotation generation) is a separate, larger
/// task — this fixes the immediate honesty problem (fabricated non-zero
/// metrics implying real processing happened) without pretending to
/// implement enrichment that doesn't exist yet: annotations_added stays a
/// real, honest 0.
async fn trigger_semantic_hook(
    graph_id: u64,
    hook_type: ZSEIHookType,
    _options: HookOptions,
) -> Result<HookResult, String> {
    let start_time = std::time::Instant::now();

    let graph = get_graph(graph_id).await?;

    Ok(HookResult {
        hook_type,
        success: false,
        nodes_processed: graph.nodes.len(),
        edges_added: graph.edges.len(),
        annotations_added: 0,
        processing_time_ms: start_time.elapsed().as_millis() as u64,
        errors: vec!["no semantic-hook processing is built for this modality: nothing was done (2026-11-27: this reported success with zero work)".to_string()],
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
        let analysis = analyze_proof(proof, MathFormat::Plain, false, false).await.unwrap();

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
}

#[cfg(test)]
mod stated_variable_type_tests {
    use super::*;
    #[test] fn a_stated_number_set_is_read_and_an_unconstrained_variable_is_not_typed() {
        assert!(matches!(stated_variable_type("x \\in \\mathbb{R}, y > 0", "x"), Some(VariableType::Real)));
        assert!(matches!(stated_variable_type("for n ∈ ℕ", "n"), Some(VariableType::Natural)));
        assert!(matches!(stated_variable_type("Let z be a complex number", "z"), Some(VariableType::Complex)));
        assert!(stated_variable_type("x + y = 2", "x").is_none());
        assert!(stated_variable_type("ax \\in \\mathbb{R}", "x").is_none());
    }
}
