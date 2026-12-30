//! BCIPipeline — Pipeline #119
//!
//! Brain-Computer Interface signal processing: neural spike sorting, motor
//! imagery decoding, cognitive state estimation, and BCI command generation
//! from invasive (ECoG, sEEG, Utah array) and non-invasive (EEG, fNIRS) recordings.
//!
//! DISTINCT FROM:
//!   - EEG (108): passive brain monitoring, sleep staging, seizure detection.
//!     BCI (119) specializes in INTENT DECODING and CONTROL:
//!     - Motor imagery → robot/prosthetic joint commands
//!     - Spike sorting for single-unit neural activity
//!     - Real-time decoding loop with feedback
//!     - P300/SSVEP/ERN for active BCI paradigms
//!     - Closed-loop neurostimulation
//!
//! CROSS-LINKS:
//!   108 (EEG)      → EEG features feed BCI decoder
//!   119 (self)     → extended from EEG via ExtendedFromEEG edge
//!   121 (Kine)     → decoded commands drive kinematic chains
//!   122 (Control)  → BCI commands feed control systems
//!   109 (3D)       → avatar/prosthetic control in 3D scene
//!
//! STORAGE: ZSEI containers under /Modalities/BCI/

#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/graph_export.rs"]
mod graph_export; // 2026-12-05: GraphML / Cytoscape JSON / TSV views of a stored graph (ExportProduct)
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/electrodes.rs"]
mod electrodes; // 2026-12-15: 10-20 / 10-10 electrode names -> cortical area and side
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../eeg/edf.rs"]
#[allow(dead_code)]
mod edf; // 2026-12-16: the EEG crate's native EDF / EDF+ / BDF reader, shared by path (one reader, not a copy)
#[path = "../eeg/gdf.rs"]
#[allow(dead_code)]
mod gdf; // 2026-12-16: the EEG crate's native GDF 2.x reader
#[path = "../eeg/brainvision.rs"]
#[allow(dead_code)]
mod brainvision; // 2026-12-17: the EEG crate's native BrainVision reader
mod csp; // 2026-12-17: common spatial patterns for two-class motor imagery
mod bci_read; // 2026-12-16: Analyze over EEG with markers (markers -> epochs -> measured band power -> leave-one-out decode)
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // E10: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // E10: yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BCIModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Full analysis of a BCI recording session
    Analyze {
        data: BCIDataSource,
        decode_motor_imagery: bool,
        sort_spikes: bool,
        estimate_cognitive_state: bool,
        extract_p300: bool,
        extract_ssvep: bool,
        /// 2026-12-16: the annotation texts (or status-channel codes, written as numbers) that are trial cues, as the PROTOCOL states them. Empty: GDF cue events, else EDF+ annotations that state a duration.
        #[serde(default)]
        cue_labels: Vec<String>,
        /// 2026-12-16: the epoch window as offsets in seconds from each cue, as the PROTOCOL states it (it is not in the file). Absent: the marker's own duration, else the gap to the next marker.
        #[serde(default)]
        epoch_window_s: Option<(f64, f64)>,
        /// 2026-12-17: the baseline window as offsets in seconds from each cue (for example -2.0 to -0.5), as the PROTOCOL states it. With it each epoch carries its ERSP in dB.
        #[serde(default)]
        baseline_window_s: Option<(f64, f64)>,
        /// 2026-12-17: for a P300 recording, which cue labels are TARGET stimuli, as the protocol states it
        #[serde(default)]
        target_labels_stated: Vec<String>,
        /// 2026-12-17: for an SSVEP recording, the stimulation frequencies, as the protocol states them
        #[serde(default)]
        stimulus_frequencies_hz: Vec<f32>,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: BCIAnalysisResult,
        project_id: u64,
        /// 2026-12-16: run the labellers that propose a brain region or a decoded class (model proposals, strength-N voted); default false (no model call)
        #[serde(default)]
        judge: bool,
    },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the same id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
        #[serde(default)]
        judge: bool,
    },
    /// Update graph with new decoded commands
    UpdateGraph {
        graph_id: u64,
        new_commands: Vec<BCICommandUpdate>,
        project_id: u64,
    },
    /// Sort spikes from raw electrode data (Utah array, Neuropixels, ECoG)
    SortSpikes {
        raw_data: SpikeRawData,
        electrode_geometry: ElectrodeGeometry,
        method: SpikeSortingMethod,
        detect_threshold_std: f32,
        /// 2026-12-02: judge each unit type the ISI rule NOMINATES (strength-N yes/no on the unit's measured statistics). Default false: the rule's nomination is
        /// reported as a nomination (`unit_type_basis`).
        #[serde(default)]
        judge: bool,
    },
    /// Decode motor imagery from EEG/ECoG features
    DecodeMotorImagery {
        features: MotorImageryFeatures,
        paradigm: MotorImaginaryParadigm,
        decoder_type: DecoderType,
        target_dof: u32,
        /// trials with known labels to fit the decoder on; without them nothing is decoded
        #[serde(default)]
        training: Vec<LabelledTrial>,
    },
    /// Extract P300 component (event-related potential)
    ExtractP300 {
        epochs: Vec<ERPEpoch>,
        stimulus_onset_ms: f32,
        target_labels: Vec<bool>,
    },
    /// Extract SSVEP response (steady-state visually evoked potential)
    ExtractSSVEP {
        epoch: Vec<f32>,
        sample_rate_hz: u32,
        stimulus_frequencies_hz: Vec<f32>,
        channel_indices: Vec<usize>,
        /// one signal per channel; needed when `channel_indices` selects channels
        #[serde(default)]
        channels: Vec<Vec<f32>>,
        /// 2026-12-02: judge the detection the SNR > 1.5 rule NOMINATES (strength-N yes/no on the measured powers). Default false.
        #[serde(default)]
        judge: bool,
    },
    /// Run closed-loop neurostimulation update
    ClosedLoopUpdate {
        graph_id: u64,
        decoded_state: DecodedNeuralState,
        feedback_type: FeedbackType,
    },
    /// Estimate high-level cognitive state from neural features
    EstimateCognitiveState {
        features: CognitiveFeatures,
        state_model: CognitiveStateModel,
        /// E10 §A 46 (2026-12-01): cognitive-state CLAIMS to judge (e.g. "high mental workload", "fatigue", "flow"). Each is judged
        /// strength-N yes/no against the PUBLISHED indices; verdicts are UNVALIDATED until labelled data exists (a recorded DATA gap).
        #[serde(default)]
        claims: Vec<String>,
    },
    /// Calibrate decoder from labeled training data
    CalibrateDecoder {
        training_data: Vec<CalibrationTrial>,
        paradigm: MotorImaginaryParadigm,
        decoder_type: DecoderType,
    },
    /// Generate BCI command from decoded neural state
    GenerateCommand {
        graph_id: u64,
        decoded_state: DecodedNeuralState,
        command_space: CommandSpace,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: BCIGraphQuery,
    },
    /// Get full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: BCISemanticHook,
    },
    /// Export BCI products
    ExportProduct {
        graph_id: u64,
        format: BCIExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: BCIDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<BCIHeadlessOp>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIDataSource {
    /// EEG recording with BCI paradigm markers
    EEGWithMarkers {
        file_path: String,
        format: BCIFileFormat,
        marker_channel: String,
        paradigm: BCIParadigm,
    },
    /// Invasive neural recording (Utah array, Neuropixels, ECoG, sEEG)
    InvasiveNeural {
        file_path: String,
        format: BCIFileFormat,
        recording_type: InvasiveRecordingType,
        electrode_count: u32,
        sample_rate_hz: u32,
    },
    /// fNIRS (functional near-infrared spectroscopy)
    FNIRS {
        file_path: String,
        format: BCIFileFormat,
        channel_count: u32,
        wavelengths_nm: Vec<u32>,
    },
    /// Combined EEG + EMG (hybrid BCI)
    EEG_EMG_Combined {
        eeg_file: String,
        emg_file: String,
        format: BCIFileFormat,
        eeg_channels: u32,
        emg_channels: u32,
    },
    /// Pre-processed features (from EEG pipeline 108 or external)
    PreprocessedFeatures {
        feature_file: String,
        feature_type: BCIFeatureType,
        sample_rate_hz: f32,
        channel_labels: Vec<String>,
    },
    /// Simulation / synthetic data for testing
    Synthetic {
        paradigm: BCIParadigm,
        class_labels: Vec<String>,
        trial_count: u32,
        snr_db: f32,
    },
    /// Live stream from BCI hardware
    LiveHardware {
        endpoint: String,
        hardware: BCIHardware,
        channel_count: u32,
        sample_rate_hz: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIFileFormat { EDF, BDF, GDF, SET_EEGLAB, XDF, MAT, HDF5, NPZ, NWB, OpenEphys, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIParadigm {
    MotorImagery,
    P300_Speller,
    SSVEP,
    ERN,                    // error-related negativity
    NIRS_HemoResponse,
    ECoG_HighGamma,
    SpikeDecoding,
    NeuralContinuous,       // continuous position/velocity decoding
    Hybrid_MI_SSVEP,
    Passive_Mental_State,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InvasiveRecordingType {
    UtahArray,      // 96/128-electrode Utah MEA
    Neuropixels,    // high-density silicon probe
    ECoG,           // electrocorticography (surface)
    SEEG,           // stereo-EEG (depth)
    Microwire,      // microwire bundles
    TDT_Omniplex,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BCIFeatureType {
    #[default] ERSP,    // event-related spectral perturbation
    CSP,                // common spatial patterns
    MFCC,
    PowerBands,         // delta/theta/alpha/beta/gamma power
    HighGamma,          // 70-150 Hz
    PhaseAmplitude,
    Connectivity,
    Raw,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIHardware {
    Emotiv_EPOC, OpenBCI_Ultracortex, Muse, Neurosky,
    BrainProducts_actiCHamp, Biosemi_ActiveTwo, ANT_Neuro,
    g_tec_g_USBamp, Ripple_Grapevine, BlackRock_Neuroport,
    Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// PROCESSING TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpikeRawData {
    pub raw_voltage: Vec<Vec<f32>>,    // [channel][sample]
    pub sample_rate_hz: u32,
    pub channel_ids: Vec<String>,
    pub duration_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ElectrodeGeometry {
    pub electrode_count: u32,
    pub positions_um: Vec<[f32; 3]>,   // x, y, z in microns
    pub array_type: String,
    pub pitch_um: f32,
    pub shank_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SpikeSortingMethod {
    #[default] Kilosort2, Kilosort3, MountainSort, SpyKING_CIRCUS,
    TSPD, IronClust, Wave_Clus, Manual, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelledTrial {
    pub label: String,
    pub features: MotorImageryFeatures,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotorImageryFeatures {
    pub epoch_id: u64,
    pub channel_labels: Vec<String>,
    pub ersp_db: Vec<Vec<f32>>,                 // [channel][freq_band]
    pub csp_features: Vec<f32>,
    /// CSP features from filters fitted on ALL trials of the recording, this one included: for describing the recording. No decoder reads them
    /// (`feature_vector` and `CalibrateDecoder` use `csp_features`, which a caller supplies), because a leave-one-out score over them would be inflated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub csp_descriptive: Vec<f32>,
    pub power_bands: HashMap<String, Vec<f32>>, // band_name → [channel]
    pub high_gamma_power: Vec<f32>,             // per channel
    pub alpha_band_power: Vec<f32>,
    pub beta_band_power: Vec<f32>,
    pub epoch_start_sec: f32,
    pub epoch_duration_sec: f32,
    pub trial_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MotorImaginaryParadigm {
    #[default] LeftRight,
    FootTongue,
    FourClass,                  // left/right/foot/tongue
    SixDOF,                     // 6 degrees of freedom
    ContinuousKinematics,
    GraspRelease,
    CustomDoF(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DecoderType {
    #[default] LDA,             // linear discriminant analysis
    SVM_RBF, SVM_Linear,
    FBCSP,                      // filter bank CSP
    RIEMANNIAN,                 // Riemannian geometry
    EEGNet,                     // compact CNN for EEG
    ShallowConvNet,
    DeepConvNet,
    LSTM_Decoder,
    Ridge_Regression,           // for continuous decoding
    KalmanFilter,               // for velocity decoding
    PopulationVector,           // for spike-based decoding
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ERPEpoch {
    pub epoch_id: u64,
    pub data: Vec<Vec<f32>>,       // [channel][sample]
    pub sample_rate_hz: u32,
    pub baseline_start_ms: f32,
    pub stimulus_onset_ms: f32,
    pub epoch_end_ms: f32,
    pub channel_labels: Vec<String>,
    pub is_target: bool,
    pub stimulus_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DecodedNeuralState {
    pub state_id: u64,
    pub timestamp_sec: f64,
    pub decoded_class: Option<String>,
    pub class_probabilities: HashMap<String, f32>,
    pub continuous_output: Vec<f32>,       // for regression decoders
    pub cognitive_state: Option<String>,
    pub mental_workload: Option<f32>,
    pub attention_level: Option<f32>,
    pub fatigue_index: Option<f32>,
    pub decoder_state: DecoderStateType,
    pub confidence_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DecoderStateType { #[default] Idle, Imagining, Executing, ErrorState, Unknown }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FeedbackType {
    #[default] Visual, Auditory, Tactile, Haptic, Proprioceptive, None
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CognitiveFeatures {
    pub frontal_theta_power: f32,
    pub parietal_alpha_power: f32,
    pub prefrontal_beta_power: f32,
    pub occipital_alpha_power: f32,
    pub frontal_asymmetry_alpha: f32,  // F4-F3 alpha power difference
    pub p300_amplitude_uv: Option<f32>,
    pub n200_amplitude_uv: Option<f32>,
    pub contingent_negative_variation: Option<f32>,
    pub theta_alpha_ratio: f32,
    pub sample_entropy: f32,
    pub permutation_entropy: f32,
    pub hjorth_activity: f32,
    pub hjorth_mobility: f32,
    pub hjorth_complexity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CognitiveStateModel {
    #[default] ThreeDimensional,    // arousal-valence-engagement
    WorkloadNASA,                   // NASA-TLX inspired
    EngagementIndex,                // beta/(alpha+theta)
    MindWandering,
    FlowState,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CalibrationTrial {
    pub trial_id: u64,
    pub features: MotorImageryFeatures,
    pub true_label: String,
    pub cue_onset_sec: f32,
    pub response_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CommandSpace {
    #[default] DiscreteClasses,
    ContinuousXY,
    ContinuousXYZ,
    SixDOF,
    RobotJointAngles { joint_count: u32 },
    ProtheticGrip,
    WheelchairNavigation,
    CursorControl,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCICommandUpdate {
    pub decoded_state: DecodedNeuralState,
    pub generated_command: Option<BCICommand>,
    pub timestamp_sec: f64,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A brain region and the channels recorded in it
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIRegion {
    pub region: String,
    pub channel_ids: Vec<String>,
}

/// A physiological connection between two named regions
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIRegionConnection {
    pub region_a: String,
    pub region_b: String,
    pub basis: String,
}

/// A tuning result of one unit
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCITuning {
    pub unit_id: u64,
    pub variable: String,
    pub preferred_value: Option<f64>,
    pub basis: String,
}

/// A unit phase-locked to an LFP band
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIPhaseLock {
    pub unit_id: u64,
    pub band_id: u64,
    pub phase_locking_value: Option<f32>,
    pub basis: String,
}

/// An error-related potential and the epoch it followed
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIErrorTie {
    pub erp_component_id: u64,
    pub epoch_id: u64,
}

/// The signals a cognitive-state estimate was computed from
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIStateFeatures {
    pub estimate_id: u64,
    pub signal_ids: Vec<u64>,
}

/// A decoded output and the command it drove
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIAction {
    pub output_id: u64,
    pub command_id: u64,
}

/// Ties a decoder or a recording system states
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BCIStatedLinks {
    pub regions: Vec<BCIRegion>,
    pub region_connections: Vec<BCIRegionConnection>,
    pub tuning: Vec<BCITuning>,
    pub phase_locking: Vec<BCIPhaseLock>,
    pub error_ties: Vec<BCIErrorTie>,
    pub state_features: Vec<BCIStateFeatures>,
    pub actions: Vec<BCIAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCIAnalysisResult {
    /// 2026-12-16: the session this recording belongs to, as the SOURCE states it (never made up from a file name or a UI stream id)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// 2026-12-16: the latency window, in seconds, a command and its effect may be apart, as the source states it. A MEASURED closed-loop latency is not a window and is kept apart (`closed_loop_latency_ms`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_window_s: Option<f64>,
    pub analysis_id: u64,
    pub source_description: String,
    pub session_duration_sec: f32,
    pub paradigm: Option<BCIParadigm>,
    pub electrode_count: u32,
    pub sample_rate_hz: u32,

    // NEURAL SIGNALS
    pub neural_signals: Vec<NeuralSignal>,
    pub spike_units: Vec<SpikeUnit>,
    pub spike_trains: Vec<SpikeTrain>,
    pub lfp_bands: Vec<LFPBand>,

    // MOTOR IMAGERY
    pub motor_imagery_epochs: Vec<MotorImageryEpoch>,
    pub decoded_motor_outputs: Vec<DecodedMotorOutput>,
    pub csp_components: Vec<CSPComponent>,

    // ERP
    pub p300_responses: Vec<P300Response>,
    pub ssvep_responses: Vec<SSVEPResponse>,
    pub erp_components: Vec<ERPComponent>,

    // COGNITIVE STATE
    pub cognitive_states: Vec<CognitiveStateEstimate>,

    // BCI COMMANDS
    pub bci_commands: Vec<BCICommand>,
    pub command_accuracy: Option<f32>,
    pub information_transfer_rate_bpm: Option<f32>,

    // DECODER
    pub decoder_calibration: Option<DecoderCalibration>,

    // CLOSED LOOP
    pub feedback_events: Vec<FeedbackEvent>,
    pub closed_loop_latency_ms: Option<f32>,

    // METADATA
    pub subject_id: Option<String>,
    pub session_date: Option<String>,
    pub electrode_labels: Vec<String>,
    pub impedances_kohm: Vec<f32>,
    pub processing_notes: Vec<String>,
    /// fork H 2026-12-03: ties no other field carries
    #[serde(default)]
    pub stated_links: BCIStatedLinks,
}

// ─────────────────────────────────────────────────────────────────────────────
// CORE DATA TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NeuralSignal {
    pub signal_id: u64,
    pub channel_id: String,
    pub channel_index: u32,
    pub signal_type: NeuralSignalType,
    pub electrode_location: Option<BrainRegion>,
    pub spike_count: u32,
    pub mean_firing_rate_hz: f32,
    pub snr_db: f32,
    pub recording_quality: RecordingQuality,
    pub spectral_power: HashMap<String, f32>,  // band → power_db
    pub phase_locking_value: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NeuralSignalType {
    #[default] LFP,        // local field potential
    SingleUnit,            // isolated single neuron
    MultiUnit,             // multi-unit activity
    ECoG_BroadBand,
    EEG_Scalp,
    FNIRS_HbO,             // oxygenated hemoglobin
    FNIRS_HbR,             // deoxygenated hemoglobin
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BrainRegion {
    #[default] Unknown,
    M1,                    // primary motor cortex
    S1,                    // somatosensory cortex
    PMC,                   // premotor cortex
    SMA,                   // supplementary motor area
    PFC,                   // prefrontal cortex
    DLPFC,                 // dorsolateral PFC
    PPC,                   // posterior parietal cortex
    V1, V2, MT,            // visual areas
    BrocalArea,
    Hippocampus,
    Amygdala,
    Cerebellum,
    Thalamus,
    STG,                   // superior temporal gyrus
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RecordingQuality { #[default] Poor, Marginal, Good, Excellent }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpikeUnit {
    pub unit_id: u64,
    pub channel_id: String,
    pub unit_type: SpikeUnitType,
    /// 2026-12-02: how `unit_type` was reached (the ISI rule's nomination, or the judged verdict)
    #[serde(default)]
    pub unit_type_basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_type_judgement: Option<serde_json::Value>,
    pub mean_firing_rate_hz: f32,
    pub interspike_interval_mean_ms: f32,
    pub interspike_interval_cv: f32,        // coefficient of variation
    pub waveform_mean: Vec<f32>,            // mean spike waveform
    pub waveform_std: Vec<f32>,
    pub isolation_quality: IsolationQuality,
    pub preferred_direction: Option<[f32; 3]>,  // for directionally tuned neurons
    pub tuning_depth: Option<f32>,
    pub brain_region: BrainRegion,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SpikeUnitType {
    #[default] Regular,       // regular spiking, likely pyramidal
    FastSpiking,              // interneurons
    BurstSpiking,
    MultiUnit,
    Noise,
    /// 2026-12-02: no rule nominated a type, or the nomination was judged NO (the old fallback asserted `Regular` for every other unit)
    Unclassified,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IsolationQuality {
    #[default] Poor,          // label noise
    Marginal,                 // some contamination
    Good,                     // well isolated
    Excellent,                // clear isolation
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpikeTrain {
    pub train_id: u64,
    pub unit_id: u64,
    pub spike_times_sec: Vec<f64>,
    pub start_sec: f64,
    pub end_sec: f64,
    pub firing_rate_hz: f32,
    pub burst_events: Vec<BurstEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BurstEvent {
    pub burst_id: u64,
    pub start_sec: f64, pub end_sec: f64,
    pub spike_count: u32,
    pub intra_burst_rate_hz: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LFPBand {
    pub band_id: u64,
    pub channel_id: String,
    pub band_name: String,             // "delta", "theta", "alpha", "beta", "gamma", "high_gamma"
    pub freq_min_hz: f32, pub freq_max_hz: f32,
    pub mean_power_db: f32,
    pub power_time_series: Vec<f32>,   // power in windows
    pub event_related_change: Option<f32>,  // ERSD in percent
    pub phase_locking_to_band: HashMap<String, f32>,  // band → PLV
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotorImageryEpoch {
    pub epoch_id: u64,
    pub trial_index: u32,
    pub cue_label: String,
    pub cue_onset_sec: f32,
    pub epoch_start_sec: f32,
    pub epoch_end_sec: f32,
    pub features: MotorImageryFeatures,
    pub decoded_label: Option<String>,
    pub correct: Option<bool>,
    pub reaction_time_ms: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DecodedMotorOutput {
    pub output_id: u64,
    pub epoch_id: u64,
    pub timestamp_sec: f64,
    pub decoded_class: String,
    pub class_probabilities: HashMap<String, f32>,
    pub continuous_output: Vec<f32>,    // for continuous decoding (position/velocity)
    pub decoder_type: DecoderType,
    pub is_correct: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CSPComponent {
    pub component_id: u64,
    pub component_index: u32,
    pub spatial_filter: Vec<f32>,      // channel weights
    pub associated_class: String,
    pub explained_variance: f32,
    pub discriminability: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct P300Response {
    pub response_id: u64,
    pub epoch_id: u64,
    pub is_target: bool,
    pub p300_amplitude_uv: f32,
    pub p300_latency_ms: f32,
    pub n200_amplitude_uv: Option<f32>,
    pub n200_latency_ms: Option<f32>,
    pub erp_waveform: Vec<f32>,        // averaged ERP time series
    pub detection: bool,
    /// The amplitude `detection` was decided against: the median P300 amplitude of the epochs supplied to the call (absent when none was measured).
    #[serde(default)]
    pub detection_threshold_uv: Option<f32>,
    /// Where the P300 and N200 of this response were read from: the channel labelled Pz when the epoch names one, else the channel average.
    #[serde(default)]
    pub p300_basis: String,
    pub channel_contributions: HashMap<String, f32>,  // channel → its baseline-corrected maximum in the P300 window
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SSVEPResponse {
    pub response_id: u64,
    pub stimulus_freq_hz: f32,
    pub response_freq_hz: f32,
    pub snr_ratio: f32,
    pub harmonics: Vec<(f32, f32)>,    // (freq_hz, power_db)
    pub channel_weights: Vec<f32>,
    pub detected: bool,
    /// 2026-12-02: absent — there is no stimulus onset reference to measure a phase lag against (the old value was `atan2(autocorrelation, 1)`, not a phase)
    #[serde(default)]
    pub phase_lag_ms: Option<f32>,
    /// how `detected` was reached
    #[serde(default)]
    pub detection_basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection_judgement: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ERPComponent {
    pub component_id: u64,
    pub component_name: String,        // "P300", "N200", "N400", "LRP", "ERN", "CNV"
    pub latency_ms: f32,
    pub amplitude_uv: f32,
    pub polarity: ERPPolarity,
    pub scalp_distribution: Vec<(String, f32)>,  // (channel_label, amplitude)
    pub functional_significance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ERPPolarity { #[default] Positive, Negative }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CognitiveStateEstimate {
    pub estimate_id: u64,
    pub timestamp_sec: f64,
    pub window_duration_sec: f32,
    // 2026-11-26 (EDITED; compiles 2026-12-14): only PUBLISHED indices, as raw values — the previous 0–1 scalings, fixed-weight composites (attention 0.6/0.4, fatigue
    // 0.4/0.4/-0.2/+0.2, arousal 0.6/0.4, vigilance 0.8/0.2) and threshold booleans (flow / mind-wandering) were invented and are removed (absent = None).
    /// θ/α power ratio (raw; a workload correlate — NOT scaled to 0–1)
    pub mental_workload: f32,
    /// engagement index β/(α+θ) (Pope et al. 1995), raw; None when α+θ = 0
    #[serde(default)]
    pub attention_level: Option<f32>,
    #[serde(default)]
    pub vigilance: Option<f32>,
    #[serde(default)]
    pub fatigue_index: Option<f32>,
    /// frontal alpha asymmetry as measured (sign: right > left → negative), raw — not clamped
    pub emotional_valence: f32,
    #[serde(default)]
    pub arousal: Option<f32>,
    #[serde(default)]
    pub mind_wandering: Option<bool>,
    #[serde(default)]
    pub flow_state: Option<bool>,
    pub model_used: String,
    pub raw_features: CognitiveFeatures,
    /// E10 §A 46: judged claims (claim, verdict record, validation status). Empty = no claim asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCICommand {
    pub command_id: u64,
    pub timestamp_sec: f64,
    pub command_type: BCICommandType,
    pub target_modality: String,       // "robotics", "prosthetic", "cursor", "wheelchair"
    pub target_node_ids: Vec<u64>,     // graph nodes (kinematics/control) this commands
    pub command_values: Vec<f32>,      // joint angles, velocities, or discrete class index
    pub command_space: CommandSpace,
    pub decoded_from_epoch_id: Option<u64>,
    pub latency_ms: Option<f32>,
    pub executed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BCICommandType {
    #[default] DiscreteClass,
    ContinuousPosition,
    ContinuousVelocity,
    JointAngle,
    GripType,
    NavigationWaypoint,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DecoderCalibration {
    pub calibration_id: u64,
    pub decoder_type: DecoderType,
    pub training_trial_count: u32,
    pub class_labels: Vec<String>,
    pub cross_validated_accuracy: f32,  // CV accuracy
    pub kappa_coefficient: f32,
    pub calibration_date: String,
    pub feature_importance: HashMap<String, f32>,  // feature → importance
    pub confusion_matrix: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FeedbackEvent {
    pub event_id: u64,
    pub timestamp_sec: f64,
    pub feedback_type: FeedbackType,
    pub stimulus: String,
    pub response_command_id: Option<u64>,
    pub correct_feedback: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BCINodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] BCISession,              // root: entire BCI session
    NeuralSignalNode,                   // single channel signal
    SpikeUnitNode,                      // sorted single unit
    SpikeTrainNode,                     // spike train from a unit
    LFPBandNode,                        // band-limited LFP
    MotorImageryEpochNode,             // single MI trial
    DecodedMotorOutputNode,            // decoded MI class or kinematics
    CSPComponentNode,                   // CSP spatial filter
    P300ResponseNode,                   // detected P300
    SSVEPResponseNode,                  // detected SSVEP
    ERPComponentNode,                   // named ERP component
    CognitiveStateNode,                // estimated mental state
    BCICommandNode,                     // generated BCI command
    DecoderCalibrationNode,            // decoder model metadata
    FeedbackEventNode,                  // closed-loop feedback
    ElectrodeNode,                     // single electrode/channel
    BrainRegionNode,                   // anatomical region
    CrossModalCommandRef,              // reference to target system node
    /// fork H 2026-12-03: a class a spatial filter separates
    ClassLabelNode,
    /// fork H 2026-12-03: a variable a unit is tuned to
    TuningNode,
    /// fork H 2026-12-03: a stimulation frequency
    StimulusFrequencyNode,
    /// fork H 2026-12-03: a named brain region
    RegionNode,
    /// fork H 2026-12-03: a CSP spatial filter
    CspFilterNode,
    /// fork H 2026-12-03: an event-related component
    ErrorPotentialNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCIGraphNode {
    pub node_id: u64,
    pub node_type: BCINodeType,
    pub content: String,

    // BCI-SPECIFIC PAYLOAD
    pub channel_id: Option<String>,
    pub brain_region: Option<String>,
    pub timestamp_sec: Option<f64>,
    pub firing_rate_hz: Option<f32>,
    pub amplitude_uv: Option<f32>,
    pub decoded_class: Option<String>,
    pub command_type: Option<String>,
    pub accuracy: Option<f32>,
    pub mental_workload: Option<f32>,
    pub attention_level: Option<f32>,
    /// 2026-12-16: what the source states about a node beyond the typed fields above (session id, time on the session clock, model-proposed and voted labels)
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, serde_json::Value>,

    // UNIVERSAL NODE FIELDS (Section B.2)
    pub provisional: bool,
    pub provisional_status: ProvisionalStatus,
    pub materialized_path: Option<String>,
    pub created_by_step: Option<u32>,
    pub updated_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub keywords: Vec<String>,
    pub embedding_hint: Option<String>,
    pub hotness_score: f32,
    pub source_chunk_index: Option<u32>,
    pub source_start_char: Option<usize>,
    pub source_end_char: Option<usize>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BCIEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── BCI-SPECIFIC ──
    CorrelatesWithIntent,       // neural signal correlates with motor intent
    DrivesMotorAction,          // decoded state drives this motor output
    DecodedFrom,                // command decoded from this epoch/signal
    CommandsRobotJoint,         // command targets robot joint (kinematics)
    ExtendedFromEEG,            // BCI extends EEG pipeline's output
    CalibratedWith,             // decoder calibrated with these trials
    FiredIn,                    // spike fired in this brain region
    PhaseLockedTo,              // LFP band phase-locks to another
    SpatialFilterOf,            // CSP filter belongs to this class
    P300DetectedIn,             // P300 detected in this epoch
    SSVEPDetectedAt,            // SSVEP at this frequency
    FeedbackProvided,           // feedback provided for this command
    ErrorRelated,               // signal is error-related negativity
    CognitiveStateFrom,         // estimated from these features
    ClosedLoopUpdate,           // closed-loop feedback updated decoder
    EncodesTuning,              // unit encodes directional tuning
    PhysiologicallyConnects,    // electrode to brain region
    SameTrialAs,                // different signals from same trial

    // ── CROSS-MODAL ──
    /// BCI command → kinematics joint (121)
    CommandsKinematicJoint,
    /// BCI command → control system (122)
    FeedsControlSystem,
    /// BCI command → 3D avatar/scene (109)
    Controls3DAvatar,
    /// BCI output extends EEG pipeline (108)
    ExtendedFromEEGGraph,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCIGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: BCIEdgeType,
    pub weight: f32,
    pub provenance: EdgeProvenance,
    pub created_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub properties: HashMap<String, serde_json::Value>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH STRUCTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCIGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<BCIGraphNode>,
    pub edges: Vec<BCIGraphEdge>,
    pub root_node_id: u64,
    pub state: GraphStateType,
    pub state_history: Vec<GraphStateTransition>,
    pub created_at: String, pub updated_at: String,
    pub version: u32, pub version_notes: Vec<VersionNote>,
    #[serde(default)]
    pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>,
    #[serde(default)]
    pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// QUERY / HOOKS / EXPORT / DISPLAY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIGraphQuery {
    NodeDetail { node_id: u64 },
    SpikeUnits,
    MotorImageryEpochs { class_label: Option<String> },
    BCICommands,
    CognitiveStates,
    P300Detections,
    SSVEPDetections,
    CrossModalLinks { node_id: u64 },
    DecoderCalibration,
    FeedbackEvents,
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCISemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIExportFormat {
    NWB,                // neurodata without borders
    MNE_FIF,            // MNE-Python format
    BIDS,               // brain imaging data structure
    EDF,                // European data format
    CSV_Spikes,         // spike times CSV
    CSV_Commands,       // BCI commands CSV
    MAT,                // MATLAB format
    HDF5,               // scientific arrays
    ROS_Bag,            // ROS bag for robot commands
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need recordings the graph does not hold.
    GraphML,
    Cytoscape_JSON,
    TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIDisplayMode {
    SpikeRasterPlot,        // spike trains over time
    ERPWaveform,            // averaged ERP
    PowerSpectrum,          // frequency power
    ClassAccuracy,          // confusion matrix
    CognitiveStateDashboard,// real-time mental state
    CommandLog,             // BCI command timeline
    BrainRegionActivity,    // topographic map
    ClosedLoopFeedback,     // feedback events
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BCIHeadlessOp {
    ReDecodeAllEpochs,
    RecomputeCognitiveStates,
    CrossLinkToKinematics { kine_graph_id: u64 },
    CrossLinkToControlSystem { ctrl_graph_id: u64 },
    ExportCommandsToROS,
    UpdateDecoderFromNewTrials { new_trials: Vec<CalibrationTrial> },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BCIModalityOutput {
    /// how a value was obtained when the input did not state everything: method, default or assumption used
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<BCIGraph>,
    pub analysis: Option<BCIAnalysisResult>,
    pub spike_units: Option<Vec<SpikeUnit>>,
    pub decoded_output: Option<DecodedMotorOutput>,
    pub p300_detection: Option<P300Response>,
    /// EVERY response of an `ExtractP300` call (one per measured epoch). `p300_detection` keeps the last one, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p300_responses: Option<Vec<P300Response>>,
    pub ssvep_detection: Option<SSVEPResponse>,
    pub cognitive_state: Option<CognitiveStateEstimate>,
    pub bci_command: Option<BCICommand>,
    pub calibration: Option<DecoderCalibration>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
    /// Set by the LinkToModality action (shared/link_handler.rs); None for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_result: Option<serde_json::Value>,
    pub error: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SHARED TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProvisionalStatus { #[default] Planned, Generating, Generated, Validated, Finalized, Failed, RolledBack }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionNote {
    pub version: u32, pub note: String,
    pub step_index: Option<u32>, pub timestamp: String, pub change_type: ChangeType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType { #[default] Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default] Unknown,
    DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64), DerivedFromFile(String),
    DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType { #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition {
    pub from: GraphStateType, pub to: GraphStateType,
    pub timestamp: String, pub triggered_by_step: Option<u32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR
// ─────────────────────────────────────────────────────────────────────────────

struct PipelineExecutor { zsei_path: String, prompt_pipeline_path: String }

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({"action":"Prompt","call_site":"bci:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"BCI neural signal analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string()).output().map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("bci", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/bci_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &BCIGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/bci_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/bci_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/bci_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<BCIGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/bci_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/bci_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    async fn infer_brain_regions(&self, signals: &[NeuralSignal]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_brain_regions_proposed(signals).await;
        crate::judge::vote_labels("bci:brain_region", proposed, |x| crate::judge::evidence_for(signals, "signal_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_brain_regions_proposed(&self, signals: &[NeuralSignal]) -> Vec<(u64, String)> {
        if signals.is_empty() { return vec![]; }
        let sig_list: Vec<serde_json::Value> = signals.iter().map(|s| serde_json::json!({
            "signal_id": s.signal_id,
            "channel_id": s.channel_id,
            "signal_type": format!("{:?}", s.signal_type),
            "mean_firing_rate_hz": s.mean_firing_rate_hz,
            "alpha_power": s.spectral_power.get("alpha"),
            "beta_power": s.spectral_power.get("beta"),
            "high_gamma": s.spectral_power.get("high_gamma"),
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (13 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Infer likely brain regions for these neural recording channels based on signal properties.
For motor BCI: high gamma in motor cortex (M1/PMC), beta in M1/SMA.
For visual BCI: alpha in occipital (V1/V2), SSVEP in V1/MT.

Signals:
{list_json}

Regions: M1, S1, PMC, SMA, PFC, DLPFC, PPC, V1, V2, MT, BrocaArea, STG, Hippocampus, Thalamus, Unknown.

Return ONLY valid JSON array:
[{{"signal_id": N, "brain_region": "RegionName"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&sig_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < signals.len() {
            let mut out = Box::pin(self.infer_brain_regions_proposed(&signals[..fit])).await;
            out.extend(Box::pin(self.infer_brain_regions_proposed(&signals[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&sig_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(sig_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || signals.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if signals.len() > 1 => {
                            let mid = signals.len() / 2;
                            let mut both = Box::pin(self.infer_brain_regions_proposed(&signals[..mid])).await;
                            both.extend(Box::pin(self.infer_brain_regions_proposed(&signals[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| Some((v["signal_id"].as_u64()?, v["brain_region"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn classify_motor_imagery_epochs(&self, epochs: &[MotorImageryEpoch]) -> Vec<(u64, String, HashMap<String, f32>)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_motor_imagery_epochs_proposed(epochs).await;
        crate::judge::vote_labels("bci:motor_imagery_class", proposed, |x| crate::judge::evidence_for(epochs, "epoch_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_motor_imagery_epochs_proposed(&self, epochs: &[MotorImageryEpoch]) -> Vec<(u64, String, HashMap<String, f32>)> {
        if epochs.is_empty() { return vec![]; }
        let epoch_list: Vec<serde_json::Value> = epochs.iter().map(|e| serde_json::json!({
            "epoch_id": e.epoch_id,
            "cue_label": e.cue_label,
            "alpha_power": e.features.alpha_band_power.iter().sum::<f32>() / e.features.alpha_band_power.len().max(1) as f32,
            "beta_power": e.features.beta_band_power.iter().sum::<f32>() / e.features.beta_band_power.len().max(1) as f32,
            "high_gamma": e.features.high_gamma_power.iter().sum::<f32>() / e.features.high_gamma_power.len().max(1) as f32,
            "csp_features": e.features.csp_features,
            "csp_descriptive": e.features.csp_descriptive,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (30 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 48;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify motor imagery epochs based on EEG features.
Beta ERD (event-related desynchronization) is the main marker for motor imagery.
Left hand MI: right hemisphere C3 beta ERD.
Right hand MI: left hemisphere C4 beta ERD.
Foot MI: vertex Cz beta ERD.
Rest: bilateral beta synchronization.

Epochs:
{list_json}

Return ONLY valid JSON array:
[{{"epoch_id": N, "decoded_label": "Left|Right|Foot|Tongue|Rest|Unknown", "probabilities": {{"Left": 0.0, "Right": 0.0, "Foot": 0.0, "Rest": 0.0}}}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&epoch_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < epochs.len() {
            let mut out = Box::pin(self.classify_motor_imagery_epochs_proposed(&epochs[..fit])).await;
            out.extend(Box::pin(self.classify_motor_imagery_epochs_proposed(&epochs[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&epoch_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(epoch_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || epochs.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if epochs.len() > 1 => {
                            let mid = epochs.len() / 2;
                            let mut both = Box::pin(self.classify_motor_imagery_epochs_proposed(&epochs[..mid])).await;
                            both.extend(Box::pin(self.classify_motor_imagery_epochs_proposed(&epochs[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["epoch_id"].as_u64()?;
                        let label = v["decoded_label"].as_str()?.to_string();
                        let probs: HashMap<String, f32> = v["probabilities"].as_object()
                            .map(|m| m.iter().filter_map(|(k, vv)| vv.as_f64().map(|f| (k.clone(), f as f32))).collect())
                            .unwrap_or_default();
                        Some((id, label, probs))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    /// E9 (2026-12-01): every feature window is estimated (was the first 20). Batches sized to the READING window (shared/window_batch.rs),
    /// in order and NON-recursive; answers keyed by the GLOBAL index (each item carries its own position, so no shift can go wrong). EEG
    /// feature windows are a time series: each batch after the first carries the PRECEDING window's features as read-only context.
    /// LEGACY (2026-12-01, §A 46): NO CALLER. Asks a model for 0–1 workload / attention / fatigue numbers — self-reported scores, against the
    /// no-self-reported-confidence doctrine. Superseded by the published indices + the claim JUDGEMENT SITE (EstimateCognitiveState
    /// `claims`); kept (legacy-until-transferred) for the comparison run only — do not wire.
    #[allow(dead_code)]
    async fn estimate_cognitive_states_llm(&self, features_list: &[CognitiveFeatures]) -> Vec<(usize, f32, f32, f32)> {
        if features_list.is_empty() { return vec![]; }
        let item = |i: usize, f: &CognitiveFeatures| serde_json::json!({
            "index": i,
            "frontal_theta": f.frontal_theta_power,
            "alpha": f.parietal_alpha_power,
            "beta": f.prefrontal_beta_power,
            "theta_alpha_ratio": f.theta_alpha_ratio,
            "frontal_asymmetry": f.frontal_asymmetry_alpha,
            "sample_entropy": f.sample_entropy,
        });
        let all: Vec<serde_json::Value> = features_list.iter().enumerate().map(|(i, f)| item(i, f)).collect();
        let mut out = Vec::new();
        // 2026-12-05 (register step 0): the batch fits the READING window INCLUDING its answers (shared/window_batch.rs), the scaffold
        // charged to it is the real prompt with one context window, and the reply budget is the batch's own (it was a fixed 500 + 1024 and
        // 500 before, whatever the model's window). The function keeps its legacy status (no caller; do not wire).
        let scaffold = Self::cognitive_state_prompt(all.first().map(Self::cognitive_state_context).as_deref().unwrap_or(""), "");
        for r in window_batch::batches_with_reply(&all, &scaffold, Self::COGNITIVE_REPLY_ITEM_TOKENS, |v| v.to_string()) {
            let prev = if r.start > 0 { Some(all[r.start - 1].clone()) } else { None };
            out.extend(self.estimate_cognitive_states_batch(&all[r.clone()], prev).await);
        }
        out
    }

    /// One answer of the shape the prompt requests (`{"index": 12, "workload": 0.62, "attention": 0.48, "fatigue": 0.3}` — 16 tokens by the
    /// shared estimator), plus half as much again.
    const COGNITIVE_REPLY_ITEM_TOKENS: usize = 24;

    /// The read-only context line a batch carries for its first window.
    fn cognitive_state_context(prev: &serde_json::Value) -> String {
        format!("\nPreceding window (context only — do NOT estimate it): {prev}\n")
    }

    /// The estimation prompt over a list of feature windows. `""` for the list gives the prompt with no windows — its scaffold.
    fn cognitive_state_prompt(context: &str, list_json: &str) -> String {
        format!(r#"
Estimate cognitive states from EEG features.
Known mappings:
- High theta/alpha ratio → high workload
- High frontal theta + low alpha → high workload, low attention
- High alpha → relaxed, low workload
- Right frontal alpha > left (negative asymmetry) → negative valence
- High frontal asymmetry (positive) → approach motivation, positive affect
- Low entropy → monotonous/fatigued; high entropy → complex activity

{context}Features:
{list_json}

Return ONLY valid JSON array:
[{{"index": N, "workload": 0.0_to_1.0, "attention": 0.0_to_1.0, "fatigue": 0.0_to_1.0}}]"#)
    }

    async fn estimate_cognitive_states_batch(&self, feat_list: &[serde_json::Value], prev: Option<serde_json::Value>) -> Vec<(usize, f32, f32, f32)> {
        let context = match &prev {
            Some(p) => Self::cognitive_state_context(p),
            None => String::new(),
        };

        let prompt = Self::cognitive_state_prompt(&context, &serde_json::to_string_pretty(feat_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(feat_list.len(), Self::COGNITIVE_REPLY_ITEM_TOKENS)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    // an answer for this batch: it parses and names something
                    Ok(rows) if !rows.is_empty() || feat_list.len() == 1 => rows,
                    // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                    // split and asked again, down to one window; every answer carries the GLOBAL index, so halves join without a shift
                    _ if feat_list.len() > 1 => {
                        let mid = feat_list.len() / 2;
                        let mut both = Box::pin(self.estimate_cognitive_states_batch(&feat_list[..mid], prev)).await;
                        both.extend(Box::pin(self.estimate_cognitive_states_batch(&feat_list[mid..], Some(feat_list[mid - 1].clone()))).await);
                        return both;
                    }
                    _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let idx = v["index"].as_u64()? as usize;
                        // 2026-12-01 (no fabricated values): a missing field was defaulted to 0.5 / 0.5 / 0.2 — invented numbers. Now a reply
                        // without all three is NO answer for that window (absent, never defaulted).
                        let wl = v["workload"].as_f64()? as f32;
                        let at = v["attention"].as_f64()? as f32;
                        let fa = v["fatigue"].as_f64()? as f32;
                        Some((idx, wl, at, fa))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships(&self, nodes: &[BCIGraphNode]) -> Vec<(u64, u64, BCIEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[BCIGraphNode]) -> (Vec<(u64, u64, BCIEdgeType, String)>, semantic_relations::Validated) {
        // EVERY node is covered (doctrine audit #10, 2026-11-04): overlapping windows of 30 instead of "the first 30 nodes at 80 chars each";
        // accepted/rejected sets are merged, duplicate (from,to) legacy pairs removed.
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let mut legacy_all = Vec::new();
        let mut validated_all = semantic_relations::Validated::default();
        for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
            let (legacy, validated) = self.infer_semantic_relationships_window(&nodes[a..b]).await;
            for e in legacy {
                if !legacy_all.iter().any(|x: &_| { let x: &(u64, u64, _, String) = x; x.0 == e.0 && x.1 == e.1 }) { legacy_all.push(e); }
            }
            validated_all.accepted.extend(validated.accepted);
            validated_all.rejected.extend(validated.rejected);
        }
        // NOMINATION -> JUDGE (2026-12-16): these were written as edges after a structural check only. Each is voted on; a NO is no edge, and its accepted record goes with it (the update path persists `accepted`).
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (legacy_all, refused) = crate::judge::vote_relations("bci:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[BCIGraphNode]) -> (Vec<(u64, u64, BCIEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let shown: Vec<&BCIGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id,
            "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "channel": n.channel_id,
            "region": n.brain_region,
            "decoded_class": n.decoded_class,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these BCI graph nodes.

Nodes:
{}

Available types:
CorrelatesWithIntent, DrivesMotorAction, DecodedFrom, PhaseLockedTo,
SpatialFilterOf, SameTrialAs, EncodesTuning, PhysiologicallyConnects,
Affects, CausedBy, Enables, TemporalPrecedes, DerivedFrom, SimilarTo

Also give each item "relation" (one of: {}) and "evidence" (a short reason naming the two nodes).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "short reason"}}]"#,
            serde_json::to_string_pretty(&node_list).unwrap_or_default(),
            semantic_relations::ZSEI_RELATIONS.join(", "));

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "relation": v["relation"].as_str().unwrap_or(""),
                    "evidence": v["evidence"].as_str().unwrap_or(""),
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = shown.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted = Self::accepted_edge_keys(&validated);
                let legacy: Vec<(u64, u64, BCIEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_bci_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    fn threshold_detect_spikes(channel: &[f32], sample_rate_hz: u32, threshold_std: f32) -> Vec<f64> {
        let n = channel.len();
        if n == 0 { return vec![]; }
        let mean: f32 = channel.iter().sum::<f32>() / n as f32;
        let std: f32 = (channel.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n as f32).sqrt();
        let threshold = -threshold_std * std;  // negative: spikes are negative deflections
        let refractory_samples = (sample_rate_hz as f32 * 0.001) as usize;  // 1ms refractory

        let mut spike_times = Vec::new();
        let mut last_spike_sample = 0usize;
        for (i, &v) in channel.iter().enumerate() {
            if v < threshold && i.saturating_sub(last_spike_sample) > refractory_samples {
                spike_times.push(i as f64 / sample_rate_hz as f64);
                last_spike_sample = i;
            }
        }
        spike_times
    }

    fn compute_isi_stats(spike_times: &[f64]) -> (f32, f32) {
        if spike_times.len() < 2 { return (0.0, 0.0); }
        let isis: Vec<f64> = spike_times.windows(2).map(|w| (w[1] - w[0]) * 1000.0).collect(); // ms
        let mean = isis.iter().sum::<f64>() / isis.len() as f64;
        let var = isis.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / isis.len() as f64;
        let cv = if mean > 0.0 { var.sqrt() / mean } else { 0.0 };
        (mean as f32, cv as f32)
    }

    fn compute_engagement_index(features: &CognitiveFeatures) -> f32 {
        // Engagement Index = beta / (alpha + theta)
        let denominator = features.parietal_alpha_power + features.frontal_theta_power;
        // 2026-11-26: undefined (α+θ = 0) is NaN, not a made-up 0.5; the published index is a ratio, not clamped to [0, 1]
        if denominator.abs() < 1e-6 { return f32::NAN; }
        features.prefrontal_beta_power / denominator
    }
}

fn map_bci_edge_str(s: &str) -> BCIEdgeType {
    match s {
        "CorrelatesWithIntent"     => BCIEdgeType::CorrelatesWithIntent,
        "DrivesMotorAction"        => BCIEdgeType::DrivesMotorAction,
        "DecodedFrom"              => BCIEdgeType::DecodedFrom,
        "CommandsRobotJoint"       => BCIEdgeType::CommandsRobotJoint,
        "ExtendedFromEEG"          => BCIEdgeType::ExtendedFromEEG,
        "CalibratedWith"           => BCIEdgeType::CalibratedWith,
        "FiredIn"                  => BCIEdgeType::FiredIn,
        "PhaseLockedTo"            => BCIEdgeType::PhaseLockedTo,
        "SpatialFilterOf"          => BCIEdgeType::SpatialFilterOf,
        "P300DetectedIn"           => BCIEdgeType::P300DetectedIn,
        "SSVEPDetectedAt"          => BCIEdgeType::SSVEPDetectedAt,
        "FeedbackProvided"         => BCIEdgeType::FeedbackProvided,
        "CognitiveStateFrom"       => BCIEdgeType::CognitiveStateFrom,
        "EncodesTuning"            => BCIEdgeType::EncodesTuning,
        "PhysiologicallyConnects"  => BCIEdgeType::PhysiologicallyConnects,
        "SameTrialAs"              => BCIEdgeType::SameTrialAs,
        "CommandsKinematicJoint"   => BCIEdgeType::CommandsKinematicJoint,
        "FeedsControlSystem"       => BCIEdgeType::FeedsControlSystem,
        "Controls3DAvatar"         => BCIEdgeType::Controls3DAvatar,
        "ExtendedFromEEGGraph"     => BCIEdgeType::ExtendedFromEEGGraph,
        "Affects"                  => BCIEdgeType::Affects,
        "CausedBy"                 => BCIEdgeType::CausedBy,
        "Enables"                  => BCIEdgeType::Enables,
        "TemporalPrecedes"         => BCIEdgeType::TemporalPrecedes,
        "DerivedFrom"              => BCIEdgeType::DerivedFrom,
        "SimilarTo"                => BCIEdgeType::SimilarTo,
        "PartOf"                   => BCIEdgeType::PartOf,
        _                          => BCIEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: BCIAnalysisResult, project_id: u64, run_judge: bool) -> BCIModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("bci", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<BCIModalityOutput, String> {
    let pending = graph_enrich::read_pending("bci", graph_id)?;
    if !judge {
        return Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let BCIModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<BCIModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a BCIModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("bci", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: BCIAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> BCIModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("BCI:brain_region_fill", &mut analysis.spike_units, "brain_region", &["M1", "S1", "PMC", "SMA", "PFC", "DLPFC", "PPC", "V1", "V2", "MT", "BrocalArea", "Hippocampus", "Amygdala", "Cerebellum", "Thalamus", "STG"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let supplied = supplied_records::records(&analysis, &["electrode_labels", "impedances_kohm", "session_date", "subject_id", "command_accuracy", "information_transfer_rate_bpm", "closed_loop_latency_ms", "processing_notes", "sample_rate_hz"]);
    // 2026-12-19 (master prompt 0.13 B): a region the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged
    // build that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<BCIGraphNode> = Vec::new();
    let mut edges: Vec<BCIGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(BCIGraphNode {
        node_id: root_id, node_type: BCINodeType::BCISession,
        content: format!("BCI session: {:.1}s {} channels paradigm={:?} units={} MI={} cmds={} cog={}",
            analysis.session_duration_sec, analysis.electrode_count, analysis.paradigm,
            analysis.spike_units.len(), analysis.motor_imagery_epochs.len(),
            analysis.bci_commands.len(), analysis.cognitive_states.len()),
        materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["bci".into(), "neural".into(), "decode".into()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── DECODER CALIBRATION NODE ──
    let mut calib_nid: Option<u64> = None;
    if let Some(ref cal) = analysis.decoder_calibration {
        let cid = node_id;
        nodes.push(BCIGraphNode {
            node_id: cid, node_type: BCINodeType::DecoderCalibrationNode,
            content: format!("Decoder [{:?}]: {}-class trials={} cv_acc={:.1}% kappa={:.2}",
                cal.decoder_type, cal.class_labels.len(), cal.training_trial_count,
                cal.cross_validated_accuracy * 100.0, cal.kappa_coefficient),
            accuracy: Some(cal.cross_validated_accuracy),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Calibration", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["decoder".into(), "calibration".into(), format!("{:?}", cal.decoder_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        calib_nid = Some(cid); node_id += 1;
    }

    // ── NEURAL SIGNAL NODES ──
    let mut sig_node_ids: HashMap<u64, u64> = HashMap::new();
    for sig in &analysis.neural_signals {
        let sid = node_id;
        nodes.push(BCIGraphNode {
            node_id: sid, node_type: BCINodeType::NeuralSignalNode,
            content: format!("NeuralSig {:?}: ch={} region={} rate={:.1}Hz snr={:.1}dB qual={:?}",
                sig.signal_type, sig.channel_id, sig.electrode_location.as_ref().map(|r| not_stated::shown(r)).unwrap_or_else(|| "not stated".to_string()),
                sig.mean_firing_rate_hz, sig.snr_db, sig.recording_quality),
            channel_id: Some(sig.channel_id.clone()),
            brain_region: sig.electrode_location.as_ref().filter(|r| not_stated::is_stated(*r)).map(|r| format!("{:?}", r)),
            firing_rate_hz: Some(sig.mean_firing_rate_hz),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Signal/{}", project_id, graph_id, sig.signal_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["neural".into(), format!("{:?}", sig.signal_type).to_lowercase()]; if let Some(ref r) = sig.electrode_location.as_ref().filter(|r| not_stated::is_stated(*r)) { kw.push(format!("{:?}", r).to_lowercase()); } kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, detached, never slows
        // real graph construction.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let ev_project_id = project_id;
            let ev_graph_id = graph_id;
            let ev_node_id = sid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "bci",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "NeuralSignalNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        sig_node_ids.insert(sig.signal_id, sid);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── ELECTRODE AND BRAIN-REGION NODES (2026-12-15, EDITED not compiled; both types were declared and never built) ──
    // One electrode per distinct channel; its signals are PartOf it; it is PartOf the region the SOURCE states (`electrode_location`) or, failing that, the area its 10-20 / 10-10
    // name states. A channel with neither is joined to no region.
    {
        let mut electrode_of: HashMap<String, u64> = HashMap::new();
        let mut region_of: HashMap<String, u64> = HashMap::new();
        for sig in &analysis.neural_signals {
            let Some(&sn) = sig_node_ids.get(&sig.signal_id) else { continue };
            let en = match electrode_of.get(&sig.channel_id) {
                Some(&n) => n,
                None => {
                    let en = node_id; node_id += 1;
                    let placed = electrodes::place(&sig.channel_id);
                    nodes.push(BCIGraphNode { node_id: en, node_type: BCINodeType::ElectrodeNode,
                        content: format!("Electrode {}{}", sig.channel_id, placed.as_ref().map(|p| format!(" ({} {}, from its 10-20 / 10-10 name)", p.region, p.hemisphere)).unwrap_or_default()),
                        channel_id: Some(sig.channel_id.clone()),
                        materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Electrode/{}", project_id, graph_id, sig.channel_id)),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["electrode".into(), sig.channel_id.to_lowercase()], hotness_score: 0.0, ..Default::default() });
                    edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: en, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                    let (region, basis) = match (&sig.electrode_location, placed.as_ref()) {
                        (Some(r), _) if not_stated::is_stated(r) => (Some(format!("{r:?}")), "stated by the source"),
                        // not stated (absent, or the Unknown variant): the area the electrode's NAME places it in, a definition; else no region
                        (_, Some(p)) => (Some(p.region.to_string()), "10-20 / 10-10 electrode naming convention"),
                        _ => (None, ""),
                    };
                    if let Some(region) = region {
                        let rn = match region_of.get(&region) {
                            Some(&n) => n,
                            None => {
                                let rn = node_id; node_id += 1;
                                nodes.push(BCIGraphNode { node_id: rn, node_type: BCINodeType::BrainRegionNode, content: format!("Brain region: {region}"), brain_region: Some(region.clone()),
                                    materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Region/{}", project_id, graph_id, region.replace(' ', "_"))),
                                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["region".into(), region.to_lowercase()], hotness_score: 0.0, ..Default::default() });
                                edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: rn, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                                edge_id += 1;
                                region_of.insert(region.clone(), rn); rn
                            }
                        };
                        let mut pr = HashMap::new(); pr.insert("basis".to_string(), serde_json::json!(basis));
                        edges.push(BCIGraphEdge { edge_id, from_node: en, to_node: rn, edge_type: BCIEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: pr, ..Default::default() });
                        edge_id += 1;
                    }
                    electrode_of.insert(sig.channel_id.clone(), en); en
                }
            };
            edges.push(BCIGraphEdge { edge_id, from_node: sn, to_node: en, edge_type: BCIEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── SPIKE UNIT NODES ──
    let mut unit_node_ids: HashMap<u64, u64> = HashMap::new();
    for unit in &analysis.spike_units {
        let uid = node_id;
        nodes.push(BCIGraphNode {
            node_id: uid, node_type: BCINodeType::SpikeUnitNode,
            content: format!("SpikeUnit {:?}: ch={} region={} rate={:.1}Hz ISI_cv={:.2} qual={:?}",
                unit.unit_type, unit.channel_id, shown_type(&unit.brain_region, run_judge),
                unit.mean_firing_rate_hz, unit.interspike_interval_cv, unit.isolation_quality),
            channel_id: Some(unit.channel_id.clone()),
            brain_region: if not_stated::is_stated(&unit.brain_region) { Some(format!("{:?}", unit.brain_region)) } else { None },
            firing_rate_hz: Some(unit.mean_firing_rate_hz),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Unit/{}", project_id, graph_id, unit.unit_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["spike-unit".to_string(), format!("{:?}", unit.unit_type).to_lowercase()]; if not_stated::is_stated(&unit.brain_region) { k.push(format!("{:?}", unit.brain_region).to_lowercase()); } k },
            hotness_score: 0.0,
            ..Default::default()
        });
        unit_node_ids.insert(unit.unit_id, uid);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: uid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Unit fired in brain region
        edges.push(BCIGraphEdge {
            edge_id, from_node: uid, to_node: uid,
            edge_type: BCIEdgeType::FiredIn, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
            properties: { let mut p = HashMap::new(); if not_stated::is_stated(&unit.brain_region) { p.insert("brain_region".into(), serde_json::json!(format!("{:?}", unit.brain_region))); } p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
    }

    // ── SPIKE TRAIN NODES ──
    for train in &analysis.spike_trains {
        let tid = node_id;
        nodes.push(BCIGraphNode {
            node_id: tid, node_type: BCINodeType::SpikeTrainNode,
            content: format!("SpikeTrain: unit={} {:.1}–{:.1}s spikes={} rate={:.1}Hz bursts={}",
                train.unit_id, train.start_sec, train.end_sec,
                train.spike_times_sec.len(), train.firing_rate_hz, train.burst_events.len()),
            firing_rate_hz: Some(train.firing_rate_hz),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/SpikeTrain/{}", project_id, graph_id, train.train_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["spike-train".into()], hotness_score: 0.0, ..Default::default()
        });
        // Train → unit
        if let Some(&unit_nid) = unit_node_ids.get(&train.unit_id) {
            edges.push(BCIGraphEdge { edge_id, from_node: unit_nid, to_node: tid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── LFP BAND NODES ──
    for lfp in &analysis.lfp_bands {
        let lid = node_id;
        nodes.push(BCIGraphNode {
            node_id: lid, node_type: BCINodeType::LFPBandNode,
            content: format!("LFP {}: ch={} {:.0}–{:.0}Hz power={:.1}dB ERD={:?}%",
                lfp.band_name, lfp.channel_id, lfp.freq_min_hz, lfp.freq_max_hz,
                lfp.mean_power_db, lfp.event_related_change),
            channel_id: Some(lfp.channel_id.clone()),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/LFP/{}", project_id, graph_id, lfp.band_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["lfp".into(), lfp.band_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: lid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── MOTOR IMAGERY EPOCH NODES ──
    let mut mi_epoch_node_ids: HashMap<u64, u64> = HashMap::new();
    for epoch in &analysis.motor_imagery_epochs {
        let eid = node_id;
        nodes.push(BCIGraphNode {
            node_id: eid, node_type: BCINodeType::MotorImageryEpochNode,
            content: format!("MI Epoch #{}: cue={} decoded={:?} correct={:?}",
                epoch.trial_index, epoch.cue_label, epoch.decoded_label, epoch.correct),
            decoded_class: epoch.decoded_label.clone(),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/MI/{}", project_id, graph_id, epoch.epoch_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["motor-imagery".into(), epoch.cue_label.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        mi_epoch_node_ids.insert(epoch.epoch_id, eid);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: eid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        if let Some(ref calib_id) = calib_nid {
            edges.push(BCIGraphEdge { edge_id, from_node: *calib_id, to_node: eid, edge_type: BCIEdgeType::CalibratedWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── DECODED MOTOR OUTPUT NODES ──
    let mut decoded_node_ids: HashMap<u64, u64> = HashMap::new();
    for dec in &analysis.decoded_motor_outputs {
        let did = node_id;
        nodes.push(BCIGraphNode {
            node_id: did, node_type: BCINodeType::DecodedMotorOutputNode,
            content: format!("DecodedOutput: class={} correct={:?} decoder={:?}",
                dec.decoded_class, dec.is_correct, dec.decoder_type),
            decoded_class: Some(dec.decoded_class.clone()),
            timestamp_sec: Some(dec.timestamp_sec),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Decoded/{}", project_id, graph_id, dec.output_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["decoded".into(), dec.decoded_class.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        decoded_node_ids.insert(dec.output_id, did);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: did, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Decoded from epoch
        if let Some(&epoch_nid) = mi_epoch_node_ids.get(&dec.epoch_id) {
            edges.push(BCIGraphEdge { edge_id, from_node: did, to_node: epoch_nid, edge_type: BCIEdgeType::DecodedFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── P300 RESPONSE NODES ──
    for p3 in &analysis.p300_responses {
        let pid = node_id;
        nodes.push(BCIGraphNode {
            node_id: pid, node_type: BCINodeType::P300ResponseNode,
            content: format!("P300: target={} amp={:.1}uV lat={:.0}ms detected={}",
                p3.is_target, p3.p300_amplitude_uv, p3.p300_latency_ms, p3.detection),
            amplitude_uv: Some(p3.p300_amplitude_uv), timestamp_sec: None,
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/P300/{}", project_id, graph_id, p3.response_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["p300".into(), "erp".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        if let Some(&epoch_nid) = mi_epoch_node_ids.get(&p3.epoch_id) {
            edges.push(BCIGraphEdge { edge_id, from_node: pid, to_node: epoch_nid, edge_type: BCIEdgeType::P300DetectedIn, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── SSVEP RESPONSE NODES ──
    for sv in &analysis.ssvep_responses {
        let sid = node_id;
        nodes.push(BCIGraphNode {
            node_id: sid, node_type: BCINodeType::SSVEPResponseNode,
            content: format!("SSVEP: stim={:.1}Hz resp={:.1}Hz snr={:.1} detected={}",
                sv.stimulus_freq_hz, sv.response_freq_hz, sv.snr_ratio, sv.detected),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/SSVEP/{}", project_id, graph_id, sv.response_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["ssvep".into(), format!("{:.0}hz", sv.stimulus_freq_hz)], hotness_score: 0.0, ..Default::default()
        });
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── COGNITIVE STATE NODES ──
    let mut cog_node_ids: Vec<u64> = Vec::new();
    for cog in &analysis.cognitive_states {
        let cid = node_id;
        nodes.push(BCIGraphNode {
            node_id: cid, node_type: BCINodeType::CognitiveStateNode,
            content: format!("CogState: theta/alpha={:.2} engagement={:?} fatigue={:?} flow={:?} wandering={:?}",
                cog.mental_workload, cog.attention_level, cog.fatigue_index, cog.flow_state, cog.mind_wandering),
            mental_workload: Some(cog.mental_workload),
            attention_level: cog.attention_level,
            timestamp_sec: Some(cog.timestamp_sec),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Cog/{}", project_id, graph_id, cog.estimate_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["cognitive-state".into(), match cog.flow_state { Some(true) => "flow".into(), Some(false) => "non-flow".into(), None => "flow-not-assessed".into() }],
            hotness_score: 0.0, ..Default::default()
        });
        cog_node_ids.push(cid);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── BCI COMMAND NODES ──
    let mut cmd_node_ids: HashMap<u64, u64> = HashMap::new();
    for cmd in &analysis.bci_commands {
        let cid = node_id;
        nodes.push(BCIGraphNode {
            node_id: cid, node_type: BCINodeType::BCICommandNode,
            content: format!("BCICmd {:?}: target={} lat={:.1}ms executed={} values={:?}",
                cmd.command_type, cmd.target_modality, cmd.latency_ms.map_or("not measured".to_string(), |l| l.to_string()), cmd.executed,
                &cmd.command_values[..cmd.command_values.len().min(3)]),
            timestamp_sec: Some(cmd.timestamp_sec),
            command_type: Some(format!("{:?}", cmd.command_type)),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Command/{}", project_id, graph_id, cmd.command_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["bci-command".into(), cmd.target_modality.clone(), format!("{:?}", cmd.command_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        cmd_node_ids.insert(cmd.command_id, cid);
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Command decoded from epoch
        if let Some(epoch_id) = cmd.decoded_from_epoch_id {
            if let Some(&epoch_nid) = mi_epoch_node_ids.get(&epoch_id) {
                edges.push(BCIGraphEdge { edge_id, from_node: cid, to_node: epoch_nid, edge_type: BCIEdgeType::DecodedFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // Cross-modal: command → kinematics (121) or control (122) or 3D (109)
        let cross_edge_type = match cmd.target_modality.as_str() {
            "kinematics" | "prosthetic" | "robot_arm" => BCIEdgeType::CommandsKinematicJoint,
            "control_system" | "wheelchair" | "drone" => BCIEdgeType::FeedsControlSystem,
            "avatar" | "3d" | "virtual_reality" => BCIEdgeType::Controls3DAvatar,
            _ => BCIEdgeType::CommandsKinematicJoint,
        };
        edges.push(BCIGraphEdge {
            edge_id, from_node: cid, to_node: cid,
            edge_type: cross_edge_type, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!(&cmd.target_modality)); p.insert("command_values".into(), serde_json::json!(&cmd.command_values)); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
    }

    // ── FEEDBACK EVENT NODES ──
    for fb in &analysis.feedback_events {
        let fid = node_id;
        nodes.push(BCIGraphNode {
            node_id: fid, node_type: BCINodeType::FeedbackEventNode,
            content: format!("Feedback [{:?}]: stim={} correct={}",
                fb.feedback_type, fb.stimulus, fb.correct_feedback),
            timestamp_sec: Some(fb.timestamp_sec),
            materialized_path: Some(format!("/Modalities/BCI/Project_{}/Graph_{}/Feedback/{}", project_id, graph_id, fb.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["feedback".into(), format!("{:?}", fb.feedback_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: fid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        if let Some(cmd_id) = fb.response_command_id {
            if let Some(&cmd_nid) = cmd_node_ids.get(&cmd_id) {
                edges.push(BCIGraphEdge { edge_id, from_node: fid, to_node: cmd_nid, edge_type: BCIEdgeType::FeedbackProvided, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // J4 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): trial-structure relationships declared in `BCIEdgeType` but never written (audit 2026-11-25). Derived from the analysis' own identifiers, no judgment:
    //   SameTrialAs — a decoded output and a P300 response of the SAME epoch_id are different signals of one trial (both are already linked to the epoch node; this links them to EACH OTHER so the trial's signals are mutually reachable);
    //   CorrelatesWithIntent — a decoded output whose class matched the epoch's cue (`correct == true`) → the epoch (the cued intent), property `cue_label`.
    // Not written here and listed in reserved_edge_types.json with reasons: PhysiologicallyConnects (needs BrainRegion nodes), SpatialFilterOf / EncodesTuning / PhaseLockedTo / SSVEPDetectedAt / ErrorRelated / CognitiveStateFrom / DrivesMotorAction (need the corresponding analysis products to be tied to epochs/classes), ExtendedFromEEG (superseded by ExtendedFromEEGGraph), CommandsRobotJoint (written by the cross-modal command pass as CommandsKinematicJoint).
    {
        let p300_node: HashMap<u64, u64> = nodes.iter().filter(|n| matches!(n.node_type, BCINodeType::P300ResponseNode)).filter_map(|n| n.materialized_path.as_ref().and_then(|p| p.rsplit('/').next()).and_then(|id| id.parse::<u64>().ok()).map(|rid| (rid, n.node_id))).collect();
        for dec in &analysis.decoded_motor_outputs {
            let Some(&did) = decoded_node_ids.get(&dec.output_id) else { continue };
            for p3 in analysis.p300_responses.iter().filter(|p| p.epoch_id == dec.epoch_id) {
                if let Some(&pid) = p300_node.get(&p3.response_id) {
                    edges.push(BCIGraphEdge { edge_id, from_node: did, to_node: pid, edge_type: BCIEdgeType::SameTrialAs, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("epoch_id".into(), serde_json::json!(dec.epoch_id)); p }, ..Default::default() });
                    edge_id += 1;
                }
            }
            if dec.is_correct == Some(true) {
                if let (Some(&enid), Some(ep)) = (mi_epoch_node_ids.get(&dec.epoch_id), analysis.motor_imagery_epochs.iter().find(|e| e.epoch_id == dec.epoch_id)) {
                    edges.push(BCIGraphEdge { edge_id, from_node: did, to_node: enid, edge_type: BCIEdgeType::CorrelatesWithIntent, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("cue_label".into(), serde_json::json!(ep.cue_label)); p }, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
    }

    // ── EEG cross-link: extended from EEG graph (108) ──
    edges.push(BCIGraphEdge {
        edge_id, from_node: root_id, to_node: root_id,
        edge_type: BCIEdgeType::ExtendedFromEEGGraph, weight: 1.0,
        provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
        properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("eeg")); p },
        ..Default::default()
    });
    edge_id += 1;

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<BCIGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<BCIGraphNode>, edges: &mut Vec<BCIGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: BCINodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/BCI/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(BCIGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(BCIGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<BCIGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: BCIEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(BCIGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let l = &analysis.stated_links;
        for r in &l.regions { node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::RegionNode, format!("Region/{}", r.region), format!("Region {} channels={}", r.region, r.channel_ids.join(","))); }
        for rc in &l.region_connections {
            let a = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::RegionNode, format!("Region/{}", rc.region_a), format!("Region {}", rc.region_a));
            let b = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::RegionNode, format!("Region/{}", rc.region_b), format!("Region {}", rc.region_b));
            link(&mut edges, &mut edge_id, a, b, BCIEdgeType::PhysiologicallyConnects, serde_json::json!(rc.basis));
        }
        // EVERY decoded component is a node, tied or not (2026-12-15: before, a CSP filter or an ERP component reached the graph only when a class / epoch tie was stated, so untied ones were lost)
        for comp in &analysis.csp_components {
            node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::CspFilterNode, format!("CSP/{}", comp.component_id), format!("CSP filter {} explained variance {} discriminability {} class {} weights {:?}", comp.component_index, comp.explained_variance, comp.discriminability, if comp.associated_class.is_empty() { "not stated" } else { comp.associated_class.as_str() }, comp.spatial_filter));
        }
        for comp in &analysis.erp_components {
            node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::ERPComponentNode, format!("ERP/{}", comp.component_id), format!("Event-related component {} latency {} ms amplitude {} uV polarity {:?} distribution {:?} significance {}", comp.component_name, comp.latency_ms, comp.amplitude_uv, comp.polarity, comp.scalp_distribution, if comp.functional_significance.is_empty() { "not stated" } else { comp.functional_significance.as_str() }));
        }
        // SpatialFilterOf: every CSP component states the class it is associated with
        for comp in analysis.csp_components.iter().filter(|c| !c.associated_class.is_empty()) {
            let f = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::CspFilterNode, format!("CSP/{}", comp.component_id), format!("CSP filter {} explained variance {}", comp.component_index, comp.explained_variance));
            let k = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::ClassLabelNode, format!("Class/{}", comp.associated_class), format!("Class {}", comp.associated_class));
            link(&mut edges, &mut edge_id, f, k, BCIEdgeType::SpatialFilterOf, serde_json::json!("the component names its class"));
        }
        for t in &l.tuning {
            let Some(u) = by(&nodes, format!("/Unit/{}", t.unit_id)) else { continue };
            let v = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::TuningNode, format!("Tuning/{}", t.variable), format!("Tuning variable {}", t.variable));
            link(&mut edges, &mut edge_id, u, v, BCIEdgeType::EncodesTuning, serde_json::json!({ "basis": t.basis, "preferred_value": t.preferred_value }));
        }
        for p in &l.phase_locking {
            let (Some(u), Some(b)) = (by(&nodes, format!("/Unit/{}", p.unit_id)), by(&nodes, format!("/LFP/{}", p.band_id))) else { continue };
            link(&mut edges, &mut edge_id, u, b, BCIEdgeType::PhaseLockedTo, serde_json::json!({ "basis": p.basis, "plv": p.phase_locking_value }));
        }
        // SSVEPDetectedAt: a response marked detected states its stimulus frequency
        for r in analysis.ssvep_responses.iter().filter(|r| r.detected) {
            let Some(rn) = by(&nodes, format!("/SSVEP/{}", r.response_id)) else { continue };
            let f = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::StimulusFrequencyNode, format!("Frequency/{:.3}", r.stimulus_freq_hz), format!("Stimulus frequency {:.3} Hz", r.stimulus_freq_hz));
            link(&mut edges, &mut edge_id, rn, f, BCIEdgeType::SSVEPDetectedAt, serde_json::json!({ "basis": r.detection_basis, "snr": r.snr_ratio }));
        }
        for e in &l.error_ties {
            let (Some(comp), Some(ep)) = (analysis.erp_components.iter().find(|c| c.component_id == e.erp_component_id), by(&nodes, format!("/MI/{}", e.epoch_id))) else { continue };
            let cn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, BCINodeType::ERPComponentNode, format!("ERP/{}", comp.component_id), format!("Event-related component {}", comp.component_id));   // same path as the node above: found, not duplicated
            link(&mut edges, &mut edge_id, cn, ep, BCIEdgeType::ErrorRelated, serde_json::json!("stated tie of the component to the epoch"));
        }
        for sf in &l.state_features {
            let Some(c) = by(&nodes, format!("/Cog/{}", sf.estimate_id)) else { continue };
            for sig in &sf.signal_ids { if let Some(sn) = by(&nodes, format!("/Signal/{sig}")) { link(&mut edges, &mut edge_id, c, sn, BCIEdgeType::CognitiveStateFrom, serde_json::json!("stated feature provenance")); } }
        }
        for a in &l.actions {
            let (Some(d), Some(cmd)) = (by(&nodes, format!("/Decoded/{}", a.output_id)), by(&nodes, format!("/Command/{}", a.command_id))) else { continue };
            link(&mut edges, &mut edge_id, d, cmd, BCIEdgeType::DrivesMotorAction, serde_json::json!("stated decoded-to-command tie"));
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&BCIGraph {
        graph_id, project_id, source_description: analysis.source_description.clone(),
        nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        zero_shot_relations: vec![], zero_shot_rejected: vec![],
    }) {
        eprintln!("bci save_graph failed: file=assets/pipelines/modalities/BCI/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs_sem) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let zs_accepted = zs_sem.accepted;
    let zs_rejected = zs_sem.rejected;
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(BCIGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── 2026-12-16: the declared node types that had no builder, the session producer, and the labellers that nothing called ──
    {
        let path_of = |nodes: &Vec<BCIGraphNode>, suffix: &str| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(suffix))).map(|n| n.node_id);
        let base = format!("/Modalities/BCI/Project_{}/Graph_{}", project_id, graph_id);
        // CSPComponentNode: the component as an entity (index, scores, class); the weights stay on the CspFilterNode it contains
        for comp in &analysis.csp_components {
            let id = node_id; node_id += 1;
            nodes.push(BCIGraphNode { node_id: id, node_type: BCINodeType::CSPComponentNode, content: format!("CSP component {} explained variance {} discriminability {} class {}", comp.component_index, comp.explained_variance, comp.discriminability, if comp.associated_class.is_empty() { "not stated" } else { comp.associated_class.as_str() }),
                materialized_path: Some(format!("{base}/CSPComponent/{}", comp.component_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["csp-component".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: id, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            if let Some(f) = path_of(&nodes, &format!("/CSP/{}", comp.component_id)) { edges.push(BCIGraphEdge { edge_id, from_node: id, to_node: f, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
        }
        // ErrorPotentialNode: one per STATED tie of an ERP component to an epoch (the occurrence of an error-related potential), derived from both
        for e in &analysis.stated_links.error_ties {
            let Some(comp) = analysis.erp_components.iter().find(|c| c.component_id == e.erp_component_id) else { continue };
            let id = node_id; node_id += 1;
            nodes.push(BCIGraphNode { node_id: id, node_type: BCINodeType::ErrorPotentialNode, content: format!("Error-related potential: component {} ({}) in epoch {}", comp.component_id, comp.component_name, e.epoch_id),
                materialized_path: Some(format!("{base}/ErrorPotential/{}-{}", comp.component_id, e.epoch_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["error-potential".into(), comp.component_name.to_lowercase()], hotness_score: 0.0, ..Default::default() });
            edges.push(BCIGraphEdge { edge_id, from_node: root_id, to_node: id, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            for suffix in [format!("/ERP/{}", comp.component_id), format!("/MI/{}", e.epoch_id)] {
                if let Some(t) = path_of(&nodes, &suffix) { edges.push(BCIGraphEdge { edge_id, from_node: id, to_node: t, edge_type: BCIEdgeType::DerivedFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            }
        }
        // CrossModalCommandRef: a command STATES the nodes of another modality's graph it commands (`target_node_ids`); each is a placeholder the cross-modal link step resolves
        for cmd in &analysis.bci_commands {
            let Some(&cn) = cmd_node_ids.get(&cmd.command_id) else { continue };
            let edge_type = match cmd.target_modality.as_str() { "control_system" | "wheelchair" | "drone" => BCIEdgeType::FeedsControlSystem, "avatar" | "3d" | "virtual_reality" => BCIEdgeType::Controls3DAvatar, _ => BCIEdgeType::CommandsKinematicJoint };
            for target in &cmd.target_node_ids {
                let id = node_id; node_id += 1;
                let mut properties = HashMap::new();
                properties.insert("target_modality".to_string(), serde_json::json!(cmd.target_modality));
                properties.insert("target_node_id".to_string(), serde_json::json!(target));
                properties.insert("resolved_by".to_string(), serde_json::json!("graph_crosslink (a judged link); until then this is only what the command states"));
                nodes.push(BCIGraphNode { node_id: id, node_type: BCINodeType::CrossModalCommandRef, content: format!("Reference: node {} of a {} graph, commanded by command {}", target, cmd.target_modality, cmd.command_id),
                    materialized_path: Some(format!("{base}/CommandTarget/{}/{}", cmd.command_id, target)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["cross-modal-ref".into(), cmd.target_modality.clone()], hotness_score: 0.0, properties, ..Default::default() });
                edges.push(BCIGraphEdge { edge_id, from_node: cn, to_node: id, edge_type: edge_type.clone(), weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, ..Default::default() }); edge_id += 1;
            }
        }
        // LABELLERS nothing called (model proposals, already vote-guarded): only for what the source did NOT state, and only when judging is on
        if run_judge {
            let unknown: Vec<NeuralSignal> = analysis.neural_signals.iter().filter(|s| s.electrode_location.as_ref().map_or(true, |r| !not_stated::is_stated(r))).cloned().collect();   // not stated = absent or the Unknown variant
            if !unknown.is_empty() {
                for (sid, region) in executor.infer_brain_regions(&unknown).await {
                    if let Some(n) = nodes.iter_mut().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Signal/{sid}")))) { n.properties.insert("judged_brain_region".to_string(), serde_json::json!(region)); n.content.push_str(&format!(" | brain region (model-proposed, voted): {region}")); }
                }
            }
            let undecoded: Vec<MotorImageryEpoch> = analysis.motor_imagery_epochs.iter().filter(|e| e.decoded_label.is_none()).cloned().collect();
            if !undecoded.is_empty() {
                for (eid, label, _probabilities) in executor.classify_motor_imagery_epochs(&undecoded).await {   // the model's probabilities are not kept: a confidence number is not stored
                    if let Some(n) = nodes.iter_mut().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/MI/{eid}")))) { n.properties.insert("judged_decoded_class".to_string(), serde_json::json!(label)); n.content.push_str(&format!(" | class (model-proposed, voted): {label}")); }
                }
            }
        }
        // SESSION PRODUCER: only what the source states. The session id and the stated latency window ride on every node; the node's own time goes beside them where it has one.
        if analysis.session_id.is_some() || analysis.latency_window_s.is_some() {
            for n in nodes.iter_mut() {
                if let Some(sid) = &analysis.session_id { n.properties.insert("session_id".to_string(), serde_json::json!(sid)); }
                if let Some(w) = analysis.latency_window_s { n.properties.insert("latency_window_s".to_string(), serde_json::json!(w)); }
                if let Some(t) = n.timestamp_sec { n.properties.insert("timestamp_s".to_string(), serde_json::json!(t)); }
            }
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }
    edges.retain(|e| e.from_node != e.to_node ||
        matches!(e.edge_type, BCIEdgeType::CommandsKinematicJoint | BCIEdgeType::FeedsControlSystem | BCIEdgeType::Controls3DAvatar | BCIEdgeType::ExtendedFromEEGGraph | BCIEdgeType::FiredIn)
    );

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = BCIGraph {
        graph_id, project_id, source_description: analysis.source_description,
        nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
        zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("bci save_graph failed: file=assets/pipelines/modalities/BCI/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("bci", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => BCIModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => BCIModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_bci_graph(&mut final_graph).await {
        eprintln!("bci persist: graph built but ZSEI persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    BCIModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// POST /zsei/query helper — same contract the other modality pipelines use:
/// envelope `{query, session_token}`, success-gated, returns the inner `result`.
async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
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

/// Persist the built graph as a real ModalityGraph container (parent =
/// project) + node/edge payload file — the proven revival pattern.
async fn persist_bci_graph(graph: &mut BCIGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("bci".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("BCI graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Bci", "created_at": now,
                "updated_at": now, "provenance": "bci-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["bci"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel = format!("graphs/bci_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    graph.graph_id = new_id;   // 2026-11-27 (G-EDIT fix): the FULL graph is written under the container id it is returned with, so load_graph / save_graph use this one file
    std::fs::write(&abs, serde_json::to_string_pretty(&*graph).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: BCIModalityAction) -> Result<BCIModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: BCIModalityOutput) -> BCIModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = BCIAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.spike_units.as_ref().filter(|v| !v.is_empty()) { a.spike_units.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.decoded_output { a.decoded_motor_outputs.push(v.clone()); any = true; }
    if let Some(v) = &out.p300_responses { a.p300_responses.extend(v.iter().cloned()); any = any || !v.is_empty(); }
    else if let Some(v) = &out.p300_detection { a.p300_responses.push(v.clone()); any = true; }
    if let Some(v) = &out.ssvep_detection { a.ssvep_responses.push(v.clone()); any = true; }
    if let Some(v) = &out.cognitive_state { a.cognitive_states.push(v.clone()); any = true; }
    if let Some(v) = &out.bci_command { a.bci_commands.push(v.clone()); any = true; }
    if let Some(v) = &out.calibration { a.decoder_calibration = Some(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: BCIModalityAction) -> Result<BCIModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        BCIModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(BCIModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(BCIModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        BCIModalityAction::Analyze { data, decode_motor_imagery, sort_spikes, estimate_cognitive_state, extract_p300, extract_ssvep, cue_labels, epoch_window_s, baseline_window_s, target_labels_stated, stimulus_frequencies_hz } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            // 2026-12-16: EEG with markers in a MotorImagery paradigm is analysed for real (bci_read.rs); every other source and paradigm still fails, saying so.
            if let BCIDataSource::EEGWithMarkers { file_path, format, marker_channel, paradigm } = &data {
                // 2026-12-17: P300 and SSVEP recordings are read the same way and handed to the existing actions, epoch by epoch
                if matches!(paradigm, BCIParadigm::P300_Speller | BCIParadigm::SSVEP) {
                    let fail = |e: String| Ok(BCIModalityOutput { success: false, error: Some(e), ..Default::default() });
                    let is_p300 = matches!(paradigm, BCIParadigm::P300_Speller);
                    if is_p300 && target_labels_stated.is_empty() { return fail("a P300 read needs target_labels_stated: which cues are targets is a protocol fact the file does not decide".to_string()); }
                    if !is_p300 && stimulus_frequencies_hz.is_empty() { return fail("an SSVEP read needs stimulus_frequencies_hz: the stimulation frequencies are a protocol fact".to_string()); }
                    let (spans, mut notes) = match bci_read::cue_spans(file_path, format, marker_channel, &cue_labels, epoch_window_s) { Ok(v) => v, Err(e) => return fail(e) };
                    let mut analysis = BCIAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("native read of {file_path}: {} cue epoch(s), {paradigm:?}", spans.len()), paradigm: Some(paradigm.clone()), ..Default::default() };
                    if let Some(first) = spans.first() {
                        analysis.sample_rate_hz = first.fs.round() as u32;
                        analysis.electrode_labels = first.labels.clone();
                        analysis.electrode_count = first.labels.len() as u32;
                    }
                    if is_p300 {
                        let epochs: Vec<ERPEpoch> = spans.iter().map(|s| ERPEpoch { epoch_id: executor.generate_id(), data: s.data.clone(), sample_rate_hz: s.fs.round() as u32, baseline_start_ms: (s.offsets_s.0 * 1000.0) as f32, stimulus_onset_ms: 0.0, epoch_end_ms: (s.offsets_s.1 * 1000.0) as f32, channel_labels: s.labels.clone(), is_target: s.label.as_ref().map_or(false, |l| target_labels_stated.iter().any(|t| t.eq_ignore_ascii_case(l))), stimulus_label: s.label.clone() }).collect();
                        let targets: Vec<bool> = epochs.iter().map(|e| e.is_target).collect();
                        if !epochs.is_empty() {
                            let out = Box::pin(execute_action(BCIModalityAction::ExtractP300 { epochs, stimulus_onset_ms: 0.0, target_labels: targets })).await?;
                            analysis.p300_responses = out.p300_responses.unwrap_or_default();
                        }
                    } else {
                        for s in &spans {
                            let Some(samples) = s.data.first().cloned() else { continue };
                            let indices: Vec<usize> = (0..s.data.len()).collect();
                            let out = Box::pin(execute_action(BCIModalityAction::ExtractSSVEP { epoch: samples, sample_rate_hz: s.fs.round() as u32, stimulus_frequencies_hz: stimulus_frequencies_hz.clone(), channel_indices: indices, channels: s.data.clone(), judge: false })).await?;
                            match out.ssvep_detection {
                                Some(r) => analysis.ssvep_responses.push(r),
                                None => notes.push(format!("the cue at {:.3} s gave no SSVEP measurement{}", s.onset_s, out.error.map(|e| format!(": {e}")).unwrap_or_default())),
                            }
                        }
                    }
                    analysis.processing_notes = notes;
                    return Ok(BCIModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
                }
                if matches!(paradigm, BCIParadigm::MotorImagery) {
                    let params = bci_read::AnalyzeParams { baseline_window_s, path: file_path, format, marker_channel, paradigm, decode: decode_motor_imagery, cue_labels: &cue_labels, epoch_window_s };
                    return Ok(match bci_read::analyze_motor_imagery(&params, || executor.generate_id()) {
                        Ok(analysis) => BCIModalityOutput { success: true, analysis: Some(analysis), notes: if sort_spikes || estimate_cognitive_state || extract_p300 || extract_ssvep { vec![format!("asked but NOT run for an EEG motor-imagery file read: sort_spikes={sort_spikes}, estimate_cognitive_state={estimate_cognitive_state}, extract_p300={extract_p300}, extract_ssvep={extract_ssvep} (their own actions read raw data; none was applied silently)")] } else { vec![] }, ..Default::default() },
                        Err(e) => BCIModalityOutput { success: false, error: Some(e), ..Default::default() },
                    });
                }
            }
            let source_description = match &data {
                BCIDataSource::EEGWithMarkers { file_path, paradigm, .. } =>
                    format!("EEG+Markers: {} paradigm={:?}", file_path, paradigm),
                BCIDataSource::InvasiveNeural { file_path, recording_type, electrode_count, .. } =>
                    format!("Invasive {:?}: {} {} electrodes", recording_type, file_path, electrode_count),
                BCIDataSource::FNIRS { file_path, channel_count, .. } =>
                    format!("fNIRS: {} {} channels", file_path, channel_count),
                BCIDataSource::EEG_EMG_Combined { eeg_file, eeg_channels, emg_channels, .. } =>
                    format!("EEG+EMG: {} {}EEG+{}EMG channels", eeg_file, eeg_channels, emg_channels),
                BCIDataSource::PreprocessedFeatures { feature_file, feature_type, .. } =>
                    format!("Features {:?}: {}", feature_type, feature_file),
                BCIDataSource::Synthetic { paradigm, trial_count, snr_db, .. } =>
                    format!("Synthetic {:?}: {} trials SNR={:.0}dB", paradigm, trial_count, snr_db),
                BCIDataSource::LiveHardware { endpoint, hardware, channel_count, .. } =>
                    format!("Live {:?}: {} {} ch", hardware, endpoint, channel_count),
            };
            return Ok(BCIModalityOutput { success: false, error: Some(format!("{} — received: {}", "BCI analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a BCI analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        BCIModalityAction::CreateGraph { analysis, project_id, judge } => {
            Ok(create_graph(&executor, analysis, project_id, judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        BCIModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        BCIModalityAction::UpdateGraph { graph_id, new_commands, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();

            for cmd_update in &new_commands {
                if let Some(ref cmd) = cmd_update.generated_command {
                    graph.nodes.push(BCIGraphNode {
                        node_id: next_nid, node_type: BCINodeType::BCICommandNode,
                        content: format!("Updated cmd: {:?} t={:.1}s", cmd.command_type, cmd.timestamp_sec),
                        timestamp_sec: Some(cmd.timestamp_sec),
                        command_type: Some(format!("{:?}", cmd.command_type)),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: vec!["bci-command".into(), "updated".into()], hotness_score: 0.0, ..Default::default()
                    });
                    graph.edges.push(BCIGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: BCIEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    next_eid += 1; next_nid += 1;
                }
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} commands → {} new nodes", new_commands.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BCIModalityAction::SortSpikes { raw_data, electrode_geometry, method, detect_threshold_std, judge: run_judge } => {
            let mut spike_units = Vec::new();
            let sample_rate_hz = raw_data.sample_rate_hz;

            for (ch_idx, (channel, ch_id)) in raw_data.raw_voltage.iter().zip(raw_data.channel_ids.iter()).enumerate() {
                let spike_times = PipelineExecutor::threshold_detect_spikes(channel, sample_rate_hz, detect_threshold_std);
                if spike_times.is_empty() { continue; }
                let (isi_mean, isi_cv) = PipelineExecutor::compute_isi_stats(&spike_times);
                let firing_rate = spike_times.len() as f32 / raw_data.duration_sec;

                // Waveform extraction: 1ms pre + 2ms post spike
                let pre_samples = (sample_rate_hz as f32 * 0.001) as usize;
                let post_samples = (sample_rate_hz as f32 * 0.002) as usize;
                let waveform_len = pre_samples + post_samples;
                let waveform_mean: Vec<f32> = spike_times.iter().fold(   /* 2026-11-26: EVERY spike (the first-100 cap removed) */
                    vec![0.0f32; waveform_len],
                    |mut acc, &spike_t| {
                        let center = (spike_t * sample_rate_hz as f64) as usize;
                        let start = center.saturating_sub(pre_samples);
                        let end = (center + post_samples).min(channel.len());
                        for (i, s) in (start..end).enumerate() {
                            if i < acc.len() { acc[i] += channel[s]; }
                        }
                        acc
                    },
                ).into_iter().map(|v| v / spike_times.len().max(1) as f32).collect();

                let waveform_std: Vec<f32> = spike_times.iter().fold(   /* 2026-11-26: EVERY spike (the first-100 cap removed) */
                    vec![0.0f32; waveform_len],
                    |mut acc, &spike_t| {
                        let center = (spike_t * sample_rate_hz as f64) as usize;
                        let start = center.saturating_sub(pre_samples);
                        let end = (center + post_samples).min(channel.len());
                        for (i, s) in (start..end).enumerate() {
                            if i < acc.len() {
                                let diff = channel[s] - waveform_mean.get(i).copied().unwrap_or(0.0);
                                acc[i] += diff * diff;
                            }
                        }
                        acc
                    },
                ).into_iter().map(|v| (v / spike_times.len().max(1) as f32).sqrt()).collect();

                // Unit type: the ISI rule only NOMINATES (CV < 0.3 and mean ISI < 5 ms → fast spiking; CV > 1.5 → bursting; anything else nominates nothing — it used to be
                // asserted `Regular`). With `judge`, a strength-N yes/no on the measured statistics decides the nomination.
                let nominated = if isi_cv < 0.3 && isi_mean < 5.0 {
                    Some(SpikeUnitType::FastSpiking)
                } else if isi_cv > 1.5 {
                    Some(SpikeUnitType::BurstSpiking)
                } else {
                    None
                };
                let (mut unit_type_judgement, mut unit_type_basis) = (None, "no rule nominated a type".to_string());
                let unit_type = match nominated {
                    None => SpikeUnitType::Unclassified,
                    Some(t) if !run_judge => { unit_type_basis = "ISI rule NOMINATION, not judged (CV < 0.3 and ISI < 5 ms: fast spiking; CV > 1.5: bursting)".to_string(); t }
                    Some(t) => {
                        let q = format!(
                            "A sorted spike unit on channel {}: firing rate {:.2} Hz, mean inter-spike interval {:.2} ms, ISI coefficient of variation {:.3}, {} spikes. \
                             Do these measurements support that this unit is {:?}?", ch_id, firing_rate, isi_mean, isi_cv, spike_times.len(), t);
                        let ex = &executor;
                        let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                        unit_type_judgement = Some(judge::verdict_record("bci:spike_unit_type", "ISI statistics rule", &q, yes));
                        unit_type_basis = if yes { "JUDGED: the rule's nomination, confirmed strength-N".to_string() } else { format!("judged NOT {t:?} (the ISI rule had nominated it)") };
                        if yes { t } else { SpikeUnitType::Unclassified }
                    }
                };

                // Isolation quality from SNR of waveform
                let peak_amp = waveform_mean.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
                let noise_rms = waveform_std.iter().map(|v| v * v).sum::<f32>() / waveform_std.len().max(1) as f32;
                let waveform_snr = if noise_rms > 1e-10 { 20.0 * (peak_amp / noise_rms.sqrt()).log10() } else { 0.0 };
                let isolation_quality = if waveform_snr > 20.0 { IsolationQuality::Excellent }
                    else if waveform_snr > 12.0 { IsolationQuality::Good }
                    else if waveform_snr > 6.0 { IsolationQuality::Marginal }
                    else { IsolationQuality::Poor };

                spike_units.push(SpikeUnit {
                    unit_id: executor.generate_id(),
                    channel_id: ch_id.clone(),
                    unit_type,
                    unit_type_basis,
                    unit_type_judgement,
                    mean_firing_rate_hz: firing_rate,
                    interspike_interval_mean_ms: isi_mean,
                    interspike_interval_cv: isi_cv,
                    waveform_mean,
                    waveform_std,
                    isolation_quality,
                    preferred_direction: None,
                    tuning_depth: None,
                    brain_region: BrainRegion::Unknown,
                });
            }

            Ok(BCIModalityOutput { success: true, spike_units: Some(spike_units), ..Default::default() })
        }

        BCIModalityAction::DecodeMotorImagery { features, paradigm, decoder_type, target_dof: _, training } => {
            let trials: Vec<(&str, Vec<f32>)> = training.iter().map(|t| (t.label.as_str(), feature_vector(&t.features))).collect();
            let fitted = diagonal_lda(&trials, &feature_vector(&features));
            let mut notes = vec![];
            let decoded = match fitted {
                Ok(c) => { notes.push(format!("diagonal linear discriminant fitted on the {} given trials ({paradigm:?}); the requested decoder is recorded, not run", trials.len())); Ok(c) }
                Err(why) if matches!(paradigm, MotorImaginaryParadigm::LeftRight) => erd_left_right(&features).map(|c| {
                    notes.push(format!("no usable training trials ({why}): decided by the contralateral mu/beta desynchronisation rule on C3 and C4, not by a trained decoder"));
                    c
                }),
                Err(why) => Err(why),
            };
            Ok(match decoded {
                Ok(decoded_class) => BCIModalityOutput {
                    success: true,
                    notes,
                    decoded_output: Some(DecodedMotorOutput {
                        output_id: executor.generate_id(),
                        epoch_id: features.epoch_id,
                        timestamp_sec: features.epoch_start_sec as f64,
                        decoded_class,
                        class_probabilities: HashMap::new(), // no self-reported scores
                        continuous_output: vec![],
                        decoder_type,
                        is_correct: None,
                    }),
                    ..Default::default()
                },
                Err(e) => BCIModalityOutput { success: false, error: Some(e), ..Default::default() },
            })
        }

        BCIModalityAction::ExtractP300 { epochs, stimulus_onset_ms, target_labels } => {
            // 2026-12-06 (register: dropped values and invented inputs). EVERY epoch's response is returned (it was the last one only).
            // The P300 and N200 are read from the channel labelled Pz when the epoch names one (P300 is largest there), else from the
            // channel average — stated in each response's `p300_basis`. A detection is decided against the median P300 amplitude of the
            // epochs supplied (it was a fixed 2.0 µV, and it also required the epoch's own target label — truth, not a detection). An
            // epoch whose 250–500 ms window lies outside its samples is reported as not measured, never answered with 0.0.
            fn corrected(signal: &[f32], onset: usize) -> Vec<f32> {
                let b = onset.min(signal.len());
                let baseline_mean = if b > 0 { signal[..b].iter().sum::<f32>() / b as f32 } else { 0.0 };
                signal.iter().map(|v| v - baseline_mean).collect()
            }
            fn win<'a>(signal: &'a [f32], a: usize, b: usize) -> &'a [f32] { &signal[a..b.min(signal.len())] }
            let mut responses: Vec<P300Response> = Vec::new();
            let mut amplitudes: Vec<f32> = Vec::new();
            let mut not_measured: Vec<u64> = Vec::new();

            for (epoch, &is_target) in epochs.iter().zip(target_labels.iter()) {
                let sample_rate_hz = epoch.sample_rate_hz as f32;
                let onset_sample = ((stimulus_onset_ms - epoch.baseline_start_ms) / 1000.0 * sample_rate_hz) as usize;
                let p300_start_sample = onset_sample + (0.250 * sample_rate_hz) as usize;
                let p300_end_sample = onset_sample + (0.500 * sample_rate_hz) as usize;
                let n200_start = onset_sample + (0.150 * sample_rate_hz) as usize;
                let n200_end = onset_sample + (0.250 * sample_rate_hz) as usize;

                let n_channels = epoch.data.len();
                let n_samples = epoch.data.first().map(|c| c.len()).unwrap_or(0);
                // the averaged ERP of the epoch, returned with every response
                let erp_waveform: Vec<f32> = (0..n_samples).map(|s| {
                    epoch.data.iter().map(|ch| ch.get(s).copied().unwrap_or(0.0)).sum::<f32>() / n_channels.max(1) as f32
                }).collect();
                // the signal the peaks are read from: the channel labelled Pz when the epoch names one, else the channel average
                let pz = epoch.channel_labels.iter().position(|l| l.trim().eq_ignore_ascii_case("pz"))
                    .filter(|&i| n_samples > 0 && epoch.data.get(i).map_or(false, |ch| ch.len() == n_samples));
                let (signal, p300_basis) = match pz {
                    Some(i) => (corrected(&epoch.data[i], onset_sample), format!("channel {}", epoch.channel_labels[i])),
                    None => (corrected(&erp_waveform, onset_sample), format!("average of {n_channels} channels")),
                };
                if n_samples == 0 || p300_start_sample >= signal.len() {
                    not_measured.push(epoch.epoch_id);
                    continue;
                }
                // P300: the positive peak 250–500 ms after the stimulus
                let (p300_amp, p300_lat_offset) = win(&signal, p300_start_sample, p300_end_sample).iter().enumerate()
                    .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(i, &v)| (v, i))
                    .unwrap_or((0.0, 0));
                let p300_latency_ms = (p300_start_sample + p300_lat_offset) as f32 / sample_rate_hz * 1000.0
                    - (onset_sample as f32 / sample_rate_hz * 1000.0 - stimulus_onset_ms);
                // N200: the negative peak 150–250 ms after the stimulus
                let (n200_amp, n200_lat_offset) = win(&signal, n200_start, n200_end).iter().enumerate()
                    .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(i, &v)| (v, i))
                    .unwrap_or((0.0, 0));
                let n200_latency_ms = (n200_start + n200_lat_offset) as f32 / sample_rate_hz * 1000.0
                    - (onset_sample as f32 / sample_rate_hz * 1000.0 - stimulus_onset_ms);
                // each channel's own P300 amplitude: its baseline-corrected maximum in the window (a channel whose length differs is left out)
                let channel_contributions: HashMap<String, f32> = epoch.channel_labels.iter().enumerate().filter_map(|(i, label)| {
                    let ch = epoch.data.get(i).filter(|ch| ch.len() == n_samples)?;
                    Some((label.clone(), win(&corrected(ch, onset_sample), p300_start_sample, p300_end_sample).iter().copied().fold(f32::NEG_INFINITY, f32::max)))
                }).collect();

                responses.push(P300Response {
                    response_id: executor.generate_id(),
                    epoch_id: epoch.epoch_id,
                    is_target,
                    p300_amplitude_uv: p300_amp,
                    p300_latency_ms,
                    n200_amplitude_uv: Some(n200_amp),
                    n200_latency_ms: Some(n200_latency_ms),
                    erp_waveform,
                    // decided below, against the threshold derived from the supplied epochs
                    detection: false,
                    detection_threshold_uv: None,
                    p300_basis,
                    channel_contributions,
                });
                amplitudes.push(p300_amp);
            }

            // the threshold is DERIVED, never a constant: the median P300 amplitude of the epochs supplied; an epoch is a detection when
            // its amplitude is above it (with one epoch nothing can be above the median, and none is)
            amplitudes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = amplitudes.get(amplitudes.len() / 2).copied();
            for r in &mut responses {
                r.detection_threshold_uv = median;
                r.detection = median.map(|m| r.p300_amplitude_uv > m).unwrap_or(false);
            }
            let detections = responses.iter().filter(|r| r.detection).count();
            Ok(BCIModalityOutput {
                success: true,
                // `p300_detection` keeps the last response, as before; every response is in `p300_responses`
                p300_detection: responses.last().cloned(),
                p300_responses: Some(responses.clone()),
                query_result: Some(serde_json::json!({
                    "epochs_supplied": epochs.len(),
                    "epochs_measured": responses.len(),
                    "epochs_not_measured": not_measured,
                    "not_measured_reason": "the 250–500 ms window after the stimulus lies outside the epoch's samples",
                    "detections": detections,
                    "threshold_uv": median,
                    "threshold_basis": "the median P300 amplitude of the supplied epochs",
                })),
                ..Default::default()
            })
        }

        BCIModalityAction::ExtractSSVEP { epoch, sample_rate_hz, stimulus_frequencies_hz, channel_indices, channels, judge: run_judge } => {
            let n = epoch.len();
            if n == 0 {
                return Ok(BCIModalityOutput { success: false, error: Some("Empty epoch".into()), ..Default::default() });
            }

            // Compute FFT magnitudes via Goertzel algorithm for target frequencies
            let compute_goertzel = |signal: &[f32], target_hz: f32, sr: u32| -> f32 {
                let k = (target_hz / sr as f32 * signal.len() as f32).round() as usize;
                let omega = 2.0 * std::f32::consts::PI * k as f32 / signal.len() as f32;
                let coeff = 2.0 * omega.cos();
                let (mut s1, mut s2) = (0.0f32, 0.0f32);
                for &x in signal.iter() {
                    let s0 = x + coeff * s1 - s2;
                    s2 = s1; s1 = s0;
                }
                (s1 * s1 + s2 * s2 - s1 * s2 * coeff).sqrt()
            };

            // Noise floor: adjacent frequency bins
            let compute_noise = |signal: &[f32], target_hz: f32, sr: u32| -> f32 {
                let noise_offsets = [-3.0f32, -2.0, -1.0, 1.0, 2.0, 3.0]; // Hz offsets
                let noise_values: Vec<f32> = noise_offsets.iter()
                    .map(|&off| compute_goertzel(signal, (target_hz + off).max(1.0), sr))
                    .collect();
                noise_values.iter().sum::<f32>() / noise_values.len() as f32
            };

            let mut best_response: Option<SSVEPResponse> = None;
            let mut best_snr = f32::NEG_INFINITY;

            for &stim_freq in &stimulus_frequencies_hz {
                // the selected channels are measured; each channel's own ratio is reported as its weight
                let signals: Vec<&[f32]> = if channel_indices.is_empty() {
                    vec![&epoch]
                } else {
                    match channel_indices.iter().map(|&i| channels.get(i).map(|c| c.as_slice())).collect() {
                        Some(v) => v,
                        None => return Ok(BCIModalityOutput { success: false, error: Some("channel_indices need `channels` holding each selected channel's samples".into()), ..Default::default() }),
                    }
                };
                let ratios: Vec<f32> = signals.iter().map(|x| {
                    let n = compute_noise(x, stim_freq, sample_rate_hz);
                    if n > 1e-8 { compute_goertzel(x, stim_freq, sample_rate_hz) / n } else { f32::NAN }
                }).collect();
                let finite: Vec<f32> = ratios.iter().copied().filter(|r| r.is_finite()).collect();
                if finite.is_empty() { continue; } // no noise floor to compare with: nothing is reported for this frequency
                let snr_ratio = finite.iter().sum::<f32>() / finite.len() as f32;

                // Compute harmonics (2f, 3f, 4f)
                let harmonics: Vec<(f32, f32)> = (2u32..=4).map(|h| {
                    let hf = stim_freq * h as f32;
                    let hp = compute_goertzel(&epoch, hf, sample_rate_hz);
                    let hp_db = if hp > 1e-10 { 20.0 * hp.log10() } else { -60.0 };
                    (hf, hp_db)
                }).collect();

                let response_freq = stim_freq; // fundamental; could also be strongest harmonic
                let detected = snr_ratio > 1.5; // SNR > 1.5 = SSVEP detected

                let channel_weights = ratios.clone();

                if snr_ratio > best_snr {
                    best_snr = snr_ratio;
                    best_response = Some(SSVEPResponse {
                        response_id: executor.generate_id(),
                        stimulus_freq_hz: stim_freq,
                        response_freq_hz: response_freq,
                        snr_ratio,
                        harmonics,
                        channel_weights,
                        detected,
                        phase_lag_ms: None,
                        detection_basis: "SNR > 1.5 rule NOMINATION, not judged".to_string(),
                        detection_judgement: None,
                    });
                }
            }

            // the strongest response only is judged (it is the one reported): the SNR rule nominates, a strength-N yes/no decides
            if run_judge {
                if let Some(r) = best_response.as_mut().filter(|r| r.detected) {
                    let q = format!(
                        "An EEG epoch of {} samples at {} Hz, stimulus {:.2} Hz: power at the stimulus frequency over the neighbouring-frequency noise = {:.3}; harmonic powers \
                         (Hz, dB) = {:?}. Is there a real steady-state visual evoked response at {:.2} Hz?", n, sample_rate_hz, r.stimulus_freq_hz, r.snr_ratio, r.harmonics, r.stimulus_freq_hz);
                    let ex = &executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    r.detection_judgement = Some(judge::verdict_record("bci:ssvep_detection", "SNR > 1.5", &q, yes));
                    r.detection_basis = if yes { "JUDGED: the SNR nomination, confirmed strength-N" } else { "judged NO (the SNR rule had nominated it)" }.to_string();
                    r.detected = yes;
                }
            }

            Ok(BCIModalityOutput {
                success: true,
                ssvep_detection: best_response,
                ..Default::default()
            })
        }

        BCIModalityAction::ClosedLoopUpdate { graph_id, decoded_state, feedback_type } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            // Add decoded state and feedback event to graph
            let state_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;

            graph.nodes.push(BCIGraphNode {
                node_id: state_nid, node_type: BCINodeType::DecodedMotorOutputNode,
                content: format!("ClosedLoop state: {:?} class={:?} feedback={:?}",
                    decoded_state.decoder_state, decoded_state.decoded_class, feedback_type),
                decoded_class: decoded_state.decoded_class.clone(),
                timestamp_sec: Some(decoded_state.timestamp_sec),
                mental_workload: decoded_state.mental_workload,
                attention_level: decoded_state.attention_level,
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["closed-loop".into(), "decoded".into()], hotness_score: 0.0, ..Default::default()
            });
            graph.edges.push(BCIGraphEdge {
                edge_id: next_eid, from_node: graph.root_node_id, to_node: state_nid,
                edge_type: BCIEdgeType::ClosedLoopUpdate, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
            });

            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Closed-loop update: {:?}", feedback_type), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BCIModalityAction::EstimateCognitiveState { features, state_model, claims } => {
            let engagement = PipelineExecutor::compute_engagement_index(&features);
            // E10 §A 46: each requested CLAIM judged yes/no on the published indices (no invented composites, no self-reported score)
            let mut claim_judgements: Vec<serde_json::Value> = Vec::new();
            let ex = &executor;
            for claim in claims.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
                let q = format!(
                    "EEG feature window, PUBLISHED indices only: θ/α power ratio {:.4} (a workload correlate), engagement index β/(α+θ) {} (Pope et al. \
                     1995), frontal alpha asymmetry {:.4} (right > left → negative), sample entropy {:.4}, frontal θ {:.4}, parietal α {:.4}, prefrontal β \
                     {:.4}. Do these measurements SUPPORT the claim \"{}\" for this window?",
                    features.theta_alpha_ratio, if engagement.is_finite() { format!("{engagement:.4}") } else { "undefined (α+θ = 0)".to_string() },
                    features.frontal_asymmetry_alpha, features.sample_entropy, features.frontal_theta_power, features.parietal_alpha_power,
                    features.prefrontal_beta_power, claim);
                let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                let mut rec = judge::verdict_record("bci:cognitive_state_claim", "published EEG indices (no composite, no threshold)", &q, yes);
                rec["claim"] = serde_json::json!(claim);
                rec["validation"] = serde_json::json!("UNVALIDATED: no labelled cognitive-state data has been graphed to check this judgement (DATA gap, register §Q 46)");
                claim_judgements.push(rec);
            }

            // 2026-11-26: published indices only (see CognitiveStateEstimate); composites with invented weights/thresholds are absent
            let workload = features.theta_alpha_ratio;
            let emotional_valence = -features.frontal_asymmetry_alpha;
            Ok(BCIModalityOutput {
                success: true,
                cognitive_state: Some(CognitiveStateEstimate {
                    estimate_id: executor.generate_id(),
                    timestamp_sec: 0.0,
                    window_duration_sec: 1.0,
                    mental_workload: workload,
                    attention_level: if engagement.is_finite() { Some(engagement) } else { None },
                    vigilance: None,
                    fatigue_index: None,
                    emotional_valence,
                    arousal: None,
                    mind_wandering: None,
                    flow_state: None,
                    model_used: format!("{:?} — published indices only (engagement β/(α+θ), θ/α ratio, frontal alpha asymmetry; raw values)", state_model),
                    raw_features: features,
                    claim_judgements,
                }),
                ..Default::default()
            })
        }

        BCIModalityAction::CalibrateDecoder { training_data, paradigm, decoder_type } => {
            // SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14). The unreachable body had a usable SCAFFOLD (class-label collection, chance-corrected kappa, a confusion
            // matrix, DecoderCalibration assembly), kept here; its NUMBERS were invented (accuracy "simulated 70-85 % from high-gamma SNR", errors spread evenly over the
            // other classes, feature importances 0.35/0.25/0.20/0.15/0.05). They are replaced by a REAL decoder:
            //  * feature vector per trial = csp_features ‖ alpha_band_power ‖ beta_band_power ‖ high_gamma_power ‖ ersp_db (flattened) ‖ power_bands (sorted by band name);
            //    every trial must have the same layout (else the error names the first mismatch — nothing is padded or truncated);
            //  * DIAGONAL LDA (class means, pooled within-class variance per feature; a feature with zero pooled variance is excluded and counted), equal priors;
            //  * LEAVE-ONE-OUT cross-validation over EVERY trial → the real confusion matrix (rows = true, columns = predicted), accuracy = trace / n,
            //    Cohen's kappa from the matrix MARGINALS (not 1/k chance);
            //  * feature importance = mean Fisher ratio (between-class variance of the class means / pooled within-class variance) of each feature GROUP, on all trials.
            // Only LDA is native: other decoder types are refused by name (no number is produced for a decoder that was not trained).
            let _ = &paradigm;
            if !matches!(decoder_type, DecoderType::LDA) { return Ok(BCIModalityOutput { success: false, error: Some(format!("decoder {:?} is not native yet — only diagonal LDA is (leave-one-out validated); no accuracy is produced for an untrained decoder", decoder_type)), ..Default::default() }); }
            let class_labels: Vec<String> = { let mut l: Vec<String> = training_data.iter().map(|t| t.true_label.clone()).collect(); l.sort(); l.dedup(); l };
            let (n, k) = (training_data.len(), class_labels.len());
            if k < 2 || n < k + 1 { return Ok(BCIModalityOutput { success: false, error: Some(format!("calibration needs >= 2 classes and more trials than classes (got {n} trials, {k} classes)")), ..Default::default() }); }
            let groups = |f: &MotorImageryFeatures| -> Vec<(String, Vec<f32>)> {
                let mut g = vec![("csp_features".to_string(), f.csp_features.clone()), ("alpha_band_power".to_string(), f.alpha_band_power.clone()), ("beta_band_power".to_string(), f.beta_band_power.clone()), ("high_gamma_power".to_string(), f.high_gamma_power.clone()), ("ersp_db".to_string(), f.ersp_db.iter().flatten().copied().collect())];
                let mut bands: Vec<&String> = f.power_bands.keys().collect(); bands.sort();
                for b in bands { g.push((format!("power_band:{b}"), f.power_bands[b].clone())); }
                g
            };
            let layout: Vec<(String, usize)> = groups(&training_data[0].features).iter().map(|(n_, v)| (n_.clone(), v.len())).collect();
            let mut x: Vec<Vec<f64>> = Vec::with_capacity(n); let mut y: Vec<usize> = Vec::with_capacity(n);
            for t in &training_data {
                let g = groups(&t.features); let lay: Vec<(String, usize)> = g.iter().map(|(a, v)| (a.clone(), v.len())).collect();
                if lay != layout { return Ok(BCIModalityOutput { success: false, error: Some(format!("trial {} has feature layout {:?}, the first trial {:?} — trials must share one layout (nothing is padded or cut)", t.trial_id, lay, layout)), ..Default::default() }); }
                x.push(g.into_iter().flat_map(|(_, v)| v.into_iter().map(|z| z as f64)).collect()); y.push(class_labels.iter().position(|c| *c == t.true_label).unwrap());
            }
            let d = x[0].len();
            if d == 0 { return Ok(BCIModalityOutput { success: false, error: Some("the trials carry no features".into()), ..Default::default() }); }
            // class means + pooled within-class variance over a subset of trials
            let fit = |skip: Option<usize>| -> (Vec<Vec<f64>>, Vec<f64>, Vec<usize>) {
                let mut cnt = vec![0usize; k]; let mut mu = vec![vec![0.0f64; d]; k];
                for i in 0..n { if Some(i) == skip { continue; } cnt[y[i]] += 1; for j in 0..d { mu[y[i]][j] += x[i][j]; } }
                for c in 0..k { if cnt[c] > 0 { for j in 0..d { mu[c][j] /= cnt[c] as f64; } } }
                let mut var = vec![0.0f64; d]; let mut dof = 0usize;
                for i in 0..n { if Some(i) == skip { continue; } dof += 1; for j in 0..d { let r = x[i][j] - mu[y[i]][j]; var[j] += r * r; } }
                let dof = dof.saturating_sub(k).max(1); for v in var.iter_mut() { *v /= dof as f64; }
                (mu, var, cnt)
            };
            let mut confusion = vec![vec![0u32; k]; k];
            for i in 0..n {
                let (mu, var, cnt) = fit(Some(i));
                let pred = (0..k).filter(|&c| cnt[c] > 0).min_by(|&a, &b| {
                    let dist = |c: usize| (0..d).filter(|&j| var[j] > 0.0).map(|j| (x[i][j] - mu[c][j]).powi(2) / var[j]).sum::<f64>();
                    dist(a).partial_cmp(&dist(b)).unwrap_or(std::cmp::Ordering::Equal) }).unwrap_or(0);
                confusion[y[i]][pred] += 1;
            }
            let acc = (0..k).map(|c| confusion[c][c]).sum::<u32>() as f64 / n as f64;
            let pe: f64 = (0..k).map(|c| { let row: u32 = confusion[c].iter().sum(); let col: u32 = (0..k).map(|r| confusion[r][c]).sum(); row as f64 * col as f64 }).sum::<f64>() / (n as f64 * n as f64);
            let kappa = if (1.0 - pe).abs() < 1e-12 { f64::NAN } else { (acc - pe) / (1.0 - pe) };
            let (mu, var, cnt) = fit(None); let mut feature_importance: HashMap<String, f32> = HashMap::new(); let mut off = 0usize; let mut excluded = 0usize;
            let grand: Vec<f64> = (0..d).map(|j| (0..k).map(|c| cnt[c] as f64 * mu[c][j]).sum::<f64>() / n as f64).collect();
            for (name, len) in &layout {
                let fr: Vec<f64> = (off..off + len).filter_map(|j| { if var[j] > 0.0 { Some((0..k).map(|c| cnt[c] as f64 * (mu[c][j] - grand[j]).powi(2)).sum::<f64>() / n as f64 / var[j]) } else { excluded += 1; None } }).collect();
                if !fr.is_empty() { feature_importance.insert(name.clone(), (fr.iter().sum::<f64>() / fr.len() as f64) as f32); }
                off += len;
            }
            if excluded > 0 { feature_importance.insert("_features_with_zero_variance_excluded".into(), excluded as f32); }
            Ok(BCIModalityOutput {
                success: true,
                calibration: Some(DecoderCalibration {
                    calibration_id: executor.generate_id(), decoder_type, training_trial_count: n as u32, class_labels,
                    cross_validated_accuracy: acc as f32, kappa_coefficient: kappa as f32, calibration_date: executor.now_iso8601(),
                    feature_importance, confusion_matrix: confusion,
                }),
                ..Default::default()
            })
        }

        BCIModalityAction::GenerateCommand { graph_id, decoded_state, command_space } => {
            // Map decoded neural state to the target command space
            let command_values: Vec<f32> = match &command_space {
                CommandSpace::DiscreteClasses => {
                    // One-hot encoding of decoded class index
                    // index of the decoded class among the classes in name order (a map has no order of its own)
                    let mut names: Vec<&String> = decoded_state.class_probabilities.keys().collect();
                    names.sort();
                    names.iter().position(|n| Some(n.as_str()) == decoded_state.decoded_class.as_deref()).map(|i| vec![i as f32]).unwrap_or_default()
                }
                CommandSpace::ContinuousXY => {
                    decoded_state.continuous_output.iter().take(2).cloned().collect()
                }
                CommandSpace::ContinuousXYZ => {
                    decoded_state.continuous_output.iter().take(3).cloned().collect()
                }
                CommandSpace::SixDOF => {
                    exactly(&decoded_state.continuous_output, 6)
                }
                CommandSpace::RobotJointAngles { joint_count } => {
                    // Map decoded continuous output to joint angles via kinematics proxy
                    let n = *joint_count as usize;
                    exactly(&decoded_state.continuous_output, n)
                }
                CommandSpace::ProtheticGrip => {
                    // Decoded class → grip aperture (0=open, 1=closed, 0.5=pinch, etc.)
                    match decoded_state.decoded_class.as_deref() {
                        Some("Right") | Some("Close") => vec![1.0],
                        Some("Left") | Some("Open") => vec![0.0],
                        Some("Foot") | Some("Pinch") => vec![0.5],
                        _ => vec![],
                    }
                }
                CommandSpace::WheelchairNavigation => {
                    // Left/Right → angular velocity; forward/back → linear velocity
                    exactly(&decoded_state.continuous_output, 2)
                }
                CommandSpace::CursorControl => {
                    exactly(&decoded_state.continuous_output, 2) // cursor velocity comes from a continuous decoder
                }
                CommandSpace::Custom(_) => decoded_state.continuous_output.clone(),
            };

            if command_values.is_empty() {
                return Ok(BCIModalityOutput { success: false, error: Some(format!("the decoded state does not hold what a {command_space:?} command needs: none is made up")), ..Default::default() });
            }

            let command_type = if command_values.len() <= 1 {
                BCICommandType::DiscreteClass
            } else {
                BCICommandType::ContinuousVelocity
            };

            let target_modality = match &command_space {
                CommandSpace::RobotJointAngles { .. } | CommandSpace::SixDOF => "kinematics".into(),
                CommandSpace::WheelchairNavigation => "control_system".into(),
                CommandSpace::ProtheticGrip => "kinematics".into(),
                CommandSpace::CursorControl => "control_system".into(),
                _ => "kinematics".into(),
            };

            Ok(BCIModalityOutput {
                success: true,
                bci_command: Some(BCICommand {
                    command_id: executor.generate_id(),
                    timestamp_sec: decoded_state.timestamp_sec,
                    command_type,
                    target_modality,
                    target_node_ids: vec![],
                    command_values,
                    command_space,
                    decoded_from_epoch_id: None,
                    latency_ms: None, // not measured
                    executed: false,
                }),
                ..Default::default()
            })
        }

        BCIModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                BCIGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                BCIGraphQuery::SpikeUnits => {
                    let units: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::SpikeUnitNode)).collect();
                    serde_json::json!({ "spike_units": units })
                }
                BCIGraphQuery::MotorImageryEpochs { class_label } => {
                    let epochs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::MotorImageryEpochNode))
                        .filter(|n| class_label.as_ref().map(|c| n.decoded_class.as_deref() == Some(c.as_str())).unwrap_or(true))
                        .collect();
                    serde_json::json!({ "epochs": epochs })
                }
                BCIGraphQuery::BCICommands => {
                    let cmds: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::BCICommandNode)).collect();
                    serde_json::json!({ "commands": cmds })
                }
                BCIGraphQuery::CognitiveStates => {
                    let states: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::CognitiveStateNode)).collect();
                    serde_json::json!({ "cognitive_states": states })
                }
                BCIGraphQuery::P300Detections => {
                    let p3s: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::P300ResponseNode)).collect();
                    serde_json::json!({ "p300_responses": p3s })
                }
                BCIGraphQuery::SSVEPDetections => {
                    let ssveps: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::SSVEPResponseNode)).collect();
                    serde_json::json!({ "ssvep_responses": ssveps })
                }
                BCIGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                            && matches!(e.edge_type,
                                BCIEdgeType::CommandsKinematicJoint |
                                BCIEdgeType::FeedsControlSystem |
                                BCIEdgeType::Controls3DAvatar |
                                BCIEdgeType::ExtendedFromEEGGraph
                            ))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                BCIGraphQuery::DecoderCalibration => {
                    let cal: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::DecoderCalibrationNode)).collect();
                    serde_json::json!({ "calibrations": cal })
                }
                BCIGraphQuery::FeedbackEvents => {
                    let fbs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BCINodeType::FeedbackEventNode)).collect();
                    serde_json::json!({ "feedback_events": fbs })
                }
                BCIGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                BCIGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                BCIGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(BCIModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        BCIModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BCIModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                BCISemanticHook::OnGraphCreated | BCISemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    // Keep this run's accepted and rejected records; exact repeats are not appended twice.
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(BCIGraphEdge {
                                edge_id: next_eid, from_node: from, to_node: to,
                                edge_type: etype, weight: 1.0,
                                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                                ..Default::default()
                            });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                BCISemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    // Retain self-loops only for known cross-modal edge types
                    graph.edges.retain(|e| {
                        if e.from_node == e.to_node {
                            matches!(e.edge_type,
                                BCIEdgeType::CommandsKinematicJoint |
                                BCIEdgeType::FeedsControlSystem |
                                BCIEdgeType::Controls3DAvatar |
                                BCIEdgeType::ExtendedFromEEGGraph |
                                BCIEdgeType::FiredIn
                            )
                        } else {
                            valid.contains(&e.from_node) && valid.contains(&e.to_node)
                        }
                    });
                }
                BCISemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(BCIModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote {
                        version: graph.version,
                        note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id),
                        step_index: None,
                        timestamp: now.clone(),
                        change_type: ChangeType::CrossLinked,
                    });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BCIModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The recording formats (NWB, FIF, BIDS, EDF, spike and command tables …) need samples the stored graph
            // does not hold: they still fail below, by name.
            if matches!(format, BCIExportFormat::GraphML | BCIExportFormat::Cytoscape_JSON | BCIExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { BCIExportFormat::GraphML => graph_export::View::GraphML, BCIExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("bci", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => BCIModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => BCIModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(BCIModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no recordings for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let ext = match &format {
                BCIExportFormat::NWB => "nwb",
                BCIExportFormat::MNE_FIF => "fif",
                BCIExportFormat::BIDS => "json",
                BCIExportFormat::EDF => "edf",
                BCIExportFormat::CSV_Spikes => "csv",
                BCIExportFormat::CSV_Commands => "csv",
                BCIExportFormat::MAT => "mat",
                BCIExportFormat::HDF5 => "h5",
                BCIExportFormat::ROS_Bag => "bag",
                BCIExportFormat::Custom(ref s) => "dat",
                BCIExportFormat::GraphML => "graphml",
                BCIExportFormat::Cytoscape_JSON => "json",
                BCIExportFormat::TSV_Network => "tsv",
            };
            let export_path = format!("/tmp/bci_export_{}_{:?}.{}", graph_id, format, ext);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(BCIModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        BCIModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("bci", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(BCIModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(BCIModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        BCIModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();

            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success

            for op in operations {
                match op {
                    BCIHeadlessOp::ReDecodeAllEpochs => { not_done.push("ReDecodeAllEpochs: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    BCIHeadlessOp::RecomputeCognitiveStates => { not_done.push("RecomputeCognitiveStates: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    BCIHeadlessOp::CrossLinkToKinematics { kine_graph_id } => { let _ = (&kine_graph_id,); not_done.push("CrossLinkToKinematics: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    BCIHeadlessOp::CrossLinkToControlSystem { ctrl_graph_id } => { let _ = (&ctrl_graph_id,); not_done.push("CrossLinkToControlSystem: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    BCIHeadlessOp::ExportCommandsToROS => { not_done.push("ExportCommandsToROS: not implemented (its body was empty; it used to count as success)".to_string()); }
                    BCIHeadlessOp::UpdateDecoderFromNewTrials { new_trials } => { let _ = (&new_trials,); not_done.push("UpdateDecoderFromNewTrials: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                }
            }

            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(BCIModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

fn feature_vector(f: &MotorImageryFeatures) -> Vec<f32> {
    f.alpha_band_power.iter().chain(&f.beta_band_power).chain(&f.high_gamma_power).chain(&f.csp_features).copied().collect()
}

/// Linear discriminant with a pooled per-feature variance (features treated as independent) and equal class priors.
fn diagonal_lda(trials: &[(&str, Vec<f32>)], x: &[f32]) -> Result<String, String> {
    let mut classes: std::collections::BTreeMap<&str, Vec<&Vec<f32>>> = Default::default();
    for (label, v) in trials {
        if v.len() != x.len() || v.is_empty() { return Err("every trial needs the same non-empty features as the epoch".to_string()); }
        classes.entry(label).or_default().push(v);
    }
    if classes.len() < 2 || classes.values().any(|t| t.len() < 2) { return Err("a decoder needs labelled trials of at least 2 classes, 2 or more of each: none is assumed".to_string()); }
    let means: std::collections::BTreeMap<&str, Vec<f64>> = classes.iter().map(|(c, t)| (*c, (0..x.len()).map(|k| t.iter().map(|v| v[k] as f64).sum::<f64>() / t.len() as f64).collect())).collect();
    let dof = (trials.len() - classes.len()) as f64;
    let var: Vec<f64> = (0..x.len()).map(|k| classes.iter().flat_map(|(c, t)| { let m = means[c][k]; t.iter().map(move |v| (v[k] as f64 - m).powi(2)) }).sum::<f64>() / dof).collect();
    let score = |m: &[f64]| -> f64 { (0..x.len()).filter(|&k| var[k] > 0.0).map(|k| (x[k] as f64 - m[k]).powi(2) / var[k]).sum() };
    Ok(means.iter().min_by(|a, b| score(a.1).total_cmp(&score(b.1))).map(|(c, _)| c.to_string()).unwrap_or_default())
}

/// Imagining a hand lowers mu / beta power over the OPPOSITE motor cortex (Pfurtscheller): less power at C3 than at C4 = right hand.
fn erd_left_right(f: &MotorImageryFeatures) -> Result<String, String> {
    let at = |name: &str| -> Option<f32> {
        let i = f.channel_labels.iter().position(|l| l.eq_ignore_ascii_case(name))?;
        let parts: Vec<f32> = [f.alpha_band_power.get(i), f.beta_band_power.get(i)].into_iter().flatten().copied().collect();
        (!parts.is_empty()).then(|| parts.iter().sum())
    };
    match (at("C3"), at("C4")) {
        (Some(c3), Some(c4)) if c3 != c4 => Ok(if c3 < c4 { "Right" } else { "Left" }.to_string()),
        (Some(_), Some(_)) => Err("C3 and C4 carry the same power: neither side is indicated".to_string()),
        _ => Err("no labelled trials, and no C3 and C4 band power to apply the desynchronisation rule to".to_string()),
    }
}

/// The first `n` decoded values, or nothing when fewer were decoded (no zero padding).
fn exactly(v: &[f32], n: usize) -> Vec<f32> {
    if v.len() >= n { v[..n].to_vec() } else { Vec::new() }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = ozone_input_arg(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() {
        eprintln!("Usage: bci_pipeline --input '<json>'");
        std::process::exit(1);
    }
    graph_enrich::remember_input(&input_json); // 2026-12-18: the creation's own input is kept for the judged pass of its graph
    // CONTRACT UNIFICATION (2026-10-14): the host serializes the
    // PipelineInput envelope {"data": {...}, "context": {...}} — unwrap
    // `data` when present (the text/math contract), else parse the payload
    // as-is. Every pipeline now speaks ONE dispatch contract.
    let input_json = {
        let probe: serde_json::Value = match serde_json::from_str(&input_json) {
            Ok(v) => v,
            Err(_) => serde_json::Value::Null,
        };
        match probe.get("data") {
            Some(inner) if probe.get("context").is_some() => inner.to_string(),
            _ => input_json,
        }
    };
    // 2026-11-26: accept the {"action": {...}} wrapper the other crates' …ModalityInput uses (this crate parses the bare action)
    let input_json = match serde_json::from_str::<serde_json::Value>(&input_json) { Ok(v) if v.as_object().map_or(false, |o| o.len() == 1 && o.contains_key("action")) => v["action"].to_string(), _ => input_json };
    // NO-RAW-DATA HONEST REFUSAL (2026-10-16, design-ladder closure): an
    // Analyze* call with no real data source (e.g. the orchestrator only
    // detected a text MENTION of this modality, no attached data file) used
    // to fall through to the generic deserialize below and surface a raw
    // "missing field `data`" parse error — technically honest but accidental,
    // not a deliberate response. Catch it explicitly and refuse cleanly.
    if let Ok(action_probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let action_type = action_probe.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if action_type.starts_with("Analyze") && action_probe.get("data").map_or(true, |d| d.is_null()) {
            println!("{}", serde_json::json!({
                "success": false,
                "error": format!("No raw BCI data provided for action '{}' — this call appears to be a text-only mention with no attached data file; real BCI analysis requires an actual data file", action_type)
            }));
            std::process::exit(1);
        }
    }
    let input: BCIModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {}", e)}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(output) => {
            println!("{}", serde_json::to_string(&output).unwrap_or_else(|_| r#"{"success":false,"error":"serialize error"}"#.into()));
        }
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": e}));
            std::process::exit(1);
        }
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

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(BCIModalityOutput { success: true, spike_units: Some(vec![SpikeUnit::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.spike_units.len(), 1);
        assert!(results_as_analysis(BCIModalityOutput { success: false, spike_units: Some(vec![SpikeUnit::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(BCIModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod decoder_tests {
    use super::*;
    #[test]
    fn a_fitted_discriminant_names_the_nearer_class_and_refuses_without_trials() {
        let t = [("left", vec![1.0, 5.0]), ("left", vec![1.2, 5.2]), ("right", vec![4.0, 2.0]), ("right", vec![4.2, 2.1])];
        assert_eq!(diagonal_lda(&t, &[1.1, 5.0]).unwrap(), "left");
        assert_eq!(diagonal_lda(&t, &[3.9, 2.0]).unwrap(), "right");
        assert!(diagonal_lda(&t[..2], &[1.0, 5.0]).is_err() && diagonal_lda(&[], &[1.0]).is_err());
        assert!(exactly(&[1.0], 2).is_empty());
        let f: MotorImageryFeatures = serde_json::from_value(serde_json::json!({"epoch_id":1,"channel_labels":["C3","C4"],"ersp_db":[],"csp_features":[],"power_bands":{},"high_gamma_power":[],"alpha_band_power":[1.0,4.0],"beta_band_power":[1.0,3.0],"epoch_start_sec":0.0,"epoch_duration_sec":1.0})).unwrap();
        assert_eq!(erd_left_right(&f).unwrap(), "Right", "less power over the left cortex = right hand");
    }
}
