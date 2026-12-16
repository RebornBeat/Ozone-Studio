//! OZONE Studio - Pipeline 108: EEG Analysis
//!
//! Modality pipeline for EEG/neurophysiological signal analysis.
//! Analyzes brain signals to detect events, frequency bands, and connectivity.
//! Creates traversable graphs that can be enriched by ZSEI semantic hooks.
//!
//! # Actions
//! - `Analyze`: Full EEG analysis (events, bands, artifacts)
//! - `DetectEvents`: Detect specific neurological events
//! - `ExtractBands`: Extract frequency band powers
//! - `ComputeConnectivity`: Compute inter-channel connectivity
//! - `StageSleep`: Automatic sleep staging
//! - `CreateGraph`: Build structural graph from analysis
//! - `QueryGraph`: Query graph for events, patterns
//! - `TriggerSemanticHook`: Trigger ZSEI hooks for semantic enrichment
//!
//! # Graph Structure
//! - Nodes: Recording, Channel, Event, Epoch, Band, SleepStage
//! - Edges: Contains, RecordedBy, Precedes, ConnectedTo, OccursDuring

#[path = "../../shared/supplied_records.rs"]
mod supplied_records;
mod asymmetry; // 2026-12-16: per-band inter-hemispheric asymmetry of a homologous pair
#[path = "../../shared/electrodes.rs"]
mod electrodes; // 2026-12-15: 10-20 / 10-10 electrode names -> cortical area and side
use serde::{Deserialize, Serialize};
use serde_json::Value;
mod gdf;   // 2026-11-27: native GDF 2.x reader
mod brainvision;   // 2026-11-27: native BrainVision (.vhdr / .vmrk / .eeg) reader
mod signal_windows;   // 2026-11-27: native multichannel window analysis (port of the graph tool's signal extractor)
mod arrays;   // 2026-11-30 (L6): native .npz / .npy array reader for SignalWindows (salvaged from the dropped npz→eeg route; the graph tool keeps the route)
mod edf;   // 2026-11-26: native EDF / EDF+ / BDF reader
// 2026-11-27 (build pass): the #[path] attribute belongs to matfile — today's module inserts had separated it (it attached to gdf)
#[path = "../../shared/matfile.rs"]
mod matfile;   // 2026-11-25: native MATLAB Level-5 reader (replaces scipy.io.loadmat for EEGLAB .set)
use std::collections::HashMap;
use std::env;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/capture.rs"]
#[allow(dead_code)]
mod capture; // E10: model-call capture for the judgement sites
#[path = "../../shared/model_call.rs"]
mod model_call; // E10: pipeline-9 call for the judgement sites
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // E10: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // E10: yes/no strength-N judgement sites

// ============================================================================
// PIPELINE METADATA
// ============================================================================

pub const PIPELINE_ID: u64 = 108;
pub const PIPELINE_NAME: &str = "eeg_analysis";
pub const PIPELINE_VERSION: &str = "0.4.0";
pub const MODALITY: &str = "eeg";

