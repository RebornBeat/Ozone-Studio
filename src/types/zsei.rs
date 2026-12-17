//! ZSEI traversal types - Section 6.7 of the specification

use serde::{Deserialize, Serialize};
use super::{ContainerID, Value};
use super::container::{Container, Modality};

/// Traversal request (§6.7)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraversalRequest {
    pub start_container: ContainerID,
    pub mode: TraversalMode,
    pub filters: Vec<Filter>,
    pub max_depth: u16,
    pub max_results: u32,
    pub budget: TraversalBudget,
    pub use_ml: bool,
    pub include_methodologies: bool,
    pub include_external_refs: bool,
    pub keyword_filter: Option<Vec<String>>,
    pub topic_filter: Option<Vec<String>>,
}

impl Default for TraversalRequest {
    fn default() -> Self {
        Self {
            start_container: 0,
            mode: TraversalMode::Hybrid,
            filters: Vec::new(),
            max_depth: 10,
            max_results: 100,
            budget: TraversalBudget::default(),
            use_ml: false,
            include_methodologies: true,
            include_external_refs: true,
            keyword_filter: None,
            topic_filter: None,
        }
    }
}

/// Traversal modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TraversalMode {
    Structural,
    Semantic,
    Contextual,
    Hybrid,
    MLGuided,
    BruteForce,
}

/// Filter for traversal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Filter {
    pub field: String,
    pub operator: Operator,
    pub value: Value,
}

/// Filter operators
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operator {
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    Contains,
    In,
    HasKeyword,
    HasTopic,
    Custom(String),
}

/// Traversal budget
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraversalBudget {
    pub max_hops: u16,
    pub max_containers: u32,
    pub max_latency_ms: u32,
}

impl Default for TraversalBudget {
    fn default() -> Self {
        Self {
            max_hops: 10,
            max_containers: 1000,
            max_latency_ms: 5000,
        }
    }
}

/// Traversal result
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TraversalResult {
    pub containers: Vec<ContainerID>,
    pub distances: Vec<f32>,
    pub paths: Vec<Path>,
    pub stats: TraversalStats,
    pub methodologies: Vec<ContainerID>,
    pub external_refs: Vec<ContainerID>,
    pub keywords_found: Vec<String>,
    pub topics_found: Vec<String>,
}

/// Path in traversal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Path {
    pub hops: Vec<ContainerID>,
    pub total_distance: f32,
}

/// Traversal statistics
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TraversalStats {
    pub containers_visited: u32,
    pub hops_taken: u16,
    pub latency_ms: u32,
    pub cache_hits: u32,
    pub ml_predictions_used: u32,
    pub brute_force_fallback: bool,
}

