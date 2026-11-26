//! Pipeline types - Section 10 of the specification

use super::{Blake3Hash, ContainerID, PipelineID, PublicKey, SemVer, TaskID, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Pipeline metadata (§10.1)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineMetadata {
    pub author: PublicKey,
    pub description: String,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub language: Language,
    pub runtime_requirements: Vec<Dependency>,
}

/// Supported languages for pipeline implementation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Go,
    Custom(String),
}

/// Dependency specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    pub name: String,
    pub version: String,
    pub optional: bool,
}

/// Schema for pipeline inputs/outputs (§10.1)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Schema {
    pub fields: Vec<Field>,
    pub validation_rules: Vec<ValidationRule>,
}

/// Field definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub field_type: FieldType,
    pub required: bool,
    pub default: Option<Value>,
    pub description: String,
}

/// Field types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FieldType {
    Text,
    Number,
    Float,
    Bool,
    Array(Box<FieldType>),
    Object(Schema),
    ContainerID,
    TaskID,
    PipelineID,
    Binary,
    Custom(String),
}

/// Validation rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationRule {
    pub field: String,
    pub rule_type: RuleType,
    pub message: String,
}

/// Rule types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RuleType {
    Required,
    MinLength(usize),
    MaxLength(usize),
    Pattern(String),
    Range(f64, f64),
    Custom(String),
}

/// Pipeline input
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineInput {
    pub data: HashMap<String, Value>,
    pub context: ExecutionContext,
}

/// Pipeline output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineOutput {
    pub data: HashMap<String, serde_json::Value>,
    pub execution_id: ExecutionID,
    pub task_id: Option<TaskID>,
    pub success: bool,
    pub error: Option<String>,
}

/// Execution context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionContext {
    pub user_id: u64,
    pub device_id: u64,
    pub workspace_id: Option<u64>,
    pub project_id: Option<u64>,
    pub task_context_id: Option<u64>,
    pub metadata: HashMap<String, String>,
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self {
            user_id: 0,
            device_id: 0,
            workspace_id: None,
            project_id: None,
            task_context_id: None,
            metadata: HashMap::new(),
        }
    }
}

/// Pipeline blueprint for library storage (§10.2)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineBlueprint {
    pub pipeline_id: PipelineID,
    pub name: String,
    pub version: SemVer,
    pub author: PublicKey,
    pub description: String,
    pub specification: BlueprintSpec,
    pub implementations: Vec<Implementation>,
    pub content_hash: Blake3Hash,
    pub peers: Vec<PeerNode>,
    pub consensus_status: ConsensusStatus,
    pub verified_by: u32,
}

/// Blueprint specification (language-agnostic)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlueprintSpec {
    pub input_schema: Schema,
    pub output_schema: Schema,
    pub dependencies: Vec<PipelineID>,
    pub sub_pipelines: Vec<PipelineID>,
    pub execution_flow: ExecutionFlow,
}

/// Implementation for a specific language
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Implementation {
    pub language: Language,
    pub runtime_requirements: Vec<Dependency>,
    pub code_location: CodePointer,
    pub executable: bool,
}

/// Code pointer for distributed storage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodePointer {
    pub hash: Blake3Hash,
    pub size: u64,
    pub chunks: Vec<ChunkID>,
    pub mirrors: Vec<PeerNode>,
}

pub type ChunkID = Blake3Hash;

/// Peer node for distributed network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerNode {
    pub peer_id: PublicKey,
    pub address: String,
    pub last_seen: u64,
}

/// Consensus status for distributed verification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsensusStatus {
    Open,
    Verifying,
    Accepted,
    Rejected,
    Expired,
}

/// Execution flow definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExecutionFlow {
    Sequential(Vec<PipelineID>),
    Parallel(Vec<PipelineID>),
    Conditional {
        condition: String,
        branches: HashMap<String, PipelineID>,
    },
    DAG(ExecutionGraph),
}

/// Execution graph for complex flows
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExecutionGraph {
    pub nodes: Vec<ExecutionNode>,
    pub edges: Vec<ExecutionEdge>,
}

/// Execution node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionNode {
    pub pipeline_id: PipelineID,
    pub inputs_required: Vec<String>,
    pub outputs_provided: Vec<String>,
}

/// Execution edge
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionEdge {
    pub from_node: PipelineID,
    pub to_node: PipelineID,
    pub data_mapping: Vec<(String, String)>,
}

/// Pipeline container for composition (§10.3)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineContainer {
    pub container_id: ContainerID,
    pub contained_pipelines: Vec<PipelineID>,
    pub execution_order: ExecutionOrder,
    pub data_flow: PipelineDataFlowGraph,
}

/// Execution order
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExecutionOrder {
    Sequential,
    Parallel,
    Conditional {
        condition: String,
        branches: HashMap<String, PipelineID>,
    },
    DAG(ExecutionGraph),
}

/// Pipeline data flow graph
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PipelineDataFlowGraph {
    pub edges: Vec<PipelineDataEdge>,
}