// ============================================================================
// INPUT/OUTPUT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct EEGModalityInput {
    pub action: EEGAction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EEGAction {
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): read a MATLAB Level-5 file NATIVELY and return its variables as JSON (numeric arrays with `dims`, column-major as stored;
    /// chars as text; structs/cells nested; unsupported classes named with the reason) — the native replacement for scipy.io.loadmat in the tools.
    ReadMat { path: String },
    /// J11 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): NATIVE per-span measurement. For each span {id,start_s,end_s} and each channel: Welch band power (Hann, 50 % overlap, own radix-2 FFT) in the requested bands — absolute (µV²) and relative to total 0.5–45 Hz power. Raw data only (a FilePath/Url
    /// is refused with a reason: decode through the EEG tool that owns the format, never guessed). Spans shorter than two analysis segments are reported as `too_short`, not padded; nothing is sampled or capped.
    Measure {
        eeg_data: EEGData,
        items: Vec<MeasureSpan>,
        #[serde(default)]
        bands: Vec<FrequencyBand>,
        #[serde(default)]
        segment_seconds: Option<f32>,
    },
    /// 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): native MULTICHANNEL WINDOW ANALYSIS (signal_windows.rs) for any time series (EEG / IMU /
    /// haptic): channel stats, per-window channel power, per-band peak channel, channel-pair power correlations. Needs raw channels and a
    /// stated sample rate (EEGData::Raw). Bands, window length and the |r| nomination threshold are the caller's (no defaults invented
    /// beyond the legacy's stated 1 s / 0.5).
    SignalWindows {
        eeg_data: EEGData,
        bands: Vec<signal_windows::WindowBand>,
        #[serde(default)]
        window_s: Option<f64>,
        #[serde(default)]
        min_abs_r: Option<f64>,
        /// E10 §A 60: run the channel-relation JUDGEMENT SITE on every nominated pair (default false: nominations, labelled).
        #[serde(default)]
        judge: bool,
    },
    /// Full EEG analysis
    Analyze {
        eeg_data: EEGData,
        #[serde(default)]
        depth: AnalysisDepth,
        #[serde(default)]
        detect_events: bool,
        #[serde(default)]
        extract_bands: bool,
        #[serde(default)]
        detect_artifacts: bool,
        /// E10 §A 51 (2026-12-01): judge each distinct annotation text's EventType (default false: annotations stay Custom(text))
        #[serde(default)]
        judge: bool,
    },

    /// Detect specific neurological events
    DetectEvents {
        eeg_data: EEGData,
        event_types: Vec<EventType>,
        #[serde(default)]
        threshold: f32,
    },

    /// Extract frequency band powers
    ExtractBands {
        eeg_data: EEGData,
        #[serde(default)]
        bands: Vec<FrequencyBand>,
        #[serde(default)]
        window_seconds: f32,
        #[serde(default)]
        overlap: f32,
    },

    /// Compute channel connectivity
    ComputeConnectivity {
        eeg_data: EEGData,
        #[serde(default)]
        method: ConnectivityMethod,
        #[serde(default)]
        frequency_band: Option<FrequencyBand>,
    },

    /// Automatic sleep staging
    StageSleep {
        eeg_data: EEGData,
        #[serde(default)]
        epoch_length: f32,
    },

    /// Extract epochs around events
    ExtractEpochs {
        eeg_data: EEGData,
        events: Vec<TimeMarker>,
        #[serde(default)]
        pre_event: f32,
        #[serde(default)]
        post_event: f32,
        /// 2026-12-11 (register: the arm returned empty epoch shells and never touched the recording): baseline window in
        /// SECONDS relative to the event onset (start, end) — the per-channel mean over it is subtracted from the whole
        /// epoch (ComputeERP's `baseline` convention). None = no correction, stated as such in the result.
        #[serde(default)]
        baseline: Option<(f32, f32)>,
        /// 2026-12-11: channels to cut, by name (every channel of the recording when None or empty). Requested names not
        /// in the recording are reported in `channels_not_found`.
        #[serde(default)]
        channels: Option<Vec<String>>,
        /// 2026-12-11: peak-to-peak rejection threshold in the channels' own unit, measured per epoch after baseline
        /// correction; an exceeding channel rejects the epoch with the measured value.
        #[serde(default)]
        amplitude_threshold: Option<f64>,
        /// 2026-12-11: keep a window that falls partly outside the recording, clipped to it, instead of rejecting it (a
        /// wholly outside window is always rejected — it holds no sample). The rule applied is stated in the result.
        #[serde(default)]
        allow_partial: bool,
    },

    /// Compute event-related potentials
    ComputeERP {
        eeg_data: EEGData,
        events: Vec<TimeMarker>,
        #[serde(default)]
        baseline: Option<(f32, f32)>,
    },

    /// Create graph from analysis
    CreateGraph {
        analysis: EEGAnalysisResult,
        project_id: u64,
        #[serde(default)]
        graph_name: Option<String>,
    },

    /// Update existing graph
    UpdateGraph {
        graph_id: u64,
        updates: EEGGraphUpdate,
    },

    /// Query EEG graph
    QueryGraph {
        graph_id: u64,
        query: EEGQuery,
    },

    /// Get graph
    GetGraph {
        graph_id: u64,
    },

    /// Link to another modality
    LinkToModality {
        eeg_graph_id: u64,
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
pub struct EEGModalityOutput {
    pub success: bool,
    pub action: String,
    pub result: EEGResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub metadata: OutputMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EEGResult {
    Analysis(EEGAnalysisResult),
    Events(EventDetectionResult),
    Bands(BandExtractionResult),
    Measured(MeasureResult),
    Connectivity(ConnectivityResult),
    Sleep(SleepStagingResult),
    Epochs(EpochExtractionResult),
    ERP(ERPResult),
    Graph(EEGGraph),
    Query(QueryResult),
    Link(LinkResult),
    Hook(HookResult),
    Empty,
    SignalWindows(signal_windows::SignalWindowsResult),
    /// 2026-11-25: untagged catch-all value variant kept LAST so it cannot shadow the typed variants on deserialisation
    MatContents(serde_json::Value),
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
pub enum EEGData {
    /// File path to EEG file (EDF, BDF, etc.)
    FilePath(String),
    /// Raw data with channel info
    Raw {
        channels: Vec<ChannelData>,
        sample_rate: f32,
        start_time: Option<String>,
    },
    /// URL to remote EEG file
    Url(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChannelData {
    pub name: String,
    pub data: Vec<f64>,
    pub unit: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, PartialEq)]
pub enum AnalysisDepth {
    Surface,
    #[default]
    Standard,
    Deep,
    Comprehensive,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum EventType {
    // Epileptiform
    Spike,
    SharpWave,
    SpikeWave,
    PolySpike,
    Seizure,
    // Sleep
    SleepSpindle,
    KComplex,
    SlowWave,
    REM,
    // Artifacts
    EyeBlink,
    EyeMovement,
    Muscle,
    Movement,
    Electrode,
    // Normal variants
    AlphaBlock,
    MuRhythm,
    Lambda,
    POSTS,
    // Other
    Stimulation,
    Response,
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FrequencyBand {
    pub name: String,
    pub low_freq: f32,
    pub high_freq: f32,
}

impl FrequencyBand {
    pub fn delta() -> Self {
        Self { name: "Delta".to_string(), low_freq: 0.5, high_freq: 4.0 }
    }
    pub fn theta() -> Self {
        Self { name: "Theta".to_string(), low_freq: 4.0, high_freq: 8.0 }
    }
    pub fn alpha() -> Self {
        Self { name: "Alpha".to_string(), low_freq: 8.0, high_freq: 13.0 }
    }
    pub fn beta() -> Self {
        Self { name: "Beta".to_string(), low_freq: 13.0, high_freq: 30.0 }
    }
    pub fn gamma() -> Self {
        Self { name: "Gamma".to_string(), low_freq: 30.0, high_freq: 100.0 }
    }

    pub fn standard_bands() -> Vec<Self> {
        vec![Self::delta(), Self::theta(), Self::alpha(), Self::beta(), Self::gamma()]
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum ConnectivityMethod {
    #[default]
    Coherence,
    PhaseLocking,
    GrangerCausality,
    MutualInformation,
    TransferEntropy,
    PLI,  // Phase Lag Index
    WPLI, // Weighted PLI
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimeMarker {
    pub time: f32,
    pub label: String,
    pub duration: Option<f32>,
}

// ============================================================================
// ANALYSIS RESULTS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGAnalysisResult {
    /// Recording identifier
    pub recording_id: String,
    /// Total duration in seconds
    pub duration_seconds: f32,
    /// Sample rate in Hz
    pub sample_rate: f32,
    /// Number of samples
    pub num_samples: u64,
    /// Channel information
    pub channels: Vec<ChannelInfo>,
    /// Detected events
    pub events: Vec<EEGEvent>,
    /// Band powers per channel
    pub band_powers: Vec<BandPower>,
    /// Connectivity matrix (if computed)
    pub connectivity: Option<ConnectivityMatrix>,
    /// Detected artifacts
    pub artifacts: Vec<Artifact>,
    /// Sleep stages (if applicable)
    pub sleep_stages: Option<Vec<SleepStage>>,
    /// Recording quality metrics
    /// Metadata
    pub metadata: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChannelInfo {
    /// Channel name (e.g., "Fp1", "Cz", "O2")
    pub name: String,
    /// Channel type
    pub channel_type: ChannelType,
    /// 3D location (if available)
    pub location: Option<Position3D>,
    /// Reference electrode
    pub reference: Option<String>,
    /// Sampling rate (if different from recording)
    pub sample_rate: Option<f32>,
    /// Unit of measurement
    pub unit: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ChannelType {
    EEG,
    EOG,
    EMG,
    ECG,
    Reference,
    Trigger,
    Misc,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Position3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGEvent {
    /// Event identifier
    pub event_id: String,
    /// Event type
    pub event_type: EventType,
    /// Start time in seconds
    pub start_time: f32,
    /// End time in seconds
    pub end_time: f32,
    /// Channels where event was detected
    pub channels: Vec<String>,
    /// Peak amplitude
    pub amplitude: Option<f32>,
    /// Peak frequency
    pub frequency: Option<f32>,
    /// Additional properties
    pub properties: HashMap<String, Value>,
}

impl EEGEvent {
    pub fn duration(&self) -> f32 {
        self.end_time - self.start_time
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BandPower {
    /// Frequency band
    pub band: FrequencyBand,
    /// Channel name
    pub channel: String,
    /// Absolute power (μV²)
    pub absolute_power: f32,
    /// Relative power (%)
    pub relative_power: f32,
    /// Power spectral density
    pub psd: Option<Vec<f32>>,
    /// Time window
    pub time_window: Option<TimeWindow>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimeWindow {
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConnectivityMatrix {
    /// Connectivity method used
    pub method: ConnectivityMethod,
    /// Channel names
    pub channels: Vec<String>,
    /// Connectivity values (n x n matrix)
    pub matrix: Vec<Vec<f32>>,
    /// Frequency band (if applicable)
    pub frequency_band: Option<FrequencyBand>,
    /// Significance threshold
    pub threshold: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Artifact {
    /// Artifact type
    pub artifact_type: ArtifactType,
    /// Start time
    pub start_time: f32,
    /// End time
    pub end_time: f32,
    /// Affected channels
    pub channels: Vec<String>,
    /// Severity (0-1)
    pub severity: f32,
    /// Was it corrected?
    pub corrected: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ArtifactType {
    EyeBlink,
    EyeMovement,
    Muscle,
    Movement,
    Electrode,
    LineNoise,
    Saturation,
    Drift,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SleepStage {
    /// Start time
    pub start_time: f32,
    /// End time
    pub end_time: f32,
    /// Sleep stage
    pub stage: SleepStageType,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum SleepStageType {
    Wake,
    N1,
    N2,
    N3,
    REM,
    Unknown,
}



// ============================================================================
// ADDITIONAL RESULT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EventDetectionResult {
    pub recording_id: String,
    pub events: Vec<EEGEvent>,
    pub total_events: usize,
    pub events_by_type: HashMap<String, usize>,
    pub detection_params: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BandExtractionResult {
    pub recording_id: String,
    pub band_powers: Vec<BandPower>,
    pub time_series: Option<Vec<BandTimeSeries>>,
    pub topography: Option<Vec<Topography>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BandTimeSeries {
    pub band: FrequencyBand,
    pub channel: String,
    pub times: Vec<f32>,
    pub powers: Vec<f32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Topography {
    pub band: FrequencyBand,
    pub time: f32,
    pub channel_values: HashMap<String, f32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConnectivityResult {
    pub recording_id: String,
    pub connectivity: ConnectivityMatrix,
    pub significant_connections: Vec<Connection>,
    pub network_metrics: Option<NetworkMetrics>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Connection {
    pub channel1: String,
    pub channel2: String,
    pub strength: f32,
    pub direction: Option<ConnectionDirection>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ConnectionDirection {
    Bidirectional,
    Forward,
    Backward,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NetworkMetrics {
    pub density: f32,
    pub clustering_coefficient: f32,
    pub path_length: f32,
    pub modularity: f32,
    pub hub_channels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SleepStagingResult {
    pub recording_id: String,
    pub stages: Vec<SleepStage>,
    pub hypnogram: Vec<(f32, SleepStageType)>,
    pub sleep_metrics: SleepMetrics,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SleepMetrics {
    /// Total sleep time (minutes)
    pub total_sleep_time: f32,
    /// Sleep efficiency (%)
    pub sleep_efficiency: f32,
    /// Sleep onset latency (minutes)
    pub sleep_onset_latency: f32,
    /// REM latency (minutes)
    pub rem_latency: Option<f32>,
    /// Wake after sleep onset (minutes)
    pub waso: f32,
    /// Time in each stage (minutes)
    pub stage_durations: HashMap<String, f32>,
    /// Number of awakenings
    pub awakenings: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EpochExtractionResult {
    pub recording_id: String,
    pub epochs: Vec<Epoch>,
    pub total_epochs: usize,
    pub rejected_epochs: usize,
    // 2026-12-11 (register: the recording was never touched; empty epoch shells): the facts a cut must state to be checkable.
    /// the sample rate(s) the epochs were cut at (one per rate group of the recording)
    #[serde(default)]
    pub sample_rates: Vec<f64>,
    /// the applied window (s before, s after the onset — the legacy ≤ 0 defaults 0.2/0.8 when the caller stated those)
    #[serde(default)]
    pub window: Option<(f32, f32)>,
    /// how a window partly or wholly outside the recording was handled: "rejected" or "kept_clipped"
    #[serde(default)]
    pub partial_policy: String,
    /// the baseline handling: the stated window and correction, or the reason none was applied
    #[serde(default)]
    pub baseline: Value,
    /// every rejection: the epoch and event index, the rule, the reason and the measured value
    #[serde(default)]
    pub rejections: Vec<Value>,
    /// channels cut per epoch (after selection, in recording order)
    #[serde(default)]
    pub channels: Vec<String>,
    /// channel → unit, as the recording states it, or as this pipeline's reader states it for a format that carries none
    /// (an EEGLAB file carries no unit; the reader's is uV, as it was for the Measure action before this arm)
    #[serde(default)]
    pub units: HashMap<String, String>,
    /// requested channels not present in the recording (absent, with that as the stated reason)
    #[serde(default)]
    pub channels_not_found: Vec<String>,
    /// epochs the stated baseline window could not be applied to (no sample of it inside the epoch, or a non-finite mean)
    #[serde(default)]
    pub epochs_without_baseline: usize,
    /// non-finite samples across all epochs — counted, never passed off as measurements
    #[serde(default)]
    pub nonfinite_samples: usize,
    /// exactly what was computed from what
    #[serde(default)]
    pub basis: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Epoch {
    pub epoch_id: String,
    /// the event's kind as the input's `events` label it (the only kind the input carries)
    pub event_label: String,
    /// the event onset in seconds from the recording start
    pub event_time: f32,
    /// requested window start in seconds (event_time − pre); the sample bounds below are what was actually kept
    pub start_time: f32,
    /// requested window end in seconds (event_time + post)
    pub end_time: f32,
    /// the recording's own samples, per selected channel (channel name → samples)
    pub data: HashMap<String, Vec<f64>>,
    pub rejected: bool,
    pub rejection_reason: Option<String>,
    // 2026-12-11 (register: the recording was never touched; empty epoch shells): the fields a cut must report to be checkable.
    /// 0-based index of this epoch in the result (`epoch_id` is epoch_{epoch_index+1})
    #[serde(default)]
    pub epoch_index: usize,
    /// 0-based index of the event in the input's `events` this epoch was cut around
    #[serde(default)]
    pub event_index: usize,
    /// the sample rate this epoch was cut at (Hz) — one epoch per event per rate group of a multi-rate recording
    #[serde(default)]
    pub sample_rate: f64,
    /// the event onset in samples: round(onset_s × sample_rate); the event's own sample (offset 0) is inside the window
    #[serde(default)]
    pub event_onset_sample: i64,
    /// first sample index of the kept window, inclusive (0 = recording start); a wholly outside rejected window reports its requested bound (which may be negative)
    #[serde(default)]
    pub first_sample: i64,
    /// last sample index of the kept window, INCLUSIVE
    #[serde(default)]
    pub last_sample: i64,
    /// samples per channel (last_sample − first_sample + 1)
    #[serde(default)]
    pub duration_samples: usize,
    /// duration_samples / sample_rate
    #[serde(default)]
    pub duration_s: f64,
    /// the baseline window (s relative to the onset) that was subtracted; None = not applied (the reason is in `baseline_note`)
    #[serde(default)]
    pub baseline_applied: Option<(f32, f32)>,
    /// states the baseline handling: the window subtracted, or exactly why none was
    #[serde(default)]
    pub baseline_note: String,
    /// true when a partly-outside window was kept clipped (allow_partial); the kept bounds are `first_sample`/`last_sample`
    #[serde(default)]
    pub clipped: bool,
    /// the clip facts when kept clipped, None otherwise
    #[serde(default)]
    pub clip_note: Option<String>,
    /// non-finite samples copied into this epoch — counted, never silently propagated as if measured
    #[serde(default)]
    pub nonfinite_samples: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ERPResult {
    pub recording_id: String,
    pub condition: String,
    pub channels: Vec<String>,
    pub times: Vec<f32>,
    pub erp_data: HashMap<String, Vec<f64>>,
    pub num_epochs: usize,
    pub peaks: Vec<ERPPeak>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ERPPeak {
    pub name: String,
    pub channel: String,
    pub latency: f32,
    pub amplitude: f64,
    pub polarity: Polarity,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum Polarity {
    Positive,
    Negative,
}

// ============================================================================
// GRAPH TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGGraph {
    pub graph_id: u64,
    pub name: String,
    pub modality: String,
    pub project_id: u64,
    pub recording_info: RecordingInfo,
    pub nodes: Vec<EEGGraphNode>,
    pub edges: Vec<EEGGraphEdge>,
    pub metadata: GraphMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecordingInfo {
    pub recording_id: String,
    pub duration_seconds: f32,
    pub sample_rate: f32,
    pub num_channels: usize,
    pub subject_id: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGGraphNode {
    pub node_id: u64,
    pub node_type: EEGNodeType,
    pub label: String,
    pub content: String,
    pub time_range: Option<TimeWindow>,
    pub channels: Vec<String>,
    pub properties: HashMap<String, Value>,
    pub annotations: Vec<SemanticAnnotation>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum EEGNodeType {
    /// the cortical area an electrode name states (10-20 / 10-10 convention): frontal, central, parietal, occipital, temporal and the mixed areas
    BrainRegion,
    /// One supplied analysis item with no typed node of its own (shared/supplied_records.rs).
    SuppliedRecord,
    Recording,
    Channel,
    Event,
    Epoch,
    Band,
    SleepStage,
    Artifact,
    ERP,
    Connectivity,
    /// 2026-12-03: the recording equipment a file header states
    Device,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: EEGEdgeType,
    pub weight: f32,
    pub properties: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum EEGEdgeType {
    // Structural
    Contains,
    RecordedBy,
    /// a channel sits over a cortical area (stated by its 10-20 / 10-10 name; the side is on the edge)
    LocatedIn,
    /// a channel carries power in a frequency band (the measured absolute and relative power are on the edge)
    HasBand,
    // Temporal
    Precedes,
    Follows,
    Overlaps,
    OccursDuring,
    // Connectivity
    ConnectedTo,
    CausesChange,
    // Cross-modality
    DescribedBy,
    CorrelatesWith,
    /// two channels at mirror positions across the midline (F3 / F4); a stated naming convention, not a measurement
    HomologousTo,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphMetadata {
    pub node_count: usize,
    pub edge_count: usize,
    pub event_count: usize,
    pub channel_count: usize,
    pub duration_seconds: f32,
    pub has_sleep_staging: bool,
    pub has_connectivity: bool,
    pub semantic_enriched: bool,
    pub cross_modal_links: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGGraphUpdate {
    pub add_nodes: Vec<EEGGraphNode>,
    pub update_nodes: Vec<EEGGraphNode>,
    pub remove_nodes: Vec<u64>,
    pub add_edges: Vec<EEGGraphEdge>,
    pub remove_edges: Vec<u64>,
    pub metadata_updates: Option<HashMap<String, Value>>,
}

// ============================================================================
// QUERY TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EEGQuery {
    pub query_type: EEGQueryType,
    pub parameters: HashMap<String, Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum EEGQueryType {
    /// Find events by type
    FindEvents { event_types: Vec<EventType> },
    /// Get band power for channels
    GetBandPower { bands: Vec<String>, channels: Vec<String> },
    /// Get connectivity between channels
    GetConnectivity { channels: Vec<String> },
    /// Get sleep stages in time range
    GetSleepStages { start_time: f32, end_time: f32 },
    /// Analyze specific epoch
    AnalyzeEpoch { start_time: f32, end_time: f32 },
    /// Get nodes by type
    GetNodesByType { node_type: EEGNodeType },
    /// Get nodes in time range
    GetNodesInTimeRange { start: f32, end: f32 },
    /// Find artifacts
    FindArtifacts { artifact_types: Vec<String> },
    /// Custom query
    Custom { query: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QueryResult {
    pub query_type: String,
    pub nodes: Vec<EEGGraphNode>,
    pub edges: Vec<EEGGraphEdge>,
    pub total_matches: usize,
    pub metadata: HashMap<String, Value>,
}

// ============================================================================
// CROSS-MODALITY & HOOKS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CrossModalityRelation {
    DescribedBy,
    CorrelatesWith,
    RecordedDuring,
    AnalyzedIn,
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

pub async fn execute(input: Value) -> Result<Value, String> {
    let start_time = std::time::Instant::now();

    // Honest refusal for a text-only "mention" with no real raw EEG data
    // attached, BEFORE the strict typed deserialization below would reject
    // it with an accidental, low-level parse error. Only the one action that
    // requires raw data (Analyze) is checked.
    if input.get("action").and_then(|a| a.get("type")).and_then(|t| t.as_str()) == Some("Analyze")
        && input.get("action").and_then(|a| a.get("eeg_data")).map(|d| d.is_null()).unwrap_or(true)
    {
        return Ok(serde_json::json!({
            "success": false,
            "action": "Analyze",
            "result": null,
            "error": "No raw EEG data provided — this call appears to be a text-only mention with no attached data file; real EEG analysis requires an actual data file",
            "metadata": {
                "pipeline_id": PIPELINE_ID,
                "pipeline_version": PIPELINE_VERSION,
                "processing_time_ms": start_time.elapsed().as_millis(),
                "timestamp": chrono::Utc::now().to_rfc3339()
            }
        }));
    }

    let input: EEGModalityInput =
        serde_json::from_value(input).map_err(|e| format!("Failed to parse input: {}", e))?;

    let result = match input.action {
        EEGAction::Analyze {
            eeg_data,
            depth,
            detect_events,
            extract_bands,
            detect_artifacts,
            judge: run_judge,
        } => {
            let mut analysis =
                analyze_eeg(&eeg_data, depth, detect_events, extract_bands, detect_artifacts)
                    .await?;
            if run_judge { judge_annotation_event_types(&mut analysis).await; }
            ("Analyze", EEGResult::Analysis(analysis))
        }

        EEGAction::DetectEvents {
            eeg_data,
            event_types,
            threshold,
        } => {
            let result = detect_events(&eeg_data, &event_types, threshold).await?;
            ("DetectEvents", EEGResult::Events(result))
        }

        EEGAction::ExtractBands {
            eeg_data,
            bands,
            window_seconds,
            overlap,
        } => {
            let result = extract_bands(&eeg_data, &bands, window_seconds, overlap).await?;
            ("ExtractBands", EEGResult::Bands(result))
        }

        EEGAction::ReadMat { path } => {
            let vars = matfile::read(&path)?;
            fn js(v: &matfile::MatVal) -> serde_json::Value { match v {
                matfile::MatVal::Num { dims, re, im, class } => serde_json::json!({"class": class, "dims": dims, "data": re, "imag": im}),
                matfile::MatVal::Char { dims, text } => serde_json::json!({"class": "char", "dims": dims, "text": text}),
                matfile::MatVal::Struct { dims, fields, elems, class_name } => serde_json::json!({"class": "struct", "class_name": class_name, "dims": dims, "fields": fields, "elements": elems.iter().map(|m| m.iter().map(|(k, x)| (k.clone(), js(x))).collect::<serde_json::Map<String, serde_json::Value>>()).collect::<Vec<_>>()}),
                matfile::MatVal::Cell { dims, items } => serde_json::json!({"class": "cell", "dims": dims, "items": items.iter().map(js).collect::<Vec<_>>()}),
                matfile::MatVal::Unsupported { class, reason } => serde_json::json!({"class": "unsupported", "mx_class": class, "reason": reason}),
            } }
            ("ReadMat", EEGResult::MatContents(serde_json::Value::Object(vars.iter().map(|(k, v)| (k.clone(), js(v))).collect())))
        }

        EEGAction::SignalWindows { eeg_data, bands, window_s, min_abs_r, judge: run_judge } => {
            let (chs, fs) = match &eeg_data {
                EEGData::Raw { channels, sample_rate, .. } => (channels.iter().map(|c| (c.name.clone(), c.data.clone())).collect::<Vec<_>>(), *sample_rate as f64),
                // 2026-11-30 (L6): an .npz of the SIGNAL layout (`data` channels × samples, `fs`, optional `names`) is read NATIVELY (arrays.rs).
                // The sampling rate comes from the file's `fs` — never assumed: no `fs` member is an error.
                EEGData::FilePath(p) if p.to_lowercase().ends_with(".npz") => {
                    let (names, chans, fs) = arrays::read_signal_npz(p)?;
                    let fs = fs.ok_or_else(|| format!("{p}: no `fs` member — the sampling rate is not stated in the file, so it is not assumed"))?;
                    (names.into_iter().zip(chans).collect::<Vec<_>>(), fs)
                }
                _ => return Err("SignalWindows needs raw channel data (EEGData::Raw) with a stated sample_rate, or a signal-layout .npz path; other files must be decoded by their reader first".to_string()),
            };
            let mut r = signal_windows::signal_windows(&chs, fs, window_s.unwrap_or(1.0), &bands, min_abs_r.unwrap_or(0.5))?;
            if run_judge {
                // §A 60: "are these channels functionally related?" — the r (a measurement) and each channel's own evidence in the question.
                let nwin = r.windows.len();
                let peak_share = |ch: usize| -> String {
                    let mut by: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
                    for w in &r.windows { for p in &w.band_peaks { if p.channel == ch { *by.entry(p.band.clone()).or_insert(0) += 1; } } }
                    if by.is_empty() { "never the band peak".to_string() } else { by.iter().map(|(b, n)| format!("{b} peak in {n}/{nwin} windows")).collect::<Vec<_>>().join(", ") }
                };
                let questions: Vec<String> = r.correlations.iter().map(|c| {
                    let (ca, cb) = (&r.channels[c.a], &r.channels[c.b]);
                    format!(
                        "Two recorded signal channels: \"{}\" ({}; flat: {}, saturated share {:.3}) and \"{}\" ({}; flat: {}, saturated share {:.3}). \
                         Their per-window power over {} windows of {} s has Pearson r = {:.3}. Are these two channels FUNCTIONALLY related (measuring \
                         related activity), rather than correlated only by a shared artefact, reference, or common noise?",
                        ca.name, peak_share(c.a), ca.flat, ca.saturated_share, cb.name, peak_share(c.b), cb.flat, cb.saturated_share,
                        nwin, r.window_s, c.r)
                }).collect();
                for (c, q) in r.correlations.iter_mut().zip(questions) {
                    let yes = judge::confirm(|p: String| model_call::ask("eeg", "channel_relation", p, 20), &q, true).await;
                    c.judgement = Some(judge::verdict_record("eeg:channel_relation", "|r| of per-window power >= threshold (legacy rule 0.5)", &q, yes));
                }
            }
            ("SignalWindows", EEGResult::SignalWindows(r))
        }

        EEGAction::Measure { eeg_data, items, bands, segment_seconds } => {
            // 2026-11-25: an EEGLAB .set file path is read NATIVELY, span by span (only each item's samples are read from the .fdt — bounded memory, every item measured)
            let result = if let EEGData::FilePath(p) = &eeg_data { let low = p.to_lowercase(); if low.ends_with(".set") { measure_eeglab(p, &items, &bands, segment_seconds)? } else if low.ends_with(".edf") || low.ends_with(".bdf") { measure_edf(p, &items, &bands, segment_seconds)? } else if low.ends_with(".vhdr") { measure_brainvision(p, &items, &bands, segment_seconds)? } else if low.ends_with(".gdf") { measure_gdf(p, &items, &bands, segment_seconds)? } else { measure_spans(&eeg_data, &items, &bands, segment_seconds)? } } else { measure_spans(&eeg_data, &items, &bands, segment_seconds)? };
            ("Measure", EEGResult::Measured(result))
        }

        EEGAction::ComputeConnectivity {
            eeg_data,
            method,
            frequency_band,
        } => {
            let result = compute_connectivity(&eeg_data, method, frequency_band).await?;
            ("ComputeConnectivity", EEGResult::Connectivity(result))
        }

        EEGAction::StageSleep {
            eeg_data,
            epoch_length,
        } => {
            let result = stage_sleep(&eeg_data, epoch_length).await?;
            ("StageSleep", EEGResult::Sleep(result))
        }

        // 2026-12-11 (register: an echo). The arm counted the events and returned an empty Epoch shell per one —
        // `data: HashMap::new()`, nothing rejected, the recording never read. Now every epoch is cut from the recording's
        // own samples (the raw channels, or a .edf/.bdf/.gdf/.vhdr/.set path read natively whole): per event the window is
        // [onset − pre, onset + post] at the recording's own sample rate (bounds rounded to the nearest sample, the
        // event's own sample included, the last index inclusive), the samples of every selected channel are copied, the
        // stated baseline mean is subtracted per channel, the stated peak-to-peak threshold is applied with the measured
        // value, and a window outside the recording is rejected — or kept clipped when allow_partial says so — each
        // rejection with the event index, the window, the recording length and the measured value. Non-finite samples are
        // counted and named. A recording that cannot be read is an error naming what is needed — never a success with
        // shells.
        EEGAction::ExtractEpochs {
            eeg_data,
            events,
            pre_event,
            post_event,
            baseline,
            channels,
            amplitude_threshold,
            allow_partial,
        } => {
            let result = extract_epochs(
                &eeg_data,
                &events,
                pre_event,
                post_event,
                baseline,
                channels.as_deref(),
                amplitude_threshold,
                allow_partial,
            )
            .await?;
            ("ExtractEpochs", EEGResult::Epochs(result))
        }

        EEGAction::ComputeERP {
            eeg_data,
            events,
            baseline,
        } => {
            let result = compute_erp(&eeg_data, &events, baseline).await?;
            ("ComputeERP", EEGResult::ERP(result))
        }

        EEGAction::CreateGraph {
            analysis,
            project_id,
            graph_name,
        } => {
            let mut graph = create_graph(analysis, project_id, graph_name).await?;
            if let Err(e) = persist_eeg_graph(&mut graph).await {
                eprintln!("eeg CreateGraph: ZSEI persistence failed: {e}");
            }
            ("CreateGraph", EEGResult::Graph(graph))
        }

        EEGAction::UpdateGraph { graph_id, updates } => {
            let graph = update_graph(graph_id, updates).await?;
            ("UpdateGraph", EEGResult::Graph(graph))
        }

        EEGAction::QueryGraph { graph_id, query } => {
            let result = query_graph(graph_id, query).await?;
            ("QueryGraph", EEGResult::Query(result))
        }

        EEGAction::GetGraph { graph_id } => {
            let graph = get_graph(graph_id).await?;
            ("GetGraph", EEGResult::Graph(graph))
        }

        EEGAction::LinkToModality {
            eeg_graph_id,
            target_graph_id,
            target_modality,
            relationship,
        } => {
            let link =
                link_to_modality(eeg_graph_id, target_graph_id, &target_modality, relationship)
                    .await?;
            ("LinkToModality", EEGResult::Link(link))
        }

        EEGAction::TriggerSemanticHook {
            graph_id,
            hook_type,
            options,
        } => {
            let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
            ("TriggerSemanticHook", EEGResult::Hook(result))
        }
    };

    let output = EEGModalityOutput {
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

/// HONESTY (doctrine audit 2026-11-04, R-FAB): the five analysis functions below used to RETURN SYNTHETIC DATA — hard-coded channel lists, random band
/// powers (`rand_float()` = clock nanoseconds), a modulo-pattern sleep hypnogram over 600 invented epochs, literal network metrics — while ignoring
/// the recording they were handed (the unit test "analysed" a file that does not exist and passed). Fabricated analysis is worse than none, so
/// they now FAIL with this message until a real implementation exists (real EEG signal work lives in tools/cerebrix-mcp / tools/connectome-mcp).
const EEG_ANALYSIS_NOT_IMPLEMENTED: &str = "EEG analysis is not implemented in this pipeline: no analysis was performed on the recording (the previous output was synthetic placeholder data and has been removed); use the cerebrix / connectome MCP providers for real EEG signal analysis";

/// E10 §A 51 (2026-12-01): a file annotation is a FACT kept as `Custom(text)`; "what event type is this annotation?" is a judgement. Per
/// DISTINCT text: one PROPOSAL call names a type from the EventType list (or "none"), then a strength-N yes/no CONFIRMS it ("does the
/// annotation 'X' denote Y?"). Confirmed → the events with that text get the type; otherwise they stay Custom(text) (never guessed). Every
/// proposal + verdict is recorded in the analysis metadata (`event_type_judgements`).
async fn judge_annotation_event_types(analysis: &mut EEGAnalysisResult) {
    const TYPES: &[&str] = &["Spike", "SharpWave", "SpikeWave", "PolySpike", "Seizure", "SleepSpindle", "KComplex", "SlowWave", "REM", "EyeBlink",
        "EyeMovement", "Muscle", "Movement", "Electrode", "AlphaBlock", "MuRhythm", "Lambda", "POSTS", "Stimulation", "Response"];
    let mut texts: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for e in &analysis.events { if let EventType::Custom(t) = &e.event_type { if !t.trim().is_empty() { texts.insert(t.clone()); } } }
    let mut mapped: std::collections::HashMap<String, EventType> = std::collections::HashMap::new();
    let mut records: Vec<serde_json::Value> = Vec::new();
    for t in texts {
        let proposal_prompt = format!(
            "An EEG recording file carries the annotation text \"{t}\". Which ONE of these event types does it denote: {}? Answer with exactly one \
             type name from the list, or the word none if no type fits.", TYPES.join(", "));
        let proposed = match model_call::ask("eeg", "annotation_event_type_proposal", proposal_prompt, 20).await {
            Ok(r) => r.trim().trim_matches(|c: char| c == '"' || c == '.' || c.is_whitespace()).to_string(),
            Err(e) => { records.push(serde_json::json!({"annotation": t, "proposal_error": e})); continue; }
        };
        let Some(name) = TYPES.iter().find(|n| n.eq_ignore_ascii_case(&proposed)).map(|n| n.to_string()) else {
            records.push(serde_json::json!({"annotation": t, "proposed": proposed, "result": "no type proposed (kept Custom)"}));
            continue;
        };
        let q = format!("An EEG recording file carries the annotation text \"{t}\". Does this annotation denote the EEG event type {name}?");
        let yes = judge::confirm(|p: String| model_call::ask("eeg", "annotation_event_type", p, 20), &q, true).await;
        let mut rec = judge::verdict_record("eeg:annotation_event_type", "proposal call (one model call names a candidate type)", &q, yes);
        rec["annotation"] = serde_json::json!(t);
        rec["proposed"] = serde_json::json!(name);
        records.push(rec);
        if yes {
            if let Ok(et) = serde_json::from_value::<EventType>(serde_json::json!(name)) { mapped.insert(t.clone(), et); }
        }
    }
    for e in analysis.events.iter_mut() {
        if let EventType::Custom(t) = &e.event_type { if let Some(et) = mapped.get(t) { e.event_type = et.clone(); } }
    }
    analysis.metadata.insert("event_type_judgements".to_string(), serde_json::json!(records));
}

async fn analyze_eeg(
    _eeg_data: &EEGData,
    depth: AnalysisDepth,
    detect_events_flag: bool,
    extract_bands_flag: bool,
    detect_artifacts_flag: bool,
) -> Result<EEGAnalysisResult, String> {
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): EDF / EDF+ / BDF are READ NATIVELY (edf.rs): every signal (its own rate, unit, transducer, prefilter), every
    // EDF+ annotation as an event, and whole-recording Welch band powers measured per sampling-rate group (signals at different rates are never resampled or dropped).
    if let EEGData::FilePath(p) = _eeg_data {
        let low = p.to_lowercase();
        if low.ends_with(".edf") || low.ends_with(".bdf") {
            let _ = (depth, detect_events_flag, extract_bands_flag, detect_artifacts_flag);
            let e = edf::open(p)?; let dur = e.duration_s();   // streaming reader: header only here
            let data_sigs: Vec<&edf::SignalInfo> = e.signals.iter().filter(|s| !s.is_annotation).collect();
            let channels: Vec<ChannelInfo> = data_sigs.iter().map(|s| ChannelInfo { name: s.label.clone(), channel_type: ChannelType::EEG, location: None, reference: None, sample_rate: Some(s.fs as f32), unit: s.unit.clone() }).collect();
            let events: Vec<EEGEvent> = e.annotations()?.iter().enumerate().map(|(i, (on, du, text))| EEGEvent { event_id: format!("ann_{}", i + 1), event_type: EventType::Custom(text.clone()), start_time: *on as f32, end_time: (*on + du.unwrap_or(0.0)) as f32, channels: vec![], amplitude: None, frequency: None, properties: HashMap::from([("source".to_string(), Value::from("EDF+ annotation"))]) }).collect();
            let band_powers = edf_whole_band_powers(&e, &FrequencyBand::standard_bands())?;
            let rates: std::collections::BTreeSet<String> = data_sigs.iter().map(|s| format!("{}", s.fs)).collect();
            let mut metadata = HashMap::new();
            metadata.insert("engine".to_string(), Value::from(format!("native {} reader{}", if e.bdf { "BDF" } else { "EDF" }, e.plus.as_deref().map(|x| format!(" ({x})")).unwrap_or_default())));
            metadata.insert("start".to_string(), Value::from(e.start.clone()));
            if let Some(equipment) = edf::recording_equipment(&e.recording_field) { metadata.insert("recording_equipment".to_string(), Value::from(equipment)); } metadata.insert("sampling_rates_hz".to_string(), serde_json::json!(rates)); metadata.insert("reader_notes".to_string(), serde_json::json!(e.notes));
            return Ok(EEGAnalysisResult { recording_id: std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), duration_seconds: dur as f32,
                sample_rate: data_sigs.first().map(|s| s.fs as f32).unwrap_or(f32::NAN), num_samples: data_sigs.first().map(|s| (s.spr * e.records) as u64).unwrap_or(0),
                channels, events, band_powers, connectivity: None, artifacts: vec![], sleep_stages: None,
                metadata });
        }
    }
    // 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): GDF 2.x READ NATIVELY (gdf.rs): every signal (own rate, unit, transducer, prefilter), the event
    // table as events, whole-recording Welch band powers per sampling-rate group in 60 s chunks (record-span reads; nothing resampled or dropped).
    if let EEGData::FilePath(p) = _eeg_data {
        if p.to_lowercase().ends_with(".gdf") {
            let _ = (depth, detect_events_flag, extract_bands_flag, detect_artifacts_flag);
            let g = gdf::open(p)?; let dur = g.duration_s();
            let mut spans = Vec::new(); let mut t = 0.0f64;
            while t < dur { let t1 = (t + 60.0).min(dur); spans.extend(gdf_span_measures(&g, "chunk", t, t1, &FrequencyBand::standard_bands(), None)?); t = t1; }
            let band_powers = aggregate_chunks(spans, dur);
            let channels: Vec<ChannelInfo> = g.signals.iter().map(|s| ChannelInfo { name: s.label.clone(), channel_type: ChannelType::EEG, location: None, reference: None, sample_rate: Some(s.fs as f32), unit: s.unit.clone() }).collect();
            let events: Vec<EEGEvent> = g.events.iter().enumerate().map(|(i, (t0, typ, ch, du))| EEGEvent { event_id: format!("gdf_{}", i + 1), event_type: EventType::Custom(format!("GDF event 0x{typ:04x}")),
                start_time: *t0 as f32, end_time: (*t0 + du.unwrap_or(0.0)) as f32, channels: ch.filter(|c| *c > 0).and_then(|c| g.signals.get(c as usize - 1)).map(|s| vec![s.label.clone()]).unwrap_or_default(),
                amplitude: None, frequency: None, properties: HashMap::from([("source".to_string(), Value::from("GDF event table")), ("type_code".to_string(), Value::from(*typ))]) }).collect();
            let rates: std::collections::BTreeSet<String> = g.signals.iter().map(|s| format!("{}", s.fs)).collect();
            let mut metadata = HashMap::new();
            metadata.insert("engine".to_string(), Value::from(format!("native {} reader", g.version)));
            metadata.insert("sampling_rates_hz".to_string(), serde_json::json!(rates)); metadata.insert("reader_notes".to_string(), serde_json::json!(g.notes));
            return Ok(EEGAnalysisResult { recording_id: std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), duration_seconds: dur as f32,
                sample_rate: g.signals.first().map(|s| s.fs as f32).unwrap_or(f32::NAN), num_samples: g.signals.first().map(|s| s.spr as u64 * g.records).unwrap_or(0),
                channels, events, band_powers, connectivity: None, artifacts: vec![], sleep_stages: None,
                metadata });
        }
    }
    // 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): BrainVision (.vhdr + .vmrk + .eeg) READ NATIVELY (brainvision.rs): every channel (name, reference,
    // resolution, unit), every marker as an event, whole-recording Welch band powers in 60 s chunks read span by span (constant memory, every sample used).
    if let EEGData::FilePath(p) = _eeg_data {
        if p.to_lowercase().ends_with(".vhdr") {
            let _ = (depth, detect_events_flag, extract_bands_flag, detect_artifacts_flag);
            let bv = brainvision::open(p)?; let dur = bv.duration_s();
            let mut items = Vec::new(); let mut t = 0.0; while t < dur { let t1 = (t + 60.0).min(dur); items.push(MeasureSpan { id: format!("chunk@{t}"), start_s: t, end_s: t1 }); t = t1; }
            let m = measure_brainvision(p, &items, &FrequencyBand::standard_bands(), None)?;
            let band_powers = aggregate_chunks(m.spans, dur);
            let channels: Vec<ChannelInfo> = bv.channels.iter().map(|c| ChannelInfo { name: c.name.clone(), channel_type: ChannelType::EEG, location: None, reference: if c.reference.is_empty() { None } else { Some(c.reference.clone()) }, sample_rate: Some(bv.fs as f32), unit: c.unit.clone() }).collect();
            let events: Vec<EEGEvent> = bv.markers.iter().enumerate().map(|(i, mk)| { let t0 = (mk.position.saturating_sub(1)) as f64 / bv.fs; EEGEvent { event_id: format!("mk_{}", i + 1),
                event_type: EventType::Custom(format!("{}:{}", mk.kind, mk.description)), start_time: t0 as f32, end_time: (t0 + mk.size as f64 / bv.fs) as f32,
                channels: if mk.channel == 0 { vec![] } else { bv.channels.get(mk.channel as usize - 1).map(|c| vec![c.name.clone()]).unwrap_or_default() }, amplitude: None, frequency: None,
                properties: {
                    let mut pr = HashMap::from([("source".to_string(), Value::from("BrainVision marker")), ("date".to_string(), mk.date.clone().map(Value::from).unwrap_or(Value::Null))]);
                    // 2026-11-30: a marker naming a channel the header does not list keeps its raw index and says so (it was silently channel-less)
                    if mk.channel != 0 && bv.channels.get(mk.channel as usize - 1).is_none() {
                        pr.insert("channel_index".to_string(), Value::from(mk.channel));
                        pr.insert("channel_unresolved".to_string(), Value::from(format!("marker channel {} is not among the {} header channels", mk.channel, bv.channels.len())));
                    }
                    pr
                } } }).collect();
            let mut metadata = HashMap::new();
            metadata.insert("engine".to_string(), Value::from(format!("native BrainVision reader ({}, {})", bv.fmt, if bv.multiplexed { "MULTIPLEXED" } else { "VECTORIZED" })));
            metadata.insert("reader_notes".to_string(), serde_json::json!(bv.notes));
            return Ok(EEGAnalysisResult { recording_id: std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), duration_seconds: dur as f32,
                sample_rate: bv.fs as f32, num_samples: bv.n_samples, channels, events, band_powers, connectivity: None, artifacts: vec![], sleep_stages: None,
                metadata });
        }
    }
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): WORKSPACE LINK PATH — an EEGLAB .set (+ .fdt) is READ NATIVELY (read_eeglab, the reader Measure already uses): every
    // channel, every event marker (its EEGLAB type kept as Custom), duration / rate / samples, and Welch band powers of the WHOLE recording per channel (measure_eeglab
    // over one span, standard bands). Quality scores are absent (NaN) — nothing judges the recording here. Other formats (EDF/BDF/…) keep the honest refusal below.
    if let EEGData::FilePath(p) = _eeg_data {
        if p.to_lowercase().ends_with(".set") {
            let _ = (depth, detect_events_flag, extract_bands_flag, detect_artifacts_flag);
            let r = read_eeglab(p)?; let dur = r.pnts as f64 / r.srate;
            // 2026-11-26 (capless handled properly): 60 s chunks, each read alone from the .fdt (constant memory), aggregated segment-weighted
            let mut items = Vec::new(); let mut t = 0.0; while t < dur { let t1 = (t + 60.0).min(dur); items.push(MeasureSpan { id: format!("chunk@{t}"), start_s: t, end_s: t1 }); t = t1; }
            let m = measure_eeglab(p, &items, &FrequencyBand::standard_bands(), None)?;
            let band_powers = aggregate_chunks(m.spans, dur);
            let channels: Vec<ChannelInfo> = r.labels.iter().map(|l| ChannelInfo { name: l.clone(), channel_type: ChannelType::EEG, location: None, reference: None, sample_rate: None, unit: "uV".into() }).collect();
            let events: Vec<EEGEvent> = r.events.iter().enumerate().map(|(i, (ty, lat))| { let t = ((lat - 1.0) / r.srate) as f32; EEGEvent { event_id: format!("evt_{}", i + 1), event_type: EventType::Custom(ty.clone()), start_time: t, end_time: t, channels: vec![], amplitude: None, frequency: None, properties: HashMap::from([("latency_samples".to_string(), Value::from(*lat)), ("source".to_string(), Value::from("EEGLAB event marker"))]) } }).collect();
            let mut metadata = HashMap::new(); metadata.insert("engine".to_string(), Value::from("native EEGLAB reader (shared/matfile.rs + .fdt); Welch band powers over the whole recording"));
            return Ok(EEGAnalysisResult { recording_id: std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), duration_seconds: dur as f32, sample_rate: r.srate as f32, num_samples: r.pnts as u64,
                channels, events, band_powers, connectivity: None, artifacts: vec![], sleep_stages: None,
                metadata });
        }
    }
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    // In production, use MNE-Python or similar for actual analysis

    let channels = vec![
        ChannelInfo {
            name: "Fp1".to_string(),
            channel_type: ChannelType::EEG,
            location: Some(Position3D { x: -0.03, y: 0.09, z: 0.04 }),
            reference: Some("A1".to_string()),
            sample_rate: None,
            unit: "μV".to_string(),
        },
        ChannelInfo {
            name: "Fp2".to_string(),
            channel_type: ChannelType::EEG,
            location: Some(Position3D { x: 0.03, y: 0.09, z: 0.04 }),
            reference: Some("A2".to_string()),
            sample_rate: None,
            unit: "μV".to_string(),
        },
        ChannelInfo {
            name: "Cz".to_string(),
            channel_type: ChannelType::EEG,
            location: Some(Position3D { x: 0.0, y: 0.0, z: 0.1 }),
            reference: Some("Avg".to_string()),
            sample_rate: None,
            unit: "μV".to_string(),
        },
    ];

    let mut events = Vec::new();
    let mut band_powers = Vec::new();
    let mut artifacts = Vec::new();

    if detect_events_flag {
        events.push(EEGEvent {
            event_id: "evt_1".to_string(),
            event_type: EventType::AlphaBlock,
            start_time: 10.5,
            end_time: 12.0,
            channels: vec!["O1".to_string(), "O2".to_string()],
            amplitude: Some(45.0),
            frequency: Some(10.0),
            properties: HashMap::new(),
        });

        events.push(EEGEvent {
            event_id: "evt_2".to_string(),
            event_type: EventType::SleepSpindle,
            start_time: 120.0,
            end_time: 121.5,
            channels: vec!["Cz".to_string(), "C3".to_string(), "C4".to_string()],
            amplitude: Some(30.0),
            frequency: Some(12.0),
            properties: HashMap::new(),
        });
    }

    if extract_bands_flag {
        for band in FrequencyBand::standard_bands() {
            for channel in &channels {
                band_powers.push(BandPower {
                    band: band.clone(),
                    channel: channel.name.clone(),
                    absolute_power: 10.0 + rand_float() * 20.0,
                    relative_power: 15.0 + rand_float() * 10.0,
                    psd: None,
                    time_window: None,
                });
            }
        }
    }

    if detect_artifacts_flag {
        artifacts.push(Artifact {
            artifact_type: ArtifactType::EyeBlink,
            start_time: 5.2,
            end_time: 5.5,
            channels: vec!["Fp1".to_string(), "Fp2".to_string()],
            severity: 0.8,
            corrected: false,
        });
    }

    // 2026-11-30: the depth → "quality score" table (0.70 / 0.85 / 0.92 / 0.95: invented, no measurement) is removed with the quality fields
    let _ = depth;

    Ok(EEGAnalysisResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        duration_seconds: 300.0,
        sample_rate: 256.0,
        num_samples: 76800,
        channels,
        events,
        band_powers,
        connectivity: None,
        artifacts,
        sleep_stages: None,
        metadata: HashMap::new(),
    })
}

#[allow(dead_code)]
/// DO NOT USE (doctrine audit R-FAB): clock-nanosecond noise is not data. Kept only so the unreachable legacy bodies still type-check until they are deleted.
fn rand_float() -> f32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos();
    (nanos % 1000) as f32 / 1000.0
}

async fn detect_events(
    _eeg_data: &EEGData,
    event_types: &[EventType],
    _threshold: f32,
) -> Result<EventDetectionResult, String> {
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    let events: Vec<EEGEvent> = event_types
        .iter()
        .enumerate()
        .map(|(i, et)| EEGEvent {
            event_id: format!("evt_{}", i + 1),
            event_type: et.clone(),
            start_time: (i as f32 + 1.0) * 10.0,
            end_time: (i as f32 + 1.0) * 10.0 + 1.0,
            channels: vec!["Cz".to_string()],
            amplitude: Some(50.0),
            frequency: Some(10.0),
            properties: HashMap::new(),
        })
        .collect();

    let mut events_by_type = HashMap::new();
    for event in &events {
        let type_name = format!("{:?}", event.event_type);
        *events_by_type.entry(type_name).or_insert(0) += 1;
    }

    Ok(EventDetectionResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        total_events: events.len(),
        events,
        events_by_type,
        detection_params: HashMap::new(),
    })
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureSpan { pub id: String, pub start_s: f64, pub end_s: f64 }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SpanMeasure { pub id: String, pub status: String, pub band_powers: Vec<BandPower>, pub n_segments: usize }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureResult { pub sample_rate: f32, pub spans: Vec<SpanMeasure>, pub note: String }

/// In-place radix-2 complex FFT (re, im), length a power of two.
fn fft_inplace(re: &mut [f64], im: &mut [f64]) {
    let n = re.len(); let mut j = 0usize;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j ^= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64; let (wr, wi) = (ang.cos(), ang.sin());
        let mut i = 0;
        while i < n {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in 0..len / 2 {
                let (a, b) = (i + k, i + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti;
                let nr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = nr;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// J11: Welch band power per span per channel. PSD in µV²/Hz (one-sided); band power = ∫ PSD over [low, high) by the rectangle rule; relative = band / total power 0.5–45 Hz (percent).
fn measure_spans(eeg: &EEGData, items: &[MeasureSpan], bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<MeasureResult, String> {
    let (channels, fs) = match eeg {
        EEGData::Raw { channels, sample_rate, .. } => (channels, *sample_rate as f64),
        _ => return Err("Measure needs raw channel data (EEGData::Raw); a file path or URL must be decoded by the tool that owns the format first — nothing is guessed here".to_string()),
    };
    if fs <= 0.0 || channels.is_empty() { return Err("Measure needs a positive sample_rate and at least one channel".to_string()); }
    let bands: Vec<FrequencyBand> = if bands.is_empty() { FrequencyBand::standard_bands() } else { bands.to_vec() };
    let seg_len = { let want = (segment_seconds.unwrap_or(1.0) as f64 * fs).round().max(8.0) as usize; want.next_power_of_two() / if want.is_power_of_two() { 1 } else { 2 } }.max(8);
    let hann: Vec<f64> = (0..seg_len).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (seg_len as f64 - 1.0)).cos()).collect();
    let wpow: f64 = hann.iter().map(|w| w * w).sum();
    let df = fs / seg_len as f64; let mut spans = Vec::with_capacity(items.len());
    for it in items {
        let a = (it.start_s * fs).floor().max(0.0) as usize; let b = (it.end_s * fs).floor() as usize;
        let mut powers: Vec<BandPower> = Vec::new(); let mut nseg_used = 0usize; let mut status = "ok".to_string();
        for ch in channels {
            let end = b.min(ch.data.len());
            if end <= a || end - a < seg_len * 3 / 2 { status = "too_short".to_string(); continue; }
            let x = &ch.data[a..end]; let hop = seg_len / 2; let mut psd = vec![0.0f64; seg_len / 2 + 1]; let mut nseg = 0usize; let mut pos = 0usize;
            while pos + seg_len <= x.len() {
                let mean = x[pos..pos + seg_len].iter().sum::<f64>() / seg_len as f64;
                let mut re: Vec<f64> = (0..seg_len).map(|i| (x[pos + i] - mean) * hann[i]).collect(); let mut im = vec![0.0f64; seg_len];
                fft_inplace(&mut re, &mut im);
                for k in 0..=seg_len / 2 { let p = (re[k] * re[k] + im[k] * im[k]) / (fs * wpow); psd[k] += if k == 0 || k == seg_len / 2 { p } else { 2.0 * p }; }
                nseg += 1; pos += hop;
            }
            if nseg == 0 { status = "too_short".to_string(); continue; }
            for v in psd.iter_mut() { *v /= nseg as f64; }
            nseg_used = nseg_used.max(nseg);
            let integ = |lo: f64, hi: f64| -> f64 { (0..psd.len()).filter(|k| { let f = *k as f64 * df; f >= lo && f < hi }).map(|k| psd[k] * df).sum() };
            // the total spans every band measured (was a fixed 0.5–45 Hz while gamma runs to 100 Hz: relative powers added to 123 %)
            let lowest = bands.iter().map(|b| b.low_freq as f64).fold(f64::INFINITY, f64::min);
            let highest = bands.iter().map(|b| b.high_freq as f64).fold(0.0, f64::max);
            let total = integ(lowest, highest);
            for band in &bands {
                let ab = integ(band.low_freq as f64, band.high_freq as f64);
                powers.push(BandPower { band: band.clone(), channel: ch.name.clone(), absolute_power: ab as f32, relative_power: if total > 0.0 { (100.0 * ab / total) as f32 } else { 0.0 }, psd: None, time_window: Some(TimeWindow { start: it.start_s as f32, end: it.end_s as f32 }) });
            }
        }
        spans.push(SpanMeasure { id: it.id.clone(), status, band_powers: powers, n_segments: nseg_used });
    }
    Ok(MeasureResult { sample_rate: fs as f32, spans, note: format!("Welch, Hann, 50% overlap, segment {} samples ({:.3} s); power = integral of the one-sided PSD (units² per Hz × Hz); relative = percent of 0.5–45 Hz total", seg_len, seg_len as f64 / fs) })
}

async fn extract_bands(
    _eeg_data: &EEGData,
    bands: &[FrequencyBand],
    _window_seconds: f32,
    _overlap: f32,
) -> Result<BandExtractionResult, String> {
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    let bands_to_use = if bands.is_empty() {
        FrequencyBand::standard_bands()
    } else {
        bands.to_vec()
    };

    // Plain loops (pre-existing fix): iterator adapters borrowed locals and
    // never compiled — same never-compiled class as the other pre-revival
    // errors in this batch.
    let mut band_powers: Vec<BandPower> = Vec::new();
    for band in &bands_to_use {
        for ch in ["Fp1", "Fp2", "Cz"] {
            band_powers.push(BandPower {
                band: band.clone(),
                channel: ch.to_string(),
                absolute_power: 15.0 + rand_float() * 20.0,
                relative_power: 20.0 + rand_float() * 10.0,
                psd: None,
                time_window: None,
            });
        }
    }

    Ok(BandExtractionResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        band_powers,
        time_series: None,
        topography: None,
    })
}

async fn compute_connectivity(
    _eeg_data: &EEGData,
    method: ConnectivityMethod,
    frequency_band: Option<FrequencyBand>,
) -> Result<ConnectivityResult, String> {
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    let channels = vec!["Fp1".to_string(), "Fp2".to_string(), "Cz".to_string()];
    let n = channels.len();

    // Generate symmetric connectivity matrix
    let mut matrix = vec![vec![0.0f32; n]; n];
    for i in 0..n {
        for j in 0..n {
            if i == j {
                matrix[i][j] = 1.0;
            } else {
                let val = 0.3 + rand_float() * 0.4;
                matrix[i][j] = val;
                matrix[j][i] = val;
            }
        }
    }

    let significant_connections: Vec<Connection> = vec![
        Connection {
            channel1: "Fp1".to_string(),
            channel2: "Fp2".to_string(),
            strength: matrix[0][1],
            direction: Some(ConnectionDirection::Bidirectional),
        },
        Connection {
            channel1: "Fp1".to_string(),
            channel2: "Cz".to_string(),
            strength: matrix[0][2],
            direction: Some(ConnectionDirection::Bidirectional),
        },
    ];

    Ok(ConnectivityResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        connectivity: ConnectivityMatrix {
            method,
            channels,
            matrix,
            frequency_band,
            threshold: Some(0.5),
        },
        significant_connections,
        network_metrics: Some(NetworkMetrics {
            density: 0.67,
            clustering_coefficient: 0.72,
            path_length: 1.5,
            modularity: 0.35,
            hub_channels: vec!["Cz".to_string()],
        }),
    })
}

async fn stage_sleep(
    _eeg_data: &EEGData,
    epoch_length: f32,
) -> Result<SleepStagingResult, String> {
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    let epoch_len = if epoch_length <= 0.0 { 30.0 } else { epoch_length };
    let total_epochs = 600; // 5 hours

    let stages: Vec<SleepStage> = (0..total_epochs)
        .map(|i| {
            let stage = match i % 20 {
                0..=2 => SleepStageType::Wake,
                3..=5 => SleepStageType::N1,
                6..=12 => SleepStageType::N2,
                13..=16 => SleepStageType::N3,
                _ => SleepStageType::REM,
            };
            SleepStage {
                start_time: i as f32 * epoch_len,
                end_time: (i + 1) as f32 * epoch_len,
                stage,
            }
        })
        .collect();

    let hypnogram: Vec<(f32, SleepStageType)> = stages
        .iter()
        .map(|s| (s.start_time, s.stage.clone()))
        .collect();

    Ok(SleepStagingResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        stages,
        hypnogram,
        sleep_metrics: SleepMetrics {
            total_sleep_time: 280.0,
            sleep_efficiency: 85.0,
            sleep_onset_latency: 15.0,
            rem_latency: Some(90.0),
            waso: 30.0,
            stage_durations: {
                let mut m = HashMap::new();
                m.insert("N1".to_string(), 20.0);
                m.insert("N2".to_string(), 140.0);
                m.insert("N3".to_string(), 60.0);
                m.insert("REM".to_string(), 60.0);
                m
            },
            awakenings: 5,
        },
    })
}

/// 2026-12-11 (ExtractEpochs): one sampling-rate group of the recording, WHOLE (sample index 0 = the recording's first
/// sample), so the sample indices of a cut are exact. Raw channels are used as carried; the native readers the Measure
/// action already uses supply file recordings (.edf/.bdf/.gdf/.vhdr/.set).
struct EpochRecording {
    sample_rate: f64,
    channels: Vec<ChannelData>,
}

/// 2026-12-11 (ExtractEpochs): the recording the epochs are cut from. A URL or an unknown format is an ERROR naming what
/// is needed — the action cannot cut without samples, and nothing is decoded by guessing. Returns the rate groups (a
/// multi-rate file is grouped per rate, nothing resampled or dropped) and a source description for the result's basis.
fn load_epoch_recordings(eeg: &EEGData) -> Result<(Vec<EpochRecording>, String), String> {
    match eeg {
        EEGData::Raw { channels, sample_rate, .. } => {
            if !sample_rate.is_finite() || *sample_rate <= 0.0 {
                return Err(format!("ExtractEpochs needs a positive sample_rate to place a window in samples; the raw recording states {sample_rate}"));
            }
            if channels.is_empty() {
                return Err("ExtractEpochs needs at least one channel of samples to cut from; the raw recording carries none".to_string());
            }
            Ok((vec![EpochRecording { sample_rate: *sample_rate as f64, channels: channels.clone() }], "the raw channels the input carried (EEGData::Raw)".to_string()))
        }
        EEGData::Url(_) => Err("ExtractEpochs needs the recording's samples: a URL is not fetched here — decode it to raw channels (EEGData::Raw) or a readable file path first".to_string()),
        EEGData::FilePath(p) => {
            let low = p.to_lowercase();
            if low.ends_with(".edf") || low.ends_with(".bdf") {
                let e = edf::open(p)?;
                let raw = e.read_records(0, e.records)?; // whole recording; record 0 starts at sample 0 of every signal
                let mut groups: std::collections::BTreeMap<u64, EpochRecording> = std::collections::BTreeMap::new();
                let mut skipped: Vec<String> = Vec::new();
                for (s, data) in e.signals.iter().zip(raw) {
                    if s.is_annotation { skipped.push(format!("{} (EDF+ annotation signal, not data)", s.label)); continue; }
                    if !(s.fs > 0.0) { skipped.push(format!("{} (sample rate {} — no sample can be placed in time)", s.label, s.fs)); continue; }
                    let g = groups.entry(s.fs.to_bits()).or_insert(EpochRecording { sample_rate: s.fs, channels: Vec::new() });
                    g.channels.push(ChannelData { name: s.label.clone(), data, unit: s.unit.clone() });
                }
                let recordings: Vec<EpochRecording> = groups.into_values().collect();
                if recordings.is_empty() { return Err(format!("{p}: no data signal with a positive sample rate — nothing to cut epochs from")); }
                let skipped_note = if skipped.is_empty() { "none".to_string() } else { skipped.join("; ") };
                return Ok((recordings, format!("{p} read natively (edf.rs), whole recording, {} record(s); signals not cut: {skipped_note}", e.records)));
            }
            if low.ends_with(".gdf") {
                let g = gdf::open(p)?;
                let raw = g.read_span(0.0, g.duration_s())?; // t0 = 0 → whole records from record 0 → sample 0 of every signal
                let mut groups: std::collections::BTreeMap<u64, EpochRecording> = std::collections::BTreeMap::new();
                let mut skipped: Vec<String> = Vec::new();
                for (s, data) in g.signals.iter().zip(raw) {
                    if !(s.fs > 0.0) { skipped.push(format!("{} (sample rate {} — no sample can be placed in time)", s.label, s.fs)); continue; }
                    let gr = groups.entry(s.fs.to_bits()).or_insert(EpochRecording { sample_rate: s.fs, channels: Vec::new() });
                    gr.channels.push(ChannelData { name: s.label.clone(), data, unit: s.unit.clone() });
                }
                let recordings: Vec<EpochRecording> = groups.into_values().collect();
                if recordings.is_empty() { return Err(format!("{p}: no signal with a positive sample rate — nothing to cut epochs from")); }
                let skipped_note = if skipped.is_empty() { "none".to_string() } else { skipped.join("; ") };
                return Ok((recordings, format!("{p} read natively (gdf.rs), whole recording, {} record(s) of {} s; signals not cut: {skipped_note}", g.records, g.record_s)));
            }
            if low.ends_with(".vhdr") {
                let bv = brainvision::open(p)?;
                if !(bv.fs > 0.0) { return Err(format!("{p}: the BrainVision header states sample rate {} — no sample can be placed in time", bv.fs)); }
                let raw = bv.read_span(0, bv.n_samples)?; // samples [0, n_samples) — base 0
                let channels = bv.channels.iter().zip(raw).map(|(c, d)| ChannelData { name: c.name.clone(), data: d, unit: c.unit.clone() }).collect::<Vec<_>>();
                if channels.is_empty() { return Err(format!("{p}: the BrainVision header lists no channel — nothing to cut epochs from")); }
                return Ok((vec![EpochRecording { sample_rate: bv.fs, channels }], format!("{p} read natively (brainvision.rs), whole recording, {} samples", bv.n_samples)));
            }
            if low.ends_with(".set") {
                let r = read_eeglab(p)?;
                if !(r.srate > 0.0) { return Err(format!("{p}: EEGLAB states srate {} — no sample can be placed in time", r.srate)); }
                let data = r.span(0, r.pnts)?; // samples [0, pnts) — base 0
                let channels = r.labels.iter().zip(data).map(|(n, d)| ChannelData { name: n.clone(), data: d, unit: "uV".into() }).collect::<Vec<_>>();
                if channels.is_empty() { return Err(format!("{p}: no channel label for the {} sample row(s) read — nothing to cut epochs from", r.pnts)); }
                return Ok((vec![EpochRecording { sample_rate: r.srate, channels }], format!("{p} read natively (matfile.rs + .fdt), whole recording, {} samples", r.pnts)));
            }
            Err(format!("ExtractEpochs needs raw channel data (EEGData::Raw) or a .edf/.bdf/.gdf/.vhdr/.set path this pipeline reads natively; {p} must be decoded by the reader that owns its format first — nothing is guessed here"))
        }
    }
}

/// 2026-12-11 (register: an echo — "the recording is never touched; empty epoch shells"). Supersedes the shell builder
/// (which computed a seconds window and returned `data: HashMap::new()` per event, rejecting nothing): every epoch is CUT
/// from the recording's own samples. The input's `events` list is the selection — every event in it is cut, none is
/// skipped and nothing is capped. Index arithmetic: onset = round(onset_s × fs); first = onset − round(pre × fs);
/// last = onset + round(post × fs), INCLUSIVE (so the event's own sample is in the window and the count is
/// round(pre·fs) + round(post·fs) + 1); .round() is half away from zero; signed arithmetic throughout (onset − pre may
/// fall before the first sample). A window wholly outside the recording (or a recording of no samples) is rejected; one
/// partly outside is rejected unless `allow_partial` keeps it clipped. The recording length a window is checked against
/// is the SHORTEST selected channel's length (a longer channel never makes a window valid for a shorter one).
#[allow(clippy::unused_async)]
async fn extract_epochs(
    eeg_data: &EEGData,
    events: &[TimeMarker],
    pre_event: f32,
    post_event: f32,
    baseline: Option<(f32, f32)>,
    channel_sel: Option<&[String]>,
    amplitude_threshold: Option<f64>,
    allow_partial: bool,
) -> Result<EpochExtractionResult, String> {
    // the caller's window; ≤ 0 keeps the legacy default (0.2 s before / 0.8 s after), stated in the result
    let pre = if pre_event <= 0.0 { 0.2 } else { pre_event };
    let post = if post_event <= 0.0 { 0.8 } else { post_event };
    if !pre.is_finite() || !post.is_finite() {
        return Err(format!("ExtractEpochs needs finite window times; stated pre_event {pre_event}, post_event {post_event}"));
    }
    if let Some((b0, b1)) = baseline {
        if !b0.is_finite() || !b1.is_finite() { return Err(format!("ExtractEpochs needs a finite baseline window; stated ({b0}, {b1}) s")); }
    }
    let (recordings, source) = load_epoch_recordings(eeg_data)?;

    // per rate group: the selected channels as (data-map key, channel index), and the recording length (shortest selected channel)
    let mut sels: Vec<Vec<(String, usize)>> = Vec::with_capacity(recordings.len());
    let mut lens: Vec<usize> = Vec::with_capacity(recordings.len());
    let mut not_found: Vec<String> = channel_sel.map(|c| c.to_vec()).unwrap_or_default();
    let mut duplicate_keys: Vec<String> = Vec::new();
    for rec in &recordings {
        let mut sel: Vec<(String, usize)> = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (idx, ch) in rec.channels.iter().enumerate() {
            let wanted = match channel_sel { None => true, Some(w) => w.iter().any(|name| name.as_str() == ch.name) };
            if !wanted { continue; }
            if channel_sel.is_some() { not_found.retain(|name| name.as_str() != ch.name); }
            let c = seen.entry(ch.name.clone()).or_insert(0);
            *c += 1;
            let key = if *c == 1 { ch.name.clone() } else { let k = format!("{}#{}", ch.name, c); duplicate_keys.push(k.clone()); k };
            sel.push((key, idx));
        }
        lens.push(sel.iter().map(|(_, i)| rec.channels[*i].data.len()).min().unwrap_or(0));
        sels.push(sel);
    }
    if let Some(w) = channel_sel {
        if sels.iter().all(|s| s.is_empty()) {
            let available: Vec<String> = recordings.iter().flat_map(|r| r.channels.iter().map(|c| c.name.clone())).collect();
            return Err(format!("none of the requested channels {w:?} is in the recording (available: {available:?})"));
        }
    }
    let mut units: HashMap<String, String> = HashMap::new();
    let mut channel_names: Vec<String> = Vec::new();
    for (gi, rec) in recordings.iter().enumerate() {
        for (key, idx) in &sels[gi] {
            units.entry(key.clone()).or_insert_with(|| rec.channels[*idx].unit.clone());
            if !channel_names.contains(key) { channel_names.push(key.clone()); }
        }
    }

    let mut epochs: Vec<Epoch> = Vec::new();
    let mut rejections: Vec<Value> = Vec::new();
    let mut nonfinite_total = 0usize;
    let mut without_baseline = 0usize;

    for (ei, event) in events.iter().enumerate() {
        for (gi, rec) in recordings.iter().enumerate() {
            let sel = &sels[gi];
            if sel.is_empty() { continue; } // this rate group holds none of the requested channels
            let fs = rec.sample_rate;
            let n = lens[gi];
            let epoch_index = epochs.len();
            let id = if recordings.len() > 1 { format!("epoch_{}@{}Hz", epoch_index + 1, fs) } else { format!("epoch_{}", epoch_index + 1) };

            if !event.time.is_finite() {
                // a non-finite onset places no window (a cast would silently land at sample 0)
                let reason = format!("event {ei} (\"{}\") onset {} s is not finite — no window can be placed at {} Hz", event.label, event.time, fs);
                rejections.push(serde_json::json!({"epoch_index": epoch_index, "event_index": ei, "event": event.label, "rule": "non-finite onset", "reason": reason}));
                if baseline.is_some() { without_baseline += 1; }
                epochs.push(Epoch {
                    epoch_id: id, event_label: event.label.clone(), event_time: event.time,
                    start_time: event.time, end_time: event.time, data: HashMap::new(),
                    rejected: true, rejection_reason: Some(reason), epoch_index, event_index: ei,
                    sample_rate: fs, event_onset_sample: 0, first_sample: 0, last_sample: 0,
                    duration_samples: 0, duration_s: 0.0, baseline_applied: None,
                    baseline_note: "no baseline applied — the onset is not finite".to_string(),
                    clipped: false, clip_note: None, nonfinite_samples: 0,
                });
                continue;
            }

            // the window at the recording's own rate (see the doc comment for the rounding and inclusion rules)
            let onset = (event.time as f64 * fs).round() as i64;
            let first = onset - (pre as f64 * fs).round() as i64;
            let last = onset + (post as f64 * fs).round() as i64; // inclusive
            let c0 = first.max(0);
            let c1 = (last + 1).min(n as i64).max(c0);
            let count = (c1 - c0) as usize;
            let wholly_outside = n == 0 || last < 0 || first >= n as i64;
            let clipped_raw = !wholly_outside && (c0 != first || c1 != last + 1);

            let mut rejected = false;
            let mut rejection_reason: Option<String> = None;
            if wholly_outside {
                rejected = true;
                let reason = format!(
                    "event {ei} (\"{}\") window [{first}, {last}] samples ({:.6}–{:.6} s) lies wholly outside the recording ({} samples, 0..{n}, {} channel(s) at {} Hz)",
                    event.label, first as f64 / fs, (last + 1) as f64 / fs, n, sel.len(), fs
                );
                rejections.push(serde_json::json!({
                    "epoch_index": epoch_index, "event_index": ei, "event": event.label,
                    "rule": "window wholly outside the recording", "requested_window_samples": [first, last],
                    "recording_samples": n, "sample_rate_hz": fs, "reason": reason
                }));
                rejection_reason = Some(reason);
            } else if clipped_raw && !allow_partial {
                rejected = true;
                let reason = format!(
                    "event {ei} (\"{}\") window [{first}, {last}] samples ({:.6}–{:.6} s) falls partly outside the recording ({} samples, 0..{n}, {} channel(s) at {} Hz); the in-range samples [{c0}, {}] are kept on the epoch but it is rejected (allow_partial is false)",
                    event.label, first as f64 / fs, (last + 1) as f64 / fs, n, sel.len(), fs, c1 - 1
                );
                rejections.push(serde_json::json!({
                    "epoch_index": epoch_index, "event_index": ei, "event": event.label,
                    "rule": "partial window rejected (allow_partial is false)", "requested_window_samples": [first, last],
                    "recording_samples": n, "sample_rate_hz": fs, "available_samples": [c0, c1 - 1], "reason": reason
                }));
                rejection_reason = Some(reason);
            }

            // the samples themselves, per selected channel (a wholly outside window holds none; a rejected partial keeps
            // its in-range samples so nothing measured is lost)
            let mut data: HashMap<String, Vec<f64>> = HashMap::with_capacity(sel.len());
            let mut nf_epoch = 0usize;
            let mut nonfinite_channels: Vec<String> = Vec::new();
            if !wholly_outside {
                for (key, idx) in sel {
                    let slice = &rec.channels[*idx].data[c0 as usize..c1 as usize];
                    let nf = slice.iter().filter(|x| !x.is_finite()).count();
                    if nf > 0 { nonfinite_channels.push(key.clone()); nf_epoch += nf; }
                    data.insert(key.clone(), slice.to_vec());
                }
            }
            nonfinite_total += nf_epoch;

            // baseline: subtract the per-channel mean over the stated window (clipped to the kept epoch); none stated →
            // nothing subtracted, and the output says so
            let mut baseline_applied: Option<(f32, f32)> = None;
            let baseline_note: String;
            match baseline {
                None => baseline_note = "no baseline window was stated in the input — no correction applied".to_string(),
                Some(_) if wholly_outside => {
                    baseline_note = "the stated baseline window holds no sample here — the epoch lies wholly outside the recording".to_string();
                    without_baseline += 1;
                }
                Some((b0, b1)) => {
                    let bf = onset + (b0 as f64 * fs).round() as i64;
                    let bl = onset + (b1 as f64 * fs).round() as i64;
                    let b0c = bf.max(c0);
                    let b1c = bl.min(c1 - 1);
                    if b1c < b0c {
                        baseline_note = format!("the stated baseline window [{b0}, {b1}] s (samples [{bf}, {bl}]) holds no sample of the kept epoch [{c0}, {}] — no correction applied", c1 - 1);
                        without_baseline += 1;
                    } else {
                        let cnt = (b1c - b0c + 1) as usize;
                        let (o0, o1) = ((b0c - c0) as usize, (b1c - c0) as usize);
                        let mut means: Vec<(String, f64)> = Vec::with_capacity(sel.len());
                        let mut finite = true;
                        for (key, _) in sel {
                            let Some(v) = data.get(key) else { continue };
                            let m = v[o0..=o1].iter().sum::<f64>() / cnt as f64;
                            if !m.is_finite() { finite = false; break; }
                            means.push((key.clone(), m));
                        }
                        if finite {
                            for (key, m) in &means {
                                if let Some(v) = data.get_mut(key) { for x in v.iter_mut() { *x -= *m; } }
                            }
                            baseline_applied = Some((b0, b1));
                            baseline_note = format!("per-channel mean over [{b0}, {b1}] s (samples [{b0c}, {b1c}], {cnt} sample(s)) subtracted from the whole epoch");
                        } else {
                            baseline_note = "the baseline window holds non-finite samples — its mean is not a measurement, no correction applied".to_string();
                            without_baseline += 1;
                        }
                    }
                }
            }

            // the caller's amplitude threshold: peak-to-peak per channel, measured after baseline correction
            if !rejected {
                if let Some(thr) = amplitude_threshold {
                    let mut exceeding: Vec<Value> = Vec::new();
                    let mut worst: Option<(f64, String, String)> = None;
                    for (key, idx) in sel {
                        if nonfinite_channels.iter().any(|k| k == key) { continue; } // peak-to-peak is not a measurement there
                        let Some(v) = data.get(key) else { continue };
                        let mut mn = f64::INFINITY;
                        let mut mx = f64::NEG_INFINITY;
                        for &x in v { if x < mn { mn = x; } if x > mx { mx = x; } }
                        let ptp = mx - mn;
                        if ptp > thr {
                            let unit = rec.channels[*idx].unit.clone();
                            exceeding.push(serde_json::json!({"channel": key, "peak_to_peak": ptp, "unit": unit}));
                            if worst.as_ref().map(|(w, _, _)| ptp > *w).unwrap_or(true) {
                                worst = Some((ptp, key.clone(), rec.channels[*idx].unit.clone()));
                            }
                        }
                    }
                    if !nonfinite_channels.is_empty() {
                        rejected = true;
                        let reason = format!(
                            "event {ei} (\"{}\"): {} non-finite sample(s) in the epoch on channel(s) {} — peak-to-peak is not a measurement there, the epoch is rejected (stated amplitude threshold {thr})",
                            event.label, nf_epoch, nonfinite_channels.join(", ")
                        );
                        rejections.push(serde_json::json!({
                            "epoch_index": epoch_index, "event_index": ei, "event": event.label,
                            "rule": "amplitude threshold", "threshold": thr, "nonfinite_samples": nf_epoch,
                            "channels": nonfinite_channels, "measured": Value::Null, "reason": reason.clone()
                        }));
                        rejection_reason = Some(reason);
                    } else if !exceeding.is_empty() {
                        rejected = true;
                        let (ptp, key, unit) = worst.unwrap_or((f64::NAN, String::new(), String::new()));
                        let reason = format!(
                            "event {ei} (\"{}\"): peak-to-peak {ptp:.6} {unit} on \"{key}\" exceeds the stated amplitude threshold {thr} ({} channel(s) exceed; measured after baseline correction)",
                            event.label, exceeding.len()
                        );
                        rejections.push(serde_json::json!({
                            "epoch_index": epoch_index, "event_index": ei, "event": event.label,
                            "rule": "amplitude threshold", "threshold": thr, "exceeding_channels": exceeding,
                            "measured_peak_to_peak": ptp, "unit": unit, "reason": reason.clone()
                        }));
                        rejection_reason = Some(reason);
                    }
                }
            }

            let clip_note = if clipped_raw && allow_partial {
                Some(format!("window [{first}, {last}] samples exceeds the recording ({} samples, 0..{n}); kept clipped to [{c0}, {}] (allow_partial)", n, c1 - 1))
            } else { None };

            epochs.push(Epoch {
                epoch_id: id,
                event_label: event.label.clone(),
                event_time: event.time,
                start_time: event.time - pre,
                end_time: event.time + post,
                data,
                rejected,
                rejection_reason,
                epoch_index,
                event_index: ei,
                sample_rate: fs,
                event_onset_sample: onset,
                first_sample: if wholly_outside { first } else { c0 },
                last_sample: if wholly_outside { last } else { c1 - 1 },
                duration_samples: if wholly_outside { 0 } else { count },
                duration_s: if wholly_outside { 0.0 } else { count as f64 / fs },
                baseline_applied,
                baseline_note,
                clipped: clipped_raw && allow_partial,
                clip_note,
                nonfinite_samples: nf_epoch,
            });
        }
    }

    let rejected_epochs = epochs.iter().filter(|e| e.rejected).count();
    let recording_id = match eeg_data {
        EEGData::FilePath(p) => std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| p.clone()),
        EEGData::Url(u) => u.clone(),
        EEGData::Raw { start_time, .. } => start_time.clone().unwrap_or_else(|| "raw_channels".to_string()),
    };
    let window_note = if pre_event <= 0.0 || post_event <= 0.0 {
        format!("the stated pre/post ({pre_event} s / {post_event} s) took the legacy ≤ 0 defaults {pre} s / {post} s")
    } else {
        format!("pre {pre} s / post {post} s as stated")
    };
    let chan_note = match channel_sel {
        Some(w) => format!("channels selected by name ({w:?}); not found in the recording: {:?}", not_found),
        None => "every channel of the recording (no selection stated)".to_string(),
    };
    let base_note = match baseline {
        Some((b0, b1)) => format!("baseline: per-channel mean over [{b0}, {b1}] s relative to the onset subtracted (not applicable to {without_baseline} epoch(s), stated per epoch)"),
        None => "baseline: none stated in the input, none applied (stated in the result)".to_string(),
    };
    let thr_note = match amplitude_threshold {
        Some(t) => format!("amplitude threshold: peak-to-peak {t} (channel units), measured after baseline correction"),
        None => "amplitude threshold: none stated, no epoch rejected for amplitude".to_string(),
    };
    let dup_note = if duplicate_keys.is_empty() { String::new() } else { format!("; duplicate channel names keyed name#k: {}", duplicate_keys.join(", ")) };
    let basis = format!(
        "every epoch was cut from the recording itself ({source}; sample index 0 = the recording's first sample): for each of the {n_events} stated event(s) and each rate group, the window is [onset − pre, onset + post] samples at the group's own sample rate — bounds = onset ± round(window × rate), .round() half away from zero, the event's own sample (offset 0) included, the last index inclusive, onsets in seconds from the recording start; {window_note}; {chan_note}; {base_note}; {thr_note}; a window wholly outside the recording is rejected and one partly outside is rejected unless allow_partial keeps it clipped (the recording length is the shortest selected channel's; each rejection names the event index, the window and the recording length, with the measured peak-to-peak for threshold rejections); multi-rate recordings are grouped by rate, one epoch per event per group (the id carries @rate when grouped); {nonfinite_total} non-finite sample(s) counted across epochs and never passed off as measurements; rejected epochs keep their computed data{dup_note}",
        n_events = events.len(),
    );

    Ok(EpochExtractionResult {
        recording_id,
        total_epochs: epochs.len(),
        rejected_epochs,
        epochs,
        sample_rates: recordings.iter().map(|r| r.sample_rate).collect(),
        window: Some((pre, post)),
        partial_policy: (if allow_partial { "kept_clipped" } else { "rejected" }).to_string(),
        baseline: match baseline {
            Some((b0, b1)) => serde_json::json!({
                "window_s_relative_to_onset": [b0, b1],
                "correction": "per-channel mean over the window (clipped to the kept epoch) subtracted from the whole epoch",
                "epochs_it_could_not_be_applied_to": without_baseline
            }),
            None => serde_json::json!({
                "correction": "none",
                "reason": "no baseline window was stated in the input",
                "epochs_it_could_not_be_applied_to": 0
            }),
        },
        rejections,
        channels: channel_names,
        units,
        channels_not_found: not_found,
        epochs_without_baseline: without_baseline,
        nonfinite_samples: nonfinite_total,
        basis,
    })
}

async fn compute_erp(
    _eeg_data: &EEGData,
    events: &[TimeMarker],
    _baseline: Option<(f32, f32)>,
) -> Result<ERPResult, String> {
    #[allow(unreachable_code, unused_variables)]
    {
        return Err(EEG_ANALYSIS_NOT_IMPLEMENTED.to_string());
    }
    let channels = vec!["Fz".to_string(), "Cz".to_string(), "Pz".to_string()];
    let times: Vec<f32> = (-100..500).map(|t| t as f32 / 1000.0).collect();

    let mut erp_data = HashMap::new();
    for ch in &channels {
        erp_data.insert(ch.clone(), vec![0.0f64; times.len()]);
    }

    Ok(ERPResult {
        recording_id: format!("rec_{}", generate_graph_id()),
        condition: events.first().map(|e| e.label.clone()).unwrap_or_else(|| "stimulus".to_string()),
        channels,
        times,
        erp_data,
        num_epochs: events.len(),
        peaks: vec![
            ERPPeak {
                name: "N100".to_string(),
                channel: "Cz".to_string(),
                latency: 0.1,
                amplitude: -5.0,
                polarity: Polarity::Negative,
            },
            ERPPeak {
                name: "P300".to_string(),
                channel: "Pz".to_string(),
                latency: 0.3,
                amplitude: 8.0,
                polarity: Polarity::Positive,
            },
        ],
    })
}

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

async fn persist_eeg_graph(graph: &mut EEGGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .filter_map(|n| n.label.to_lowercase().split_whitespace().next().map(String::from))
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("eeg".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!(
        "EEG graph ({} nodes, {} edges)",
        graph.nodes.len(), graph.edges.len()
    );
    let now = chrono::Utc::now().timestamp() as u64;
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Unknown", "created_at": now,
                "updated_at": now, "provenance": "eeg-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["eeg"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/eeg_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    std::fs::write(&abs, serde_json::to_string_pretty(&serde_json::json!({
        "graph_id": new_id, "nodes": graph.nodes, "edges": graph.edges,
        // 2026-11-27: everything needed to load the graph back is stored (get_graph used to return an EMPTY graph with invented fields)
        "name": graph.name, "project_id": graph.project_id, "recording_info": graph.recording_info, "metadata": graph.metadata, "created_at": graph.created_at, "updated_at": graph.updated_at
    })).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

/// (row, column) of a 10-20 / 10-10 electrode label on the scalp grid: rows front → back (Fp, AF, F, FC/FT, C/T, CP/TP, P, PO, O, I), columns 0 = midline, odd = left
/// (1 → −1, 3 → −2 …), even = right. `EEG ` prefixes and a reference suffix (`-REF`, `-LE`, `-A1` …) are ignored; the old names T3/T4/T5/T6 are T7/T8/P7/P8.
fn electrode_position(label: &str) -> Option<(i32, i32)> {
    let upper = label.trim().to_ascii_uppercase();
    let name = upper.strip_prefix("EEG ").unwrap_or(&upper).split(['-', ' ']).next()?.to_string();
    let name = match name.as_str() { "T3" => "T7", "T4" => "T8", "T5" => "P7", "T6" => "P8", other => other }.to_string();
    let split = name.find(|c: char| c.is_ascii_digit() || c == 'Z')?;
    let (letters, number) = name.split_at(split);
    let row = match letters { "FP" => 0, "AF" => 1, "F" => 2, "FC" | "FT" => 3, "C" | "T" => 4, "CP" | "TP" => 5, "P" => 6, "PO" => 7, "O" => 8, "I" => 9, _ => return None };
    let column = if number == "Z" { 0 } else {
        let n: i32 = number.parse().ok().filter(|n| (1..=10).contains(n))?;
        if n % 2 == 1 { -((n + 1) / 2) } else { n / 2 }
    };
    Some((row, column))
}

async fn create_graph(
    analysis: EEGAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
) -> Result<EEGGraph, String> {
    // every supplied item with no typed node is kept in the graph (2026-12-14: these stayed only in the analysis)
    supplied_records::typed(&[("erp", "ERP"), ("epochs", "Epoch"), ("connectivity", "Connectivity")]);
    let mut supplied = supplied_records::records(&analysis, &["recording_id", "epochs", "connectivity", "num_samples"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    if let Some(items) = analysis.metadata.get("erp").and_then(|v| v.as_array()) { for erp in items { supplied.push(("erp".to_string(), erp.clone())); } }
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;

    // Create root recording node
    let rec_node_id = node_id_counter;
    nodes.push(EEGGraphNode {
        node_id: rec_node_id,
        node_type: EEGNodeType::Recording,
        label: "EEG Recording".to_string(),
        content: format!("{:.0}s @ {:.0}Hz, {} channels",
            analysis.duration_seconds, analysis.sample_rate, analysis.channels.len()),
        time_range: Some(TimeWindow {
            start: 0.0,
            end: analysis.duration_seconds,
        }),
        channels: analysis.channels.iter().map(|c| c.name.clone()).collect(),
        properties: {
            let mut props = HashMap::new();
            props.insert("duration".to_string(), Value::from(analysis.duration_seconds));
            props.insert("sample_rate".to_string(), Value::from(analysis.sample_rate));
            props
        },
        annotations: vec![],
    });
    node_id_counter += 1;

    // Create channel nodes
    for channel in &analysis.channels {
        let ch_node_id = node_id_counter;
        nodes.push(EEGGraphNode {
            node_id: ch_node_id,
            node_type: EEGNodeType::Channel,
            label: channel.name.clone(),
            content: format!("{:?} channel", channel.channel_type),
            time_range: None,
            channels: vec![channel.name.clone()],
            // 2026-11-30: the engine's MEASURED band powers of this channel (Welch; absolute + relative per band) and its unit / rate are kept ON
            // the graph — they were computed by Analyze and then left out of the graph entirely
            properties: {
                let mut props = HashMap::new();
                let bands: serde_json::Map<String, Value> = analysis.band_powers.iter().filter(|b| b.channel == channel.name)
                    .map(|b| (b.band.name.clone(), serde_json::json!({"absolute_power": b.absolute_power, "relative_power_percent": b.relative_power, "low_hz": b.band.low_freq, "high_hz": b.band.high_freq})))
                    .collect();
                if !bands.is_empty() { props.insert("band_powers".to_string(), Value::Object(bands)); }
                props.insert("unit".to_string(), Value::from(channel.unit.clone()));
                if let Some(sr) = channel.sample_rate { props.insert("sample_rate".to_string(), Value::from(sr)); }
                props
            },
            annotations: vec![],
        });

        edges.push(EEGGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: rec_node_id,
            to_node: ch_node_id,
            edge_type: EEGEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });
        // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
        // pattern as 3D/main.rs's first real producer): best-effort report
        // of this real channel node as it's connected.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let pid = project_id;
            let gid = graph_id;
            let nid = ch_node_id;
            let rid = rec_node_id;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": pid,
                        "modality": "eeg",
                        "graph_id": gid,
                        "node_id": nid,
                        "related_node_id": rid,
                        "node_type": "Channel",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        node_id_counter += 1;
    }

    // Create band nodes: one per frequency band the recording was measured in; a channel is joined to each band it has power in, the measured values on the edge
    // (the same numbers also stay on the channel node: nothing is moved, only made traversable)
    {
        let mut band_node: HashMap<String, u64> = HashMap::new();
        let channel_node: HashMap<String, u64> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).map(|n| (n.label.clone(), n.node_id)).collect();
        for b in &analysis.band_powers {
            let key = format!("{}|{}|{}", b.band.name, b.band.low_freq, b.band.high_freq);
            let band_id = *band_node.entry(key).or_insert_with(|| {
                let id = node_id_counter; node_id_counter += 1;
                let mut props = HashMap::new();
                props.insert("low_hz".to_string(), Value::from(b.band.low_freq)); props.insert("high_hz".to_string(), Value::from(b.band.high_freq));
                nodes.push(EEGGraphNode { node_id: id, node_type: EEGNodeType::Band, label: b.band.name.clone(), content: format!("{} band {}–{} Hz", b.band.name, b.band.low_freq, b.band.high_freq), time_range: b.time_window.clone(), channels: vec![], properties: props, annotations: vec![] });
                edges.push(EEGGraphEdge { edge_id: edges.len() as u64 + 1, from_node: rec_node_id, to_node: id, edge_type: EEGEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
                id
            });
            if let Some(&ch) = channel_node.get(&b.channel) {
                let mut props = HashMap::new();
                props.insert("absolute_power".to_string(), Value::from(b.absolute_power)); props.insert("relative_power_percent".to_string(), Value::from(b.relative_power));
                edges.push(EEGGraphEdge { edge_id: edges.len() as u64 + 1, from_node: ch, to_node: band_id, edge_type: EEGEdgeType::HasBand, weight: 1.0, properties: props });
            }
        }
    }

    // Create brain-region nodes: one per area the channel NAMES state (10-20 / 10-10); a channel whose name is not the system's is placed nowhere
    {
        let mut region_node: HashMap<&'static str, u64> = HashMap::new();
        let placed: Vec<(u64, electrodes::Placement)> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).filter_map(|n| electrodes::place(&n.label).map(|p| (n.node_id, p))).collect();
        for (ch, p) in placed {
            let rid = *region_node.entry(p.region).or_insert_with(|| {
                let id = node_id_counter; node_id_counter += 1;
                let mut props = HashMap::new(); props.insert("basis".to_string(), Value::from("10-20 / 10-10 electrode naming convention"));
                nodes.push(EEGGraphNode { node_id: id, node_type: EEGNodeType::BrainRegion, label: p.region.to_string(), content: format!("Cortical area: {} (from electrode names)", p.region), time_range: None, channels: vec![], properties: props, annotations: vec![] });
                edges.push(EEGGraphEdge { edge_id: edges.len() as u64 + 1, from_node: rec_node_id, to_node: id, edge_type: EEGEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
                id
            });
            let mut props = HashMap::new(); props.insert("hemisphere".to_string(), Value::from(p.hemisphere)); props.insert("electrode".to_string(), Value::from(p.label.clone()));
            edges.push(EEGGraphEdge { edge_id: edges.len() as u64 + 1, from_node: ch, to_node: rid, edge_type: EEGEdgeType::LocatedIn, weight: 1.0, properties: props });
        }
    }

    // Homologous electrode pairs (2026-12-16): channels at mirror positions across the midline, from the same naming convention that places them (electrodes::homologue). One edge per pair, left -> right.
    {
        let chans: Vec<(u64, String)> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).map(|n| (n.node_id, electrodes::clean(&n.label))).collect();
        let raw: HashMap<u64, String> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).map(|n| (n.node_id, n.label.clone())).collect();   // band powers are keyed by the channel's own label
        let bands_of = |id: u64| -> Vec<asymmetry::Band> { raw.get(&id).map(|label| analysis.band_powers.iter().filter(|b| &b.channel == label).map(|b| (b.band.name.clone(), b.band.low_freq as f32, b.band.high_freq as f32, b.absolute_power)).collect()).unwrap_or_default() };
        for (id, name) in &chans {
            let Some(h) = electrodes::homologue(name) else { continue };
            if electrodes::place(name).map_or(true, |p| p.hemisphere != "left") { continue; }
            if let Some((hid, _)) = chans.iter().find(|(_, other)| other.eq_ignore_ascii_case(&h)) {
                let mut props = HashMap::new(); props.insert("basis".to_string(), Value::from("10-20 / 10-10 mirror pairs: odd (left) with the next even (right) number"));
                let (index, gaps) = asymmetry::index(&bands_of(*id), &bands_of(*hid));
                if !index.is_empty() { props.insert("band_asymmetry".to_string(), Value::Object(index)); }
                if !gaps.is_empty() { props.insert("band_asymmetry_gaps".to_string(), serde_json::json!(gaps)); }
                edges.push(EEGGraphEdge { edge_id: edges.len() as u64 + 1, from_node: *id, to_node: *hid, edge_type: EEGEdgeType::HomologousTo, weight: 1.0, properties: props });
            }
        }
    }

    // Create event nodes
    for event in &analysis.events {
        let evt_node_id = node_id_counter;
        nodes.push(EEGGraphNode {
            node_id: evt_node_id,
            node_type: EEGNodeType::Event,
            label: format!("{:?}", event.event_type),
            content: format!("{:.2}s - {:.2}s", event.start_time, event.end_time),
            time_range: Some(TimeWindow {
                start: event.start_time,
                end: event.end_time,
            }),
            channels: event.channels.clone(),
            properties: HashMap::new(),
            annotations: vec![],
        });

        edges.push(EEGGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: rec_node_id,
            to_node: evt_node_id,
            edge_type: EEGEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });

        node_id_counter += 1;
    }

    // Create artifact nodes
    for artifact in &analysis.artifacts {
        let art_node_id = node_id_counter;
        nodes.push(EEGGraphNode {
            node_id: art_node_id,
            node_type: EEGNodeType::Artifact,
            label: format!("{:?}", artifact.artifact_type),
            content: format!("{:.2}s - {:.2}s", artifact.start_time, artifact.end_time),
            time_range: Some(TimeWindow {
                start: artifact.start_time,
                end: artifact.end_time,
            }),
            channels: artifact.channels.clone(),
            properties: HashMap::new(),
            annotations: vec![],
        });

        edges.push(EEGGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: rec_node_id,
            to_node: art_node_id,
            edge_type: EEGEdgeType::Contains,
            weight: artifact.severity,
            properties: HashMap::new(),
        });

        node_id_counter += 1;
    }

    // Create sleep stage nodes if available
    if let Some(stages) = &analysis.sleep_stages {
        for stage in stages {
            let stage_node_id = node_id_counter;
            nodes.push(EEGGraphNode {
                node_id: stage_node_id,
                node_type: EEGNodeType::SleepStage,
                label: format!("{:?}", stage.stage),
                content: format!("{:.0}s - {:.0}s", stage.start_time, stage.end_time),
                time_range: Some(TimeWindow {
                    start: stage.start_time,
                    end: stage.end_time,
                }),
                channels: vec![],
                properties: HashMap::new(),
                annotations: vec![],
            });

            edges.push(EEGGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: rec_node_id,
                to_node: stage_node_id,
                edge_type: EEGEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });

            node_id_counter += 1;
        }
    }

    // J3 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): the relationships this builder declared in `EEGEdgeType` but never wrote (audit 2026-11-25: only `Contains` was emitted). All derived from MEASURED times / the measured connectivity matrix, no judgment:
    //   Precedes / Follows (events in start order; Follows stored as the inverse so "what came before me" is reachable inbound) · Overlaps (events/artifacts that overlap in time) · OccursDuring (an event or artifact inside a sleep-stage window)
    //   · CorrelatesWith (channel pairs whose connectivity value reaches the analysis threshold; the VALUE rides on the edge as property `value`).
    // Left to cross-modal / device passes and listed in reserved_edge_types.json: (2026-12-03: RecordedBy, ConnectedTo and CausesChange are now written below) DescribedBy (prompt / text link, see eeg_trials).
    {
        let timed: Vec<(u64, f64, f64, EEGNodeType)> = nodes.iter().filter_map(|n| n.time_range.as_ref().map(|t| (n.node_id, t.start as f64, t.end as f64, n.node_type.clone()))).collect();
        let mut push = |edges: &mut Vec<EEGGraphEdge>, a: u64, b: u64, t: EEGEdgeType, props: HashMap<String, Value>| { let id = edges.len() as u64 + 1; edges.push(EEGGraphEdge { edge_id: id, from_node: a, to_node: b, edge_type: t, weight: 1.0, properties: props }); };
        let mut ev: Vec<&(u64, f64, f64, EEGNodeType)> = timed.iter().filter(|t| t.3 == EEGNodeType::Event).collect();
        ev.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for w in 0..ev.len().saturating_sub(1) { push(&mut edges, ev[w].0, ev[w + 1].0, EEGEdgeType::Precedes, HashMap::new()); push(&mut edges, ev[w + 1].0, ev[w].0, EEGEdgeType::Follows, HashMap::new()); }
        let evart: Vec<&(u64, f64, f64, EEGNodeType)> = timed.iter().filter(|t| t.3 == EEGNodeType::Event || t.3 == EEGNodeType::Artifact).collect();
        for (i, a) in evart.iter().enumerate() { for b in &evart[i + 1..] { if a.0 != b.0 && a.1 < b.2 && b.1 < a.2 { push(&mut edges, a.0, b.0, EEGEdgeType::Overlaps, HashMap::new()); } } }
        let stages: Vec<&(u64, f64, f64, EEGNodeType)> = timed.iter().filter(|t| t.3 == EEGNodeType::SleepStage).collect();
        for e in &evart { for st in &stages { if e.1 >= st.1 && e.2 <= st.2 { push(&mut edges, e.0, st.0, EEGEdgeType::OccursDuring, HashMap::new()); } } }
        if let Some(cm) = &analysis.connectivity {
            let ch_node: HashMap<String, u64> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).map(|n| (n.label.clone(), n.node_id)).collect();
            let thr = cm.threshold.unwrap_or(0.0);
            for i in 0..cm.channels.len() { for j in (i + 1)..cm.channels.len() {
                let v = cm.matrix.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.0);
                if v.abs() >= thr && v != 0.0 { if let (Some(a), Some(b)) = (ch_node.get(&cm.channels[i]), ch_node.get(&cm.channels[j])) { let mut p = HashMap::new(); p.insert("value".to_string(), Value::from(v as f64)); p.insert("method".to_string(), Value::from(format!("{:?}", cm.method))); push(&mut edges, *a, *b, EEGEdgeType::CorrelatesWith, p); } }
            } }
        }
        // ConnectedTo (2026-12-03): electrodes that are neighbours in the standard 10-20 / 10-10 layout, read from the CHANNEL NAMES. Spatial adjacency, not measured coupling;
        // a label that is not a layout position (a reference, EOG, a numbered intracranial contact …) takes part in no edge.
        {
            let placed: Vec<(u64, (i32, i32))> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).filter_map(|n| electrode_position(&n.label).map(|p| (n.node_id, p))).collect();
            for (i, (a, pa)) in placed.iter().enumerate() {
                for (b, pb) in &placed[i + 1..] {
                    if (pa.0 - pb.0).abs() + (pa.1 - pb.1).abs() != 1 { continue; }
                    let mut p = HashMap::new();
                    p.insert("basis".to_string(), Value::from("adjacent positions in the 10-20 / 10-10 layout, from the channel names"));
                    push(&mut edges, *a, *b, EEGEdgeType::ConnectedTo, p);
                }
            }
        }
        // RecordedBy (2026-12-03): the equipment the file header states
        if let Some(equipment) = analysis.metadata.get("recording_equipment").and_then(|v| v.as_str()) {
            let device = nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            nodes.push(EEGGraphNode { node_id: device, node_type: EEGNodeType::Device, label: equipment.to_string(), content: format!("Recording equipment: {equipment}"), time_range: None, channels: vec![], properties: HashMap::new(), annotations: vec![] });
            push(&mut edges, rec_node_id, device, EEGEdgeType::RecordedBy, HashMap::new());
        }
        // CausesChange (2026-12-03): only a STATED effective-connectivity result — `metadata.effective_connectivity` = [{from, to, method, value}] by channel name
        if let Some(rows) = analysis.metadata.get("effective_connectivity").and_then(|v| v.as_array()) {
            let ch_node: HashMap<String, u64> = nodes.iter().filter(|n| n.node_type == EEGNodeType::Channel).map(|n| (n.label.clone(), n.node_id)).collect();
            for r in rows {
                let (Some(from), Some(to), Some(method)) = (r["from"].as_str(), r["to"].as_str(), r["method"].as_str()) else { continue };
                let (Some(&a), Some(&b)) = (ch_node.get(from), ch_node.get(to)) else { continue };
                let mut p = HashMap::new();
                p.insert("method".to_string(), Value::from(method));
                p.insert("value".to_string(), r["value"].clone());
                push(&mut edges, a, b, EEGEdgeType::CausesChange, p);
            }
        }
        // F6 (EDITED 2026-11-25): BAD-CHANNEL EVIDENCE from the connectivity graph — a channel with NO CorrelatesWith edge while connectivity was computed is flagged `suspect_channel` on its node (evidence for review; nothing is re-referenced or dropped)
        if analysis.connectivity.is_some() {
            let linked: std::collections::HashSet<u64> = edges.iter().filter(|e| e.edge_type == EEGEdgeType::CorrelatesWith).flat_map(|e| [e.from_node, e.to_node]).collect();
            for n in nodes.iter_mut().filter(|n| n.node_type == EEGNodeType::Channel) { if !linked.contains(&n.node_id) { n.properties.insert("suspect_channel".to_string(), Value::from("no connectivity above threshold with any other channel")); } }
        }
    }

    if let Err(e) = supplied_records::draw(&mut nodes, &mut edges, None, &supplied) {
        eprintln!("create_graph: supplied records not drawn: {e}");
    }
    let nodes_len = nodes.len();
    let edge_count = edges.len();
    Ok(EEGGraph {
        graph_id,
        name: graph_name.unwrap_or_else(|| format!("EEG Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id,
        recording_info: RecordingInfo {
            recording_id: analysis.recording_id,
            duration_seconds: analysis.duration_seconds,
            sample_rate: analysis.sample_rate,
            num_channels: analysis.channels.len(),
            subject_id: None,
            session_id: None,
        },
        nodes,
        edges,
        metadata: GraphMetadata {
            node_count: nodes_len,
            edge_count: edge_count,
            event_count: analysis.events.len(),
            channel_count: analysis.channels.len(),
            duration_seconds: analysis.duration_seconds,
            has_sleep_staging: analysis.sleep_stages.is_some(),
            has_connectivity: analysis.connectivity.is_some(),
            semantic_enriched: false,
            cross_modal_links: 0,
        },
        created_at: now.clone(),
        updated_at: now,
    })
}

async fn update_graph(graph_id: u64, updates: EEGGraphUpdate) -> Result<EEGGraph, String> {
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

    // 2026-11-27 (G-EDIT, FULL_STATE_CAPTURE §1): the updates were applied IN MEMORY and returned as success but NEVER WRITTEN — every
    // modification was lost. The updated graph is now written back (durable replace) to the registered file get_graph reads and the host indexes.
    {
        let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let abs = std::path::Path::new(&dir).join(format!("graphs/eeg_{}.json", graph_id));
        let tmp = abs.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &abs).map_err(|e| format!("graph update NOT saved ({}): {e}", abs.display()))?;
    }
    Ok(graph)
}

async fn query_graph(graph_id: u64, query: EEGQuery) -> Result<QueryResult, String> {
    let graph = get_graph(graph_id).await?;
    let limit = query.limit.unwrap_or(usize::MAX);   // 2026-11-27: no default cap (was 100); a caller states a limit when it wants one

    let (nodes, edges) = match query.query_type.clone() {
        EEGQueryType::GetNodesByType { node_type } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == node_type)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        EEGQueryType::GetNodesInTimeRange { start, end } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.time_range
                        .as_ref()
                        .map(|tr| tr.start <= end && tr.end >= start)
                        .unwrap_or(false)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        EEGQueryType::FindEvents { event_types } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == EEGNodeType::Event)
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

async fn get_graph(graph_id: u64) -> Result<EEGGraph, String> {
    // 2026-11-27: this returned an EMPTY graph (no nodes, no edges) with invented fields (project 1, "now" timestamps, a 300 s / 256 Hz / 19-channel recording)
    // for ANY graph id — every action that loads a graph worked on nothing. It now loads the persisted sidecar (graphs/eeg_<id>.json, written by persist_eeg_graph);
    // a parse failure is an error; fields an older sidecar did not store are STATED unknowns (0 / NaN / empty), never invented.
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let abs = std::path::Path::new(&dir).join(format!("graphs/eeg_{}.json", graph_id));
    let raw = std::fs::read_to_string(&abs).map_err(|e| format!("no persisted eeg graph at {}: {e}", abs.display()))?;
    let sidecar: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("corrupt eeg graph sidecar {}: {e}", abs.display()))?;
    let nodes = serde_json::from_value(sidecar.get("nodes").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("eeg graph sidecar {}: nodes do not match the node schema: {e}", abs.display()))?;
    let edges = serde_json::from_value(sidecar.get("edges").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("eeg graph sidecar {}: edges do not match the edge schema: {e}", abs.display()))?;
    let recording_info: RecordingInfo = sidecar.get("recording_info").and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or(RecordingInfo { recording_id: String::new(), duration_seconds: f32::NAN, sample_rate: f32::NAN, num_channels: 0, subject_id: None, session_id: None });
    Ok(EEGGraph {
        graph_id,
        name: sidecar.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("eeg graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id: sidecar.get("project_id").and_then(|v| v.as_u64()).unwrap_or(0),
        recording_info,
        nodes,
        edges,
        metadata: sidecar.get("metadata").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
        created_at: sidecar.get("created_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
        updated_at: sidecar.get("updated_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
    })
}

/// Append one real ZSEI Relation (RelatedTo, discovered_via Manual) to a
/// container's existing `context.relationships`, preserving every other
/// context field exactly (ContainerUpdate.context is a full replace, not a
/// merge). Idempotent: skips the write if an edge to target_id already
/// exists, since this is called from both directions by link_to_modality.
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
        r.get("target_id").and_then(|t| t.as_u64()) == Some(target_id)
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
    eeg_graph_id: u64,
    target_graph_id: u64,
    _target_modality: &str,
    relationship: CrossModalityRelation,
) -> Result<LinkResult, String> {
    // Real, bidirectional, idempotent ZSEI relationship — both containers
    // must actually exist; this used to unconditionally fabricate a
    // "success" LinkResult for any graph_id, real or not, with nothing
    // behind it. An honest error here is correct behavior, not a regression.
    add_relationship(eeg_graph_id, target_graph_id).await?;
    add_relationship(target_graph_id, eeg_graph_id).await?;

    Ok(LinkResult {
        link_id: generate_graph_id(),
        source_graph_id: eeg_graph_id,
        target_graph_id,
        relationship: format!("{:?}", relationship),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// Real counts from the actual persisted graph — this previously returned
/// hardcoded `nodes_processed: 15, edges_added: 8, annotations_added: 22`
/// unconditionally. Full semantic enrichment (real cross-node annotation
/// generation) is a separate, larger task — this fixes the immediate
/// honesty problem without pretending enrichment exists: annotations_added
/// stays a real, honest 0.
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

#[tokio::main]
async fn main() {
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
        eprintln!("Usage: eeg --input '<json>' (or JSON on stdin)");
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
    async fn test_analyze_eeg() {
        let input = serde_json::json!({
            "action": {
                "type": "Analyze",
                "eeg_data": {"FilePath": "/test/recording.edf"},
                "depth": "Standard",
                "detect_events": true,
                "extract_bands": true,
                "detect_artifacts": true
            }
        });

        // the synthetic analysis was removed (R-FAB): an unimplemented analysis must FAIL, never "succeed" on a file that does not exist
        let result = execute(input).await;
        assert!(result.is_err() || result.as_ref().map(|v| v["success"] == serde_json::json!(false)).unwrap_or(false));
    }

    /// J11: a pure 10 Hz sine (known amplitude 10 µV) must put its power in alpha and the right absolute power; a span shorter than the analysis window must be reported `too_short`; a file path must be refused (no invented data).
    #[test]
    fn measure_recovers_a_known_alpha_sine() {
        let fs = 250.0f64; let n = (fs * 8.0) as usize;
        let data: Vec<f64> = (0..n).map(|i| 10.0 * (2.0 * std::f64::consts::PI * 10.0 * i as f64 / fs).sin()).collect();
        let eeg = EEGData::Raw { channels: vec![ChannelData { name: "Cz".into(), data, unit: "uV".into() }], sample_rate: fs as f32, start_time: None };
        let items = vec![MeasureSpan { id: "a".into(), start_s: 0.0, end_s: 8.0 }, MeasureSpan { id: "short".into(), start_s: 0.0, end_s: 0.5 }];
        let r = measure_spans(&eeg, &items, &[], None).unwrap();
        let a = &r.spans[0]; assert_eq!(a.status, "ok");
        let alpha = a.band_powers.iter().find(|b| b.band.name == "Alpha").unwrap();
        let rest: f32 = a.band_powers.iter().filter(|b| b.band.name != "Alpha").map(|b| b.relative_power).sum();
        assert!(alpha.relative_power > 80.0, "alpha share {}", alpha.relative_power);
        assert!(rest < alpha.relative_power, "other bands {} vs alpha {}", rest, alpha.relative_power);
        // sine of amplitude 10 has variance 50 µV²; the alpha band must hold ≈ that (Hann/Welch leakage tolerance 25 %)
        assert!((alpha.absolute_power - 50.0).abs() < 12.5, "alpha power {}", alpha.absolute_power);
        assert_eq!(r.spans[1].status, "too_short");
        assert!(measure_spans(&EEGData::FilePath("x.edf".into()), &items, &[], None).is_err());
    }

    #[test]
    fn test_frequency_bands() {
        let bands = FrequencyBand::standard_bands();
        assert_eq!(bands.len(), 5);
        assert_eq!(bands[0].name, "Delta");
        assert_eq!(bands[2].name, "Alpha");
    }

    /// 2026-12-11 (ExtractEpochs): a 1-channel ramp 0..9 at 10 Hz, one event at 0.5 s, pre 0.2 / post 0.4 — derived by
    /// hand: onset = round(0.5·10) = 5, first = 5 − round(0.2·10) = 3, last = 5 + round(0.4·10) = 9 (inclusive; the
    /// event's own sample, offset 0, is inside). The epoch must hold the recording's own samples [3..=9], not shells.
    #[tokio::test]
    async fn extract_epochs_cuts_the_recordings_own_samples() {
        let eeg = EEGData::Raw { channels: vec![ChannelData { name: "Cz".into(), data: (0..10).map(|i| i as f64).collect(), unit: "uV".into() }], sample_rate: 10.0, start_time: None };
        let events = vec![TimeMarker { time: 0.5, label: "stim".into(), duration: None }];
        let r = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, None, false).await.unwrap();
        assert_eq!(r.total_epochs, 1);
        assert_eq!(r.rejected_epochs, 0);
        assert_eq!(r.sample_rates, vec![10.0]);
        let e = &r.epochs[0];
        assert_eq!(e.epoch_index, 0);
        assert_eq!(e.event_index, 0);
        assert_eq!(e.event_onset_sample, 5);
        assert_eq!(e.first_sample, 3);
        assert_eq!(e.last_sample, 9);
        assert_eq!(e.duration_samples, 7);
        assert!((e.duration_s - 0.7).abs() < 1e-9);
        assert!(!e.rejected);
        assert_eq!(e.sample_rate, 10.0);
        assert_eq!(e.data["Cz"], vec![3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(r.units["Cz"], "uV");
        assert!(!r.basis.is_empty());
    }

    /// Event at 0.1 s — derived by hand: onset = round(0.1·10) = 1, first = 1 − 2 = −1, last = 1 + 4 = 5, so the window
    /// [−1, 5] falls partly outside the 10-sample recording. allow_partial false → REJECTED with the reason naming the
    /// window and the recording length; allow_partial true → KEPT clipped to [0, 5], the data still the recording's own
    /// (values 0..=5 at indices 0..=5).
    #[tokio::test]
    async fn extract_epochs_rejects_a_window_partly_outside_or_keeps_it_clipped() {
        let eeg = EEGData::Raw { channels: vec![ChannelData { name: "Cz".into(), data: (0..10).map(|i| i as f64).collect(), unit: "uV".into() }], sample_rate: 10.0, start_time: None };
        let events = vec![TimeMarker { time: 0.1, label: "early".into(), duration: None }];
        let r = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, None, false).await.unwrap();
        assert_eq!(r.partial_policy, "rejected");
        assert_eq!(r.rejections.len(), 1);
        let e = &r.epochs[0];
        assert!(e.rejected);
        let reason = e.rejection_reason.as_ref().unwrap();
        assert!(reason.contains("partly outside"), "{reason}");
        assert!(reason.contains("10 samples"), "{reason}");
        // a partially rejected epoch keeps its in-range samples, so its bounds are the kept range; the requested
        // window [−1, 5] is named in the reason and the rejection record
        assert_eq!(e.first_sample, 0);
        assert_eq!(e.last_sample, 5);
        assert_eq!(e.data["Cz"], vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(r.rejections[0]["requested_window_samples"], serde_json::json!([-1, 5]));
        // same cut, partial allowed → kept clipped, first kept sample is the recording's own sample 0
        let r2 = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, None, true).await.unwrap();
        assert_eq!(r2.partial_policy, "kept_clipped");
        assert_eq!(r2.rejections.len(), 0);
        let e2 = &r2.epochs[0];
        assert!(!e2.rejected);
        assert!(e2.clipped);
        assert!(e2.clip_note.is_some());
        assert_eq!(e2.first_sample, 0);
        assert_eq!(e2.last_sample, 5);
        assert_eq!(e2.duration_samples, 6);
        assert_eq!(e2.data["Cz"], vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    }

    /// Baseline correction over a known offset — derived by hand: flat 7.0 recording, event at 0.5 s (onset 5), baseline
    /// (−0.2, 0.0) s → samples [5−2, 5+0] = [3, 5], all 7.0 → mean exactly 7.0 → the whole epoch becomes exactly 0.0.
    /// With no baseline stated the offset stays and the result says no correction was applied.
    #[tokio::test]
    async fn extract_epochs_baseline_removes_a_known_offset() {
        let eeg = EEGData::Raw { channels: vec![ChannelData { name: "Cz".into(), data: vec![7.0; 10], unit: "uV".into() }], sample_rate: 10.0, start_time: None };
        let events = vec![TimeMarker { time: 0.5, label: "stim".into(), duration: None }];
        let r = extract_epochs(&eeg, &events, 0.2, 0.4, Some((-0.2, 0.0)), None, None, false).await.unwrap();
        let e = &r.epochs[0];
        assert_eq!(e.baseline_applied, Some((-0.2, 0.0)));
        assert!(e.data["Cz"].iter().all(|x| *x == 0.0), "{:?}", e.data["Cz"]);
        assert!(e.baseline_note.contains("[3, 5]"), "{}", e.baseline_note);
        assert_eq!(r.epochs_without_baseline, 0);
        let r2 = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, None, false).await.unwrap();
        assert!(r2.epochs[0].baseline_applied.is_none());
        assert!(r2.epochs[0].data["Cz"].iter().all(|x| *x == 7.0));
        assert_eq!(r2.baseline.get("correction"), Some(&serde_json::json!("none")));
        assert!(r2.baseline.get("reason").is_some());
    }

    /// A two-channel selection — derived by hand: three ramps (Fz = i, Cz = 2i, Oz = 3i, i = 0..9), event at 0.5 s →
    /// window [3, 9]. Selecting Fz and Cz cuts exactly those two (Fz [3..=9], Cz [6, 8, 10, 12, 14, 16, 18]); Oz is not
    /// cut; a requested name that is not in the recording is reported in channels_not_found.
    #[tokio::test]
    async fn extract_epochs_cuts_only_the_selected_channels() {
        let eeg = EEGData::Raw { channels: vec![
            ChannelData { name: "Fz".into(), data: (0..10).map(|i| i as f64).collect(), unit: "uV".into() },
            ChannelData { name: "Cz".into(), data: (0..10).map(|i| (2 * i) as f64).collect(), unit: "uV".into() },
            ChannelData { name: "Oz".into(), data: (0..10).map(|i| (3 * i) as f64).collect(), unit: "uV".into() },
        ], sample_rate: 10.0, start_time: None };
        let events = vec![TimeMarker { time: 0.5, label: "stim".into(), duration: None }];
        let sel = vec!["Fz".to_string(), "Cz".to_string()];
        let r = extract_epochs(&eeg, &events, 0.2, 0.4, None, Some(sel.as_slice()), None, false).await.unwrap();
        let e = &r.epochs[0];
        assert_eq!(e.data.len(), 2);
        assert_eq!(e.data["Fz"], vec![3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(e.data["Cz"], vec![6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0]);
        assert!(r.channels.contains(&"Fz".to_string()) && r.channels.contains(&"Cz".to_string()));
        assert!(!r.channels.contains(&"Oz".to_string()));
        let sel2 = vec!["Fz".to_string(), "Xx".to_string()];
        let r2 = extract_epochs(&eeg, &events, 0.2, 0.4, None, Some(sel2.as_slice()), None, false).await.unwrap();
        assert_eq!(r2.channels_not_found, vec!["Xx".to_string()]);
        assert_eq!(r2.epochs[0].data.len(), 1);
    }

    /// Amplitude threshold — derived by hand: window [3, 9] of [0, 1, 2, 30, 4, 5, 6, 7, 8, 9] holds [30, 4, 5, 6, 7, 8, 9]
    /// → peak-to-peak 30 − 4 = 26.0. A stated threshold of 10 rejects with the measured value; a threshold of 100 keeps
    /// the same epoch. And a recording the pipeline cannot read (unknown format, URL) is an error naming what it needs —
    /// never a success with shells.
    #[tokio::test]
    async fn extract_epochs_threshold_rejects_with_the_measured_value() {
        let eeg = EEGData::Raw { channels: vec![ChannelData { name: "Cz".into(), data: vec![0.0, 1.0, 2.0, 30.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], unit: "uV".into() }], sample_rate: 10.0, start_time: None };
        let events = vec![TimeMarker { time: 0.5, label: "spike".into(), duration: None }];
        let r = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, Some(10.0), false).await.unwrap();
        assert_eq!(r.rejected_epochs, 1);
        assert!(r.epochs[0].rejected);
        let reason = r.epochs[0].rejection_reason.as_ref().unwrap();
        assert!(reason.contains("peak-to-peak"), "{reason}");
        assert!((r.rejections[0]["measured_peak_to_peak"].as_f64().unwrap() - 26.0).abs() < 1e-9);
        let r2 = extract_epochs(&eeg, &events, 0.2, 0.4, None, None, Some(100.0), false).await.unwrap();
        assert!(!r2.epochs[0].rejected);
        assert_eq!(r2.rejections.len(), 0);
        assert!(extract_epochs(&EEGData::FilePath("x.fif".into()), &events, 0.2, 0.4, None, None, None, false).await.is_err());
        assert!(extract_epochs(&EEGData::Url("http://example.com/rec.edf".into()), &events, 0.2, 0.4, None, None, None, false).await.is_err());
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

/// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE EEGLAB reader (replaces scipy/h5py for .set/.fdt). The .set is a Level-5 MAT-file (shared/matfile.rs); the struct may be
/// saved as one variable `EEG` or as its fields at top level (both handled). `data` is either the name of the companion .fdt (float32 little-endian, column-major
/// nbchan × pnts × trials → channels interleaved per sample) or an in-file numeric matrix. Channel labels from `chanlocs.labels`; events from `event.type` / `event.latency`.
pub struct EegLab { pub nbchan: usize, pub pnts: usize, pub srate: f64, pub labels: Vec<String>, pub events: Vec<(String, f64)>, fdt: Option<std::path::PathBuf>, inline: Option<Vec<f64>> }
pub fn read_eeglab(path: &str) -> Result<EegLab, String> {
    let vars = matfile::read(path)?;
    let get = |name: &str| -> Option<matfile::MatVal> { vars.get("EEG").and_then(|e| e.field(0, name).cloned()).or_else(|| vars.get(name).cloned()) };
    let nbchan = get("nbchan").and_then(|v| v.scalar()).ok_or("EEGLAB: no nbchan")? as usize;
    let pnts = get("pnts").and_then(|v| v.scalar()).ok_or("EEGLAB: no pnts")? as usize;
    let trials = get("trials").and_then(|v| v.scalar()).unwrap_or(1.0).max(1.0) as usize;
    let srate = get("srate").and_then(|v| v.scalar()).ok_or("EEGLAB: no srate")?;
    let mut labels = Vec::new();
    if let Some(cl) = get("chanlocs") { for i in 0..nbchan { labels.push(cl.field(i, "labels").and_then(|l| l.text()).map(|t| t.trim().to_string()).unwrap_or_else(|| format!("ch{}", i + 1))); } } else { labels = (1..=nbchan).map(|i| format!("ch{i}")).collect(); }
    let mut events = Vec::new();
    if let Some(ev) = get("event") { let n: usize = ev.dims().iter().product(); for i in 0..n { let ty = ev.field(i, "type").map(|t| t.text().map(String::from).unwrap_or_else(|| t.scalar().map(|x| x.to_string()).unwrap_or_default())).unwrap_or_default(); if let Some(lat) = ev.field(i, "latency").and_then(|l| l.scalar()) { events.push((ty, lat)); } } }
    let data = get("data").ok_or("EEGLAB: no data field")?;
    let (fdt, inline) = match &data {
        matfile::MatVal::Char { text, .. } => { let p = std::path::Path::new(path).with_file_name(text.trim()); let need = (nbchan * pnts * trials * 4) as u64; let have = std::fs::metadata(&p).map_err(|e| format!("{}: {e}", p.display()))?.len(); if have != need { return Err(format!("{}: {have} bytes != nbchan×pnts×trials×4 = {need} (refusing to guess the layout)", p.display())); } (Some(p), None) }
        matfile::MatVal::Num { re, .. } => (None, Some(re.clone())),
        _ => return Err("EEGLAB: `data` is neither a file name nor a numeric matrix".into()),
    };
    Ok(EegLab { nbchan, pnts: pnts * trials, srate, labels, events, fdt, inline })
}
impl EegLab {
    /// channels × samples for [a, b) (sample indices; clipped to the recording)
    pub fn span(&self, a: usize, b: usize) -> Result<Vec<Vec<f64>>, String> {
        let (a, b) = (a.min(self.pnts), b.min(self.pnts)); let n = b.saturating_sub(a); let mut out = vec![Vec::with_capacity(n); self.nbchan];
        if let Some(d) = &self.inline { for t in a..b { for c in 0..self.nbchan { out[c].push(d[t * self.nbchan + c]); } } return Ok(out); }
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(self.fdt.as_ref().unwrap()).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start((a * self.nbchan * 4) as u64)).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; n * self.nbchan * 4]; f.read_exact(&mut buf).map_err(|e| e.to_string())?;
        for (k, ch) in buf.chunks_exact(4).enumerate() { out[k % self.nbchan].push(f32::from_le_bytes(ch.try_into().unwrap()) as f64); }
        Ok(out)
    }
}
/// 2026-11-26 (streaming, capless handled properly): EDF / BDF spans measured with the same Welch path, per SAMPLING-RATE GROUP (each group one Raw recording at
/// its own rate; nothing resampled or dropped). Only the records a span covers are read (edf.rs read_span) — memory = the span, never the recording.
fn edf_span_measures(e: &edf::Edf, id: &str, t0: f64, t1: f64, bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<Vec<SpanMeasure>, String> {
    let data = e.read_span(t0, t1)?;
    let mut groups: std::collections::BTreeMap<u64, Vec<usize>> = std::collections::BTreeMap::new();
    for (i, s) in e.signals.iter().enumerate() { if !s.is_annotation { groups.entry(s.fs.to_bits()).or_default().push(i); } }
    let mut out = Vec::new();
    for (bits, idx) in groups {
        let fs = f64::from_bits(bits);
        let raw = EEGData::Raw { channels: idx.iter().map(|&i| ChannelData { name: e.signals[i].label.clone(), data: data[i].clone(), unit: e.signals[i].unit.clone() }).collect(), sample_rate: fs as f32, start_time: None };
        let mut m = measure_spans(&raw, &[MeasureSpan { id: format!("{id}@{fs}Hz"), start_s: 0.0, end_s: t1 - t0 }], bands, segment_seconds)?;
        for bp in m.spans[0].band_powers.iter_mut() { bp.time_window = Some(TimeWindow { start: t0 as f32, end: t1 as f32 }); }
        out.push(m.spans.remove(0));
    }
    Ok(out)
}
fn measure_edf(path: &str, items: &[MeasureSpan], bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<MeasureResult, String> {
    let e = edf::open(path)?; let mut spans = Vec::new();
    for it in items { spans.extend(edf_span_measures(&e, &it.id, it.start_s, it.end_s, bands, segment_seconds)?); }
    let rates: std::collections::BTreeSet<String> = e.signals.iter().filter(|s| !s.is_annotation).map(|s| format!("{}", s.fs)).collect();
    Ok(MeasureResult { sample_rate: e.signals.iter().find(|s| !s.is_annotation).map(|s| s.fs as f32).unwrap_or(f32::NAN), spans, note: format!("{} {} streamed natively ({} records of {} s; rate groups {:?} Hz); Welch per span per rate group", if e.bdf { "BDF" } else { "EDF" }, path, e.records, e.record_s, rates) })
}
/// WHOLE-recording band powers in constant memory: 60 s processing chunks (a granularity, not a cap — every sample is used), Welch per chunk, aggregated per
/// (channel, band) as the segment-weighted mean absolute power; relative power = 100 · Σ absolute / Σ total (total = 0.5–45 Hz, the measure_spans definition).
fn edf_whole_band_powers(e: &edf::Edf, bands: &[FrequencyBand]) -> Result<Vec<BandPower>, String> {
    let dur = e.duration_s(); let mut spans = Vec::new(); let mut t = 0.0;
    while t < dur { let t1 = (t + 60.0).min(dur); spans.extend(edf_span_measures(e, "chunk", t, t1, bands, None)?); t = t1; }
    Ok(aggregate_chunks(spans, dur))
}
/// Segment-weighted aggregation of per-chunk Welch band powers into whole-recording values (absolute = Σ abs·n / Σ n; relative = 100 · Σ abs·n / Σ total·n).
fn aggregate_chunks(spans: Vec<SpanMeasure>, dur: f64) -> Vec<BandPower> {
    let mut acc: std::collections::BTreeMap<(String, String), (f64, f64, f64, BandPower)> = std::collections::BTreeMap::new();   // (abs·n, total·n, n, template)
    {
        for sp in spans {
            let n = sp.n_segments as f64; if n == 0.0 { continue; }
            for bp in sp.band_powers { let total = if bp.relative_power > 0.0 { bp.absolute_power as f64 * 100.0 / bp.relative_power as f64 } else { 0.0 };
                let k = (bp.channel.clone(), format!("{:?}", bp.band)); let ent = acc.entry(k).or_insert((0.0, 0.0, 0.0, bp.clone()));
                ent.0 += bp.absolute_power as f64 * n; ent.1 += total * n; ent.2 += n; }
        }
    }
    acc.into_values().map(|(a, tt, n, mut bp)| { bp.absolute_power = (a / n) as f32; bp.relative_power = if tt > 0.0 { (100.0 * a / tt) as f32 } else { 0.0 }; bp.time_window = Some(TimeWindow { start: 0.0, end: dur as f32 }); bp }).collect()
}

/// 2026-11-27: GDF spans, per sampling-rate group (whole records covering the span; record granularity stated in the note).
fn gdf_span_measures(g: &gdf::Gdf, id: &str, t0: f64, t1: f64, bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<Vec<SpanMeasure>, String> {
    let data = g.read_span(t0, t1)?;
    let mut groups: std::collections::BTreeMap<u64, Vec<usize>> = std::collections::BTreeMap::new();
    for (i, s) in g.signals.iter().enumerate() { groups.entry(s.fs.to_bits()).or_default().push(i); }
    let mut out = Vec::new();
    for (bits, idx) in groups {
        let fs = f64::from_bits(bits);
        let raw = EEGData::Raw { channels: idx.iter().map(|&i| ChannelData { name: g.signals[i].label.clone(), data: data[i].clone(), unit: g.signals[i].unit.clone() }).collect(), sample_rate: fs as f32, start_time: None };
        let len_s = data.get(idx[0]).map(|d| d.len() as f64 / fs).unwrap_or(0.0);
        let mut m = measure_spans(&raw, &[MeasureSpan { id: format!("{id}@{fs}Hz"), start_s: 0.0, end_s: len_s }], bands, segment_seconds)?;
        for bp in m.spans[0].band_powers.iter_mut() { bp.time_window = Some(TimeWindow { start: t0 as f32, end: t1 as f32 }); }
        out.push(m.spans.remove(0));
    }
    Ok(out)
}
fn measure_gdf(path: &str, items: &[MeasureSpan], bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<MeasureResult, String> {
    let g = gdf::open(path)?; let mut spans = Vec::new();
    for it in items { spans.extend(gdf_span_measures(&g, &it.id, it.start_s, it.end_s, bands, segment_seconds)?); }
    Ok(MeasureResult { sample_rate: g.signals.first().map(|s| s.fs as f32).unwrap_or(f32::NAN), spans, note: format!("{} read natively in whole records of {} s (a span is widened to whole records); per sampling-rate group", g.version, g.record_s) })
}

/// 2026-11-27: BrainVision spans — each item's samples are read alone from the .eeg (seek; constant memory), then the shared Welch measure.
fn measure_brainvision(path: &str, items: &[MeasureSpan], bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<MeasureResult, String> {
    let bv = brainvision::open(path)?; let mut spans = Vec::with_capacity(items.len());
    for it in items {
        let (a, b) = ((it.start_s * bv.fs).floor().max(0.0) as u64, (it.end_s * bv.fs).floor().max(0.0) as u64);
        let data = bv.read_span(a, b)?;
        let raw = EEGData::Raw { channels: bv.channels.iter().zip(data).map(|(c, d)| ChannelData { name: c.name.clone(), data: d, unit: c.unit.clone() }).collect(), sample_rate: bv.fs as f32, start_time: None };
        let mut m = measure_spans(&raw, &[MeasureSpan { id: it.id.clone(), start_s: 0.0, end_s: it.end_s - it.start_s }], bands, segment_seconds)?;
        spans.push(m.spans.remove(0));
    }
    Ok(MeasureResult { sample_rate: bv.fs as f32, spans, note: format!("BrainVision {} read natively span by span; Welch as measure_spans", bv.fmt) })
}

fn measure_eeglab(path: &str, items: &[MeasureSpan], bands: &[FrequencyBand], segment_seconds: Option<f32>) -> Result<MeasureResult, String> {
    let r = read_eeglab(path)?; let fs = r.srate; let mut spans = Vec::with_capacity(items.len());
    for it in items {
        let (a, b) = ((it.start_s * fs).floor().max(0.0) as usize, (it.end_s * fs).floor() as usize);
        let data = r.span(a, b)?;
        let raw = EEGData::Raw { channels: r.labels.iter().zip(data).map(|(n, d)| ChannelData { name: n.clone(), data: d, unit: "uV".into() }).collect(), sample_rate: fs as f32, start_time: None };
        let one = MeasureSpan { id: it.id.clone(), start_s: 0.0, end_s: it.end_s - it.start_s };
        let mut m = measure_spans(&raw, &[one], bands, segment_seconds)?;
        for bp in m.spans[0].band_powers.iter_mut() { bp.time_window = Some(TimeWindow { start: it.start_s as f32, end: it.end_s as f32 }); }
        spans.push(m.spans.remove(0));
    }
    Ok(MeasureResult { sample_rate: fs as f32, spans, note: format!("EEGLAB {} read natively ({} ch, {} samples, {} events); Welch per span", path, r.nbchan, r.pnts, r.events.len()) })
}

#[cfg(test)]
mod electrode_layout_tests {
    use super::*;
    #[test]
    fn names_give_grid_positions_and_other_labels_none() {
        assert_eq!(electrode_position("EEG Fp1-REF"), Some((0, -1)));
        assert_eq!(electrode_position("Cz"), Some((4, 0)));
        assert_eq!(electrode_position("T3"), electrode_position("T7"));
        assert_eq!(electrode_position("C4"), Some((4, 2)));
        assert_eq!(electrode_position("EOG1"), None);
        assert_eq!(electrode_position("A1"), None);
        assert_eq!(electrode_position("GRID12"), None);
    }
}
