//! OZONE Studio - Pipeline 104: Video Analysis
//!
//! Modality pipeline for video processing and structural graph creation.
//! Analyzes videos to detect scenes, shots, objects over time, and audio content.
//! Creates traversable graphs that can be enriched by ZSEI semantic hooks.
//!
//! # Actions
//! - `Analyze`: Extract scenes, shots, keyframes, object tracks
//! - `CreateGraph`: Build structural graph from analysis
//! - `ExtractFrame`: Extract single frame at timestamp
//! - `ExtractClip`: Extract video clip between timestamps
//! - `QueryGraph`: Query graph for specific information
//! - `TriggerSemanticHook`: Trigger ZSEI hooks for semantic enrichment
//!
//! # Graph Structure
//! - Nodes: Video, Scene, Shot, Keyframe, ObjectTrack, AudioTrack
//! - Edges: Contains, Precedes, Follows, AppearsIn, SynchronizedWith

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::env;

#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/capture.rs"]
#[allow(dead_code)]
mod capture; // 2026-12-16: model-call capture for the shot-type judgement site
#[path = "../../shared/model_call.rs"]
mod model_call; // 2026-12-16: pipeline-9 call for the judgement site
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // 2026-12-16: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // 2026-12-16: yes/no strength-N judgement sites
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations; // 2026-12-30 (C2): the whole graph's semantic relations, proposed, validated, voted (as chemistry, dna and math have)
#[path = "../../shared/llm_review.rs"]
mod llm_review; // 2026-12-30 (C2): a model reply that cannot be read is captured for review (the JSON extractor of the relation proposals)
#[path = "../../shared/stored_edges.rs"]
mod stored_edges; // 2026-12-30 (C2): the semantic hook appends its confirmed edges to the stored graph file as JSON (read again at the write; every other key kept)

// ============================================================================
// PIPELINE METADATA
// ============================================================================

pub const PIPELINE_ID: u64 = 104;
pub const PIPELINE_NAME: &str = "video_analysis";
pub const PIPELINE_VERSION: &str = "0.4.0";
pub const MODALITY: &str = "video";