/// Pipeline data edge
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineDataEdge {
    pub from: (PipelineID, String),
    pub to: (PipelineID, String),
    pub transform: Option<String>,
}

/// Built-in pipeline identifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u64)]
pub enum BuiltinPipeline {
    // Core System Pipelines (1-38)
    // Auth = 1: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // ThemeLoader = 2: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // ZSEIQuery = 3: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // ZSEIWrite = 4: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    TaskManager = 5,
    WorkspaceTab = 6,
    LibraryTab = 7,
    SettingsTab = 8,
    Prompt = 9,
    Voice = 10,
    // MethodologyFetch = 11: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    MethodologyCreate = 12,
    // BlueprintSearch = 13: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    BlueprintCreate = 14,
    // 15 PipelineCreation removed 2026-11-26 (deprecated stub; capability creation = tool_creation + methodology_create)
    // ZeroShotSimulation = 16: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    TraversalML = 17,
    // CodeAnalysis = 18: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // PackageContext = 19: REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
    // TextAnalysis = 20: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    ContextAggregation = 21,
    // GraphVisualization = 22: REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
    // TaskRecommendation = 23: REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
    // Reordering = 24: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // BrowserNavigation = 25: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // IntegrityCheck = 26: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // Consensus = 27: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // ExternalReference = 28: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // PackageRelationship = 29: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    FileLink = 30,
    URLLink = 31,
    PackageLink = 32,
    // Sync = 33: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // DeviceRegister = 34: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // HomeReturn = 35: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // TaskViewer = 36: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
    // LogViewer = 37: REMOVED 2026-11-26 (operator; capture: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §7)
    // DeviceStatus = 38: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)

    // Consciousness Pipelines (39-54) - only with feature
    ConsciousnessDecisionGate = 39,

    ExperienceCategorization = 40,

    CoreMemoryFormation = 41,

    ExperienceRetrieval = 42,

    EmotionalBaselineUpdate = 43,

    ILoop = 44,

    InternalLanguage = 45,

    NarrativeConstruction = 46,

    RelationshipDevelopment = 47,

    EthicalAssessment = 48,

    EthicalSimulation = 49,

    PlaybackReview = 50,

    UserFeedback = 51,

    CollectiveConsciousness = 52,

    VoiceIdentity = 53,

    MetaPortionConsciousness = 54,

    // ContextViewer = 55: REMOVED 2026-11-26 (operator: superseded; features ported/captured first: docs/PIPELINE_USAGE_AND_SUPERSESSION_REVIEW_2026-11-26.md §8–§9)
}

impl BuiltinPipeline {
    pub fn id(&self) -> PipelineID {
        *self as PipelineID
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::TaskManager => "TaskManagerPipeline",
            Self::WorkspaceTab => "WorkspaceTabPipeline",
            Self::LibraryTab => "LibraryTabPipeline",
            Self::SettingsTab => "SettingsTabPipeline",
            Self::Prompt => "PromptPipeline",
            Self::Voice => "VoicePipeline",
            Self::MethodologyCreate => "MethodologyCreatePipeline",
            Self::BlueprintCreate => "BlueprintCreatePipeline",
            Self::TraversalML => "TraversalMLPipeline",
            Self::ContextAggregation => "ContextAggregationPipeline",
            Self::FileLink => "FileLinkPipeline",
            Self::URLLink => "URLLinkPipeline",
            Self::PackageLink => "PackageLinkPipeline",
            Self::ConsciousnessDecisionGate => "ConsciousnessDecisionGatePipeline",
            Self::ExperienceCategorization => "ExperienceCategorizationPipeline",
            Self::CoreMemoryFormation => "CoreMemoryFormationPipeline",
            Self::ExperienceRetrieval => "ExperienceRetrievalPipeline",
            Self::EmotionalBaselineUpdate => "EmotionalBaselineUpdatePipeline",
            Self::ILoop => "ILoopPipeline",
            Self::InternalLanguage => "InternalLanguagePipeline",
            Self::NarrativeConstruction => "NarrativeConstructionPipeline",
            Self::RelationshipDevelopment => "RelationshipDevelopmentPipeline",
            Self::EthicalAssessment => "EthicalAssessmentPipeline",
            Self::EthicalSimulation => "EthicalSimulationPipeline",
            Self::PlaybackReview => "PlaybackReviewPipeline",
            Self::UserFeedback => "UserFeedbackPipeline",
            Self::CollectiveConsciousness => "CollectiveConsciousnessPipeline",
            Self::VoiceIdentity => "VoiceIdentityPipeline",
            Self::MetaPortionConsciousness => "MetaPortionConsciousnessPipeline",
        }
    }
}

/// Unique identifier for a single pipeline execution instance
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ExecutionID(Uuid);

impl ExecutionID {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn as_str(&self) -> String {
        self.0.to_string()
    }
}

impl std::fmt::Display for ExecutionID {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "exec:{}",
            self.0.to_string().chars().take(8).collect::<String>()
        )
    }
}