/// ZSEI query types (§6.8)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ZSEIQuery {
    // User Organization
    GetUserWorkspaces { user_id: u64 },
    GetProjects { workspace_id: ContainerID },
    GetProjectContext { project_id: ContainerID },
    /// Fetch one container by id, full content. Previously nothing exposed
    /// this over the public query surface — StoreAccess::get_container is
    /// an in-process-only method, so external pipeline processes (anything
    /// resolving a SearchContainersByKeywords hit into real content) had no
    /// way to fetch a container at all over /zsei/query.
    GetContainer { container_id: ContainerID },
    /// Resolve a container's real `object_store_path` and return the actual
    /// file content it points to — GetContainer only ever returns the
    /// pointer, never what it points at. Found needed 2026-09-23: AMT trees
    /// and persisted modality graphs are real, on-disk, and fully described
    /// by a queryable container, but were structurally unreachable over
    /// /zsei/query because nothing ever read the pointed-to file. Parses
    /// the file as JSON when possible (the real shape for AMT trees and
    /// persisted graphs); falls back to the raw string on parse failure so
    /// non-JSON content files are still honestly returned, not dropped.
    GetContainerContent { container_id: ContainerID },
    GetFileReferences { project_id: ContainerID },
    GetExternalReferences { project_id: ContainerID },
    /// The CrossModalIndex derived read-model (2026-10-13, operator decision:
    /// "best of both worlds"). Built per request FROM context.relationships —
    /// the only written truth — so there is no second writer and nothing to
    /// invalidate. `src`/`dst` are case-insensitive modality labels
    /// (e.g. "Text", "Code"); omit either for all pairs. Same-modality edges
    /// and dangling targets are excluded by construction (src/cross_modal_index.rs).
    GetCrossModalPairs { src: Option<String>, dst: Option<String> },
    /// 2026-12-01 (§27 UI): how many containers the store holds and how deep the container tree is (longest child chain from the root). Read-only.
    GetStats {},
    
    // Category/Methodology
    GetCategories { modality: Modality, parent_category: Option<ContainerID> },
    GetMethodologies { category_ids: Vec<ContainerID> },
    GetMethodologiesByKeywords { keywords: Vec<String> },
    GetMethodologiesByTopics { topics: Vec<String> },
    /// Every container of one type (the name as serialized, e.g. "Blueprint", "Methodology", "FileReference"); an unknown name is an ERROR,
    /// never a silent unfiltered list. Added 2026-11-26 when pipelines 11 / 13 were removed: their recent / popular / by-category views read
    /// a legacy side index; callers now list by type and read the stored hints (last_accessed, access_frequency, hotness: as stored) and
    /// context.categories themselves. Also closes the "no list-all-of-type query" gap named in file_beacon.rs.
    /// `by_use`: order by observed use (stored hotness, highest first) instead of by id. Computed at read time; nothing is written.
    ListContainersByType { container_type: String, #[serde(default)] by_use: bool },

    /// Generic keyword search over all containers, optionally filtered by
    /// container type (parsed by name; unknown names match unfiltered).
    SearchContainersByKeywords {
        keywords: Vec<String>,
        container_type: Option<String>,
        /// Explicit search strategy override ("scan" default / "exact" /
        /// "scan-legacy" — see src/zsei/search.rs's SearchRegistry). None
        /// (the default for every existing caller) keeps today's behavior.
        /// Added because the default "scan" strategy's keyword length/
        /// stopword filter (src/zsei/search.rs, fixed this session for a
        /// real false-positive substring-match bug) has an unintended side
        /// effect: real ISO-3166-1 alpha-2 region codes ("eu", "gb", "ch",
        /// "no", "us", ...) are exactly 2 characters and get silently
        /// filtered out before matching ever runs — confirmed live,
        /// jurisdiction lookups by region code returned zero results even
        /// for containers that definitely existed with that exact keyword.
        /// Callers doing exact short-code lookups (jurisdiction region
        /// matching) should set this to Some("exact".into()) rather than
        /// relying on the general-purpose fuzzy scan.
        #[serde(default)]
        strategy: Option<String>,
    },

    // Blueprint
    SearchBlueprints { task_signature: TaskSignature },
    SearchBlueprintsByKeywords { keywords: Vec<String> },
    
    // External References
    GetPackageInfo { registry: super::container::PackageRegistry, name: String },
    GetURLContext { url: String },
    
    // Semantic
    SemanticSearch { embedding: Vec<f32>, top_k: u32, filters: Vec<Filter> },
    
    // Context
    GetContextForTask { task_id: u64, token_budget: u32 },
    GetWorkspaceContext { workspace_id: ContainerID },
    
    // Traversal
    Traverse(TraversalRequest),
    
    // Write Operations
    CreateContainer { parent_id: ContainerID, container: Container },
    UpdateContainer { container_id: ContainerID, updates: ContainerUpdate },
    /// Append one relationship to a container unless it already has one of that type to that target. Applied inside the store's write lock: a caller
    /// that read the context, added to it and wrote it back could lose an edge another writer added in between.
    AddRelationship { container_id: ContainerID, relation: super::container::Relation },
    DeleteContainer { container_id: ContainerID },
    /// Re-parent a container (ported 2026-11-26 from the removed ZSEIWrite pipeline 4, which wrote container files directly beside the host
    /// store). Refuses the root (0), itself, a parent that does not exist, and any move that would make a cycle.
    MoveContainer { container_id: ContainerID, new_parent_id: ContainerID },
    LinkFile { project_id: ContainerID, file_path: String },
    LinkURL { project_id: ContainerID, url: String },
    LinkPackage { 
        project_id: ContainerID, 
        registry: super::container::PackageRegistry, 
        name: String, 
        version: String 
    },
    UnlinkFile { project_id: ContainerID, file_ref_id: ContainerID },
    
    // Integrity
    VerifyIntegrity { container_id: ContainerID },
    GetVersionHistory { container_id: ContainerID },
    Rollback { container_id: ContainerID, to_version: u64 },
}

/// Task signature for blueprint matching
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSignature {
    pub input_types: Vec<String>,
    pub output_type: String,
    pub constraints: Vec<String>,
    pub hash: super::Blake3Hash,
}

/// Container update for partial updates
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContainerUpdate {
    pub metadata: Option<super::container::Metadata>,
    pub context: Option<super::container::Context>,
    pub storage: Option<super::container::StoragePointers>,
    pub hints: Option<super::container::TraversalHints>,
}

/// ZSEI query result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ZSEIQueryResult {
    Containers(Vec<ContainerID>),
    Container(Container),
    /// Real content of a container's `object_store_path` file — parsed JSON
    /// when the file is JSON (the real, common case), the raw file text
    /// when it isn't or parsing fails, or `None` when the container has no
    /// `object_store_path` at all (content lives entirely inline in
    /// `local_state` for some container types — honest absence, not an
    /// error). Never a fabricated/placeholder value on any path.
    Content {
        container_id: ContainerID,
        json: Option<serde_json::Value>,
        raw: Option<String>,
    },
    ContainerID(ContainerID),
    TraversalResult(TraversalResult),
    Success,
    VersionHistory(Vec<super::container::VersionRecord>),
    IntegrityResult(IntegrityCheckResult),
    Error(String),
}

/// Integrity check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityCheckResult {
    pub container_id: ContainerID,
    pub passed: bool,
    pub issues: Vec<IntegrityIssue>,
    pub checked_at: u64,
}

/// Integrity issue
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityIssue {
    pub issue_type: IntegrityIssueType,
    pub description: String,
    pub severity: super::Severity,
    pub auto_repairable: bool,
}

/// Integrity issue types
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegrityIssueType {
    ChunkBoundaryBreak,
    OrphanedReference,
    SemanticDrift,
    VersionMismatch,
    ReconstructionFailure,
    RelationshipBroken,
    HashMismatch,
}