// ============================================================================
// INPUT/OUTPUT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct VideoModalityInput {
    pub action: VideoAction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum VideoAction {
    /// K14: native per-span measurement (see the K14 block at the end of this file).
    Measure { frames: Vec<MeasureFrame>, items: Vec<MeasureSpan> },
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): the same measurement over a whole VIDEO FILE — ffmpeg (the labelled external decoder; no native video codec stack exists) streams
    /// EVERY frame as raw RGB scaled to `width`×`height` (default 160×90: an analysis resolution for luma histograms, stated); only per-frame histograms are kept (bounded memory).
    /// Replaces PySceneDetect's fixed threshold (27) with the clip's own data-derived threshold. Empty `items` = one span over the whole clip.
    MeasureFile { path: String, #[serde(default)] items: Vec<MeasureSpan>, #[serde(default)] width: Option<u32>, #[serde(default)] height: Option<u32>, /// F3: audio onsets (s) of the same file from the audio pipeline — cross-modal evidence for near-threshold frame pairs
        #[serde(default)] audio_onsets_s: Vec<f64> },
    /// CINEMA (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14; port of craft-mcp studies/video.py + autotool `cinema`): shot cuts from the clip's own threshold (MeasureFile rule),
    /// PACING (shots, average shot length, CV), per-shot GRADE consistency (median luma, warm balance (R−B)/(R+B), across-shot spread), per-shot COMPOSITION (keyframe
    /// luminance-contrast centroid vs the rule-of-thirds points, 1/12-frame tolerance), AUDIO–VISUAL SYNC (spectral-flux onsets via an own radix-2 FFT on ffmpeg-decoded mono
    /// audio; cut→nearest-onset distance vs a DETERMINISTIC chance baseline = the same distance for an evenly spaced grid of times). ffmpeg stays the labelled decoder.
    Cinema { path: String, #[serde(default)] width: Option<u32>, #[serde(default)] height: Option<u32>,
        /// 2026-12-16: judge each shot's TYPE (close-up ... long shot) on its measured subject scale (strength-N yes/no on a declared pick; the host sets it). Without it the measurements are reported and the type is absent.
        #[serde(default)] judge: bool },
    /// Analyze video: scenes, shots, objects, timeline
    Analyze {
        /// 2026-12-16: measure the shots (the clip's own cut threshold) and judge each shot's type on its measured subject scale; the typed shots fill `shots` (the host sets it). Without it `shots` stays empty and says so.
        #[serde(default)]
        judge: bool,
        video_data: VideoData,
        #[serde(default)]
        depth: AnalysisDepth,
        #[serde(default = "default_sample_rate")]
        sample_rate_fps: f32,
        #[serde(default)]
        detect_scenes: bool,
        #[serde(default)]
        detect_objects: bool,
        #[serde(default)]
        analyze_audio: bool,
        #[serde(default)]
        extract_keyframes: bool,
    },

    /// Create graph from analysis result
    CreateGraph {
        analysis: VideoAnalysisResult,
        project_id: u64,
        #[serde(default)]
        graph_name: Option<String>,
    },

    /// Update existing graph
    UpdateGraph {
        graph_id: u64,
        updates: VideoGraphUpdate,
    },

    /// Query video graph
    QueryGraph {
        graph_id: u64,
        query: VideoQuery,
    },

    /// Get graph
    GetGraph {
        graph_id: u64,
    },

    /// Extract frame at timestamp
    ExtractFrame {
        video_data: VideoData,
        timestamp: f32,
        #[serde(default)]
        format: ImageFormat,
    },

    /// Extract video clip
    ExtractClip {
        video_data: VideoData,
        start_time: f32,
        end_time: f32,
        #[serde(default)]
        include_audio: bool,
    },

    /// Detect scene boundaries
    DetectScenes {
        video_data: VideoData,
        #[serde(default)]
        threshold: f32,
        #[serde(default)]
        min_scene_length: f32,
    },

    /// Track objects through video
    TrackObjects {
        video_data: VideoData,
        #[serde(default)]
        object_classes: Option<Vec<String>>,
        #[serde(default)]
        sample_rate_fps: f32,
    },

    /// Link to another modality
    LinkToModality {
        video_graph_id: u64,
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

fn default_sample_rate() -> f32 {
    1.0
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VideoModalityOutput {
    pub success: bool,
    pub action: String,
    pub result: VideoResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub metadata: OutputMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VideoResult {
    Analysis(VideoAnalysisResult),
    Graph(VideoGraph),
    Query(QueryResult),
    Frame(FrameResult),
    Clip(ClipResult),
    Scenes(Vec<Scene>),
    Tracks(Vec<ObjectTrack>),
    Link(LinkResult),
    Hook(HookResult),
    Empty,
    /// 2026-11-25: untagged catch-all value variant kept LAST so it cannot shadow the typed variants on deserialisation
    Measured(serde_json::Value),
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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VideoData {
    FilePath(String),
    Url(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, PartialEq)]
pub enum AnalysisDepth {
    Surface,
    #[default]
    Standard,
    Deep,
    Comprehensive,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default)]
pub enum ImageFormat {
    #[default]
    PNG,
    JPEG,
    WebP,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct VideoAnalysisResult {
    /// Total duration in seconds
    pub duration_seconds: f32,
    /// Video width
    pub width: u32,
    /// Video height
    pub height: u32,
    /// Frame rate
    pub fps: f32,
    /// Total frame count
    pub frame_count: u64,
    /// Video codec
    pub codec: String,
    /// Container format
    pub format: String,
    /// Bitrate in kbps
    pub bitrate_kbps: u32,
    /// Detected scenes
    pub scenes: Vec<Scene>,
    /// Detected shots
    pub shots: Vec<Shot>,
    /// Extracted keyframes
    pub keyframes: Vec<Keyframe>,
    /// Object tracks over time
    pub object_tracks: Vec<ObjectTrack>,
    /// Audio analysis (if included)
    pub audio_analysis: Option<AudioAnalysis>,
    /// Video quality metrics
    pub quality: VideoQuality,
    /// Metadata
    pub metadata: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Scene {
    /// Unique scene identifier
    pub scene_id: String,
    /// Scene number (1-indexed)
    pub scene_number: usize,
    /// Start time in seconds
    pub start_time: f32,
    /// End time in seconds
    pub end_time: f32,
    /// Start frame number
    pub start_frame: u64,
    /// End frame number
    pub end_frame: u64,
    /// Scene description
    pub description: Option<String>,
    /// Dominant colors in scene
    pub dominant_colors: Vec<Color>,
    /// Key objects appearing in scene
    pub key_objects: Vec<String>,
    /// Scene type/category
    pub scene_type: Option<SceneType>,
    /// 2026-11-27 (was `confidence`): the MEASURED ffmpeg scene score of the cut that OPENS this scene; None for the first scene (it
    /// starts at 0 by definition — the old 1.0 there was not a score)
    #[serde(default)]
    pub cut_score: Option<f32>,
    /// Thumbnail frame number
    pub thumbnail_frame: u64,
}

impl Scene {
    pub fn duration(&self) -> f32 {
        self.end_time - self.start_time
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum SceneType {
    Indoor,
    Outdoor,
    Dialog,
    Action,
    Establishing,
    CloseUp,
    Montage,
    Transition,
    Credits,
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Shot {
    /// Unique shot identifier
    pub shot_id: String,
    /// Parent scene ID
    pub scene_id: String,
    /// Shot number within scene
    pub shot_number: usize,
    /// Start time in seconds
    pub start_time: f32,
    /// End time in seconds
    pub end_time: f32,
    /// Start frame
    pub start_frame: u64,
    /// End frame
    pub end_frame: u64,
    /// Shot type
    pub shot_type: ShotType,
    /// Camera movement
    pub camera_movement: Option<CameraMovement>,
}

impl Shot {
    pub fn duration(&self) -> f32 {
        self.end_time - self.start_time
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ShotType {
    ExtremeCloseUp,
    CloseUp,
    MediumCloseUp,
    MediumShot,
    MediumLongShot,
    LongShot,
    ExtremeLongShot,
    OverTheShoulder,
    PointOfView,
    TwoShot,
    GroupShot,
    InsertShot,
    CutawayShot,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CameraMovement {
    Static,
    Pan,
    Tilt,
    Zoom,
    Dolly,
    Tracking,
    Crane,
    Handheld,
    Steadicam,
    Aerial,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Keyframe {
    /// Frame number
    pub frame_number: u64,
    /// Timestamp in seconds
    pub timestamp: f32,
    /// Why this frame is significant
    pub significance: KeyframeSignificance,
    /// Significance score. 2026-12-03: absent — keyframes read from the container carry none (was a literal 1.0)
    #[serde(default)]
    pub score: Option<f32>,
    /// Objects detected in frame
    pub objects: Vec<DetectedObject>,
    /// Scene ID this keyframe belongs to
    pub scene_id: Option<String>,
    /// Shot ID this keyframe belongs to
    pub shot_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum KeyframeSignificance {
    SceneStart,
    SceneEnd,
    ShotBoundary,
    PeakAction,
    VisuallyDistinct,
    ObjectAppearance,
    FaceDetected,
    TextVisible,
    Periodic,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DetectedObject {
    pub object_id: String,
    pub label: String,
    pub bounding_box: BoundingBox,
    pub attributes: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BoundingBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ObjectTrack {
    /// Track identifier
    pub track_id: String,
    /// Object label/class
    pub object_label: String,
    /// Object appearances over time
    pub appearances: Vec<ObjectAppearance>,
    /// Total time object is visible
    pub total_visible_time: f32,
    /// First appearance timestamp
    pub first_seen: f32,
    /// Last appearance timestamp
    pub last_seen: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ObjectAppearance {
    /// Start time
    pub start_time: f32,
    /// End time
    pub end_time: f32,
    /// Bounding boxes with timestamps
    pub bounding_boxes: Vec<TimestampedBox>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimestampedBox {
    pub timestamp: f32,
    pub frame_number: u64,
    pub bounding_box: BoundingBox,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub percentage: f32,
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AudioAnalysis {
    /// Has audio track
    pub has_audio: bool,
    /// Audio codec
    pub codec: Option<String>,
    /// Sample rate
    pub sample_rate: Option<u32>,
    /// Channels
    pub channels: Option<u8>,
    /// Speech segments
    pub speech_segments: Vec<AudioSegment>,
    /// Music segments
    pub music_segments: Vec<AudioSegment>,
    /// Silence segments
    pub silence_segments: Vec<AudioSegment>,
    /// Loudness in LUFS
    pub loudness_lufs: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AudioSegment {
    pub start_time: f32,
    pub end_time: f32,
    pub segment_type: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct VideoQuality {
    /// Average bitrate quality
    pub bitrate_quality: f32,
    /// Resolution quality score
    pub resolution_quality: f32,
    /// Frame rate stability
    pub framerate_stability: f32,
    /// Compression artifacts level
    pub compression_artifacts: f32,
    /// Overall quality score
    pub overall_score: f32,
    /// Quality issues
    pub issues: Vec<QualityIssue>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QualityIssue {
    pub issue_type: String,
    pub severity: f32,
    pub start_time: Option<f32>,
    pub end_time: Option<f32>,
    pub description: String,
}

// ============================================================================
// GRAPH TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoGraph {
    pub graph_id: u64,
    pub name: String,
    pub modality: String,
    pub project_id: u64,
    pub source: VideoSource,
    pub nodes: Vec<VideoGraphNode>,
    pub edges: Vec<VideoGraphEdge>,
    pub metadata: GraphMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoSource {
    pub path: Option<String>,
    pub url: Option<String>,
    pub hash: String,
    pub duration_seconds: f32,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub format: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoGraphNode {
    pub node_id: u64,
    pub node_type: VideoNodeType,
    pub label: String,
    pub content: String,
    pub time_range: Option<TimeRange>,
    pub frame_range: Option<FrameRange>,
    pub properties: HashMap<String, Value>,
    pub annotations: Vec<SemanticAnnotation>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimeRange {
    pub start: f32,
    pub end: f32,
}

impl TimeRange {
    pub fn duration(&self) -> f32 {
        self.end - self.start
    }

    pub fn overlaps(&self, other: &TimeRange) -> bool {
        self.start < other.end && self.end > other.start
    }

    pub fn contains(&self, time: f32) -> bool {
        time >= self.start && time <= self.end
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FrameRange {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum VideoNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    Video,
    Scene,
    Shot,
    Keyframe,
    ObjectTrack,
    ObjectAppearance,
    AudioTrack,
    AudioSegment,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: VideoEdgeType,
    pub weight: f32,
    pub properties: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum VideoEdgeType {
    Contains,
    ContainedBy,
    Precedes,
    Follows,
    Overlaps,
    AppearsIn,
    SynchronizedWith,
    SimilarTo,
    TransitionsTo,
    ContinuesFrom,
    // Cross-modality
    DescribedBy,
    TranscribedAs,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphMetadata {
    pub node_count: usize,
    pub edge_count: usize,
    pub scene_count: usize,
    pub shot_count: usize,
    pub keyframe_count: usize,
    pub object_track_count: usize,
    pub has_audio_analysis: bool,
    pub semantic_enriched: bool,
    pub cross_modal_links: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoGraphUpdate {
    pub add_nodes: Vec<VideoGraphNode>,
    pub update_nodes: Vec<VideoGraphNode>,
    pub remove_nodes: Vec<u64>,
    pub add_edges: Vec<VideoGraphEdge>,
    pub remove_edges: Vec<u64>,
    pub metadata_updates: Option<HashMap<String, Value>>,
}

// ============================================================================
// QUERY TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoQuery {
    pub query_type: VideoQueryType,
    pub parameters: HashMap<String, Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VideoQueryType {
    /// Find scenes
    FindScenes { scene_types: Option<Vec<String>> },
    /// Find object by label
    FindObject { label: String },
    /// Get timeline of all events
    GetTimeline { start_time: f32, end_time: f32 },
    /// Get nodes at specific time
    GetNodesAtTime { time: f32 },
    /// Semantic search
    SemanticSearch { query: String },
    /// Get keyframes
    GetKeyframes { scene_id: Option<String> },
    /// Get object tracks
    GetObjectTracks { min_duration: Option<f32> },
    /// Get nodes by type
    GetNodesByType { node_type: VideoNodeType },
    /// Custom query
    Custom { query: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QueryResult {
    pub query_type: String,
    pub nodes: Vec<VideoGraphNode>,
    pub edges: Vec<VideoGraphEdge>,
    pub total_matches: usize,
    pub metadata: HashMap<String, Value>,
}

// ============================================================================
// EXTRACTION RESULTS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FrameResult {
    pub timestamp: f32,
    pub frame_number: u64,
    pub width: u32,
    pub height: u32,
    pub format: ImageFormat,
    pub data: String, // Base64 encoded (empty when over the inline cap — see `path`/`note`)
    /// Temp-file path of the extracted frame (real file written by ffmpeg output).
    #[serde(default)]
    pub path: Option<String>,
    /// FNV-1a 64 content hash (hex) of the encoded frame bytes — identity, not security.
    #[serde(default)]
    pub content_hash_fnv64: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Pixel-grid geometry in frame "video-px" (docs/SPATIAL_GEOMETRY_LAYER.md).
    #[serde(default)]
    pub geom: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClipResult {
    pub start_time: f32,
    pub end_time: f32,
    pub duration: f32,
    pub has_audio: bool,
    pub path: Option<String>,
    pub data: Option<String>, // Base64 if small enough
    #[serde(default)]
    pub note: Option<String>,
}

// ============================================================================
// CROSS-MODALITY & HOOKS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CrossModalityRelation {
    TranscribedAs,
    DescribedBy,
    IllustratedBy,
    SynchronizedWith,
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

/// Runs one action. 2026-12-03: a successful action that returns a typed result also returns `analysis`, the form `CreateGraph` reads. Its required fields are MEASURED
/// from the same media with every optional detector off — nothing is filled in. When that measurement fails, `analysis_absent` says why and there is no `analysis`.
pub async fn execute(input: Value) -> Result<Value, String> {
    let request = input.clone();
    let mut out = execute_action(input).await?;
    if out["success"] == serde_json::json!(true) && out.get("analysis").is_none() {
        match carried_analysis(request, &out["action"], &out["result"]).await {
            Ok(Some(analysis)) => out["analysis"] = analysis,
            Ok(None) => {}
            Err(why) => out["analysis_absent"] = serde_json::json!(why),
        }
    }
    Ok(out)
}

/// The `analysis` of one successful action: Analyze's result is already one; scenes and tracks go into the analysis probed from the same video.
async fn carried_analysis(request: Value, action: &Value, result: &Value) -> Result<Option<Value>, String> {
    let action = action.as_str().unwrap_or("");
    if action == "Analyze" { return Ok(Some(result.clone())); }
    if !matches!(action, "DetectScenes" | "TrackObjects") || result.as_array().map_or(true, |a| a.is_empty()) { return Ok(None); }
    let request: VideoModalityInput = serde_json::from_value(request).map_err(|e| format!("cannot re-read the request: {e}"))?;
    let data = match &request.action {
        VideoAction::DetectScenes { video_data, .. } | VideoAction::TrackObjects { video_data, .. } => video_data,
        _ => return Ok(None),
    };
    let mut analysis = analyze_video(data, AnalysisDepth::default(), 0.0, false, false, false, false).await?;
    let read = |e: serde_json::Error| format!("the {action} result cannot be placed in the analysis: {e}");
    if action == "DetectScenes" { analysis.scenes = serde_json::from_value(result.clone()).map_err(read)?; } else { analysis.object_tracks = serde_json::from_value(result.clone()).map_err(read)?; }
    serde_json::to_value(analysis).map(Some).map_err(|e| e.to_string())
}

async fn execute_action(input: Value) -> Result<Value, String> {
    let start_time = std::time::Instant::now();

    // Honest refusal for a text-only "mention" with no real raw video data
    // attached, BEFORE the strict typed deserialization below would reject
    // it with an accidental, low-level parse error. Only the one action that
    // requires raw data (Analyze) is checked.
    if input.get("action").and_then(|a| a.get("type")).and_then(|t| t.as_str()) == Some("Analyze")
        && input.get("action").and_then(|a| a.get("video_data")).map(|d| d.is_null()).unwrap_or(true)
    {
        return Ok(serde_json::json!({
            "success": false,
            "action": "Analyze",
            "result": null,
            "error": "No raw video data provided — this call appears to be a text-only mention with no attached data file; real video analysis requires an actual data file",
            "metadata": {
                "pipeline_id": PIPELINE_ID,
                "pipeline_version": PIPELINE_VERSION,
                "processing_time_ms": start_time.elapsed().as_millis(),
                "timestamp": chrono::Utc::now().to_rfc3339()
            }
        }));
    }

    let input: VideoModalityInput =
        serde_json::from_value(input).map_err(|e| format!("Failed to parse input: {}", e))?;

    let result = match input.action {
        VideoAction::MeasureFile { path, items, width, height, audio_onsets_s } => { let mut v = measure_video_file(&path, items, width.unwrap_or(160), height.unwrap_or(90))?;
            // F3 (EDITED 2026-11-25): CROSS-MODAL feedback — frame pairs just under the clip threshold (≥ 70 % of it) within ±2 frames of an AUDIO ONSET are listed as candidate cuts (evidence from another modality; NOT added to the boundaries unless the F3 gate adopts the rule)
            if !audio_onsets_s.is_empty() && crate::feedback_enabled_video() { if let (Some(thr), Some(fps), Some(d)) = (v["boundary_threshold"].as_f64(), v["fps"].as_f64(), v.get("pair_distances").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|y| y.as_f64()).collect::<Vec<f64>>())) {
                let cands: Vec<f64> = (0..d.len()).filter(|&i| d[i] <= thr && d[i] >= 0.7 * thr).map(|i| (i + 1) as f64 / fps).filter(|t| audio_onsets_s.iter().any(|o| (o - t).abs() <= 2.0 / fps)).collect();
                v["candidate_cuts_near_audio_onsets_s"] = serde_json::json!(cands); v["f3_rule"] = serde_json::json!("pairs at 70-100 % of the threshold within ±2 frames of an audio onset (candidates only)"); } } ("MeasureFile", VideoResult::Measured(v)) }
        VideoAction::Cinema { path, width, height, judge } => { let mut v = cinema_study(&path, width.unwrap_or(160), height.unwrap_or(90))?; if judge { type_shots(&mut v).await; } ("Cinema", VideoResult::Measured(v)) }
        VideoAction::Measure { frames, items } => { let v = measure_video(&frames, &items)?; ("Measure", VideoResult::Measured(v)) }

        VideoAction::Analyze {
            judge,
            video_data,
            depth,
            sample_rate_fps,
            detect_scenes,
            detect_objects,
            analyze_audio,
            extract_keyframes,
        } => {
            let analysis = analyze_video(
                &video_data,
                depth,
                sample_rate_fps,
                detect_scenes,
                detect_objects,
                analyze_audio,
                extract_keyframes,
            )
            .await?;
            let mut analysis = analysis;
            if judge { fill_shots(&video_data, &mut analysis).await; }
            ("Analyze", VideoResult::Analysis(analysis))
        }

        VideoAction::CreateGraph {
            analysis,
            project_id,
            graph_name,
        } => {
            let mut graph = create_graph(analysis, project_id, graph_name).await?;
            if let Err(e) = persist_video_graph(&mut graph).await {
                eprintln!("video CreateGraph: ZSEI persistence failed: {e}");
            }
            ("CreateGraph", VideoResult::Graph(graph))
        }

        VideoAction::UpdateGraph { graph_id, updates } => {
            let graph = update_graph(graph_id, updates).await?;
            ("UpdateGraph", VideoResult::Graph(graph))
        }

        VideoAction::QueryGraph { graph_id, query } => {
            let result = query_graph(graph_id, query).await?;
            ("QueryGraph", VideoResult::Query(result))
        }

        VideoAction::GetGraph { graph_id } => {
            let graph = get_graph(graph_id).await?;
            ("GetGraph", VideoResult::Graph(graph))
        }

        VideoAction::ExtractFrame {
            video_data,
            timestamp,
            format,
        } => {
            let frame = extract_frame(&video_data, timestamp, format).await?;
            ("ExtractFrame", VideoResult::Frame(frame))
        }

        VideoAction::ExtractClip {
            video_data,
            start_time,
            end_time,
            include_audio,
        } => {
            let clip = extract_clip(&video_data, start_time, end_time, include_audio).await?;
            ("ExtractClip", VideoResult::Clip(clip))
        }

        VideoAction::DetectScenes {
            video_data,
            threshold,
            min_scene_length,
        } => {
            let scenes = detect_scenes(&video_data, threshold, min_scene_length).await?;
            ("DetectScenes", VideoResult::Scenes(scenes))
        }

        VideoAction::TrackObjects {
            video_data,
            object_classes,
            sample_rate_fps,
        } => {
            let tracks = track_objects(&video_data, object_classes, sample_rate_fps).await?;
            ("TrackObjects", VideoResult::Tracks(tracks))
        }

        VideoAction::LinkToModality {
            video_graph_id,
            target_graph_id,
            target_modality,
            relationship,
        } => {
            let link =
                link_to_modality(video_graph_id, target_graph_id, &target_modality, relationship)
                    .await?;
            ("LinkToModality", VideoResult::Link(link))
        }

        VideoAction::TriggerSemanticHook {
            graph_id,
            hook_type,
            options,
        } => {
            let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
            ("TriggerSemanticHook", VideoResult::Hook(result))
        }
    };

    let output = VideoModalityOutput {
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

// ============================================================================
// REAL VIDEO ANALYSIS (D16): ffprobe / ffmpeg adapters.
// Every value below is either read from the file's own container/stream
// metadata (ffprobe), or measured by an ffmpeg filter (scene cuts, silence,
// loudness), or ABSENT with a reason. Object detection / tracking / shot typing
// / speech-vs-music classification need models and are visual-mcp's surface.
// ============================================================================

const FFPROBE_MISSING: &str = "ffprobe not installed (video metadata is absent)";
const FFMPEG_MISSING: &str = "ffmpeg not installed (this operation is absent)";
// 2026-12-01 (no caps): MAX_KEYFRAMES (400) REMOVED — `parse_keyframes` truncated the I-frame list to 400, so a long video lost every keyframe past
// the 400th. All keyframes are kept. (MAX_INLINE_FRAME_BYTES stays: it only decides inline vs by-path delivery of ONE frame's bytes — the frame
// is always readable from `path`, as the note says.)
const MAX_INLINE_FRAME_BYTES: usize = 2 * 1024 * 1024;

/// A video made available as a local file. Byte inputs are written to the temp dir
/// and removed on drop.
#[derive(Debug)]   // 2026-11-30: the test's unwrap_err needs it (the test target did not compile)
struct LocalVideo {
    path: String,
    temp: bool,
}

impl Drop for LocalVideo {
    fn drop(&mut self) {
        if self.temp {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn fnv64_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}", h)
}

fn materialize_video(v: &VideoData) -> Result<LocalVideo, String> {
    match v {
        VideoData::FilePath(p) => {
            if p.contains('\0') || !std::path::Path::new(p).is_file() {
                return Err(format!("video file not found: {p}"));
            }
            Ok(LocalVideo { path: p.clone(), temp: false })
        }
        VideoData::Bytes(b) => {
            let path = std::env::temp_dir().join(format!("ozone-video-in-{}.bin", fnv64_hex(b)));
            std::fs::write(&path, b).map_err(|e| format!("cannot stage video bytes: {e}"))?;
            Ok(LocalVideo { path: path.to_string_lossy().into_owned(), temp: true })
        }
        VideoData::Url(u) => Err(format!("video URL input is absent: this pipeline does no network I/O ({u})")),
    }
}

/// Run an external tool; "not found" becomes the exact absent-reason string.
fn run_tool(bin: &str, args: &[String], missing: &str) -> Result<(Vec<u8>, String, bool), String> {
    match std::process::Command::new(bin).args(args).output() {
        Ok(o) => Ok((o.stdout, String::from_utf8_lossy(&o.stderr).into_owned(), o.status.success())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(missing.to_string()),
        Err(e) => Err(format!("{bin} failed to start: {e}")),
    }
}

fn tail(s: &str, n: usize) -> String {
    let t: Vec<&str> = s.lines().rev().take(n).collect();
    t.into_iter().rev().collect::<Vec<_>>().join(" | ")
}

fn ffprobe_json(path: &str) -> Result<Value, String> {
    let args: Vec<String> = ["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", "-i", path].iter().map(|s| s.to_string()).collect();
    let (out, err, ok) = run_tool("ffprobe", &args, FFPROBE_MISSING)?;
    if !ok {
        return Err(format!("ffprobe could not read the file: {}", tail(&err, 2)));
    }
    serde_json::from_slice(&out).map_err(|e| format!("ffprobe returned unparseable JSON: {e}"))
}

/// "30000/1001" -> 29.97; "0/0" and malformed -> None.
fn parse_frame_rate(s: &str) -> Option<f64> {
    let (n, d) = s.split_once('/')?;
    let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    if d == 0.0 || n <= 0.0 {
        None
    } else {
        Some(n / d)
    }
}

fn jstr(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn jnum_str(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| x.as_f64()))
}

/// Container/stream facts -> VideoAnalysisResult (pure; testable on canned ffprobe JSON).
fn probe_to_analysis(j: &Value, want_audio: bool) -> VideoAnalysisResult {
    let empty = Vec::new();
    let streams = j.get("streams").and_then(|s| s.as_array()).unwrap_or(&empty);
    let fmt = j.get("format").cloned().unwrap_or(Value::Null);
    let video = streams.iter().find(|s| {
        s.get("codec_type").and_then(|c| c.as_str()) == Some("video")
            && s.get("disposition").and_then(|d| d.get("attached_pic")).and_then(|a| a.as_i64()) != Some(1)
    });
    let audio = streams.iter().find(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("audio"));
    let mut meta: HashMap<String, Value> = HashMap::new();
    meta.insert("source".to_string(), Value::String("ffprobe".to_string()));
    let mut absent: Vec<Value> = vec![
        Value::String("shots: absent — shot typing/camera movement needs a classifier".to_string()),
        Value::String("object_tracks: absent — detection/tracking needs models (visual-mcp over extracted frames)".to_string()),
        Value::String("quality.*: absent — no computed estimator (0.0 means 'not computed')".to_string()),
    ];

    let mut res = VideoAnalysisResult::default();
    if let Some(v) = video {
        res.width = v.get("width").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        res.height = v.get("height").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let fps = jstr(v, "avg_frame_rate").and_then(|s| parse_frame_rate(&s)).or_else(|| jstr(v, "r_frame_rate").and_then(|s| parse_frame_rate(&s)));
        match fps {
            Some(f) => res.fps = f as f32,
            None => absent.push(Value::String("fps: absent — stream reports no valid frame rate".to_string())),
        }
        res.codec = jstr(v, "codec_name").unwrap_or_default();
        for k in ["pix_fmt", "profile", "level", "field_order", "display_aspect_ratio", "sample_aspect_ratio", "color_space", "color_range", "bits_per_raw_sample"] {
            if let Some(x) = v.get(k) {
                meta.insert(k.to_string(), x.clone());
            }
        }
        let rot = v
            .get("tags")
            .and_then(|t| t.get("rotate"))
            .and_then(|r| r.as_str().and_then(|s| s.parse::<i64>().ok()))
            .or_else(|| {
                v.get("side_data_list")
                    .and_then(|l| l.as_array())
                    .and_then(|l| l.iter().find_map(|d| d.get("rotation").and_then(|r| r.as_i64())))
            });
        if let Some(r) = rot {
            meta.insert("rotation_degrees".to_string(), Value::from(r));
        }
        if let Some(n) = jnum_str(v, "nb_frames") {
            res.frame_count = n as u64;
        }
    } else {
        absent.push(Value::String("video stream: absent — the file has no video stream".to_string()));
    }
    let dur = jnum_str(&fmt, "duration").or_else(|| video.and_then(|v| jnum_str(v, "duration")));
    match dur {
        Some(d) => res.duration_seconds = d as f32,
        None => absent.push(Value::String("duration: absent — container reports none".to_string())),
    }
    if res.frame_count == 0 && res.fps > 0.0 && res.duration_seconds > 0.0 {
        res.frame_count = (res.duration_seconds as f64 * res.fps as f64).floor() as u64;
        meta.insert("frame_count_estimated".to_string(), Value::Bool(true));
        meta.insert("frame_count_basis".to_string(), Value::String("floor(duration x fps); the stream reports no nb_frames".to_string()));
    }
    res.format = jstr(&fmt, "format_name").unwrap_or_default();
    if let Some(n) = jstr(&fmt, "format_long_name") {
        meta.insert("format_long_name".to_string(), Value::String(n));
    }
    if let Some(b) = jnum_str(&fmt, "bit_rate") {
        res.bitrate_kbps = (b / 1000.0).round() as u32;
    }
    if let Some(tags) = fmt.get("tags") {
        for k in ["creation_time", "title", "encoder", "major_brand"] {
            if let Some(x) = tags.get(k) {
                meta.insert(k.to_string(), x.clone());
            }
        }
    }
    if want_audio {
        res.audio_analysis = Some(match audio {
            Some(a) => AudioAnalysis {
                has_audio: true,
                codec: jstr(a, "codec_name"),
                sample_rate: jnum_str(a, "sample_rate").map(|x| x as u32),
                channels: a.get("channels").and_then(|c| c.as_u64()).map(|c| c as u8),
                speech_segments: Vec::new(),
                music_segments: Vec::new(),
                silence_segments: Vec::new(),
                loudness_lufs: None,
            },
            None => AudioAnalysis { has_audio: false, codec: None, sample_rate: None, channels: None, speech_segments: Vec::new(), music_segments: Vec::new(), silence_segments: Vec::new(), loudness_lufs: None },
        });
        absent.push(Value::String("audio speech/music segments: absent — classification needs a model".to_string()));
    }
    meta.insert("absent_reasons".to_string(), Value::Array(absent));
    meta.insert(
        "geom".to_string(),
        serde_json::json!({"frame": "video-px", "kind": "grid", "x": 0, "y": 0, "w": res.width, "h": res.height, "origin": "top-left"}),
    );
    meta.insert(
        "span".to_string(),
        serde_json::json!({"frame": "time:video", "kind": "span", "start": 0.0, "end": res.duration_seconds}),
    );
    res.metadata = meta;
    res
}

/// Scene cuts from ffmpeg's `select` + `metadata=print` output (stdout+stderr text).
/// Lines carry `pts_time:<t>` then `lavfi.scene_score=<s>`; both layouts of
/// different ffmpeg versions are accepted.
fn parse_scene_cuts(text: &str) -> Vec<(f64, f64)> {
    let mut cur: Option<f64> = None;
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(i) = line.find("pts_time:") {
            let rest = &line[i + "pts_time:".len()..];
            let num: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
            if let Ok(t) = num.parse::<f64>() {
                cur = Some(t);
            }
        }
        if let Some(i) = line.find("lavfi.scene_score=") {
            let rest = &line[i + "lavfi.scene_score=".len()..];
            let num: String = rest.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if let (Some(t), Ok(s)) = (cur, num.parse::<f64>()) {
                out.push((t, s));
                cur = None;
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    out
}

/// silencedetect stderr -> (start, end) pairs; an unterminated silence ends at `total`.
fn parse_silence(text: &str, total: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut open: Option<f64> = None;
    let num_after = |line: &str, key: &str| -> Option<f64> {
        let i = line.find(key)?;
        let rest = &line[i + key.len()..];
        let n: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
        n.parse().ok()
    };
    for line in text.lines() {
        if let Some(s) = num_after(line, "silence_start:") {
            open = Some(s.max(0.0));
        } else if let Some(e) = num_after(line, "silence_end:") {
            if let Some(s) = open.take() {
                out.push((s, e));
            }
        }
    }
    if let Some(s) = open {
        if total > s {
            out.push((s, total));
        }
    }
    out
}

/// ebur128 summary -> integrated loudness (LUFS).
fn parse_integrated_lufs(text: &str) -> Option<f32> {
    let i = text.rfind("Integrated loudness")?;
    let rest = &text[i..];
    let j = rest.find("I:")?;
    let num: String = rest[j + 2..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    num.parse().ok()
}

/// ffprobe `-skip_frame nokey` frames JSON -> I-frame timestamps.
fn parse_keyframes(j: &Value) -> Vec<f64> {
    let mut v: Vec<f64> = j
        .get("frames")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().filter_map(|f| jnum_str(f, "pts_time").or_else(|| jnum_str(f, "best_effort_timestamp_time"))).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    v
}

fn scene_cuts_for(path: &str, threshold: f64) -> Result<Vec<(f64, f64)>, String> {
    let thr = if threshold > 0.0 { threshold.clamp(0.05, 0.95) } else { 0.4 };
    let args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostats".into(),
        "-i".into(),
        path.into(),
        "-an".into(),
        "-vf".into(),
        format!("select='gt(scene,{thr:.3})',metadata=print"),
        "-f".into(),
        "null".into(),
        "-".into(),
    ];
    let (out, err, ok) = run_tool("ffmpeg", &args, FFMPEG_MISSING)?;
    if !ok {
        return Err(format!("ffmpeg scene detection failed: {}", tail(&err, 2)));
    }
    let text = format!("{}\n{}", String::from_utf8_lossy(&out), err);
    Ok(parse_scene_cuts(&text))
}

/// Cuts -> contiguous scenes covering [0, duration]; cuts closer than `min_len` to the
/// previous kept cut (or to either end) are dropped. First scene has no cut score: confidence 1.0
/// is NOT a claim — it starts at 0 by definition (see metadata).
fn scenes_from_cuts(cuts: &[(f64, f64)], duration: f64, fps: f64, min_len: f64) -> Vec<Scene> {
    let mut kept: Vec<(f64, f64)> = Vec::new();
    let mut last = 0.0f64;
    for (t, s) in cuts {
        if *t > last + min_len && *t < duration - min_len.min(duration) {
            kept.push((*t, *s));
            last = *t;
        }
    }
    let mut bounds: Vec<(f64, Option<f64>)> = vec![(0.0, None)];
    bounds.extend(kept.into_iter().map(|(t, sc)| (t, Some(sc))));
    let mut scenes = Vec::new();
    for (i, (start, score)) in bounds.iter().enumerate() {
        let end = bounds.get(i + 1).map(|b| b.0).unwrap_or(duration);
        if end <= *start {
            continue;
        }
        let sf = (*start * fps).round() as u64;
        let ef = (end * fps).round() as u64;
        scenes.push(Scene {
            scene_id: format!("scene_{}", i + 1),
            scene_number: i + 1,
            start_time: *start as f32,
            end_time: end as f32,
            start_frame: sf,
            end_frame: ef,
            description: None,
            dominant_colors: Vec::new(),
            key_objects: Vec::new(),
            scene_type: None,
            cut_score: score.map(|v| v as f32),
            thumbnail_frame: sf + (ef.saturating_sub(sf)) / 2,
        });
    }
    scenes
}

fn analyze_video_blocking(
    path: &str,
    detect_scenes: bool,
    detect_objects: bool,
    analyze_audio: bool,
    extract_keyframes: bool,
) -> Result<VideoAnalysisResult, String> {
    let probe = ffprobe_json(path)?;
    let mut res = probe_to_analysis(&probe, analyze_audio);
    let dur = res.duration_seconds as f64;
    let fps = res.fps as f64;
    let mut notes: Vec<Value> = Vec::new();

    if detect_scenes {
        if dur > 0.0 && fps > 0.0 {
            match scene_cuts_for(path, 0.4) {
                Ok(cuts) => {
                    res.scenes = scenes_from_cuts(&cuts, dur, fps, 0.0);
                    notes.push(Value::String("scenes: ffmpeg select(scene>0.4); cut_score = the opening cut's measured scene score; scene 1 starts at 0 by definition (cut_score None)".to_string()));
                }
                Err(e) => notes.push(Value::String(format!("scenes: absent — {e}"))),
            }
        } else {
            notes.push(Value::String("scenes: absent — duration or frame rate unknown".to_string()));
        }
    }
    if extract_keyframes {
        let args: Vec<String> = ["-v", "quiet", "-select_streams", "v:0", "-skip_frame", "nokey", "-show_entries", "frame=pts_time,best_effort_timestamp_time", "-of", "json", "-i", path].iter().map(|s| s.to_string()).collect();
        match run_tool("ffprobe", &args, FFPROBE_MISSING) {
            Ok((out, _, true)) => {
                let times = parse_keyframes(&serde_json::from_slice::<Value>(&out).unwrap_or(Value::Null));
                for t in times {
                    let scene = res.scenes.iter().find(|s| (s.start_time as f64) <= t + 1e-3 && t < s.end_time as f64 + 1e-3);
                    let at_start = scene.map(|s| (s.start_time as f64 - t).abs() < 0.05).unwrap_or(false);
                    res.keyframes.push(Keyframe {
                        frame_number: (t * fps).round() as u64,
                        timestamp: t as f32,
                        significance: if at_start { KeyframeSignificance::SceneStart } else { KeyframeSignificance::Periodic },
                        score: None,
                        objects: Vec::new(),
                        scene_id: scene.map(|s| s.scene_id.clone()),
                        shot_id: None,
                    });
                }
                notes.push(Value::String("keyframes: codec I-frames (score 1.0 = certain I-frame, NOT visual importance; capped at 400)".to_string()));
            }
            Ok((_, err, false)) => notes.push(Value::String(format!("keyframes: absent — ffprobe failed: {}", tail(&err, 2)))),
            Err(e) => notes.push(Value::String(format!("keyframes: absent — {e}"))),
        }
    }
    if analyze_audio {
        if let Some(a) = res.audio_analysis.as_mut() {
            if a.has_audio {
                let sil_args: Vec<String> = ["-hide_banner", "-nostats", "-i", path, "-vn", "-af", "silencedetect=noise=-35dB:d=0.5", "-f", "null", "-"].iter().map(|s| s.to_string()).collect();
                match run_tool("ffmpeg", &sil_args, FFMPEG_MISSING) {
                    Ok((_, err, true)) => {
                        a.silence_segments = parse_silence(&err, dur)
                            .into_iter()
                            .map(|(s, e)| AudioSegment { start_time: s as f32, end_time: e as f32, segment_type: "silence".to_string() })
                            .collect();
                        notes.push(Value::String("audio silence: ffmpeg silencedetect noise<=-35dB d>=0.5s (threshold decision; a segment is present when the rule is satisfied)".to_string()));
                    }
                    Ok((_, err, false)) => notes.push(Value::String(format!("audio silence: absent — ffmpeg failed: {}", tail(&err, 2)))),
                    Err(e) => notes.push(Value::String(format!("audio silence: absent — {e}"))),
                }
                let ld_args: Vec<String> = ["-hide_banner", "-nostats", "-i", path, "-vn", "-af", "ebur128=framelog=quiet", "-f", "null", "-"].iter().map(|s| s.to_string()).collect();
                if let Ok((_, err, true)) = run_tool("ffmpeg", &ld_args, FFMPEG_MISSING) {
                    a.loudness_lufs = parse_integrated_lufs(&err);
                }
            }
        }
    }
    if detect_objects {
        notes.push(Value::String("object_tracks: absent — detection needs models (extract frames, then visual-mcp yolo_detect)".to_string()));
    }
    if !notes.is_empty() {
        res.metadata.insert("analysis_notes".to_string(), Value::Array(notes));
    }
    Ok(res)
}

async fn analyze_video(
    video_data: &VideoData,
    _depth: AnalysisDepth,
    _sample_rate_fps: f32,
    detect_scenes: bool,
    detect_objects: bool,
    analyze_audio: bool,
    extract_keyframes: bool,
) -> Result<VideoAnalysisResult, String> {
    let lv = materialize_video(video_data)?;
    tokio::task::spawn_blocking(move || {
        let path = lv.path.clone();
        let r = analyze_video_blocking(&path, detect_scenes, detect_objects, analyze_audio, extract_keyframes);
        drop(lv);
        r
    })
    .await
    .map_err(|e| format!("analysis task failed: {e}"))?
}

// ============================================================================
// ZSEI OVER HTTP + PERSISTENCE (the text/code/math/image revival pattern)
// ============================================================================

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let client = reqwest::Client::new();
    let body = serde_json::json!({"query": query, "session_token": ""});
    let resp = client
        .post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("ZSEI unreachable: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
    } else {
        Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string())
    }
}

async fn persist_video_graph(graph: &mut VideoGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .filter_map(|n| n.label.to_lowercase().split_whitespace().next().map(String::from))
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("video".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!(
        "Video graph ({} nodes, {} edges)",
        graph.nodes.len(), graph.edges.len()
    );
    let now = chrono::Utc::now().timestamp() as u64;
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Video", "created_at": now,
                "updated_at": now, "provenance": "video-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["video"], "relationships": [], "learned_associations": [], "embedding": null},
            "storage": {"db_shard_id": null, "vector_index_ref": null,
                "object_store_path": null, "compression_type": "None"},
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
        }
    });
    let result = zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": graph.project_id, "container": container }
    })).await?;
    let new_id = result.get("ContainerID").and_then(|c| c.as_u64())
        .ok_or("CreateContainer returned no ContainerID")?;
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel = format!("graphs/video_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    std::fs::write(&abs, serde_json::to_string_pretty(&serde_json::json!({
        "graph_id": new_id, "nodes": graph.nodes, "edges": graph.edges,
        // 2026-11-27: the source, name, project, metadata and timestamps were NOT persisted, so get_graph invented them on load; they are stored now
        "name": graph.name, "project_id": graph.project_id, "source": graph.source, "metadata": graph.metadata, "created_at": graph.created_at, "updated_at": graph.updated_at
    })).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

async fn create_graph(
    analysis: VideoAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
) -> Result<VideoGraph, String> {
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let supplied = supplied_records::records(&analysis, &["bitrate_kbps", "music_segments", "silence_segments", "speech_segments", "quality"]);
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;

    // Create root video node
    let video_node_id = node_id_counter;
    nodes.push(VideoGraphNode {
        node_id: video_node_id,
        node_type: VideoNodeType::Video,
        label: "Video".to_string(),
        content: format!(
            "{}x{} {:.1}s @ {:.0}fps",
            analysis.width, analysis.height, analysis.duration_seconds, analysis.fps
        ),
        time_range: Some(TimeRange {
            start: 0.0,
            end: analysis.duration_seconds,
        }),
        frame_range: Some(FrameRange {
            start: 0,
            end: analysis.frame_count,
        }),
        properties: {
            let mut props = HashMap::new();
            props.insert("width".to_string(), Value::from(analysis.width));
            props.insert("height".to_string(), Value::from(analysis.height));
            props.insert("fps".to_string(), Value::from(analysis.fps));
            props.insert("codec".to_string(), Value::from(analysis.codec.clone()));
            // Geometry (docs/SPATIAL_GEOMETRY_LAYER.md): the picture plane is a pixel
            // grid in frame "video-px"; the clip's extent in time is a Span.
            props.insert("geom".to_string(), serde_json::json!({"frame": "video-px", "kind": "grid", "x": 0, "y": 0, "w": analysis.width, "h": analysis.height, "origin": "top-left"}));
            props.insert("frame".to_string(), Value::from("video-px"));
            props.insert("span".to_string(), serde_json::json!({"frame": "time:video", "kind": "span", "start": 0.0, "end": analysis.duration_seconds}));
            props
        },
        annotations: vec![],
    });
    node_id_counter += 1;

    // AUDIO (2026-12-15): the analysis carried a whole AudioAnalysis (codec, sample rate, channels, loudness, speech / music / silence segments) and the graph kept only a boolean `has_audio_analysis`
    // elsewhere. The audio track is a node of its own with everything stated about it, and every speech / music / silence segment is an AudioSegment node on it (its time span as stated).
    // A file that states it has NO audio track gets the fact on the video node and no invented track.
    if let Some(au) = &analysis.audio_analysis {
        if let Some(root) = nodes.iter_mut().find(|n| n.node_id == video_node_id) { root.properties.insert("has_audio".to_string(), Value::from(au.has_audio)); }
        if au.has_audio {
            let track_id = node_id_counter; node_id_counter += 1;
            nodes.push(VideoGraphNode {
                node_id: track_id, node_type: VideoNodeType::AudioTrack, label: "Audio track".to_string(),
                content: format!("Audio: codec {:?}, {:?} Hz, {:?} channel(s), loudness {:?} LUFS; {} speech, {} music, {} silence segment(s)", au.codec, au.sample_rate, au.channels, au.loudness_lufs, au.speech_segments.len(), au.music_segments.len(), au.silence_segments.len()),
                time_range: Some(TimeRange { start: 0.0, end: analysis.duration_seconds }), frame_range: None,
                properties: match serde_json::to_value(au) { Ok(Value::Object(m)) => m.into_iter().filter(|(k, _)| !k.ends_with("_segments")).collect(), _ => HashMap::new() },
                annotations: vec![],
            });
            edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: video_node_id, to_node: track_id, edge_type: VideoEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
            for (kind, segs) in [("speech", &au.speech_segments), ("music", &au.music_segments), ("silence", &au.silence_segments)] {
                for sg in segs {
                    let seg_id = node_id_counter; node_id_counter += 1;
                    nodes.push(VideoGraphNode {
                        node_id: seg_id, node_type: VideoNodeType::AudioSegment, label: format!("{kind} segment"),
                        content: format!("{kind} {:.2}-{:.2} s ({})", sg.start_time, sg.end_time, sg.segment_type),
                        time_range: Some(TimeRange { start: sg.start_time, end: sg.end_time }), frame_range: None,
                        properties: HashMap::from([("kind".to_string(), Value::from(kind)), ("segment_type".to_string(), Value::from(sg.segment_type.clone()))]),
                        annotations: vec![],
                    });
                    edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: track_id, to_node: seg_id, edge_type: VideoEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
                }
            }
        }
    }

    // Create scene nodes
    let mut scene_node_map: HashMap<String, u64> = HashMap::new();
    for scene in &analysis.scenes {
        let scene_node_id = node_id_counter;
        scene_node_map.insert(scene.scene_id.clone(), scene_node_id);

        nodes.push(VideoGraphNode {
            node_id: scene_node_id,
            node_type: VideoNodeType::Scene,
            label: format!("Scene {}", scene.scene_number),
            content: scene
                .description
                .clone()
                .unwrap_or_else(|| format!("Scene {}", scene.scene_number)),
            time_range: Some(TimeRange {
                start: scene.start_time,
                end: scene.end_time,
            }),
            frame_range: Some(FrameRange {
                start: scene.start_frame,
                end: scene.end_frame,
            }),
            properties: {
                let mut props = HashMap::new();
                if let Some(cs) = scene.cut_score { props.insert("cut_score".to_string(), serde_json::json!(cs)); }
                if let Some(st) = &scene.scene_type {
                    props.insert(
                        "scene_type".to_string(),
                        serde_json::to_value(st).unwrap_or(Value::Null),
                    );
                }
                props.insert("geom".to_string(), serde_json::json!({"frame": "time:video", "kind": "span", "start": scene.start_time, "end": scene.end_time}));
                props
            },
            annotations: vec![],
        });

        edges.push(VideoGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: video_node_id,
            to_node: scene_node_id,
            edge_type: VideoEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });

        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, never awaited inline.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let pid = project_id;
            let gid = graph_id;
            let nid = scene_node_id;
            let scene_num = scene.scene_number;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": pid,
                        "modality": "video",
                        "graph_id": gid,
                        "node_id": nid,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": format!("Scene:{}", scene_num),
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        node_id_counter += 1;
    }

    // Add temporal edges between scenes
    for i in 0..analysis.scenes.len() {
        if i + 1 < analysis.scenes.len() {
            let current_id = scene_node_map[&analysis.scenes[i].scene_id];
            let next_id = scene_node_map[&analysis.scenes[i + 1].scene_id];

            edges.push(VideoGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: current_id,
                to_node: next_id,
                edge_type: VideoEdgeType::Precedes,
                weight: 1.0,
                properties: HashMap::new(),
            });
        }
    }

    // Create shot nodes
    for shot in &analysis.shots {
        let shot_node_id = node_id_counter;

        nodes.push(VideoGraphNode {
            node_id: shot_node_id,
            node_type: VideoNodeType::Shot,
            label: format!("Shot {}", shot.shot_number),
            content: if matches!(shot.shot_type, ShotType::Unknown) { "shot (type not stated)".to_string() } else { format!("{:?}", shot.shot_type) },
            time_range: Some(TimeRange {
                start: shot.start_time,
                end: shot.end_time,
            }),
            frame_range: Some(FrameRange {
                start: shot.start_frame,
                end: shot.end_frame,
            }),
            properties: {
                let mut props = HashMap::new();
                props.insert("geom".to_string(), serde_json::json!({"frame": "time:video", "kind": "span", "start": shot.start_time, "end": shot.end_time}));
                props
            },
            annotations: vec![],
        });

        // Edge from scene to shot
        if let Some(&scene_node_id) = scene_node_map.get(&shot.scene_id) {
            edges.push(VideoGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: scene_node_id,
                to_node: shot_node_id,
                edge_type: VideoEdgeType::Contains,
                weight: 1.0,   // present (2026-11-27: was a confidence)
                properties: HashMap::new(),
            });
        }

        node_id_counter += 1;
    }

    // Create keyframe nodes
    for keyframe in &analysis.keyframes {
        let kf_node_id = node_id_counter;

        nodes.push(VideoGraphNode {
            node_id: kf_node_id,
            node_type: VideoNodeType::Keyframe,
            label: format!("Frame {}", keyframe.frame_number),
            content: format!("{:?} at {:.2}s", keyframe.significance, keyframe.timestamp),
            time_range: Some(TimeRange {
                start: keyframe.timestamp,
                end: keyframe.timestamp,
            }),
            frame_range: Some(FrameRange {
                start: keyframe.frame_number,
                end: keyframe.frame_number,
            }),
            properties: {
                let mut props = HashMap::new();
                props.insert("keyframe_score".to_string(), serde_json::json!(keyframe.score));   // 2026-11-27: was the node's confidence
                props.insert("geom".to_string(), serde_json::json!({"frame": "time:video", "kind": "span", "start": keyframe.timestamp, "end": keyframe.timestamp}));
                props
            },
            annotations: vec![],
        });

        // Edge from scene to keyframe
        if let Some(scene_id) = &keyframe.scene_id {
            if let Some(&scene_node_id) = scene_node_map.get(scene_id) {
                edges.push(VideoGraphEdge {
                    edge_id: edges.len() as u64 + 1,
                    from_node: scene_node_id,
                    to_node: kf_node_id,
                    edge_type: VideoEdgeType::Contains,
                    weight: keyframe.score.unwrap_or(1.0), // structural edge weight when the keyframe has no score
                    properties: HashMap::new(),
                });
            }
        }

        node_id_counter += 1;
    }

    // Create object track nodes
    for track in &analysis.object_tracks {
        let track_node_id = node_id_counter;

        nodes.push(VideoGraphNode {
            node_id: track_node_id,
            node_type: VideoNodeType::ObjectTrack,
            label: track.object_label.clone(),
            content: format!(
                "{} visible for {:.1}s",
                track.object_label, track.total_visible_time
            ),
            time_range: Some(TimeRange {
                start: track.first_seen,
                end: track.last_seen,
            }),
            frame_range: None,
            // 2026-12-16: every stated field of the track (its id, label, first / last seen, total visible time, whatever else the structure holds) except the appearances, which are nodes of their own below; the node used to carry none of them
            properties: match serde_json::to_value(track) { Ok(Value::Object(m)) => m.into_iter().filter(|(k, _)| k != "appearances").collect(), _ => HashMap::new() },
            annotations: vec![],
        });

        edges.push(VideoGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: video_node_id,
            to_node: track_node_id,
            edge_type: VideoEdgeType::Contains,
            weight: 1.0,   // present (2026-11-27: was a confidence)
            properties: HashMap::new(),
        });

        node_id_counter += 1;

        // 2026-12-16: each appearance of the track (a stretch of time the object is visible, with the timestamped boxes) is a node on the track; the boxes are an attribute of ONE appearance node, never a node per box
        for (ai, ap) in track.appearances.iter().enumerate() {
            let ap_id = node_id_counter; node_id_counter += 1;
            nodes.push(VideoGraphNode {
                node_id: ap_id, node_type: VideoNodeType::ObjectAppearance, label: format!("{} appearance {}", track.object_label, ai + 1),
                content: format!("{} visible {:.2}-{:.2} s ({} box(es))", track.object_label, ap.start_time, ap.end_time, ap.bounding_boxes.len()),
                time_range: Some(TimeRange { start: ap.start_time, end: ap.end_time }), frame_range: None,
                properties: match serde_json::to_value(ap) { Ok(Value::Object(m)) => m.into_iter().collect(), _ => HashMap::new() },
                annotations: vec![],
            });
            edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: track_node_id, to_node: ap_id, edge_type: VideoEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
        }
        // AppearsIn (2026-12-16): the track appears in a scene when one of its appearances' time spans INTERSECTS the scene's (shared time > 0): a fact of the stated times, no judgement. One edge per (track, scene).
        for scene in &analysis.scenes {
            let overlap: f32 = track.appearances.iter().map(|ap| (ap.end_time.min(scene.end_time) - ap.start_time.max(scene.start_time)).max(0.0)).sum();
            if overlap > 0.0 {
                if let Some(&sid) = scene_node_map.get(&scene.scene_id) {
                    edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: track_node_id, to_node: sid, edge_type: VideoEdgeType::AppearsIn, weight: 1.0, properties: HashMap::from([("shared_seconds".to_string(), Value::from(overlap)), ("basis".to_string(), Value::from("the track's appearance spans intersect the scene's span"))]) });
                }
            }
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): time-derived relationships declared in `VideoEdgeType` but never written — `Follows` (stored inverse of every `Precedes`, so "what came before" is reachable inbound), `ContainedBy` (a node whose time range lies inside its parent kind's: Shot⊂Scene, Keyframe⊂Shot, ObjectAppearance⊂ObjectTrack, AudioSegment⊂AudioTrack) and `Overlaps` (two different nodes of the same kind whose ranges partially overlap: tracks, appearances, audio segments). All from measured start/end times. Cross-modal ones (DescribedBy, TranscribedAs, SynchronizedWith, SimilarTo) stay with the link passes (reserved_edge_types.json).
    {
        let timed: Vec<(u64, f32, f32, VideoNodeType)> = nodes.iter().filter_map(|n| n.time_range.as_ref().map(|t| (n.node_id, t.start, t.end, n.node_type.clone()))).collect();
        let push = |edges: &mut Vec<VideoGraphEdge>, a: u64, b: u64, t: VideoEdgeType| { let id = edges.len() as u64 + 1; edges.push(VideoGraphEdge { edge_id: id, from_node: a, to_node: b, edge_type: t, weight: 1.0, properties: HashMap::new() }); };
        let prec: Vec<(u64, u64)> = edges.iter().filter(|e| e.edge_type == VideoEdgeType::Precedes).map(|e| (e.from_node, e.to_node)).collect();
        for (a, b) in prec { push(&mut edges, b, a, VideoEdgeType::Follows); }
        let child_of = |c: &VideoNodeType, p: &VideoNodeType| matches!((c, p), (VideoNodeType::Shot, VideoNodeType::Scene) | (VideoNodeType::Keyframe, VideoNodeType::Shot) | (VideoNodeType::ObjectAppearance, VideoNodeType::ObjectTrack) | (VideoNodeType::AudioSegment, VideoNodeType::AudioTrack));
        for c in &timed { for p in &timed { if c.0 != p.0 && child_of(&c.3, &p.3) && c.1 >= p.1 && c.2 <= p.2 { push(&mut edges, c.0, p.0, VideoEdgeType::ContainedBy); } } }
        for (i, a) in timed.iter().enumerate() { for b in &timed[i + 1..] {
            if a.3 == b.3 && matches!(a.3, VideoNodeType::ObjectTrack | VideoNodeType::ObjectAppearance | VideoNodeType::AudioSegment) && a.1 < b.2 && b.1 < a.2 { push(&mut edges, a.0, b.0, VideoEdgeType::Overlaps); }
        } }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): SHOT SEQUENCE — shots in time order (analysis.shots by start_frame): `TransitionsTo` from each shot to the next one when they
    // are frame-adjacent (next.start_frame ≤ this.end_frame + 1: a cut joins them); `ContinuesFrom` next → this when both belong to the SAME scene (the analysis's own scene_id),
    // i.e. the cut stays within one scene. Shots separated by a frame gap get neither (the gap is not a transition the analysis saw).
    {
        let mut sh: Vec<&Shot> = analysis.shots.iter().collect(); sh.sort_by_key(|x| x.start_frame);
        let nid = |x: &Shot| nodes.iter().find(|n| n.node_type == VideoNodeType::Shot && n.frame_range.as_ref().map_or(false, |f| f.start == x.start_frame && f.end == x.end_frame) && n.label == format!("Shot {}", x.shot_number)).map(|n| n.node_id);
        let mut pairs: Vec<(u64, u64, bool, f32)> = Vec::new();
        for w in sh.windows(2) { if w[1].start_frame <= w[0].end_frame + 1 { if let (Some(a), Some(b)) = (nid(w[0]), nid(w[1])) { pairs.push((a, b, w[0].scene_id == w[1].scene_id, w[1].start_time)); } } }
        for (a, b, same, t) in pairs {
            let mut p = HashMap::new(); p.insert("cut_time_s".to_string(), Value::from(t));
            edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: a, to_node: b, edge_type: VideoEdgeType::TransitionsTo, weight: 1.0, properties: p });
            if same { edges.push(VideoGraphEdge { edge_id: edges.len() as u64 + 1, from_node: b, to_node: a, edge_type: VideoEdgeType::ContinuesFrom, weight: 1.0, properties: HashMap::new() }); }
        }
    }

    let edge_count = edges.len();
    let node_count = nodes.len();
    let mut final_graph = VideoGraph {
        graph_id,
        name: graph_name.unwrap_or_else(|| format!("Video Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id,
        source: VideoSource {
            path: None,
            url: None,
            hash: format!("hash_{}", graph_id),
            duration_seconds: analysis.duration_seconds,
            width: analysis.width,
            height: analysis.height,
            fps: analysis.fps,
            format: analysis.format,
        },
        nodes,
        edges,
        metadata: GraphMetadata {
            node_count: node_count,
            edge_count: edge_count,
            scene_count: analysis.scenes.len(),
            shot_count: analysis.shots.len(),
            keyframe_count: analysis.keyframes.len(),
            object_track_count: analysis.object_tracks.len(),
            has_audio_analysis: analysis.audio_analysis.is_some(),
            semantic_enriched: false,
            cross_modal_links: 0,
        },
        created_at: now.clone(),
        updated_at: now,
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, None, &supplied) {
        eprintln!("video create_graph: supplied records not drawn: {e}");
    }
    Ok(final_graph)
}

async fn update_graph(graph_id: u64, updates: VideoGraphUpdate) -> Result<VideoGraph, String> {
    let mut graph = get_graph(graph_id).await?;
    let now = chrono::Utc::now().to_rfc3339();

    for node in updates.add_nodes {
        graph.nodes.push(node);
    }

    for update_node in updates.update_nodes {
        if let Some(existing) = graph
            .nodes
            .iter_mut()
            .find(|n| n.node_id == update_node.node_id)
        {
            *existing = update_node;
        }
    }

    graph
        .nodes
        .retain(|n| !updates.remove_nodes.contains(&n.node_id));

    for edge in updates.add_edges {
        graph.edges.push(edge);
    }

    graph
        .edges
        .retain(|e| !updates.remove_edges.contains(&e.edge_id));

    graph.metadata.node_count = graph.nodes.len();
    graph.metadata.edge_count = graph.edges.len();
    graph.updated_at = now;

    // 2026-11-27 (G-EDIT, FULL_STATE_CAPTURE §1): the updates were applied IN MEMORY and returned as success but NEVER WRITTEN — every
    // modification was lost. The updated graph is now written back (durable replace) to the registered file get_graph reads and the host indexes.
    {
        let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let abs = std::path::Path::new(&dir).join(format!("graphs/video_{}.json", graph_id));
        let tmp = abs.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &abs).map_err(|e| format!("graph update NOT saved ({}): {e}", abs.display()))?;
    }
    Ok(graph)
}

async fn query_graph(graph_id: u64, query: VideoQuery) -> Result<QueryResult, String> {
    let graph = get_graph(graph_id).await?;
    let limit = query.limit.unwrap_or(usize::MAX);   // 2026-11-27: no default cap (was 100); a caller states a limit when it wants one

    let (nodes, edges) = match query.query_type.clone() {
        VideoQueryType::FindScenes { scene_types } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.node_type == VideoNodeType::Scene
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        VideoQueryType::FindObject { label } => {
            let label_lower = label.to_lowercase();
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.node_type == VideoNodeType::ObjectTrack
                        && n.label.to_lowercase().contains(&label_lower)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        VideoQueryType::GetTimeline { start_time, end_time } => {
            let time_range = TimeRange {
                start: start_time,
                end: end_time,
            };
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.time_range
                        .as_ref()
                        .map(|tr| tr.overlaps(&time_range))
                        .unwrap_or(false)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        VideoQueryType::GetNodesAtTime { time } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.time_range
                        .as_ref()
                        .map(|tr| tr.contains(time))
                        .unwrap_or(false)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        VideoQueryType::GetKeyframes { scene_id } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == VideoNodeType::Keyframe)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        VideoQueryType::GetNodesByType { node_type } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == node_type)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        // 2026-11-27: an unimplemented query type returned ZERO matches as a success (indistinguishable from "nothing matched"); now an error
        other => return Err(format!("query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched", other)),
    };

    Ok(QueryResult {
        query_type: format!("{:?}", query.query_type),
        total_matches: nodes.len(),
        nodes,
        edges,
        metadata: HashMap::new(),
    })
}

async fn get_graph(graph_id: u64) -> Result<VideoGraph, String> {
    // Load the real persisted sidecar (written by persist_video_graph at graphs/video_<id>.json).
    // 2026-11-27: (a) nodes / edges that fail to deserialize were SILENTLY replaced by an empty list — now an error naming the file and the reason;
    // (b) the source (hash "hash_<id>", fixed duration / rate / size / format), project 1 and "now" timestamps were INVENTED on every load — the
    // persisted values are read now; a sidecar written before they were stored gives STATED unknowns (NaN / 0 / empty, noted in metadata), never invented values.
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let abs = std::path::Path::new(&dir).join(format!("graphs/video_{}.json", graph_id));
    let raw = std::fs::read_to_string(&abs)
        .map_err(|e| format!("no persisted video graph at {}: {e}", abs.display()))?;
    let sidecar: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("corrupt video graph sidecar {}: {e}", abs.display()))?;
    let nodes = serde_json::from_value(sidecar.get("nodes").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("video graph sidecar {}: nodes do not match the node schema: {e}", abs.display()))?;
    let edges = serde_json::from_value(sidecar.get("edges").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("video graph sidecar {}: edges do not match the edge schema: {e}", abs.display()))?;
    let stored_source: Option<VideoSource> = sidecar.get("source").and_then(|v| serde_json::from_value(v.clone()).ok());
    let metadata: GraphMetadata = sidecar.get("metadata").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    Ok(VideoGraph {
        graph_id,
        name: sidecar.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("Video Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id: sidecar.get("project_id").and_then(|v| v.as_u64()).unwrap_or(0),   // 0 = not stored (an older sidecar), never an assumed project
        source: stored_source.unwrap_or(VideoSource { path: None, url: None, hash: String::new(), duration_seconds: f32::NAN, width: 0, height: 0, fps: f32::NAN, format: String::new() }),
        nodes,
        edges,
        metadata,
        created_at: sidecar.get("created_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
        updated_at: sidecar.get("updated_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
    })
}

/// width/height from PNG, JPEG (SOF) or WEBP bytes — only what the bytes decide.
fn encoded_frame_dims(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() >= 24 && b.starts_with(&[0x89u8, b'P', b'N', b'G']) {
        return Some((u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]])));
    }
    if b.len() >= 4 && b[0] == 0xFF && b[1] == 0xD8 {
        let mut i = 2usize;
        while i + 9 <= b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let m = b[i + 1];
            if (0xC0..=0xCF).contains(&m) && ![0xC4u8, 0xC8, 0xCC].contains(&m) {
                return Some((u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32, u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32));
            }
            i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        }
        return None;
    }
    if b.len() >= 30 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return match &b[12..16] {
            b"VP8X" => Some((1 + (b[24] as u32 | (b[25] as u32) << 8 | (b[26] as u32) << 16), 1 + (b[27] as u32 | (b[28] as u32) << 8 | (b[29] as u32) << 16))),
            b"VP8L" if b[20] == 0x2F => {
                let bits = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
                Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
            }
            b"VP8 " if b[23..26] == [0x9D, 0x01, 0x2A] => Some(((u16::from_le_bytes([b[26], b[27]]) & 0x3FFF) as u32, (u16::from_le_bytes([b[28], b[29]]) & 0x3FFF) as u32)),
            _ => None,
        };
    }
    None
}

fn extract_frame_blocking(path: &str, timestamp: f32, format: ImageFormat) -> Result<FrameResult, String> {
    if !timestamp.is_finite() || timestamp < 0.0 {
        return Err("timestamp must be a finite number of seconds >= 0".to_string());
    }
    let (codec, ext) = match format {
        ImageFormat::PNG => ("png", "png"),
        ImageFormat::JPEG => ("mjpeg", "jpg"),
        ImageFormat::WebP => ("libwebp", "webp"),
    };
    let args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostats".into(),
        "-v".into(),
        "error".into(),
        "-ss".into(),
        format!("{timestamp:.3}"),
        "-i".into(),
        path.into(),
        "-frames:v".into(),
        "1".into(),
        "-f".into(),
        "image2pipe".into(),
        "-c:v".into(),
        codec.into(),
        "-".into(),
    ];
    let (bytes, err, ok) = run_tool("ffmpeg", &args, FFMPEG_MISSING)?;
    if !ok || bytes.is_empty() {
        return Err(format!(
            "no frame produced at {timestamp:.3}s (past the end of the stream, or the {codec} encoder is unavailable): {}",
            tail(&err, 2)
        ));
    }
    let (width, height) = encoded_frame_dims(&bytes).unwrap_or((0, 0));
    let mut note: Vec<String> = Vec::new();
    let frame_number = match ffprobe_json(path) {
        Ok(j) => {
            let a = probe_to_analysis(&j, false);
            if a.fps > 0.0 {
                (timestamp as f64 * a.fps as f64).floor() as u64
            } else {
                note.push("frame_number is 0: the stream reports no frame rate".to_string());
                0
            }
        }
        Err(e) => {
            note.push(format!("frame_number is 0: {e}"));
            0
        }
    };
    let hash = fnv64_hex(&bytes);
    let out_path = std::env::temp_dir().join(format!("ozone-video-frame-{hash}.{ext}"));
    let path_str = match std::fs::write(&out_path, &bytes) {
        Ok(_) => Some(out_path.to_string_lossy().into_owned()),
        Err(e) => {
            note.push(format!("frame file not written: {e}"));
            None
        }
    };
    let data = if bytes.len() <= MAX_INLINE_FRAME_BYTES {
        use base64::{engine::general_purpose::STANDARD, Engine};
        STANDARD.encode(&bytes)
    } else {
        note.push(format!("frame data not inlined ({} bytes > {} byte cap): read it from `path`", bytes.len(), MAX_INLINE_FRAME_BYTES));
        String::new()
    };
    Ok(FrameResult {
        timestamp,
        frame_number,
        width,
        height,
        format,
        data,
        path: path_str,
        content_hash_fnv64: Some(hash),
        note: if note.is_empty() { None } else { Some(note.join("; ")) },
        geom: Some(serde_json::json!({"frame": "video-px", "kind": "grid", "x": 0, "y": 0, "w": width, "h": height, "origin": "top-left", "at_time": timestamp})),
    })
}

async fn extract_frame(video_data: &VideoData, timestamp: f32, format: ImageFormat) -> Result<FrameResult, String> {
    let lv = materialize_video(video_data)?;
    tokio::task::spawn_blocking(move || {
        let r = extract_frame_blocking(&lv.path, timestamp, format);
        drop(lv);
        r
    })
    .await
    .map_err(|e| format!("frame task failed: {e}"))?
}

fn extract_clip_blocking(path: &str, start_time: f32, end_time: f32, include_audio: bool) -> Result<ClipResult, String> {
    if !(start_time.is_finite() && end_time.is_finite()) || start_time < 0.0 || end_time <= start_time {
        return Err("clip range must satisfy 0 <= start < end (finite seconds)".to_string());
    }
    let hash = fnv64_hex(format!("{path}|{start_time}|{end_time}|{include_audio}").as_bytes());
    let out_path = std::env::temp_dir().join(format!("ozone-video-clip-{hash}.mp4"));
    let out_str = out_path.to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostats".into(),
        "-v".into(),
        "error".into(),
        "-y".into(),
        "-ss".into(),
        format!("{start_time:.3}"),
        "-i".into(),
        path.into(),
        "-t".into(),
        format!("{:.3}", end_time - start_time),
        "-c".into(),
        "copy".into(),
        "-avoid_negative_ts".into(),
        "make_zero".into(),
    ];
    if !include_audio {
        args.push("-an".into());
    }
    args.push(out_str.clone());
    let (_, err, ok) = run_tool("ffmpeg", &args, FFMPEG_MISSING)?;
    let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    if !ok || size == 0 {
        return Err(format!("clip extraction failed: {}", tail(&err, 2)));
    }
    let has_audio = ffprobe_json(&out_str)
        .map(|j| j.get("streams").and_then(|s| s.as_array()).map(|a| a.iter().any(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("audio"))).unwrap_or(false))
        .unwrap_or(include_audio);
    Ok(ClipResult {
        start_time,
        end_time,
        duration: end_time - start_time,
        has_audio,
        path: Some(out_str),
        data: None,
        note: Some("stream copy (-c copy): cut points snap to the nearest preceding keyframe; the written duration may exceed the request".to_string()),
    })
}

async fn extract_clip(video_data: &VideoData, start_time: f32, end_time: f32, include_audio: bool) -> Result<ClipResult, String> {
    let lv = materialize_video(video_data)?;
    tokio::task::spawn_blocking(move || {
        let r = extract_clip_blocking(&lv.path, start_time, end_time, include_audio);
        drop(lv);
        r
    })
    .await
    .map_err(|e| format!("clip task failed: {e}"))?
}

async fn detect_scenes(video_data: &VideoData, threshold: f32, min_scene_length: f32) -> Result<Vec<Scene>, String> {
    let lv = materialize_video(video_data)?;
    tokio::task::spawn_blocking(move || {
        let r = (|| -> Result<Vec<Scene>, String> {
            let a = probe_to_analysis(&ffprobe_json(&lv.path)?, false);
            if !(a.duration_seconds > 0.0 && a.fps > 0.0) {
                return Err("scene detection absent: duration or frame rate unknown".to_string());
            }
            let cuts = scene_cuts_for(&lv.path, threshold as f64)?;
            Ok(scenes_from_cuts(&cuts, a.duration_seconds as f64, a.fps as f64, min_scene_length.max(0.0) as f64))
        })();
        drop(lv);
        r
    })
    .await
    .map_err(|e| format!("scene task failed: {e}"))?
}

async fn track_objects(_video_data: &VideoData, _object_classes: Option<Vec<String>>, _sample_rate_fps: f32) -> Result<Vec<ObjectTrack>, String> {
    // D16: the old canned 'person' track is deleted. Tracking needs per-frame
    // detections (extract frames here, run visual-mcp yolo_detect, then link boxes
    // across frames); that composition is orchestration above this pipeline.
    Err("object tracking is absent: it needs per-frame detections from visual-mcp (extract frames, yolo_detect, then link) — this pipeline does not fabricate tracks".to_string())
}

/// Append one real ZSEI Relation (RelatedTo, discovered_via Manual — this is
/// an explicit LinkToModality call, not something inferred) to a container's
/// existing `context.relationships`, preserving every other context field
/// exactly (ContainerUpdate.context is a full replace, not a merge, so the
/// current context has to be read back first). Idempotent: skips the write
/// if an identical relation to target_id already exists (unlike math's
/// equivalent, which lacks this check and produces duplicate edges on
/// repeated calls).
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

    let already_linked = relationships.iter().any(|r| {
        r.get("target_id").and_then(|v| v.as_u64()) == Some(target_id)
            && r.get("relation_type").and_then(|v| v.as_str()) == Some("RelatedTo")
            && r.get("discovered_via").and_then(|v| v.as_str()) == Some("Manual")
    });
    if already_linked {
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
    video_graph_id: u64,
    target_graph_id: u64,
    _target_modality: &str,
    relationship: CrossModalityRelation,
) -> Result<LinkResult, String> {
    // Real, bidirectional ZSEI relationship — both containers must actually
    // exist; this used to unconditionally fabricate a "success" LinkResult
    // for any graph_id, real or not, with nothing behind it (2026-10-12
    // audit finding). An honest error here (e.g. a target_graph_id that was
    // never persisted) is correct behavior, not a regression.
    add_relationship(video_graph_id, target_graph_id).await?;
    add_relationship(target_graph_id, video_graph_id).await?;

    Ok(LinkResult {
        link_id: generate_graph_id(),
        source_graph_id: video_graph_id,
        target_graph_id,
        relationship: format!("{:?}", relationship),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// 2026-12-30 (C2): the edge type of this graph that a name from the model maps to. Only the SEMANTIC types are offered: the temporal ones (Precedes, Follows, Overlaps,
/// Contains, TransitionsTo) are measured from the shots' times at creation. A name the graph does not hold is None (kept for review).
fn map_video_edge_str(s: &str) -> Option<VideoEdgeType> {
    Some(match s.trim() {
        "SimilarTo" => VideoEdgeType::SimilarTo,
        "ContinuesFrom" => VideoEdgeType::ContinuesFrom,
        _ => return None,
    })
}

async fn infer_semantic_relationships_window(nodes: &[VideoGraphNode]) -> Vec<(u64, u64, VideoEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let node_list: Vec<Value> = nodes.iter().map(|n| serde_json::json!({
        "node_id": n.node_id, "type": format!("{:?}", n.node_type), "label": n.label, "content": n.content,
        "start_s": n.time_range.as_ref().map(|t| t.start), "end_s": n.time_range.as_ref().map(|t| t.end),
    })).collect();
    let prompt = format!(r#"Identify the semantic relationships between these nodes of a video graph (one video's scenes, shots, keyframes, tracked objects and transcript, with their times in seconds).

Nodes: {}

Edge types this graph holds for this: SimilarTo, ContinuesFrom

Give each item "edge_type" (one of those names), "relation" (one of: {}), "reason" (a short reason) and "evidence" (what in the two nodes' own content states it). Propose a relationship only where the nodes' own content supports it: the order and overlap in time are already measured and are of no interest; two shots of the same scene or subject, or a shot that continues the action of an earlier one across a cut, are.

Return ONLY a valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "short reason"}}]"#,
        serde_json::to_string_pretty(&node_list).unwrap_or_default(),
        semantic_relations::ZSEI_RELATIONS.join(", "));
    let raw = match model_call::ask("video", "proposed_relation", prompt, semantic_relations::reply_budget_tokens()).await {
        Ok(raw) => raw,
        Err(e) => { eprintln!("video semantic relations: the proposal call failed, so this window proposed nothing: {e}"); return vec![]; }
    };
    let items: Vec<Value> = serde_json::from_str(&llm_review::extract_reviewed(&raw, '[', ']', "[]", env!("CARGO_PKG_NAME"))).unwrap_or_default();
    let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
    let proposal = serde_json::json!({ "relations": items.iter().map(|v| serde_json::json!({
        "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "relation": v["relation"].as_str().unwrap_or(""),
        "evidence": v["evidence"].as_str().unwrap_or(""),
    })).collect::<Vec<_>>() });
    let validated = semantic_relations::validate_structural(&proposal, &ids);
    let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect();
    // every proposal is either an edge to vote on or a row for review: none is dropped without a record
    let mut edges: Vec<(u64, u64, VideoEdgeType, String)> = Vec::new();
    for v in &items {
        let shown = v.to_string();
        let (Some(from), Some(to)) = (v["from_node_id"].as_u64(), v["to_node_id"].as_u64()) else {
            judge::record_unresolved("video:proposed_relation", &shown, "a node id that is not a number, so no node of this window");
            continue;
        };
        let label = v["relation"].as_str().unwrap_or("").trim().to_string();
        if !accepted.contains(&(from.to_string(), to.to_string(), label)) {
            judge::record_unresolved("video:proposed_relation", &shown, "not accepted by the structural check: a node id not shown in this window, a pair of one node with itself, or a relation name with no ZSEI mapping");
            continue;
        }
        match map_video_edge_str(v["edge_type"].as_str().unwrap_or("")) {
            Some(edge_type) => edges.push((from, to, edge_type, v["reason"].as_str().unwrap_or("").to_string())),
            None => judge::record_unresolved("video:proposed_relation", &shown, "an edge_type this graph does not hold for this"),
        }
    }
    edges
}

/// 2026-12-30 (C2): the whole graph, in windows that each fit the reading model; each proposal is then voted, and a refused one is kept for review.
async fn infer_semantic_relationships_validated(nodes: &[VideoGraphNode]) -> Vec<(u64, u64, VideoEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let mut all: Vec<(u64, u64, VideoEdgeType, String)> = Vec::new();
    for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
        for e in infer_semantic_relationships_window(&nodes[a..b]).await {
            if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1 && x.2 == e.2) { all.push(e); }
        }
    }
    let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {} ({})", n.node_type, n.label, n.content));
    let (kept, refused) = judge::vote_relations("video:proposed_relation", all, describe, |p: String| async move { model_call::ask("video", "proposed_relation", p, 20).await }).await;
    for (what, why) in refused { judge::record_unresolved("video:proposed_relation", &what, &why); }
    kept
}

/// 2026-12-30 (C2, ZCode's plan of 2026-12-12 "7 gen-1 honest zeros made real"): the semantic hook, built (see audio's). Never a success with no work.
async fn trigger_semantic_hook(
    graph_id: u64,
    hook_type: ZSEIHookType,
    _options: HookOptions,
) -> Result<HookResult, String> {
    let start_time = std::time::Instant::now();

    let graph = get_graph(graph_id).await?;
    let nodes_processed = graph.nodes.len();
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = std::path::Path::new(&dir).join(format!("graphs/video_{}.json", graph_id));
    let mut edges_added = 0usize;
    let mut errors: Vec<String> = Vec::new();
    match hook_type {
        ZSEIHookType::OnGraphCreated | ZSEIHookType::OnInferRelationships => {
            let confirmed = infer_semantic_relationships_validated(&graph.nodes).await;
            let new_edges: Vec<stored_edges::NewEdge> = confirmed
                .into_iter()
                .map(|(from, to, edge_type, evidence)| {
                    let mut properties = serde_json::Map::new();
                    properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (video:proposed_relation), by the hook OnInferRelationships"));
                    properties.insert("judged".to_string(), Value::from(true));
                    properties.insert("evidence".to_string(), Value::from(evidence));
                    stored_edges::NewEdge { from, to, edge_type: serde_json::to_value(&edge_type).unwrap_or(Value::Null), properties }
                })
                .collect();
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

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();

    let args: Vec<String> = env::args().collect();
    let mut input_json = String::new();
    let mut ai = 1usize;
    while ai < args.len() {
        if args[ai] == "--input" && ai + 1 < args.len() { input_json = ozone_input_arg(&args[ai + 1]); ai += 2; } else { ai += 1; }
    }
    if input_json.is_empty() {
        use std::io::Read;
        let _ = std::io::stdin().read_to_string(&mut input_json);
    }
    if input_json.trim().is_empty() {
        eprintln!("Usage: video --input '<json>' (or JSON on stdin)");
        std::process::exit(1);
    }
    let input: Value = match serde_json::from_str::<Value>(&input_json) {
        Ok(v) => match v.get("data") { Some(d) => d.clone(), None => v },
        Err(e) => {
            eprintln!("Failed to parse input JSON: {}", e);
            std::process::exit(1);
        }
    };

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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_analyze_video_missing_file_is_an_error_not_a_canned_result() {
        // D16: the 120 s / 30 fps / 'person' track fabrication is gone; a missing file errors.
        let input = serde_json::json!({
            "action": {
                "type": "Analyze",
                "video_data": {"FilePath": "/test/video-does-not-exist.mp4"},
                "depth": "Standard",
                "sample_rate_fps": 1.0,
                "detect_scenes": true,
                "detect_objects": true,
                "analyze_audio": true,
                "extract_keyframes": true
            }
        });
        let result = execute(input).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[test]
    fn test_time_range() {
        let tr1 = TimeRange {
            start: 0.0,
            end: 30.0,
        };
        let tr2 = TimeRange {
            start: 25.0,
            end: 60.0,
        };

        assert!(tr1.overlaps(&tr2));
        assert!(tr1.contains(15.0));
        assert!(!tr1.contains(35.0));
    }

    fn canned_probe() -> Value {
        serde_json::json!({
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 1280, "height": 720,
                 "avg_frame_rate": "30000/1001", "r_frame_rate": "30000/1001", "pix_fmt": "yuv420p",
                 "nb_frames": "300", "duration": "10.01", "side_data_list": [{"rotation": -90}]},
                {"codec_type": "audio", "codec_name": "aac", "sample_rate": "48000", "channels": 2}
            ],
            "format": {"format_name": "mov,mp4,m4a,3gp,3g2,mj2", "format_long_name": "QuickTime / MOV",
                       "duration": "10.010000", "bit_rate": "2500000", "tags": {"creation_time": "2026-01-02T03:04:05Z"}}
        })
    }

    #[test]
    fn probe_json_becomes_real_metadata_only() {
        let a = probe_to_analysis(&canned_probe(), true);
        assert_eq!((a.width, a.height), (1280, 720));
        assert!((a.fps - 29.97).abs() < 0.01);
        assert_eq!(a.codec, "h264");
        assert_eq!(a.frame_count, 300);
        assert_eq!(a.bitrate_kbps, 2500);
        assert!((a.duration_seconds - 10.01).abs() < 1e-3);
        let au = a.audio_analysis.unwrap();
        assert!(au.has_audio && au.sample_rate == Some(48000) && au.channels == Some(2));
        assert!(au.speech_segments.is_empty() && au.music_segments.is_empty());
        assert_eq!(a.metadata["rotation_degrees"], -90);
        assert!(a.scenes.is_empty() && a.shots.is_empty() && a.object_tracks.is_empty());
        assert_eq!(a.metadata["geom"]["frame"], "video-px");
        assert_eq!(a.metadata["span"]["kind"], "span");
        assert!(a.metadata["absent_reasons"].to_string().contains("object_tracks"));
    }

    #[test]
    fn missing_stream_fields_are_absent_not_invented() {
        let a = probe_to_analysis(&serde_json::json!({"streams": [], "format": {}}), true);
        assert_eq!(a.width, 0);
        assert_eq!(a.duration_seconds, 0.0);
        assert!(!a.audio_analysis.unwrap().has_audio);
        let r = a.metadata["absent_reasons"].to_string();
        assert!(r.contains("video stream") && r.contains("duration"));
    }

    #[test]
    fn frame_count_is_marked_estimated_when_not_reported() {
        let j = serde_json::json!({"streams": [{"codec_type": "video", "width": 8, "height": 8, "avg_frame_rate": "10/1", "duration": "2.0"}], "format": {"duration": "2.0"}});
        let a = probe_to_analysis(&j, false);
        assert_eq!(a.frame_count, 20);
        assert_eq!(a.metadata["frame_count_estimated"], true);
    }

    #[test]
    fn frame_rate_parsing_rejects_zero_and_garbage() {
        assert_eq!(parse_frame_rate("25/1"), Some(25.0));
        assert!(parse_frame_rate("0/0").is_none());
        assert!(parse_frame_rate("abc").is_none());
        assert!(parse_frame_rate("30/0").is_none());
    }

    #[test]
    fn scene_cuts_parse_both_ffmpeg_layouts_and_build_contiguous_scenes() {
        let text = "[Parsed_metadata_1 @ 0x1] frame:120  pts:3003    pts_time:4.004\n[Parsed_metadata_1 @ 0x1] lavfi.scene_score=0.62\nframe:300 pts:9009 pts_time:10.01\nlavfi.scene_score=0.45\n";
        let cuts = parse_scene_cuts(text);
        assert_eq!(cuts.len(), 2);
        assert!((cuts[0].0 - 4.004).abs() < 1e-9 && (cuts[0].1 - 0.62).abs() < 1e-9);
        let scenes = scenes_from_cuts(&cuts, 20.0, 25.0, 0.0);
        assert_eq!(scenes.len(), 3);
        assert_eq!(scenes[0].start_time, 0.0);
        assert!((scenes[2].end_time - 20.0).abs() < 1e-6);
        assert!(scenes.windows(2).all(|w| (w[0].end_time - w[1].start_time).abs() < 1e-6));
        assert!(scenes.iter().all(|s| s.description.is_none() && s.key_objects.is_empty() && s.scene_type.is_none()));
        // min length merges: a cut 0.2 s after the previous one is dropped
        let close = vec![(5.0, 0.5), (5.2, 0.5), (12.0, 0.7)];
        assert_eq!(scenes_from_cuts(&close, 20.0, 25.0, 1.0).len(), 3);
        // a score line with no preceding time is not paired
        assert!(parse_scene_cuts("lavfi.scene_score=0.9\n").is_empty());
    }

    #[test]
    fn silence_and_loudness_parsers() {
        let text = "[silencedetect @ 0x1] silence_start: 1.5\n[silencedetect @ 0x1] silence_end: 3.25 | silence_duration: 1.75\n[silencedetect @ 0x1] silence_start: 8.0\n";
        let s = parse_silence(text, 10.0);
        assert_eq!(s, vec![(1.5, 3.25), (8.0, 10.0)]);
        assert!(parse_silence("nothing here", 10.0).is_empty());
        let l = "  Integrated loudness:\n    I:         -23.4 LUFS\n    Threshold: -33.4 LUFS\n";
        assert_eq!(parse_integrated_lufs(l), Some(-23.4));
        assert_eq!(parse_integrated_lufs("no summary"), None);
    }

    #[test]
    fn keyframe_json_is_sorted_deduped_and_capped() {
        let j = serde_json::json!({"frames": [{"pts_time": "4.0"}, {"pts_time": "0.0"}, {"best_effort_timestamp_time": "2.0"}, {"pts_time": "4.0"}]});
        assert_eq!(parse_keyframes(&j), vec![0.0, 2.0, 4.0]);
        assert!(parse_keyframes(&Value::Null).is_empty());
    }

    #[test]
    fn staged_bytes_are_removed_and_urls_are_refused() {
        let lv = materialize_video(&VideoData::Bytes(vec![1, 2, 3, 4])).unwrap();
        let path = lv.path.clone();
        assert!(std::path::Path::new(&path).is_file());
        drop(lv);
        assert!(!std::path::Path::new(&path).exists());
        assert!(materialize_video(&VideoData::Url("http://x/y.mp4".to_string())).unwrap_err().contains("no network"));
        assert!(materialize_video(&VideoData::FilePath("/definitely/not/here.mp4".to_string())).is_err());
    }

    #[test]
    fn track_objects_never_fabricates() {
        let r = futures_block(track_objects(&VideoData::Bytes(vec![]), None, 1.0));
        assert!(r.unwrap_err().contains("absent"));
    }

    fn futures_block<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    #[test]
    fn frame_dimension_sniffing() {
        let mut png = vec![0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&64u32.to_be_bytes());
        png.extend_from_slice(&48u32.to_be_bytes());
        assert_eq!(encoded_frame_dims(&png), Some((64, 48)));
        assert_eq!(encoded_frame_dims(b"nope"), None);
    }

    fn tool_available(bin: &str) -> bool {
        std::process::Command::new(bin).arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
    }

    /// Conditional integration test: runs only where ffmpeg+ffprobe exist (EU), builds a
    /// real 2 s 64x48 10 fps test pattern, and checks the pipeline's measurements against
    /// the values it was generated with. Skips (returns) when the tools are absent — an
    /// honest skip, not a pass claim.
    #[test]
    fn real_ffmpeg_roundtrip_when_tools_exist() {
        if !(tool_available("ffmpeg") && tool_available("ffprobe")) {
            eprintln!("SKIPPED: ffmpeg/ffprobe not installed");
            return;
        }
        let out = std::env::temp_dir().join("ozone-video-test-64x48.mp4");
        let st = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=duration=2:size=64x48:rate=10", "-pix_fmt", "yuv420p", out.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st.success());
        let a = analyze_video_blocking(out.to_str().unwrap(), true, false, false, true).unwrap();
        assert_eq!((a.width, a.height), (64, 48));
        assert!((a.fps - 10.0).abs() < 0.01);
        assert!((a.duration_seconds - 2.0).abs() < 0.2);
        assert!(!a.keyframes.is_empty());
        let f = extract_frame_blocking(out.to_str().unwrap(), 0.5, ImageFormat::PNG).unwrap();
        assert_eq!((f.width, f.height), (64, 48));
        assert!(f.content_hash_fnv64.is_some() && f.path.is_some());
        let _ = std::fs::remove_file(&out);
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

// ===== K14 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): native per-span `Measure` — same contract as the audio/EEG Measure: spans in, measured descriptors out, `too_short`/`empty`/`invalid` reported (never padded, never invented). =====
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureSpan { pub id: String, pub start_s: f64, pub end_s: f64 }
#[allow(dead_code)]
fn mz_q(v: &mut Vec<f64>, p: f64) -> serde_json::Value { if v.is_empty() { return serde_json::Value::Null; } v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); serde_json::json!(v[(((v.len() - 1) as f64) * p) as usize]) }

/// One transition per RUN of frame pairs above the clip's threshold (pairs at most two apart belong to one run): listing every frame of a
/// fade or of fast motion counted 114 "boundaries" in a trailer with about twenty. A run of one or two pairs standing CUT_RATIO times above
/// its neighbours is a `cut`; anything longer or less abrupt is a `sustained_change` (fade, dissolve, flash or motion — not told apart).
fn transitions(d: &[f64], thr: Option<f64>, time: &dyn Fn(usize) -> f64) -> Vec<serde_json::Value> {
    const CUT_RATIO: f64 = 3.0;
    let Some(t) = thr else { return Vec::new() };
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for i in (0..d.len()).filter(|&i| d[i] > t) {
        match runs.last_mut() { Some(r) if i - r.1 <= 2 => r.1 = i, _ => runs.push((i, i)) }
    }
    runs.into_iter().map(|(a, b)| {
        let peak = (a..=b).max_by(|&x, &y| d[x].total_cmp(&d[y])).unwrap_or(a);
        let near: Vec<f64> = (a.saturating_sub(4)..a).chain(b + 1..(b + 5).min(d.len())).map(|i| d[i]).collect();
        let level = if near.is_empty() { 0.0 } else { near.iter().sum::<f64>() / near.len() as f64 };
        let cut = b - a < 2 && d[peak] >= CUT_RATIO * level;
        serde_json::json!({ "start_s": time(a + 1), "end_s": time(b + 1), "peak_s": time(peak + 1), "distance": d[peak], "kind": if cut { "cut" } else { "sustained_change" } })
    }).collect()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureFrame { pub timestamp_s: f64, pub width: u32, pub height: u32, pub rgb_base64: String }
/// Video spans from RAW RGB frames (decoded by the media tool; a frame whose byte count is not width×height×3 is an ERROR, never guessed): per frame mean luma (BT.601) and a 32-bin luma histogram; between consecutive frames the histogram distance d = ½ Σ|hᵢ − hᵢ₋₁| (0..1). SHOT BOUNDARIES = frame pairs with d above the clip's OWN threshold, median(d) + 4 × 1.4826 × MAD(d) (data-derived; needs ≥ 8 pairs, else no boundaries are reported and the reason says so). Per span: frames, estimated fps, median luma, median d (motion proxy), boundary timestamps inside the span.
fn measure_video(frames: &[MeasureFrame], items: &[MeasureSpan]) -> Result<serde_json::Value, String> {
    use base64::Engine as _;
    let mut fs: Vec<&MeasureFrame> = frames.iter().collect(); fs.sort_by(|a, b| a.timestamp_s.partial_cmp(&b.timestamp_s).unwrap_or(std::cmp::Ordering::Equal));
    let mut hist: Vec<[f64; 32]> = Vec::new(); let mut luma: Vec<f64> = Vec::new();
    for f in &fs {
        let raw = base64::engine::general_purpose::STANDARD.decode(f.rgb_base64.as_bytes()).map_err(|e| format!("frame at {}s: base64: {e}", f.timestamp_s))?;
        if raw.len() != (f.width as usize) * (f.height as usize) * 3 || raw.is_empty() { return Err(format!("frame at {}s: {} bytes != width×height×3 = {} — raw RGB required; nothing is guessed", f.timestamp_s, raw.len(), (f.width as usize) * (f.height as usize) * 3)); }
        let mut h = [0.0f64; 32]; let mut sum = 0.0f64; let npx = raw.len() / 3;
        for p in raw.chunks_exact(3) { let y = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64; sum += y; h[((y / 256.0) * 32.0) as usize] += 1.0; }
        for v in h.iter_mut() { *v /= npx as f64; } hist.push(h); luma.push(sum / npx as f64);
    }
    let d: Vec<f64> = (1..hist.len()).map(|i| 0.5 * (0..32).map(|b| (hist[i][b] - hist[i - 1][b]).abs()).sum::<f64>()).collect();
    let med = |v: &[f64]| { let mut s = v.to_vec(); s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); if s.is_empty() { f64::NAN } else { s[(s.len() - 1) / 2] } };
    let (thr, why) = if d.len() >= 8 { let m = med(&d); let mad = med(&d.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()); (Some(m + 4.0 * 1.4826 * mad), "median + 4 × 1.4826 × MAD of the clip's own frame-pair distances".to_string()) } else { (None, format!("only {} frame pairs (< 8): no boundary threshold can be derived", d.len())) };
    let found = transitions(&d, thr, &|i| fs[i].timestamp_s);
    let bounds: Vec<f64> = found.iter().filter_map(|t| t["peak_s"].as_f64()).collect();
    let mut out = Vec::new();
    for it in items {
        let idx: Vec<usize> = (0..fs.len()).filter(|&i| fs[i].timestamp_s >= it.start_s && fs[i].timestamp_s < it.end_s).collect();
        if idx.len() < 2 { out.push(serde_json::json!({ "id": it.id, "status": "too_short", "frames": idx.len() })); continue; }
        let dd: Vec<f64> = idx.windows(2).filter(|w| w[1] == w[0] + 1).map(|w| d[w[0]]).collect(); let t0 = fs[idx[0]].timestamp_s; let t1 = fs[idx[idx.len() - 1]].timestamp_s;
        out.push(serde_json::json!({ "id": it.id, "status": "ok", "frames": idx.len(), "fps_estimate": if t1 > t0 { (idx.len() - 1) as f64 / (t1 - t0) } else { f64::NAN }, "median_luma": med(&idx.iter().map(|&i| luma[i]).collect::<Vec<_>>()), "median_hist_distance": med(&dd), "shot_boundaries_s": bounds.iter().cloned().filter(|t| *t >= it.start_s && *t < it.end_s).collect::<Vec<_>>() }));
    }
    Ok(serde_json::json!({ "spans": out, "boundary_threshold": thr, "boundary_threshold_basis": why, "frames": fs.len(), "frame_pairs": d.len(), "shot_boundaries_s": bounds, "transitions": found }))
}

/// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): MeasureFile core — histograms per decoded frame (ffmpeg rawvideo pipe), then the same boundary rule as `measure_video`.
fn measure_video_file(path: &str, mut items: Vec<MeasureSpan>, w: u32, h: u32) -> Result<serde_json::Value, String> {
    use std::io::Read;
    let probe = std::process::Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "default=nw=1:nk=1", path]).output().map_err(|e| format!("ffprobe (the external decoder's prober) not runnable: {e}"))?;
    let rate = String::from_utf8_lossy(&probe.stdout).trim().to_string();
    let fps = match rate.split_once('/') { Some((a, b)) => a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0).max(1e-9), None => rate.parse::<f64>().unwrap_or(0.0) };
    if !(fps > 0.0) { return Err(format!("no video frame rate from ffprobe for {path} ({rate:?})")); }
    let mut child = std::process::Command::new("ffmpeg").args(["-v", "error", "-i", path, "-vf", &format!("scale={w}:{h}"), "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]).stdout(std::process::Stdio::piped()).spawn().map_err(|e| format!("ffmpeg (external decoder) not runnable: {e}"))?;
    let mut out = child.stdout.take().ok_or("no ffmpeg stdout")?; let fsz = (w * h * 3) as usize; let mut buf = vec![0u8; fsz];
    let (mut hist, mut luma): (Vec<[f64; 32]>, Vec<f64>) = (Vec::new(), Vec::new());
    loop {
        match out.read_exact(&mut buf) { Ok(()) => {} Err(_) => break }
        let mut hh = [0.0f64; 32]; let mut sum = 0.0; let npx = (w * h) as f64;
        for p in buf.chunks_exact(3) { let y = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64; sum += y; hh[((y / 256.0) * 32.0) as usize] += 1.0; }
        for v in hh.iter_mut() { *v /= npx; } hist.push(hh); luma.push(sum / npx);
    }
    let _ = child.wait();
    if hist.is_empty() { return Err(format!("ffmpeg decoded no frames from {path}")); }
    let ts: Vec<f64> = (0..hist.len()).map(|i| i as f64 / fps).collect();
    if items.is_empty() { items.push(MeasureSpan { id: "clip".into(), start_s: 0.0, end_s: ts[ts.len() - 1] + 1.0 / fps }); }
    let d: Vec<f64> = (1..hist.len()).map(|i| 0.5 * (0..32).map(|b| (hist[i][b] - hist[i - 1][b]).abs()).sum::<f64>()).collect();
    let med = |v: &[f64]| { let mut s = v.to_vec(); s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); if s.is_empty() { f64::NAN } else { s[(s.len() - 1) / 2] } };
    let (thr, why) = if d.len() >= 8 { let m = med(&d); let mad = med(&d.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()); (Some(m + 4.0 * 1.4826 * mad), "median + 4 × 1.4826 × MAD of the clip's own frame-pair distances".to_string()) } else { (None, format!("only {} frame pairs (< 8)", d.len())) };
    let found = transitions(&d, thr, &|i| ts[i]);
    let bounds: Vec<f64> = found.iter().filter_map(|t| t["peak_s"].as_f64()).collect();
    let spans: Vec<serde_json::Value> = items.iter().map(|it| {
        let idx: Vec<usize> = (0..ts.len()).filter(|&i| ts[i] >= it.start_s && ts[i] < it.end_s).collect();
        if idx.len() < 2 { return serde_json::json!({"id": it.id, "status": "too_short", "frames": idx.len()}); }
        let dd: Vec<f64> = idx.windows(2).map(|w| d[w[0]]).collect();
        serde_json::json!({"id": it.id, "status": "ok", "frames": idx.len(), "median_luma": med(&idx.iter().map(|&i| luma[i]).collect::<Vec<_>>()), "median_hist_distance": med(&dd), "shot_boundaries_s": bounds.iter().cloned().filter(|t| *t >= it.start_s && *t < it.end_s).collect::<Vec<_>>()})
    }).collect();
    Ok(serde_json::json!({"pair_distances": d, "spans": spans, "fps": fps, "frames": hist.len(), "analysis_resolution": [w, h], "boundary_threshold": thr, "boundary_threshold_basis": why, "transitions": found, "shot_boundaries_s": bounds, "scene_count": bounds.len() + 1, "decoder": "ffmpeg (external, labelled)"}))
}

/// F3 switch (shared contract semantics, local copy): OZONE_FEEDBACK=off kills it; it is computed only when OZONE_FEEDBACK_VIDEO=on (off until its gate passes)
pub fn feedback_enabled_video() -> bool { if std::env::var("OZONE_FEEDBACK").map(|v| v == "off").unwrap_or(false) { return false; } std::env::var("OZONE_FEEDBACK_VIDEO").map(|v| v == "on").unwrap_or(false) }

/// 2026-12-16: real `Shot` values for the analysis (the pipeline never produced any: "shots: absent"). The cuts are the clip's own (data-derived threshold, `cinema_study`), the type is the judged pick on the measured subject
/// scale (`type_shots`; Unknown when no pick survives the vote), the scene is the one whose time span holds the shot's start. Camera movement stays absent: nothing here measures it. A measurement that fails is said, never filled.
async fn fill_shots(video_data: &VideoData, analysis: &mut VideoAnalysisResult) {
    let say = |analysis: &mut VideoAnalysisResult, why: String| {
        if let Some(Value::Array(a)) = analysis.metadata.get_mut("absent_reasons") { a.push(Value::String(format!("shots: not measured — {why}"))); }
    };
    let lv = match materialize_video(video_data) { Ok(l) => l, Err(e) => { say(analysis, e); return; } };
    let path = lv.path.clone();
    let measured = tokio::task::spawn_blocking(move || { let r = cinema_study(&path, 160, 90); drop(lv); r }).await;
    let mut v = match measured { Ok(Ok(v)) => v, Ok(Err(e)) => { say(analysis, e); return; } Err(e) => { say(analysis, format!("measurement task failed: {e}")); return; } };
    type_shots(&mut v).await;
    let fps = analysis.fps as f64;
    let mut made = Vec::new();
    for s in v.get("shots").and_then(|s| s.as_array()).cloned().unwrap_or_default() {
        let (Some(a), Some(b), Some(k)) = (s["start_s"].as_f64(), s["end_s"].as_f64(), s["shot"].as_u64()) else { continue };
        let scene = analysis.scenes.iter().find(|sc| (sc.start_time as f64) <= a + 1e-3 && a < sc.end_time as f64 + 1e-3);
        made.push(Shot {
            shot_id: format!("shot_{k}"),
            scene_id: scene.map(|sc| sc.scene_id.clone()).unwrap_or_default(),
            shot_number: k as usize,
            start_time: a as f32, end_time: b as f32,
            start_frame: (a * fps).round() as u64, end_frame: (b * fps).round() as u64,
            shot_type: s.get("shot_type").and_then(|x| x.as_str()).and_then(|n| serde_json::from_value::<ShotType>(serde_json::json!(n)).ok()).unwrap_or(ShotType::Unknown),
            camera_movement: s.get("camera_movement").and_then(|x| x.as_str()).and_then(|n| serde_json::from_value::<CameraMovement>(serde_json::json!(n)).ok()),
        });
    }
    if let Some(Value::Array(a)) = analysis.metadata.get_mut("absent_reasons") {
        a.retain(|x| !x.as_str().map_or(false, |s| s.starts_with("shots: absent")));
        if made.iter().any(|s| s.camera_movement.is_none()) { a.push(Value::String("shot camera movement: absent for a shot with no measurable frame-to-frame motion, or whose pick did not survive the vote".to_string())); }
        if made.iter().any(|s| matches!(s.shot_type, ShotType::Unknown)) { a.push(Value::String("shot type: Unknown for a shot whose keyframe could not be measured or whose pick did not survive the vote (see the review store)".to_string())); }
    }
    analysis.shots = made;
}

/// 2026-12-16: the TYPE of each measured shot (rule measures, judge decides): one declared type is picked on the shot's subject-scale numbers and voted (site video:shot_type).
/// No pick, a pick off the list, or a NO leaves `shot_type` absent and a row goes to the review store; a shot with no measurable keyframe is never typed.
async fn type_shots(v: &mut serde_json::Value) {
    let variants = ["ExtremeCloseUp", "CloseUp", "MediumCloseUp", "MediumShot", "MediumLongShot", "LongShot", "ExtremeLongShot", "OverTheShoulder", "PointOfView", "TwoShot", "GroupShot", "InsertShot", "CutawayShot"];
    let Some(shots) = v.get_mut("shots").and_then(|s| s.as_array_mut()) else { return };
    for s in shots.iter_mut() {
        let Some(scale) = s.get("subject_scale").filter(|x| !x.is_null()).cloned() else { continue };
        let evidence = format!("a video shot of {:.2} s; subject-scale measurements of its middle frame: {}", s["end_s"].as_f64().unwrap_or(0.0) - s["start_s"].as_f64().unwrap_or(0.0), scale);
        if let Some(name) = judge::pick_declared("video:shot_type", &evidence, &variants, |p: String| model_call::ask("video", "shot_type", p, 20)).await {
            s["shot_type"] = serde_json::json!(name);
        }
        // the camera movement, named on the measured frame-to-frame motion and voted (site video:camera_movement); translation alone cannot tell a pan from a truck, which is what the judge is told
        if let Some(motion) = s.get("camera_motion").filter(|x| !x.is_null()).cloned() {
            let evidence = format!("a video shot; measured whole-frame motion between consecutive frames: {motion}. A horizontal drift with low jitter suggests a pan or a lateral move, a vertical one a tilt or crane, high jitter a handheld camera, no drift and no jitter a static camera; zoom and dolly are not measured by translation");
            let movements = ["Static", "Pan", "Tilt", "Zoom", "Dolly", "Tracking", "Crane", "Handheld", "Steadicam", "Aerial"];
            if let Some(name) = judge::pick_declared("video:camera_movement", &evidence, &movements, |p: String| model_call::ask("video", "camera_movement", p, 20)).await {
                s["camera_movement"] = serde_json::json!(name);
            }
        }
    }
}

/// The whole-frame translation (dx, dy) in pixels that best maps `prev` onto `cur`: the offset within +-6 px with the smallest mean absolute luminance difference over the common area. None for a frame too small or flat (every offset fits equally).
fn global_shift(prev: &[u8], cur: &[u8], w: usize, h: usize) -> Option<(i32, i32)> {
    const R: i32 = 6;
    if w <= 4 * R as usize || h <= 4 * R as usize || prev.len() != w * h || cur.len() != w * h { return None; }
    let (mut best, mut worst, mut at) = (f64::INFINITY, 0.0f64, (0, 0));
    for dy in -R..=R { for dx in -R..=R {
        let (mut sum, mut n) = (0u64, 0u64);
        for y in R as usize..h - R as usize { let py = (y as i32 - dy) as usize; for x in R as usize..w - R as usize {
            sum += cur[y * w + x].abs_diff(prev[py * w + (x as i32 - dx) as usize]) as u64; n += 1;
        } }
        let m = sum as f64 / n as f64;
        if m < best || (m == best && dx.abs() + dy.abs() < i32::abs(at.0) + i32::abs(at.1)) { best = m; at = (dx, dy); }
        worst = worst.max(m);
    } }
    if worst - best < 0.5 { None } else { Some(at) }
}

/// What a shot's frame-to-frame shifts add up to, as fractions of the frame per second. None when no pair of frames could be measured.
fn shift_summary(pairs: &[Option<(i32, i32)>], w: u32, h: u32, fps: f64) -> Option<serde_json::Value> {
    let v: Vec<(f64, f64)> = pairs.iter().flatten().map(|(dx, dy)| (*dx as f64 / w as f64 * fps, *dy as f64 / h as f64 * fps)).collect();
    if v.is_empty() { return None; }
    let n = v.len() as f64;
    let (mx, my) = (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n);
    let jitter = (v.iter().map(|p| (p.0 - mx).powi(2) + (p.1 - my).powi(2)).sum::<f64>() / n).sqrt();
    Some(serde_json::json!({ "frame_pairs_measured": v.len(), "mean_horizontal_frames_per_s": mx, "mean_vertical_frames_per_s": my, "jitter_frames_per_s": jitter, "basis": "best whole-frame translation within 6 px between consecutive decoded frames; positive = picture content moves right / down" }))
}

#[cfg(test)]
mod global_shift_tests {
    use super::*;
    fn frame(ox: i32, oy: i32) -> Vec<u8> { (0..90).flat_map(|y| (0..160).map(move |x| { let (u, v) = (x - ox, y - oy); (((u * 7 + v * 13).rem_euclid(97) * 2) + ((u / 9 + v / 7).rem_euclid(5) * 12)) as u8 })).collect() }
    #[test] fn a_translated_frame_gives_its_translation() { assert_eq!(global_shift(&frame(0, 0), &frame(3, -2), 160, 90), Some((3, -2))); }
    #[test] fn a_flat_frame_gives_nothing() { assert_eq!(global_shift(&vec![80; 160 * 90], &vec![80; 160 * 90], 160, 90), None); }
}

/// Cinema core (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14) — see `VideoAction::Cinema`.
fn cinema_study(path: &str, w: u32, h: u32) -> Result<serde_json::Value, String> {
    use std::io::Read;
    let m = measure_video_file(path, vec![], w, h)?;
    let fps = m["fps"].as_f64().ok_or("no fps")?; let frames = m["frames"].as_u64().unwrap_or(0) as usize; let dur = frames as f64 / fps;
    let cuts: Vec<f64> = m["shot_boundaries_s"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
    let mut bounds = vec![0.0]; bounds.extend(cuts.iter().cloned()); bounds.push(dur);
    let lens: Vec<f64> = bounds.windows(2).map(|b| b[1] - b[0]).collect();
    let mean = |v: &[f64]| if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
    let sd = |v: &[f64]| { let m = mean(v); (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt() };
    let asl = mean(&lens);
    // second decode pass: per-frame RGB means + the keyframe (middle frame) of every shot kept for composition — every shot, no cap
    let mids: Vec<usize> = bounds.windows(2).map(|b| (((b[0] + b[1]) / 2.0) * fps) as usize).collect();
    let mut child = std::process::Command::new("ffmpeg").args(["-v", "error", "-i", path, "-vf", &format!("scale={w}:{h}"), "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]).stdout(std::process::Stdio::piped()).spawn().map_err(|e| format!("ffmpeg (external decoder) not runnable: {e}"))?;
    let mut out = child.stdout.take().ok_or("no ffmpeg stdout")?; let fsz = (w * h * 3) as usize; let mut buf = vec![0u8; fsz];
    let (mut rgb, mut keys): (Vec<[f64; 3]>, std::collections::HashMap<usize, Vec<u8>>) = (Vec::new(), std::collections::HashMap::new());
    let mut fi = 0usize;
    // 2026-12-17: the global shift of every frame against the one before it (index i = frames i-1 -> i), measured in the same pass
    let mut shifts: Vec<Option<(i32, i32)>> = Vec::new();
    let mut previous: Option<Vec<u8>> = None;
    loop { if out.read_exact(&mut buf).is_err() { break; }
        let luma: Vec<u8> = buf.chunks_exact(3).map(|p| (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) as u8).collect();
        shifts.push(previous.as_ref().and_then(|p| global_shift(p, &luma, w as usize, h as usize)));
        previous = Some(luma);
        let n = (w * h) as f64; let mut s = [0f64; 3]; for p in buf.chunks_exact(3) { s[0] += p[0] as f64; s[1] += p[1] as f64; s[2] += p[2] as f64; } rgb.push([s[0] / n, s[1] / n, s[2] / n]); if mids.contains(&fi) { keys.insert(fi, buf.clone()); } fi += 1; }
    let _ = child.wait();
    let mut shots = Vec::new(); let (mut warm, mut lum, mut thirds) = (Vec::new(), Vec::new(), 0usize);
    for (k, b) in bounds.windows(2).enumerate() {
        let (a, z) = ((b[0] * fps) as usize, ((b[1] * fps) as usize).min(rgb.len()));
        if z <= a { continue; }
        let sl = &rgb[a..z]; let r = mean(&sl.iter().map(|x| x[0]).collect::<Vec<_>>()); let g = mean(&sl.iter().map(|x| x[1]).collect::<Vec<_>>()); let bl = mean(&sl.iter().map(|x| x[2]).collect::<Vec<_>>());
        let wb = (r - bl) / (r + bl).max(1e-9); let y = 0.299 * r + 0.587 * g + 0.114 * bl; warm.push(wb); lum.push(y);
        // composition: centroid of the top-10 % local luminance contrast (|∇Y|) of the keyframe; "on thirds" if within 1/12 of the frame of a thirds intersection
        let focal = keys.get(&mids[k]).map(|f| {
            let yy = |x: u32, yv: u32| { let i = ((yv * w + x) * 3) as usize; 0.299 * f[i] as f64 + 0.587 * f[i + 1] as f64 + 0.114 * f[i + 2] as f64 };
            let mut gm: Vec<(f64, u32, u32)> = Vec::new(); for yv in 1..h - 1 { for x in 1..w - 1 { let gx = yy(x + 1, yv) - yy(x - 1, yv); let gy = yy(x, yv + 1) - yy(x, yv - 1); gm.push(((gx * gx + gy * gy).sqrt(), x, yv)); } }
            if gm.is_empty() { return (0.5, 0.5, false); }
            gm.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)); let top = &gm[..(gm.len() / 10).max(1)];
            let tw: f64 = top.iter().map(|t| t.0).sum::<f64>().max(1e-9); let (cx, cy) = (top.iter().map(|t| t.0 * t.1 as f64).sum::<f64>() / tw / w as f64, top.iter().map(|t| t.0 * t.2 as f64).sum::<f64>() / tw / h as f64);
            let on = [1.0 / 3.0, 2.0 / 3.0].iter().any(|&tx| [1.0 / 3.0, 2.0 / 3.0].iter().any(|&ty| (cx - tx).abs() <= 1.0 / 12.0 && (cy - ty).abs() <= 1.0 / 12.0)); (cx, cy, on) });
        if let Some((_, _, true)) = focal { thirds += 1; }
        // SUBJECT SCALE (2026-12-16, measured on the same keyframe): how much of the frame the detail occupies and where. A close-up fills the frame with contrast; a long shot concentrates it in a small region; a shallow depth of field
        // puts the sharp detail in the centre and leaves the border soft. Three numbers, all from the gradient of the luminance: nothing is detected or named here, the judge reads them.
        let scale = keys.get(&mids[k]).and_then(|f| {
            let (wu, hu) = (w as usize, h as usize); if wu < 5 || hu < 5 { return None; }
            let yy = |x: usize, yv: usize| { let i = (yv * wu + x) * 3; 0.299 * f[i] as f64 + 0.587 * f[i + 1] as f64 + 0.114 * f[i + 2] as f64 };
            let mut g: Vec<(f64, usize, usize)> = Vec::with_capacity((wu - 2) * (hu - 2));
            for yv in 1..hu - 1 { for x in 1..wu - 1 { let gx = yy(x + 1, yv) - yy(x - 1, yv); let gy = yy(x, yv + 1) - yy(x, yv - 1); g.push(((gx * gx + gy * gy).sqrt(), x, yv)); } }
            let n = g.len() as f64; let mg = g.iter().map(|v| v.0).sum::<f64>() / n; if mg <= 1e-9 { return None; }
            let area = g.iter().filter(|v| v.0 > 2.0 * mg).count() as f64 / n;
            let mut s: Vec<&(f64, usize, usize)> = g.iter().collect(); s.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)); let top = &s[..(s.len() / 10).max(1)];
            let tw: f64 = top.iter().map(|v| v.0).sum::<f64>().max(1e-9);
            let (cx, cy) = (top.iter().map(|v| v.0 * v.1 as f64).sum::<f64>() / tw, top.iter().map(|v| v.0 * v.2 as f64).sum::<f64>() / tw);
            let sx = (top.iter().map(|v| v.0 * (v.1 as f64 - cx).powi(2)).sum::<f64>() / tw).sqrt() / wu as f64;
            let sy = (top.iter().map(|v| v.0 * (v.2 as f64 - cy).powi(2)).sum::<f64>() / tw).sqrt() / hu as f64;
            let centre = |x: usize, yv: usize| x >= wu / 3 && x < 2 * wu / 3 && yv >= hu / 3 && yv < 2 * hu / 3;
            let (mut cs, mut cn, mut bs, mut bn) = (0.0f64, 0usize, 0.0f64, 0usize);
            for v in &g { if centre(v.1, v.2) { cs += v.0; cn += 1; } else { bs += v.0; bn += 1; } }
            let ratio = if cn > 0 && bn > 0 && bs > 1e-9 { Some((cs / cn as f64) / (bs / bn as f64)) } else { None };
            Some(serde_json::json!({ "high_contrast_area_fraction": area, "contrast_spread_x": sx, "contrast_spread_y": sy, "centre_to_border_contrast_ratio": ratio, "basis": "keyframe luminance gradient; high contrast = more than twice the frame's mean gradient; spread = contrast-weighted standard deviation of the top 10 % points as a fraction of the frame; the centre is the middle ninth" }))
        });
        shots.push(serde_json::json!({"shot": k + 1, "start_s": b[0], "end_s": b[1], "mean_rgb": [r, g, bl], "warm_balance": wb, "mean_luma": y, "focal_xy": focal.map(|f| [f.0, f.1]), "focal_on_thirds": focal.map(|f| f.2), "subject_scale": scale, "camera_motion": shift_summary(shifts.get(a + 1..z).unwrap_or(&[]), w, h, fps)}));
    }
    // audio: ffmpeg → mono f32 at 22050 Hz; spectral flux (N 2048, hop 512, Hann); onsets = local maxima above mean + 1.5 sd (the reference rule)
    let sr = 22050.0; let av = (|| -> Result<serde_json::Value, String> {
        let o = std::process::Command::new("ffmpeg").args(["-v", "error", "-i", path, "-vn", "-ac", "1", "-ar", "22050", "-f", "f32le", "pipe:1"]).output().map_err(|e| e.to_string())?;
        let a: Vec<f32> = o.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if a.iter().fold(0f32, |m, x| m.max(x.abs())) <= 1e-4 { return Ok(serde_json::json!({"note": "no audio signal"})); }
        let (n, hop) = (2048usize, 512usize); let win: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n - 1) as f64).cos()).collect();
        let mut prev: Option<Vec<f64>> = None; let mut flux = Vec::new(); let mut s0 = 0;
        loop { if s0 > 0 && s0 + n > a.len() { break; } let mut re: Vec<f64> = (0..n).map(|i| a.get(s0 + i).copied().unwrap_or(0.0) as f64 * win[i]).collect(); let mut im = vec![0f64; n]; fft(&mut re, &mut im);
            let mg: Vec<f64> = (0..=n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).collect(); if let Some(p) = &prev { flux.push(mg.iter().zip(p).map(|(x, y)| (x - y).max(0.0)).sum::<f64>()); } prev = Some(mg); s0 += hop; }
        let (fm, fs) = (mean(&flux), sd(&flux)); let thr = fm + 1.5 * fs;
        let onsets: Vec<f64> = (1..flux.len().saturating_sub(1)).filter(|&i| flux[i] > thr && flux[i] >= flux[i - 1] && flux[i] >= flux[i + 1]).map(|i| i as f64 * hop as f64 / sr).collect();
        if onsets.is_empty() || cuts.is_empty() { return Ok(serde_json::json!({"audio_onsets": onsets.len(), "transitions": cuts.len(), "note": "no onsets or no cuts — sync not measurable"})); }
        let near = |t: f64| onsets.iter().map(|o| (t - o).abs()).fold(f64::INFINITY, f64::min);
        let mut d: Vec<f64> = cuts.iter().map(|&t| near(t)).collect(); d.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut ch: Vec<f64> = (0..400).map(|i| near((i as f64 + 0.5) * dur / 400.0)).collect(); ch.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (md, mc) = (d[(d.len() - 1) / 2], ch[(ch.len() - 1) / 2]);
        // H-cinema2 (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): the yes/no is no longer `md < 0.7 × mc` (a fixed factor dressed as a judgement). It is a distribution-free 95 % interval
        // for the median cut-to-onset distance (order statistics of the sorted distances, exact binomial(n, ½) tails) compared against the chance median: closer than chance = the
        // interval's UPPER bound lies below the chance median; farther = its LOWER bound lies above; otherwise not decided. Too few transitions for a 95 % interval = null, said so.
        let nd = d.len(); let lncomb = |n: usize, k: usize| -> f64 { (1..=k).map(|i| ((n - k + i) as f64).ln() - (i as f64).ln()).sum() };
        let cdf = |k: usize| -> f64 { (0..=k).map(|i| (lncomb(nd, i) - nd as f64 * std::f64::consts::LN_2).exp()).sum() };   // P(Binomial(nd, ½) ≤ k)
        let lo_k = (0..nd).take_while(|&k| cdf(k) <= 0.025).last();   // largest k with P(X ≤ k) ≤ 2.5 % → lower bound = d[k] (0-based), upper bound = d[nd − 1 − k] by symmetry
        let (ci, verdict, basis) = match lo_k { Some(k) => { let (l, u) = (d[k], d[nd - 1 - k]); (serde_json::json!([l, u]), if u < mc { serde_json::json!(true) } else if l > mc { serde_json::json!(false) } else { serde_json::Value::Null }, format!("distribution-free 95 % interval of the median from order statistics {} and {} of {} distances; compared with the chance median", k + 1, nd - k, nd)) },
            None => (serde_json::Value::Null, serde_json::Value::Null, format!("{nd} transitions — too few for a 95 % interval of the median (needs ≥ 6); not decided")) };
        Ok(serde_json::json!({"transitions": cuts.len(), "audio_onsets": onsets.len(), "audio_onsets_s": onsets, "median_distance_to_nearest_onset_s": md, "median_distance_ci95_s": ci, "chance_median_distance_s": mc, "chance_basis": "400 evenly spaced times over the clip (deterministic)", "closer_than_chance": verdict, "closer_than_chance_basis": basis, "within_0_1_s": d.iter().filter(|x| **x <= 0.1).count(), "within_0_25_s": d.iter().filter(|x| **x <= 0.25).count()}))
    })().unwrap_or_else(|e| serde_json::json!({"note": format!("audio not analysed: {e}")}));
    Ok(serde_json::json!({"engine": "native video Cinema (ffmpeg = labelled decoder)", "pacing": {"shots": lens.len(), "transitions": cuts.len(), "average_shot_length_s": asl, "shot_length_cv": if asl > 0.0 { sd(&lens) / asl } else { 0.0 }, "boundary_threshold": m["boundary_threshold"].clone(), "boundary_threshold_basis": m["boundary_threshold_basis"].clone()},
        "composition_and_grade": {"keyframes": shots.len(), "shots_with_focal_point_on_a_thirds_point": thirds, "warm_balance_std_across_shots": sd(&warm), "mean_luminance_std_across_shots": sd(&lum), "focal_basis": "centroid of the top-10 % luminance-gradient pixels of the middle frame"},
        "shots": shots, "audio_visual_sync": av,
        "not_computed": ["transition KIND (dissolve / fade / wipe — only hard boundaries by the histogram rule)", "shot SIZE (needs subject detection)", "180-degree rule", "match-on-action", "J / L cuts", "camera movement type"]}))
}
/// iterative radix-2 FFT (n a power of two), in place
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len(); let mut j = 0;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j |= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2; while len <= n { let ang = -2.0 * std::f64::consts::PI / len as f64; for s in (0..n).step_by(len) { for k in 0..len / 2 { let (c, sn) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (a, b) = (s + k, s + k + len / 2);
        let (tr, ti) = (re[b] * c - im[b] * sn, re[b] * sn + im[b] * c); re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti; } } len <<= 1; }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[tokio::test]
    async fn an_analysis_result_is_the_analysis_and_other_actions_carry_nothing() {
        let request = serde_json::json!({ "action": { "type": "GetGraph", "graph_id": 1 } });
        let result = serde_json::json!({ "measured": true });
        assert_eq!(carried_analysis(request.clone(), &serde_json::json!("Analyze"), &result).await, Ok(Some(result.clone())));
        assert_eq!(carried_analysis(request, &serde_json::json!("GetGraph"), &result).await, Ok(None));
    }
}
