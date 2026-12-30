//! ElectromagneticSensing — Pipeline #118
//!
//! Passive EM sensing: spectrum monitoring, signal detection and classification,
//! propagation modeling, antenna pattern analysis, interference mapping,
//! direction-of-arrival estimation, and signal intelligence.
//!
//! DISTINCT FROM:
//!   - Radar (124): ACTIVE EM — controls source, measures return, enables precise
//!     ranging via known timing. Passive EM only RECEIVES; it has no controlled source.
//!   - Network Topology (123): logical/digital layer; EM is the physical RF layer.
//!
//! CROSS-LINKS:
//!   109 (3D)      → antenna geometry / propagation in 3D space
//!   117 (Geo)     → signals placed on geographic map, coverage maps
//!   122 (Control) → signal-based control (radio link quality, jamming detection)
//!   123 (Network) → RF layer underpins network connectivity
//!   124 (Radar)   → active vs passive EM fusion, interference patterns
//!
//! STORAGE: ZSEI containers under /Modalities/Electromagnetic/

mod harmonics; // 2026-12-16: harmonic candidates between detected signals
mod emfeatures; // 2026-12-14: measured duration / flatness / AM index / FM deviation of a detected signal
mod antenna; // 2026-12-16: antenna pattern files (Measured_CSV, MSI Planet) -> the pattern analysis
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[allow(dead_code)]
mod itm; // Longley-Rice (NTIA reference port)
mod p528; // ITU-R P.528-5 aeronautical paths
mod p1546; // ITU-R P.1546-6 point-to-area
mod p1546_tables; // generated: the tabulated field strengths
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/graph_export.rs"]
mod graph_export; // 2026-12-05: GraphML / Cytoscape JSON / TSV views of a stored graph (ExportProduct)
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review
mod sigmf;        // 2026-12-03: native SigMF recording reader

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EMModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze a recorded or live EM signal/spectrum
    Analyze {
        data: EMDataSource,
        detect_signals: bool,
        classify_modulations: bool,
        locate_emitters: bool,
        model_propagation: bool,
    },
    /// Create a graph from analysis result
    CreateGraph {
        analysis: EMAnalysisResult,
        project_id: u64,
        /// 2026-12-03: judge the relationships a measurement only NOMINATES (strength-N yes/no). Default false; the host sets it.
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
    /// Update graph with new spectrum captures
    UpdateGraph {
        graph_id: u64,
        new_captures: Vec<SpectrumCapture>,
        project_id: u64,
    },
    /// Detect and classify signals in a raw IQ recording
    DetectSignals {
        iq_data: Vec<(f32, f32)>,
        sample_rate_hz: f64,
        center_freq_hz: f64,
        detector_type: SignalDetectorType,
        threshold_db: f32,
    },
    /// 2026-12-03 (fork H): signal detection on a SigMF recording — the `.sigmf-meta` file states sample type, rate and centre frequency; the threshold is the caller's
    AnalyzeSigMF {
        meta_path: String,
        threshold_db: f32,
    },
    /// Estimate direction of arrival for a detected signal
    EstimateDoA {
        signal_id: u64,
        array_data: Vec<Vec<(f32, f32)>>,      // per-element IQ
        element_positions_m: Vec<[f32; 3]>,
        freq_hz: f64,
        method: DoAMethod,
    },
    /// Model EM propagation for given transmitter/environment
    ModelPropagation {
        transmitter: TransmitterSpec,
        environment: PropagationEnvironment,
        frequency_hz: f64,
        max_range_m: f32,
        model: PropagationModel,
        #[serde(default)]
        receiver_height_m: Option<f32>,
        /// call-site row 136: when the environment is given in the caller's own words (`Custom`), pick the declared environment it describes and vote on the pick (the host sets it)
        #[serde(default)]
        judge: bool,
    },
    /// Analyze antenna pattern from measurement or model
    AnalyzeAntennaPattern {
        pattern_data: AntennaPatternData,
        frequency_hz: f64,
    },
    /// Detect and characterize interference
    DetectInterference {
        graph_id: u64,
        target_signal_id: u64,
        threshold_db: f32,
    },
    /// Compute coverage map for a transmitter
    ComputeCoverage {
        transmitter: TransmitterSpec,
        area_extent: GeoExtent,
        resolution_m: f32,
        frequency_hz: f64,
        model: PropagationModel,
        #[serde(default)]
        receiver_height_m: Option<f32>,
        /// received power from which a cell counts as covered
        #[serde(default)]
        threshold_dbm: Option<f32>,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: EMGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: EMSemanticHook,
    },
    /// Export EM products
    ExportProduct {
        graph_id: u64,
        format: EMExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: EMDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<EMOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMDataSource {
    /// Raw IQ file (SDR capture: SigMF, raw binary, wav)
    IQFile {
        file_path: String,
        format: IQFileFormat,
        sample_rate_hz: f64,
        center_freq_hz: f64,
        gain_db: f32,
        /// detection level above the median bin; without it no signals are detected (the level is the caller's choice)
        #[serde(default)]
        threshold_db: Option<f32>,
    },
    /// Pre-computed spectrum (power spectral density)
    SpectrumFile {
        file_path: String,
        format: SpectrumFileFormat,
        freq_start_hz: f64,
        freq_end_hz: f64,
        resolution_hz: f64,
        #[serde(default)]
        threshold_db: Option<f32>,
    },
    /// TDOA / multi-static measurement dataset
    TDOAMeasurements {
        sensor_files: Vec<SensorCapture>,
        sync_method: SyncMethod,
    },
    /// RF survey / spectrum scan
    SpectrumScan {
        file_path: String,
        scan_start_hz: f64,
        scan_stop_hz: f64,
        dwell_time_ms: f32,
        sweep_count: u32,
    },
    /// Antenna measurement (near-field or far-field)
    AntennaPattern {
        file_path: String,
        format: AntennaDataFormat,
        frequency_hz: f64,
    },
    /// Live SDR stream
    LiveSDR {
        endpoint: String,
        sdr_type: SDRType,
        center_freq_hz: f64,
        sample_rate_hz: f64,
        gain_db: f32,
    },
    /// Multiple captures from a MIMO / distributed array
    ArrayCapture {
        element_files: Vec<String>,
        element_positions_m: Vec<[f32; 3]>,
        format: IQFileFormat,
        sample_rate_hz: f64,
        center_freq_hz: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IQFileFormat { SigMF, RawBinary_FC32, RawBinary_SC16, WAV_IQ, HackRF, RTL_SDR, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpectrumFileFormat { CSV, NPZ, HDF5, SigMF_Meta, CRFS_BIN, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AntennaDataFormat { CST, GRASP, NEC2, HFSS, Measured_CSV, Touchstone, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SDRType { RTL_SDR, HackRF, USRP, LimeSDR, BladeRF, PlutoSDR, AirSpy, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMethod { GPS_PPS, Rubidium, NetworkPTP, PostProcessing }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SensorCapture {
    pub sensor_id: String,
    pub location: Option<[f64; 3]>,   // lat, lon, alt
    pub file_path: String,
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub timestamp_utc: f64,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A propagation path blocked by a named obstacle
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMObstruction {
    pub path_id: u64,
    pub obstacle: String,
}

/// The emitter an antenna pattern belongs to
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMPatternOf {
    pub pattern_id: u64,
    pub emitter_id: u64,
}

/// A signal amplitude envelope on a stated time base
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMEnvelope {
    pub signal_id: u64,
    pub start_utc: f64,
    pub sample_interval_s: f64,
    pub values: Vec<f32>,
}

/// The path a propagation model was computed for
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMModelPath {
    pub model_id: u64,
    pub path_id: u64,
}

/// A propagation path that diffracts around a named edge
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMDiffraction {
    pub path_id: u64,
    pub edge: String,
}

/// Relationships stated by a reader / processor
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EMStatedLinks {
    pub obstructions: Vec<EMObstruction>,
    pub pattern_of: Vec<EMPatternOf>,
    pub envelopes: Vec<EMEnvelope>,
    pub model_paths: Vec<EMModelPath>,
    pub diffractions: Vec<EMDiffraction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EMAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,

    // SPECTRUM CHARACTERIZATION
    pub spectrum_snapshots: Vec<SpectrumSnapshot>,
    pub frequency_occupancy: Vec<FrequencyBand>,    // occupied bands detected
    pub noise_floor_db: f32,
    pub dynamic_range_db: f32,
    pub peak_signal_db: f32,

    // SIGNAL DETECTION
    pub detected_signals: Vec<DetectedSignal>,
    pub unclassified_signals: Vec<UnclassifiedSignal>,

    // EMITTER LOCALIZATION
    pub emitters: Vec<SignalEmitter>,
    pub doa_estimates: Vec<DoAEstimate>,
    pub tdoa_localizations: Vec<TDOALocalization>,

    // PROPAGATION
    pub propagation_paths: Vec<PropagationPath>,
    pub coverage_maps: Vec<CoverageMap>,
    pub propagation_models: Vec<PropagationModelResult>,

    // ANTENNA
    pub antenna_patterns: Vec<AntennaPattern>,

    // INTERFERENCE
    pub interference_events: Vec<InterferenceEvent>,
    pub interference_sources: Vec<InterferenceSource>,

    // METADATA
    pub capture_start_utc: f64,
    pub capture_duration_sec: f32,
    pub platform_location: Option<[f64; 3]>,
    pub processing_notes: Vec<String>,
    /// 2026-12-03: relationships the input STATES that no other field carries (see `EMStatedLinks`)
    #[serde(default)]
    pub stated_links: EMStatedLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectrumSnapshot {
    pub snapshot_id: u64,
    pub center_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub timestamp_utc: f64,
    pub duration_sec: f32,
    pub psd_db_hz: Vec<f32>,                // power spectral density
    pub freq_bins_hz: Vec<f64>,             // frequency for each PSD bin
    pub peak_freq_hz: f64,
    pub peak_power_db: f32,
    pub rms_power_db: f32,
    pub occupancy_fraction: f32,           // fraction of bins above noise floor
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrequencyBand {
    pub band_id: u64,
    pub start_freq_hz: f64,
    pub end_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub center_freq_hz: f64,
    pub peak_power_db: f32,
    pub mean_power_db: f32,
    pub occupancy_percent: f32,
    pub allocation: Option<String>,         // known allocation: "WiFi 2.4GHz", "LTE Band 7", etc.
    pub modulation_type: Option<ModulationType>,
    pub signal_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetectedSignal {
    pub signal_id: u64,
    pub center_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub power_dbm: f32,
    pub snr_db: f32,
    pub duration_sec: Option<f32>,
    pub burst_type: BurstType,
    pub modulation: ModulationType,
    pub modulation_confidence_note: String,
    pub symbol_rate_sps: Option<f64>,
    pub protocol_hint: Option<String>,     // "LTE", "WiFi 802.11n", "TETRA", "ADS-B", etc.
    pub occupied_bandwidth_hz: f64,
    pub peak_freq_hz: f64,
    pub timestamp_utc: f64,
    pub doa_estimate: Option<DoAEstimate>,
    pub emitter_id: Option<u64>,
    pub features: SignalFeatures,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SignalFeatures {
    /// not measured by any rule here: absent (2026-12-14: these were zero by default, which states a measurement that was never made)
    pub spectral_kurtosis: Option<f32>,
    pub cyclostationary_freq_hz: Option<f64>,
    pub am_index: Option<f32>,
    pub fm_deviation_hz: Option<f64>,
    pub phase_continuity: Option<f32>,         // 0=discontinuous, 1=continuous
    pub instantaneous_bandwidth_hz: Option<f64>,
    pub spectral_flatness: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ModulationType {
    #[default] Unknown,
    // Analog
    AM, FM, SSB_USB, SSB_LSB, DSB, PM, CW,
    // Digital
    BPSK, QPSK, QAM16, QAM64, QAM256, QAM1024,
    FSK2, FSK4, MSK, GMSK, OFDM, FHSS, DSSS,
    // Protocol-specific
    WiFi_OFDM, LTE_OFDM, NR5G, GSM_GMSK, UMTS, TETRA, ADS_B, AIS, ACARS,
    LoRa, Zigbee, Bluetooth, UWB, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BurstType { #[default] Continuous, Burst, Pulsed, FHSS_Hopping, Intermittent }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UnclassifiedSignal {
    pub signal_id: u64,
    pub center_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub power_dbm: f32,
    pub snr_db: f32,
    pub timestamp_utc: f64,
    pub anomaly_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SignalEmitter {
    pub emitter_id: u64,
    pub location: Option<[f64; 3]>,        // lat, lon, alt — None if unknown
    pub location_uncertainty_m: Option<f32>,
    pub transmit_power_dbm: Option<f32>,
    pub antenna_gain_dbi: Option<f32>,
    pub signal_ids: Vec<u64>,
    pub emitter_class: EmitterClass,
    pub identifier: Option<String>,         // call sign, ICAO, MMSI, MAC, etc.
    /// 2026-12-16: Option: an unstated time is absent, not 0.0
    #[serde(default)]
    pub first_seen_utc: Option<f64>,
    #[serde(default)]
    pub last_seen_utc: Option<f64>,
    pub mobility: EmitterMobility,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EmitterClass {
    #[default] Unknown,
    CivilianAircraft, MilitaryAircraft, Vessel, GroundVehicle,
    BaseStation, WiFiAP, CellTower, Satellite, Radar, Jammer,
    IoTDevice, HandheldRadio, Broadcast, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EmitterMobility { #[default] Unknown, Stationary, Mobile, SlowMoving, FastMoving }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DoAEstimate {
    pub estimate_id: u64,
    pub signal_id: u64,
    pub azimuth_deg: f32,
    pub elevation_deg: Option<f32>,
    pub azimuth_uncertainty_deg: Option<f32>,
    pub method: DoAMethod,
    pub timestamp_utc: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DoAMethod { #[default] MUSIC, ESPRIT, Bartlett, Capon, MVDR, DBT, MaximumLikelihood }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TDOALocalization {
    pub localization_id: u64,
    pub signal_id: u64,
    pub sensor_ids: Vec<String>,
    pub tdoa_measurements_sec: Vec<f64>,   // per sensor pair
    pub estimated_location: [f64; 3],      // lat, lon, alt
    pub cep_m: f32,                        // circular error probable
    pub method: String,
    pub timestamp_utc: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PropagationPath {
    pub path_id: u64,
    pub transmitter_id: Option<u64>,
    pub transmitter_location: [f64; 3],
    pub receiver_location: [f64; 3],
    pub frequency_hz: f64,
    pub path_loss_db: f32,
    pub delay_sec: f64,
    pub doppler_hz: Option<f32>,
    pub propagation_mode: PropagationMode,
    pub multipath_components: Vec<MultipathComponent>,
    pub fresnel_zone_clearance_m: Option<f32>,
    pub terrain_obstruction: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PropagationMode {
    #[default] LOS,         // line of sight
    NLOS,                   // non-line-of-sight
    Diffraction,
    Reflection,
    Troposcatter,
    Ionospheric,
    Ducting,
    GroundWave,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MultipathComponent {
    pub component_id: u32,
    pub relative_delay_sec: f64,
    pub relative_power_db: f32,
    pub doppler_hz: f32,
    pub reflection_surface: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CoverageMap {
    pub map_id: u64,
    pub transmitter_id: Option<u64>,
    pub frequency_hz: f64,
    pub area_extent: GeoExtent,
    pub resolution_m: f32,
    pub path_loss_grid_db: Vec<Vec<Option<f32>>>,  // [row][col] = path loss in dB; None = outside the model's validity
    pub covered_area_km2: Option<f32>,     // area received above the stated threshold
    pub threshold_db: Option<f32>,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoExtent {
    pub min_lat: f64, pub max_lat: f64,
    pub min_lon: f64, pub max_lon: f64,
    pub min_alt_m: f32, pub max_alt_m: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PropagationModelResult {
    pub model_id: u64,
    pub model_type: PropagationModel,
    pub frequency_hz: f64,
    pub environment: PropagationEnvironment,
    pub path_loss_vs_range_db: Vec<(f32, f32)>,  // (range_m, loss_db)
    pub breakpoint_m: Option<f32>,               // free-space → NLOS transition
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PropagationModel {
    #[default] FreeSpace,
    COST231_Hata, Okumura_Hata, ITU_R_P528, ITU_R_P1546, Longley_Rice,
    Two_Ray, Winner_II, _3GPP_UMa, _3GPP_UMi, Indoor_COST231,
    Terrain_Following, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PropagationEnvironment {
    #[default] OpenArea, SuburbanMacro, UrbanMicro, UrbanMacro,
    DenseUrban, Indoor, Tunnel, Maritime, Aeronautical, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TransmitterSpec {
    pub transmitter_id: Option<u64>,
    pub location: [f64; 3],
    pub power_dbm: f32,
    pub antenna_gain_dbi: f32,
    pub frequency_hz: f64,
    pub bandwidth_hz: f64,
    pub antenna_height_m: f32,
    pub polarization: EMPolarization,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EMPolarization { #[default] Vertical, Horizontal, Circular_RHCP, Circular_LHCP, Elliptical }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AntennaPattern {
    pub pattern_id: u64,
    pub antenna_type: AntennaType,
    pub frequency_hz: f64,
    pub gain_dbi: f32,
    pub beamwidth_e_deg: f32,
    /// 2026-12-02: H beamwidth / sidelobe level / front-to-back are absent when the pattern holds no sample to measure them from (were copied from E, or fell back to
    /// the max / min gain); polarisation is not stated by the input, so it is absent (was a literal Vertical).
    #[serde(default)]
    pub beamwidth_h_deg: Option<f32>,
    #[serde(default)]
    pub sidelobe_level_db: Option<f32>,
    #[serde(default)]
    pub front_to_back_db: Option<f32>,
    #[serde(default)]
    pub polarization: Option<EMPolarization>,
    /// "measured E-plane samples" or "SYNTHESISED from the declared gain and beamwidth (not a measurement)"
    #[serde(default)]
    pub pattern_basis: String,
    pub gain_pattern_e_plane: Vec<(f32, f32)>,  // (angle_deg, gain_db)
    pub gain_pattern_h_plane: Vec<(f32, f32)>,
    pub is_steerable: bool,
    pub steering_angle: Option<[f32; 2]>,      // (az_deg, el_deg)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AntennaType {
    #[default] Unknown, Dipole, Monopole, Yagi, Log_Periodic, Horn, Patch, Parabolic_Dish,
    Phased_Array, Helix, Slot, Fractal, Whip, Loop, MIMO_Array, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AntennaPatternData {
    pub antenna_type: AntennaType,
    pub gain_dbi: f32,
    pub beamwidth_deg: f32,
    pub element_count: u32,
    pub e_plane_data: Vec<(f32, f32)>,
    pub h_plane_data: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterferenceEvent {
    pub event_id: u64,
    pub victim_signal_id: u64,
    pub interferer_signal_id: Option<u64>,
    pub interference_type: InterferenceType,
    pub sir_db: f32,                           // signal-to-interference ratio
    pub frequency_overlap_hz: f64,
    pub duration_sec: Option<f32>,
    pub timestamp_utc: f64,
    pub impact: InterferenceImpact,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum InterferenceType {
    #[default] Unknown, Co_Channel, Adjacent_Channel, Intermodulation, Harmonic,
    Desensitization, Phase_Noise, Jamming, Spoofing, Unintentional, Natural,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum InterferenceImpact { #[default] None, Marginal, Moderate, Severe, LossOfSignal }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterferenceSource {
    pub source_id: u64,
    pub center_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub power_dbm: f32,
    pub location: Option<[f64; 3]>,
    pub interference_type: InterferenceType,
    pub victim_signal_ids: Vec<u64>,
    pub is_intentional: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectrumCapture {
    pub capture_id: u64,
    pub timestamp_utc: f64,
    pub center_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub psd_db_hz: Vec<f32>,
    pub peak_power_db: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// DETECTION / ESTIMATION TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalDetectorType { EnergyDetector, CyclostationaryDetector, MatchedFilter, CAFACorrelation, WaveformML }

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EMNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] EMScene,                 // root: entire capture/analysis
    SpectrumSnapshotNode,               // single PSD snapshot
    FrequencyBandNode,                  // identified occupied band
    DetectedSignalNode,                 // characterized signal
    UnclassifiedSignalNode,             // unknown/anomalous signal
    SignalEmitterNode,                  // located transmitter
    DoAEstimateNode,                    // direction of arrival
    TDOALocalizationNode,              // TDOA-based position
    PropagationPathNode,               // single propagation path
    MultipathComponentNode,            // multipath ray
    CoverageMapNode,                   // coverage map product
    PropagationModelNode,              // propagation model result
    AntennaPatternNode,                // antenna radiation pattern
    InterferenceEventNode,             // interference occurrence
    InterferenceSourceNode,            // interference emitter
    GeographicLocationNode,            // geo-referenced position
    FrequencyAllocationNode,           // spectrum allocation record
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EMGraphNode {
    pub node_id: u64,
    pub node_type: EMNodeType,
    pub content: String,

    // EM-SPECIFIC
    pub freq_hz: Option<f64>,
    pub bandwidth_hz: Option<f64>,
    pub power_dbm: Option<f32>,
    pub location: Option<[f64; 3]>,
    pub azimuth_deg: Option<f32>,
    pub snr_db: Option<f32>,
    pub timestamp_utc: Option<f64>,
    pub modulation: Option<String>,
    pub protocol: Option<String>,
    pub emitter_class: Option<String>,
    /// 2026-12-16: the emitter's mobility as a stated FIELD (it lived only inside `content` text, so nothing could read it back without parsing prose)
    #[serde(default)]
    pub mobility: Option<String>,

    // UNIVERSAL NODE FIELDS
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
pub enum EMEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── EM-SPECIFIC ──
    HarmonicCandidateOf,        // 2026-12-16: NOMINATED: this signal sits at k times the other's frequency; not judged
    HarmonicOf,                 // 2026-12-16: a nominated harmonic the judge confirmed (site em:harmonic_of)
    TransmitsTo,                // emitter transmits to receiver
    InterferesWith,             // source interferes with signal
    PropagatesThrough,          // signal propagates through medium/path
    ObstructedBy,               // path is obstructed
    ReflectsFrom,               // signal reflects from surface
    DiffractsAround,            // signal diffracts around obstacle
    DoAPointsTo,                // DoA estimate points toward emitter
    TDOALocalizes,              // TDOA localizes this emitter
    OccupiesBand,               // signal occupies frequency band
    DetectedIn,                 // signal detected in snapshot
    InterfererOf,               // this source is the interferer
    VictimOf,                   // this signal is victim of interference
    AntennaPatternOf,           // pattern belongs to emitter
    CoverageOf,                 // coverage map belongs to transmitter
    TemporallyCorrelatedWith,   // signals correlated in time
    FrequencyAdjacentTo,        // adjacent frequency allocation
    SameEmitterAs,              // two signals from same emitter
    PropagationModelOf,         // model characterizes this path

    // ── CROSS-MODAL ──
    /// Signal emitter plotted on geospatial map (117)
    PlottedOnGeoMap,
    /// Propagation path through 3D scene geometry (109)
    PropagationThrough3D,
    /// RF link quality feeds control system (122)
    LinkQualityToControl,
    /// RF physical layer of network topology node (123)
    PhysicalLayerOf,
    /// Passive EM vs Active Radar interference (124)
    InterferesWithRadar,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EMGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: EMEdgeType,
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
pub struct EMGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<EMGraphNode>,
    pub edges: Vec<EMGraphEdge>,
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
// QUERY / HOOKS / DISPLAY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMGraphQuery {
    NodeDetail { node_id: u64 },
    SignalsByModulation { modulation: String },
    EmittersByClass { emitter_class: String },
    InterferenceEvents,
    OccupiedBands { freq_start_hz: f64, freq_end_hz: f64 },
    PropagationPaths,
    AntennaPatterns,
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMExportFormat {
    GeoJSON,        // emitter/interference events as features
    KML,            // on Google Earth
    CSV,            // signal/emitter tables
    SigMF,          // signal metadata format
    HDF5,           // scientific arrays
    WigleCSV,       // WiFi survey format
    GNSS_XML,       // for ADS-B/AIS data
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need positions and samples the graph does not hold.
    GraphML,
    Cytoscape_JSON,
    TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMDisplayMode {
    Spectrogram,        // time-freq heatmap
    PowerSpectrum,      // frequency vs power
    Waterfall,          // scrolling spectrogram
    CoverageMap,        // geographic coverage
    EmitterMap,         // located emitters on map
    InterferenceTable,  // tabular interference events
    AntennaPattern,     // polar radiation plot
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EMOperation {
    ReClassifySignals,
    ReLocalizeEmitters,
    ComputeInterference,
    UpdateCoverage { transmitter_id: u64 },
    CrossLinkToGeo { geo_graph_id: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EMModalityOutput {
    /// how a value was obtained when the input did not state everything: method, default or assumption used
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<EMGraph>,
    pub analysis: Option<EMAnalysisResult>,
    pub detected_signals: Option<Vec<DetectedSignal>>,
    pub doa_estimate: Option<DoAEstimate>,
    pub propagation_model: Option<PropagationModelResult>,
    pub antenna_pattern: Option<AntennaPattern>,
    pub coverage_map: Option<CoverageMap>,
    pub interference_events: Option<Vec<InterferenceEvent>>,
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
pub struct VersionNote { pub version: u32, pub note: String, pub step_index: Option<u32>, pub timestamp: String, pub change_type: ChangeType }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType { #[default] Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default] Unknown, DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64), DerivedFromFile(String),
    DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType { #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition { pub from: GraphStateType, pub to: GraphStateType, pub timestamp: String, pub triggered_by_step: Option<u32> }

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
        let input = serde_json::json!({"action":"Prompt","call_site":"electromagnetic:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"EM signal analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("electromagnetic", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/electromagnetic_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &EMGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/electromagnetic_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/em_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/electromagnetic_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<EMGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/electromagnetic_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/em_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    async fn classify_signals_llm(&self, signals: &[DetectedSignal]) -> Vec<(u64, String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_signals_llm_proposed(signals).await;
        crate::judge::vote_labels("em:signal_class", proposed, |x| crate::judge::evidence_for(signals, "signal_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_signals_llm_proposed(&self, signals: &[DetectedSignal]) -> Vec<(u64, String, String)> {
        if signals.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = signals.iter().map(|s| serde_json::json!({
            "signal_id": s.signal_id,
            "center_freq_mhz": s.center_freq_hz / 1e6,
            "bandwidth_mhz": s.bandwidth_hz / 1e6,
            "power_dbm": s.power_dbm,
            "snr_db": s.snr_db,
            "burst_type": format!("{:?}", s.burst_type),
            "symbol_rate_ksps": s.symbol_rate_sps.map(|r| r / 1000.0),
            "spectral_kurtosis": s.features.spectral_kurtosis,
            "phase_continuity": s.features.phase_continuity,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (20 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 32;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each RF signal's modulation type and likely protocol/application.

Signals:
{list_json}

Modulation options: AM, FM, SSB_USB, SSB_LSB, BPSK, QPSK, QAM16, QAM64, QAM256, OFDM, FSK2, GMSK, FHSS, DSSS, WiFi_OFDM, LTE_OFDM, NR5G, GSM_GMSK, ADS_B, AIS, LoRa, Bluetooth, Unknown

Return ONLY valid JSON array:
[{{"signal_id": N, "modulation": "ModType", "protocol_hint": "protocol_or_application"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < signals.len() {
            let mut out = Box::pin(self.classify_signals_llm_proposed(&signals[..fit])).await;
            out.extend(Box::pin(self.classify_signals_llm_proposed(&signals[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || signals.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if signals.len() > 1 => {
                            let mid = signals.len() / 2;
                            let mut both = Box::pin(self.classify_signals_llm_proposed(&signals[..mid])).await;
                            both.extend(Box::pin(self.classify_signals_llm_proposed(&signals[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| Some((v["signal_id"].as_u64()?, v["modulation"].as_str()?.to_string(), v["protocol_hint"].as_str().unwrap_or("").to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn classify_emitters_llm(&self, emitters: &[SignalEmitter]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_emitters_llm_proposed(emitters).await;
        crate::judge::vote_labels("em:emitter_class", proposed, |x| crate::judge::evidence_for(emitters, "emitter_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_emitters_llm_proposed(&self, emitters: &[SignalEmitter]) -> Vec<(u64, String)> {
        if emitters.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = emitters.iter().map(|e| serde_json::json!({
            "emitter_id": e.emitter_id,
            "signal_count": e.signal_ids.len(),
            "mobility": if not_stated::is_stated(&e.mobility) { serde_json::json!(format!("{:?}", e.mobility)) } else { serde_json::Value::Null },
            "has_location": e.location.is_some(),
            "identifier": e.identifier,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (13 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each RF emitter type:
CivilianAircraft, MilitaryAircraft, Vessel, GroundVehicle, BaseStation,
WiFiAP, CellTower, Satellite, Radar, Jammer, IoTDevice, HandheldRadio, Broadcast, Unknown.

Emitters: {list_json}
Return ONLY valid JSON array: [{{"emitter_id": N, "emitter_class": "ClassName"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < emitters.len() {
            let mut out = Box::pin(self.classify_emitters_llm_proposed(&emitters[..fit])).await;
            out.extend(Box::pin(self.classify_emitters_llm_proposed(&emitters[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || emitters.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if emitters.len() > 1 => {
                            let mid = emitters.len() / 2;
                            let mut both = Box::pin(self.classify_emitters_llm_proposed(&emitters[..mid])).await;
                            both.extend(Box::pin(self.classify_emitters_llm_proposed(&emitters[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| Some((v["emitter_id"].as_u64()?, v["emitter_class"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_semantic_relationships(&self, nodes: &[EMGraphNode]) -> Vec<(u64, u64, EMEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[EMGraphNode]) -> (Vec<(u64, u64, EMEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("electromagnetic:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[EMGraphNode]) -> (Vec<(u64, u64, EMEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let shown: Vec<&EMGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "freq_mhz": n.freq_hz.map(|f| f / 1e6),
            "power_dbm": n.power_dbm,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these EM graph nodes.

Nodes: {}

Available types: TransmitsTo, InterferesWith, PropagatesThrough, OccupiesBand, DetectedIn,
SameEmitterAs, TemporallyCorrelatedWith, FrequencyAdjacentTo, Affects, CausedBy, Enables, DerivedFrom

Also give each item "relation" (one of: {}) and "evidence" (a phrase copied exactly from that node's content).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "exact phrase"}}]"#,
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
                let entities: Vec<String> = shown.iter().map(|n| n.node_id.to_string()).collect();
                let source: String = shown.iter()
                    .map(|n| format!("{} {}", n.node_id, n.content.to_string()))
                    .collect::<Vec<_>>().join("\n");
                let validated = semantic_relations::validate_mapped(&proposal, &entities, &source);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                    .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                    .collect();
                let legacy: Vec<(u64, u64, EMEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_em_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    fn compute_free_space_path_loss(dist_m: f32, freq_hz: f64) -> f32 {
        if dist_m <= 0.0 || freq_hz <= 0.0 { return 0.0; }
        let lambda_m = 3e8 / freq_hz;
        (4.0 * std::f64::consts::PI * dist_m as f64 / lambda_m).log10() as f32 * 20.0
    }
}

fn map_em_edge_str(s: &str) -> EMEdgeType {
    match s {
        "TransmitsTo"              => EMEdgeType::TransmitsTo,
        "InterferesWith"           => EMEdgeType::InterferesWith,
        "PropagatesThrough"        => EMEdgeType::PropagatesThrough,
        "ObstructedBy"             => EMEdgeType::ObstructedBy,
        "ReflectsFrom"             => EMEdgeType::ReflectsFrom,
        "OccupiesBand"             => EMEdgeType::OccupiesBand,
        "DetectedIn"               => EMEdgeType::DetectedIn,
        "InterfererOf"             => EMEdgeType::InterfererOf,
        "VictimOf"                 => EMEdgeType::VictimOf,
        "AntennaPatternOf"         => EMEdgeType::AntennaPatternOf,
        "CoverageOf"               => EMEdgeType::CoverageOf,
        "SameEmitterAs"            => EMEdgeType::SameEmitterAs,
        "TemporallyCorrelatedWith" => EMEdgeType::TemporallyCorrelatedWith,
        "FrequencyAdjacentTo"      => EMEdgeType::FrequencyAdjacentTo,
        "PropagationModelOf"       => EMEdgeType::PropagationModelOf,
        "PlottedOnGeoMap"          => EMEdgeType::PlottedOnGeoMap,
        "PhysicalLayerOf"          => EMEdgeType::PhysicalLayerOf,
        "InterferesWithRadar"      => EMEdgeType::InterferesWithRadar,
        "Affects"                  => EMEdgeType::Affects,
        "CausedBy"                 => EMEdgeType::CausedBy,
        "Enables"                  => EMEdgeType::Enables,
        "TemporalPrecedes"         => EMEdgeType::TemporalPrecedes,
        "DerivedFrom"              => EMEdgeType::DerivedFrom,
        "PartOf"                   => EMEdgeType::PartOf,
        _                          => EMEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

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

// HONESTY PASS (2026-10-31, modality fork F): a cross-modality "edge" whose
// target is the SAME node is not a link — it is a placeholder with target ids
// stuffed in properties. Such edges are removed here (the persist boundary every
// create/update/hook path crosses) and recorded as an UNRESOLVED reference in the
// node's keywords: `pending_link:<EdgeType>:no-target-node`. A real cross-graph
// link is created by the host only when a real target node exists.
fn drop_self_loops_pending<N, E>(nodes: &mut Vec<N>, edges: &mut Vec<E>)
where
    N: HasNodeIdKeywords,
    E: HasEdgeEndsDebug,
{
    let mut kept: Vec<E> = Vec::with_capacity(edges.len());
    for e in edges.drain(..) {
        if e.ends().0 == e.ends().1 {
            let tag = format!("pending_link:{}:no-target-node", e.type_name());
            let id = e.ends().0;
            if let Some(n) = nodes.iter_mut().find(|n| n.nid() == id) {
                if !n.kw().contains(&tag) {
                    n.kw().push(tag);
                }
            }
        } else {
            kept.push(e);
        }
    }
    *edges = kept;
}
trait HasNodeIdKeywords {
    fn nid(&self) -> u64;
    fn kw(&mut self) -> &mut Vec<String>;
}
trait HasEdgeEndsDebug {
    fn ends(&self) -> (u64, u64);
    fn type_name(&self) -> String;
}

impl HasNodeIdKeywords for EMGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for EMGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

async fn persist_em_graph(graph: &mut EMGraph) -> Result<(), String> {
    drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("electromagnetic".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("EM graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Electromagnetic", "created_at": now,
                "updated_at": now, "provenance": "electromagnetic-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["electromagnetic"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/electromagnetic_{}.json", new_id);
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

/// IQ samples of a raw or WAV file: (samples, real-valued, sample rate, description). The WAV header states its own rate.
fn read_iq(path: &str, format: &IQFileFormat, stated_rate: f64) -> Result<(Vec<(f32, f32)>, bool, f64, String), String> {
    let datatype = match format {
        IQFileFormat::RawBinary_FC32 => "cf32_le",
        IQFileFormat::RawBinary_SC16 => "ci16_le",
        IQFileFormat::HackRF => "ci8",
        IQFileFormat::RTL_SDR => "cu8",
        IQFileFormat::Custom(t) => t.as_str(),
        IQFileFormat::SigMF => {
            let meta = sigmf::parse_meta(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
            let data = path.strip_suffix(".sigmf-meta").map(|s| format!("{s}.sigmf-data")).ok_or("give the .sigmf-meta file")?;
            if meta.channels != 1 { return Err(format!("{path}: {} channels: use AnalyzeSigMF, which reads each", meta.channels)); }
            let bytes = std::fs::read(&data).map_err(|e| format!("{data}: {e}"))?;
            return Ok((sigmf::samples(&meta.datatype, &bytes)?, sigmf::is_real(&meta.datatype), meta.sample_rate_hz, format!("SigMF {path}: {}", meta.datatype)));
        }
        IQFileFormat::WAV_IQ => return read_wav_iq(path),
    };
    if !(stated_rate > 0.0) { return Err("a positive sample_rate_hz is needed: the file does not state it".into()); }
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let iq = sigmf::samples(datatype, &bytes).map_err(|e| format!("{path}: {e}"))?;
    Ok((iq, sigmf::is_real(datatype), stated_rate, format!("IQ {path}: {datatype}")))
}

/// A two-channel WAV is I and Q; a one-channel WAV is a real capture.
fn read_wav_iq(path: &str) -> Result<(Vec<(f32, f32)>, bool, f64, String), String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" { return Err(format!("{path}: not a WAV file")); }
    let (mut at, mut fmt, mut data) = (12usize, None, None);
    while at + 8 <= b.len() {
        let size = u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]) as usize;
        let body = b.get(at + 8..at + 8 + size).ok_or_else(|| format!("{path}: a chunk runs past the end"))?;
        match &b[at..at + 4] { b"fmt " => fmt = Some(body), b"data" => data = Some(body), _ => {} }
        at += 8 + size + (size & 1);
    }
    let (f, d) = (fmt.ok_or("no fmt chunk")?, data.ok_or("no data chunk")?);
    if f.len() < 16 { return Err(format!("{path}: short fmt chunk")); }
    let (mut tag, channels, rate, bits) = (u16::from_le_bytes([f[0], f[1]]), u16::from_le_bytes([f[2], f[3]]), u32::from_le_bytes([f[4], f[5], f[6], f[7]]), u16::from_le_bytes([f[14], f[15]]));
    if tag == 0xFFFE && f.len() >= 26 { tag = u16::from_le_bytes([f[24], f[25]]); }
    let kind = match (tag, bits) { (1, 8) => "u8", (1, 16) => "i16_le", (1, 32) => "i32_le", (3, 32) => "f32_le", (3, 64) => "f64_le", _ => return Err(format!("{path}: WAV format {tag} with {bits} bits is not read")) };
    let real = match channels { 1 => true, 2 => false, n => return Err(format!("{path}: {n} channels is not an IQ capture")) };
    let iq = sigmf::samples(&format!("{}{kind}", if real { "r" } else { "c" }), d)?;
    Ok((iq, real, rate as f64, format!("WAV {path}: {channels} channel(s), {bits}-bit")))
}

/// Signals of each channel of a capture. A real capture's spectrum is mirrored, so only offsets from 0 upward are kept.
async fn analyze_iq(executor: &PipelineExecutor, channels: &[Vec<(f32, f32)>], real: bool, rate: f64, centre: f64, threshold_db: Option<f32>, note: String) -> Result<EMAnalysisResult, String> {
    let samples = channels.first().map(Vec::len).unwrap_or(0);
    if samples == 0 { return Err("the capture holds no sample".into()); }
    let mut signals = Vec::new();
    let mut facts = Vec::new();
    for (c, iq) in channels.iter().enumerate() {
        let power = iq.iter().map(|&(i, q)| (i as f64).powi(2) + (q as f64).powi(2)).sum::<f64>() / iq.len() as f64;
        facts.push(format!("channel {}: mean power {:.6e} (full scale 1)", c + 1, power));
        if let Some(t) = threshold_db {
            let detect = EMModalityAction::DetectSignals { iq_data: iq.clone(), sample_rate_hz: rate, center_freq_hz: centre, detector_type: SignalDetectorType::EnergyDetector, threshold_db: t };
            let out = Box::pin(execute(detect)).await?;
            if !out.success { return Err(out.error.unwrap_or_else(|| "signal detection failed".into())); }
            // a real capture: drop the negative mirror, but keep a signal that reaches 0 Hz, its peak and centre written on the positive side
            signals.extend(out.detected_signals.unwrap_or_default().into_iter().filter(|s| !real || s.center_freq_hz + s.bandwidth_hz / 2.0 >= centre).map(|mut s| {
                if real { s.peak_freq_hz = centre + (s.peak_freq_hz - centre).abs(); s.center_freq_hz = centre + (s.center_freq_hz - centre).abs(); }
                s
            }));
        }
    }
    let detection = threshold_db.map(|t| format!("signals {t} dB above the median bin")).unwrap_or_else(|| "no detection (no threshold_db, or not asked)".to_string());
    Ok(EMAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("{note}; {samples} samples, {}; {detection}", facts.join("; ")), detected_signals: signals, capture_duration_sec: (samples as f64 / rate) as f32, ..Default::default() })
}

/// A spectrum in text: `frequency_hz,power_db` rows (a header line is allowed), or the sweep rows of `rtl_power`
/// (date, time, low, high, step, samples, power …). Every row is used; signals are runs above the median plus the threshold.
fn analyze_spectrum_csv(executor: &PipelineExecutor, path: &str, threshold_db: Option<f32>) -> Result<EMAnalysisResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bins: Vec<(f64, f32)> = Vec::new();
    let mut first = true;
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') { continue; }
        let c: Vec<&str> = line.split([',', ';', '\t']).map(str::trim).collect();
        let bad = || format!("{path}: line {} is neither `frequency,power` nor an rtl_power row", n + 1);
        if c.len() >= 7 && c[0].len() == 10 && c[0].as_bytes()[4] == b'-' {
            let (low, step) = (c[2].parse::<f64>().map_err(|_| bad())?, c[4].parse::<f64>().map_err(|_| bad())?);
            for (k, v) in c[6..].iter().enumerate() { bins.push((low + k as f64 * step, v.parse().map_err(|_| bad())?)); }
        } else {
            match (c.first().and_then(|v| v.parse::<f64>().ok()), c.get(1).and_then(|v| v.parse::<f32>().ok())) {
                (Some(f), Some(p)) => bins.push((f, p)),
                _ if first => {}
                _ => return Err(bad()),
            }
        }
        first = false;
    }
    if bins.len() < 2 { return Err(format!("{path}: fewer than two frequency bins")); }
    bins.sort_by(|a, b| a.0.total_cmp(&b.0));
    let values: Vec<f32> = bins.iter().map(|b| b.1).collect();
    let mut signals = Vec::new();
    if let Some(t) = threshold_db {
        let (floor, runs) = runs_above_median(&values, t);
        for (a, b) in runs {
            let peak = (a..b).max_by(|&x, &y| values[x].total_cmp(&values[y])).unwrap_or(a);
            let width = bins[b - 1].0 - bins[a].0;
            signals.push(DetectedSignal { signal_id: executor.generate_id(), center_freq_hz: (bins[a].0 + bins[b - 1].0) / 2.0, bandwidth_hz: width, occupied_bandwidth_hz: width, peak_freq_hz: bins[peak].0,
                power_dbm: values[peak], snr_db: values[peak] - floor, burst_type: BurstType::Continuous, modulation: ModulationType::Unknown, ..Default::default() });
        }
    }
    let detection = threshold_db.map(|t| format!("signals {t} dB above the median bin")).unwrap_or_else(|| "no detection (no threshold_db, or not asked)".to_string());
    Ok(EMAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("spectrum {path}: {} bins from {} to {} Hz; {detection}; levels as written in the file", bins.len(), bins[0].0, bins[bins.len() - 1].0), detected_signals: signals, ..Default::default() })
}

/// Power per frequency bin (dB) of an IQ block: Hann window, zero-padded to a power of two, radix-2 FFT, bins reordered from −rate/2 to +rate/2.
fn periodogram_db(iq: &[(f32, f32)]) -> Vec<f32> {
    let len = iq.len();
    let n = len.next_power_of_two().max(2);
    let mut re = vec![0.0f64; n];
    let mut im = vec![0.0f64; n];
    let mut window_sum = 0.0f64;
    for (k, &(i, q)) in iq.iter().enumerate() {
        let w = if len > 1 { 0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / (len - 1) as f64).cos() } else { 1.0 };
        re[k] = i as f64 * w;
        im[k] = q as f64 * w;
        window_sum += w;
    }
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut size = 2;
    while size <= n {
        let angle = -2.0 * std::f64::consts::PI / size as f64;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (c, s) = ((angle * k as f64).cos(), (angle * k as f64).sin());
                let (a, b) = (start + k, start + k + size / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        size <<= 1;
    }
    let norm = window_sum.max(1e-12).powi(2);
    (0..n).map(|k| { let x = (k + n / 2) % n; (10.0 * ((re[x] * re[x] + im[x] * im[x]) / norm).max(1e-30).log10()) as f32 }).collect()
}

/// (median of the values, half-open index runs whose values exceed median + threshold)
/// Median path loss of the named model at one range. A model outside its published validity, or one that needs inputs or tables not
/// given, returns the reason instead of a number.
/// Longley-Rice without a terrain profile: ITM's area mode over average terrain. Every value not stated by the request is named.
fn longley_rice_area(d_m: f32, f_hz: f64, tx_h: f32, rx_h: Option<f32>) -> Result<(f32, Vec<String>), String> {
    let radio = itm::Radio { h_tx_m: tx_h as f64, h_rx_m: rx_h.unwrap_or(1.5) as f64, climate: 5, n_0: 301.0, f_mhz: f_hz / 1e6, vertical: true, epsilon: 15.0, sigma: 0.005, mdvar: 3, time: 50.0, location: 50.0, situation: 50.0 };
    let loss = itm::area(&radio, [0, 0], d_m as f64 / 1000.0, 90.0)?;
    Ok((loss as f32, vec![format!("Longley-Rice area mode with assumed: receiver height {} m, average terrain (delta h 90 m), random siting, continental temperate climate, N0 301, ground e=15 s=0.005, vertical polarisation, 50% time / location / situation", radio.h_rx_m)]))
}

fn path_loss_db(model: &PropagationModel, d_m: f32, f_hz: f64, tx_h: f32, rx_h: Option<f32>) -> Result<f32, String> {
    path_loss_noted(model, d_m, f_hz, tx_h, rx_h).map(|(l, _)| l)
}

/// The P.1546 area, path zone and representative receiver clutter height for a stated environment. An environment the recommendation does not cover is an error naming it; none stated is rural, said.
/// Clutter heights: 10 m open / suburban / sea, 20 m urban, 30 m dense urban (P.1546-6 representative values, not re-verified against the recommendation text).
fn p1546_environment(env: Option<&PropagationEnvironment>) -> Result<(p1546::Area, p1546::Zone, f64, String), String> {
    use PropagationEnvironment as E;
    Ok(match env {
        None => (p1546::Area::Rural, p1546::Zone::Land, 10.0, "environment not stated: rural is used".to_string()),
        Some(E::OpenArea) => (p1546::Area::Rural, p1546::Zone::Land, 10.0, "rural (stated open area)".to_string()),
        Some(E::SuburbanMacro) => (p1546::Area::Suburban, p1546::Zone::Land, 10.0, "suburban (stated)".to_string()),
        Some(E::UrbanMicro) | Some(E::UrbanMacro) => (p1546::Area::Urban, p1546::Zone::Land, 20.0, "urban (stated)".to_string()),
        Some(E::DenseUrban) => (p1546::Area::DenseUrban, p1546::Zone::Land, 30.0, "dense urban (stated)".to_string()),
        Some(E::Maritime) => (p1546::Area::Sea, p1546::Zone::Sea, 10.0, "sea path (stated maritime)".to_string()),
        Some(other) => return Err(format!("P.1546 is a terrestrial point-to-area method and has no {other:?} environment: state one of OpenArea, SuburbanMacro, UrbanMicro, UrbanMacro, DenseUrban, Maritime, or choose another model")),
    })
}

#[cfg(test)]
mod p1546_environment_tests {
    use super::*;
    #[test] fn the_stated_environment_selects_the_area() {
        assert_eq!(p1546_environment(Some(&PropagationEnvironment::DenseUrban)).unwrap().0, p1546::Area::DenseUrban);
        assert_eq!(p1546_environment(Some(&PropagationEnvironment::Maritime)).unwrap().1, p1546::Zone::Sea);
        assert!(p1546_environment(None).unwrap().3.contains("not stated"));
        assert!(p1546_environment(Some(&PropagationEnvironment::Tunnel)).is_err());
    }
}

/// The loss and what had to be assumed for it: the standards' reference receiver height (1.5 m) when none is stated, and any input
/// outside the model's published range (the formula is still evaluated, and said to be extrapolated).
fn path_loss_noted(model: &PropagationModel, d_m: f32, f_hz: f64, tx_h: f32, rx_h: Option<f32>) -> Result<(f32, Vec<String>), String> {
    path_loss_in(model, None, d_m, f_hz, tx_h, rx_h)
}

fn path_loss_in(model: &PropagationModel, environment: Option<&PropagationEnvironment>, d_m: f32, f_hz: f64, tx_h: f32, rx_h: Option<f32>) -> Result<(f32, Vec<String>), String> {
    if matches!(model, PropagationModel::Longley_Rice) {
        return longley_rice_area(d_m, f_hz, tx_h, rx_h);
    }
    if matches!(model, PropagationModel::ITU_R_P1546) {
        let h2 = rx_h.unwrap_or(10.0) as f64;
        let (area, zone, r2, env_note) = p1546_environment(environment)?;
        let link = p1546::Link { f_mhz: f_hz / 1e6, t: 50.0, heff: tx_h as f64, h2, r2, area, path: vec![(d_m as f64 / 1000.0, zone)], q: 50.0, ha: Some(tx_h as f64), hb: None, r1: None, tca: None, theta_eff: None, terrain_known: false, terrain_ends: None, wa: None };
        let r = p1546::field_strength(&link)?;
        let mut n = vec![format!("P.1546: {env_note}, 50% of time and locations, effective height = antenna height {tx_h} m; loss equivalent to {:.1} dB(uV/m) for 1 kW", r.e_dbuv_m)];
        if rx_h.is_none() { n.push("receiver height not stated: the 10 m reference height is used".to_string()); }
        return Ok((r.loss_db as f32, n));
    }
    if matches!(model, PropagationModel::ITU_R_P528) {
        let other = rx_h.unwrap_or(1.5);
        let (low, high) = (tx_h.min(other).max(1.5) as f64, tx_h.max(other).max(1.5) as f64);
        let r = p528::basic_transmission_loss(d_m as f64 / 1000.0, low, high, f_hz / 1e6, false, 50.0)?;
        let mut n = vec![format!("P.528: {}, heights {low} and {high} m, horizontal polarisation, 50% of time", r.mode)];
        if rx_h.is_none() { n.push("receiver height not stated: 1.5 m is used".to_string()); }
        return Ok((r.a_db as f32, n));
    }
    let notes = std::cell::RefCell::new(Vec::<String>::new());
    let fspl = 20.0 * (d_m as f64).log10() + 20.0 * f_hz.log10() + 20.0 * (4.0 * std::f64::consts::PI / 299_792_458.0).log10();
    let (f_mhz, d_km, f_ghz) = (f_hz / 1e6, d_m as f64 / 1000.0, f_hz / 1e9);
    let hm = || -> Result<f64, String> {
        Ok(rx_h.map(f64::from).unwrap_or_else(|| { notes.borrow_mut().push("receiver height not stated: the 1.5 m reference height is used".to_string()); 1.5 }))
    };
    let within = |v: f64, lo: f64, hi: f64, what: &str| -> Result<(), String> {
        if !(lo..=hi).contains(&v) { notes.borrow_mut().push(format!("extrapolated: {what} is outside the model's published range {lo}–{hi}")); }
        Ok(())
    };
    let hata = |base: f64, slope_f: f64| -> Result<f64, String> {
        let (hb, hm) = (tx_h as f64, hm()?);
        within(hb, 30.0, 200.0, "base height (m)")?;
        within(hm, 1.0, 10.0, "receiver height (m)")?;
        within(d_km, 1.0, 20.0, "range (km)")?;
        let a_hm = (1.1 * f_mhz.log10() - 0.7) * hm - (1.56 * f_mhz.log10() - 0.8); // small / medium city
        Ok(base + slope_f * f_mhz.log10() - 13.82 * hb.log10() - a_hm + (44.9 - 6.55 * hb.log10()) * d_km.log10())
    };
    let loss = match model {
        PropagationModel::FreeSpace => fspl,
        PropagationModel::Okumura_Hata => { within(f_mhz, 150.0, 1500.0, "frequency (MHz)")?; hata(69.55, 26.16)? }
        PropagationModel::COST231_Hata => { within(f_mhz, 1500.0, 2000.0, "frequency (MHz)")?; hata(46.3, 33.9)? }
        PropagationModel::Two_Ray => {
            let (ht, hr) = (tx_h as f64, hm()?);
            if !(ht > 0.0 && hr > 0.0) { return Err("antenna heights must be positive".to_string()); }
            let breakpoint = 4.0 * ht * hr * f_hz / 299_792_458.0;
            if d_m as f64 <= breakpoint { fspl } else { 40.0 * (d_m as f64).log10() - 20.0 * (ht * hr).log10() }
        }
        // 3GPP TR 38.901 line-of-sight, first segment (the range is used as the 3D distance)
        PropagationModel::_3GPP_UMa => { within(f_ghz, 0.5, 100.0, "frequency (GHz)")?; within(d_m as f64, 10.0, 5000.0, "range (m)")?; 28.0 + 22.0 * (d_m as f64).log10() + 20.0 * f_ghz.log10() }
        PropagationModel::_3GPP_UMi => { within(f_ghz, 0.5, 100.0, "frequency (GHz)")?; within(d_m as f64, 10.0, 5000.0, "range (m)")?; 32.4 + 21.0 * (d_m as f64).log10() + 20.0 * f_ghz.log10() }
        // COST 231 indoor multi-floor, one-slope form: L = 37 + 30 log d + 18.3 n^((n+2)/(n+1) - 0.46), n floors between
        PropagationModel::Indoor_COST231 => {
            notes.borrow_mut().push("indoor COST231 with no floor between the two ends (floors are not stated by the request)".to_string());
            37.0 + 30.0 * (d_m as f64).max(1.0).log10()
        }
        // WINNER II D1.1.2, urban macro C2 line of sight, first segment
        PropagationModel::Winner_II => {
            within(f_ghz, 2.0, 6.0, "frequency (GHz)")?;
            within(d_m as f64, 10.0, 5000.0, "range (m)")?;
            notes.borrow_mut().push("WINNER II C2 line-of-sight, first segment; written from the formula, not checked against the document".to_string());
            26.0 * (d_m as f64).log10() + 39.0 + 20.0 * (f_ghz / 5.0).log10()
        }
        other => return Err(format!("{other:?} needs its published tables, which are not installed")),
    };
    Ok((loss as f32, notes.into_inner()))
}

/// Azimuth from the array broadside by delay-and-sum (Bartlett) over all elements and snapshots: the angle whose steering vector
/// collects the most power. Elements are taken along x.
fn bartlett_azimuth(data: &[Vec<(f32, f32)>], positions: &[[f32; 3]], freq_hz: f64) -> Result<f32, String> {
    let n = data.len();
    let snapshots = data.iter().map(|e| e.len()).min().unwrap_or(0);
    if n < 2 || snapshots == 0 { return Err("need at least 2 elements with samples".to_string()); }
    if positions.len() != n { return Err(format!("{n} elements but {} positions: the spacing is not assumed", positions.len())); }
    if !(freq_hz > 0.0) { return Err("the carrier frequency must be positive".to_string()); }
    let k = std::f64::consts::TAU * freq_hz / 299_792_458.0;
    let power = |deg: f64| -> f64 {
        let s = deg.to_radians().sin();
        (0..snapshots).map(|t| {
            let (re, im) = (0..n).fold((0.0f64, 0.0f64), |(re, im), e| {
                let (i, q) = (data[e][t].0 as f64, data[e][t].1 as f64);
                let (sn, cs) = (-k * positions[e][0] as f64 * s).sin_cos();
                (re + i * cs - q * sn, im + i * sn + q * cs)
            });
            re * re + im * im
        }).sum()
    };
    let best = (-900..=900).map(|x| x as f64 / 10.0).max_by(|a, b| power(*a).total_cmp(&power(*b))).unwrap_or(0.0);
    Ok(best as f32)
}

fn runs_above_median(values: &[f32], threshold_db: f32) -> (f32, Vec<(usize, usize)>) {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    let mut runs = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &v) in values.iter().enumerate() {
        if v > median + threshold_db { start.get_or_insert(i); } else if let Some(s) = start.take() { runs.push((s, i)); }
    }
    if let Some(s) = start { runs.push((s, values.len())); }
    (median, runs)
}

#[cfg(test)]
mod periodogram_tests {
    use super::*;
    #[test]
    fn a_complex_tone_appears_at_its_own_frequency() {
        let n = 256;
        // a tone at +rate/8: bin n/2 + n/8 after reordering
        let iq: Vec<(f32, f32)> = (0..n).map(|k| { let p = 2.0 * std::f32::consts::PI * k as f32 / 8.0; (p.cos(), p.sin()) }).collect();
        let psd = periodogram_db(&iq);
        let peak = (0..psd.len()).max_by(|&a, &b| psd[a].total_cmp(&psd[b])).unwrap();
        assert_eq!(peak, n / 2 + n / 8);
        let (_, runs) = runs_above_median(&psd, 40.0);
        assert!(runs.iter().any(|&(a, b)| a <= peak && peak < b));
        assert_eq!(runs_above_median(&[0.0, 0.0, 9.0, 9.0, 0.0, 9.0, 0.0, 0.0, 0.0], 3.0).1, vec![(2, 4), (5, 6)]);
    }
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: EMAnalysisResult, project_id: u64, run_judge: bool) -> EMModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("electromagnetic", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<EMModalityOutput, String> {
    let pending = graph_enrich::read_pending("electromagnetic", graph_id)?;
    if !judge {
        return Ok(EMModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let EMModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<EMModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as an EMModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("electromagnetic", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: EMAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> EMModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("electromagnetic:modulation_fill", &mut analysis.detected_signals, "modulation", &["AM", "FM", "SSB_USB", "SSB_LSB", "DSB", "PM", "CW", "BPSK", "QPSK", "QAM16", "QAM64", "QAM256", "QAM1024", "FSK2", "FSK4", "MSK", "GMSK", "OFDM", "FHSS", "DSSS", "WiFi_OFDM", "LTE_OFDM", "NR5G", "GSM_GMSK", "UMTS", "TETRA", "ADS_B", "AIS", "ACARS", "LoRa", "Zigbee", "Bluetooth", "UWB"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("electromagnetic:emitter_class_fill", &mut analysis.emitters, "emitter_class", &["CivilianAircraft", "MilitaryAircraft", "Vessel", "GroundVehicle", "BaseStation", "WiFiAP", "CellTower", "Satellite", "Radar", "Jammer", "IoTDevice", "HandheldRadio", "Broadcast"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("electromagnetic:mobility_fill", &mut analysis.emitters, "mobility", &["Stationary", "Mobile", "SlowMoving", "FastMoving"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("electromagnetic:antenna_type_fill", &mut analysis.antenna_patterns, "antenna_type", &["Dipole", "Monopole", "Yagi", "Log_Periodic", "Horn", "Patch", "Parabolic_Dish", "Phased_Array", "Helix", "Slot", "Fractal", "Whip", "Loop", "MIMO_Array"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("electromagnetic:interference_type_fill", &mut analysis.interference_events, "interference_type", &["Co_Channel", "Adjacent_Channel", "Intermodulation", "Harmonic", "Desensitization", "Phase_Noise", "Jamming", "Spoofing", "Unintentional", "Natural"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("electromagnetic:interference_type_fill", &mut analysis.interference_sources, "interference_type", &["Co_Channel", "Adjacent_Channel", "Intermodulation", "Harmonic", "Desensitization", "Phase_Noise", "Jamming", "Spoofing", "Unintentional", "Natural"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    // 2026-12-16 (COMPUTED, nothing judged): an interference SOURCE is the interferer signal an event names. Where the analysis carries no sources, each interferer that is also a detected signal becomes one: its measured
    // centre frequency / bandwidth / power, the victims of every event naming it, the event type when all its events agree (else Unknown), and the location of an emitter that states that signal. `is_intentional` is never stated by measurement: None.
    if analysis.interference_sources.is_empty() {
        let mut by: std::collections::BTreeMap<u64, (Vec<u64>, Vec<String>)> = Default::default();
        for ev in &analysis.interference_events { if let Some(src) = ev.interferer_signal_id { let e = by.entry(src).or_default(); e.0.push(ev.victim_signal_id); e.1.push(format!("{:?}", ev.interference_type)); } }
        for (sid, (mut victims, kinds)) in by {
            let Some(sig) = analysis.detected_signals.iter().find(|s| s.signal_id == sid) else { continue };
            victims.sort_unstable(); victims.dedup();
            let ty = analysis.interference_events.iter().find(|e| e.interferer_signal_id == Some(sid)).map(|e| e.interference_type.clone()).filter(|_| kinds.windows(2).all(|w| w[0] == w[1])).unwrap_or(InterferenceType::Unknown);
            let location = analysis.emitters.iter().find(|em| em.signal_ids.contains(&sid)).and_then(|em| em.location);
            analysis.interference_sources.push(InterferenceSource { source_id: sid, center_freq_hz: sig.center_freq_hz, bandwidth_hz: sig.bandwidth_hz, power_dbm: sig.power_dbm, location, interference_type: ty, victim_signal_ids: victims, is_intentional: None });
        }
    }
    supplied_records::typed(&[("frequency_allocations", "FrequencyAllocationNode"), ("unclassified_signals", "UnclassifiedSignalNode"), ("multipath_components", "MultipathComponentNode"), ("interference_sources", "InterferenceSourceNode")]);
    let mut supplied = supplied_records::records(&analysis, &["antenna_patterns", "coverage_maps", "diffractions", "doa_estimates", "emitters", "envelopes", "frequency_occupancy", "interference_events", "interference_sources", "model_paths", "obstructions", "pattern_of", "propagation_models", "propagation_paths", "spectrum_snapshots", "tdoa_localizations", "unclassified_signals", "multipath_components", "noise_floor_db", "dynamic_range_db", "peak_signal_db", "capture_start_utc", "capture_duration_sec", "platform_location", "processing_notes"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    { let mut by: std::collections::BTreeMap<String, Vec<u64>> = std::collections::BTreeMap::new();
      for b in &analysis.frequency_occupancy { if let Some(a) = b.allocation.as_ref().filter(|a| !a.trim().is_empty()) { by.entry(a.clone()).or_default().push(b.band_id); } }
      for (allocation, bands) in by { supplied.push(("frequency_allocations".to_string(), serde_json::json!({ "allocation": allocation, "stated_on_band_ids": bands }))); } }
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<EMGraphNode> = Vec::new();
    let mut edges: Vec<EMGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(EMGraphNode {
        node_id: root_id, node_type: EMNodeType::EMScene,
        content: format!("EM scene: {} snapshots {} signals {} emitters {} interference",
            analysis.spectrum_snapshots.len(), analysis.detected_signals.len(),
            analysis.emitters.len(), analysis.interference_events.len()),
        materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["electromagnetic".into(), "spectrum".into()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── SPECTRUM SNAPSHOTS ──
    let snap_node_ids: Vec<(u64, u64)> = analysis.spectrum_snapshots.iter().map(   /* 2026-11-26: every snapshot (the 50 cap removed) */|snap| {
        let sid = node_id;
        nodes.push(EMGraphNode {
            node_id: sid, node_type: EMNodeType::SpectrumSnapshotNode,
            content: format!("Spectrum: {:.1}MHz bw={:.1}MHz peak={:.1}dB occ={:.0}%",
                snap.center_freq_hz / 1e6, snap.bandwidth_hz / 1e6, snap.peak_power_db, snap.occupancy_fraction * 100.0),
            freq_hz: Some(snap.center_freq_hz), bandwidth_hz: Some(snap.bandwidth_hz),
            power_dbm: Some(snap.peak_power_db), timestamp_utc: Some(snap.timestamp_utc),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Snapshot/{}", project_id, graph_id, snap.snapshot_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["spectrum".into(), "snapshot".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (snap.snapshot_id, sid)
    }).collect();

    // ── FREQUENCY BANDS ──
    let band_node_ids: Vec<(u64, u64)> = analysis.frequency_occupancy.iter().map(|band| {
        let bid = node_id;
        nodes.push(EMGraphNode {
            node_id: bid, node_type: EMNodeType::FrequencyBandNode,
            content: format!("Band: {:.1}–{:.1}MHz peak={:.1}dB occ={:.0}% mod={} alloc={}",
                band.start_freq_hz / 1e6, band.end_freq_hz / 1e6, band.peak_power_db,
                band.occupancy_percent,
                band.modulation_type.as_ref().filter(|m| not_stated::is_stated(*m)).map(|m| format!("{m:?}")).unwrap_or_else(|| "not stated".to_string()),
                band.allocation.as_deref().filter(|a| !not_stated::is_unknown_label(a)).map(|a| format!("{a:?}")).unwrap_or_else(|| "not stated".to_string())),   // 2026-12-16: not stated is said, never "unknown"
            freq_hz: Some(band.center_freq_hz), bandwidth_hz: Some(band.bandwidth_hz),
            power_dbm: Some(band.peak_power_db),
            modulation: band.modulation_type.as_ref().filter(|m| not_stated::is_stated(*m)).map(|m| format!("{:?}", m)),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Band/{}", project_id, graph_id, band.band_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["frequency-band".into()]; if let Some(ref a) = band.allocation { kw.push(a.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: bid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (band.band_id, bid)
    }).collect();

    // ── DETECTED SIGNALS ──
    let signal_node_ids: Vec<(u64, u64)> = analysis.detected_signals.iter().map(|sig| {
        let sid = node_id;
        nodes.push(EMGraphNode {
            node_id: sid, node_type: EMNodeType::DetectedSignalNode,
            content: format!("Signal: {:.2}MHz bw={:.0}kHz pwr={:.1}dBm snr={:.1}dB mod={} proto={}{}{}{}{}{}",
                sig.center_freq_hz / 1e6, sig.bandwidth_hz / 1e3, sig.power_dbm,
                sig.snr_db, shown_type(&sig.modulation, run_judge), sig.protocol_hint.as_deref().filter(|p| !not_stated::is_unknown_label(p)).map(|p| format!("{p:?}")).unwrap_or_else(|| "not stated".to_string()),
                sig.duration_sec.map(|d| format!(" duration={d:.4}s")).unwrap_or_default(),
                sig.features.spectral_flatness.map(|v| format!(" flatness={v:.3}")).unwrap_or_default(),
                sig.features.am_index.map(|v| format!(" am_index={v:.3}")).unwrap_or_default(),
                sig.features.fm_deviation_hz.map(|v| format!(" fm_deviation={v:.1}Hz")).unwrap_or_default(),
                format!(" peak={:.2}MHz occupied_bw={:.0}kHz", sig.peak_freq_hz / 1e6, sig.occupied_bandwidth_hz / 1e3)),
            freq_hz: Some(sig.center_freq_hz), bandwidth_hz: Some(sig.bandwidth_hz),
            power_dbm: Some(sig.power_dbm), snr_db: Some(sig.snr_db),
            timestamp_utc: Some(sig.timestamp_utc),
            modulation: if not_stated::is_stated(&sig.modulation) { Some(format!("{:?}", sig.modulation)) } else { None },
            protocol: sig.protocol_hint.clone(),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Signal/{}", project_id, graph_id, sig.signal_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["signal".to_string()]; if not_stated::is_stated(&sig.modulation) { kw.push(format!("{:?}", sig.modulation).to_lowercase()); } if let Some(ref p) = sig.protocol_hint { kw.push(p.to_lowercase()); } kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Signal occupies band
        for &(band_id, band_nid) in &band_node_ids {
            let band = analysis.frequency_occupancy.iter().find(|b| b.band_id == band_id);
            if let Some(b) = band {
                if sig.center_freq_hz >= b.start_freq_hz && sig.center_freq_hz <= b.end_freq_hz {
                    edges.push(EMGraphEdge { edge_id, from_node: sid, to_node: band_nid, edge_type: EMEdgeType::OccupiesBand, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
        }

        // Signal detected in snapshot
        for &(_, snap_nid) in snap_node_ids.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
            edges.push(EMGraphEdge { edge_id, from_node: sid, to_node: snap_nid, edge_type: EMEdgeType::DetectedIn, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }

        node_id += 1;
        (sig.signal_id, sid)
    }).collect();

    // HARMONIC CANDIDATES (2026-12-16): nominated from the stated frequencies and bandwidths; the edge type says candidate and no judge has run
    for c in harmonics::candidates(&analysis.detected_signals.iter().map(|s| harmonics::S { id: s.signal_id, freq_hz: s.center_freq_hz, bandwidth_hz: s.bandwidth_hz }).collect::<Vec<_>>()) {
        let nid = |id: u64| signal_node_ids.iter().find(|(s, _)| *s == id).map(|(_, n)| *n);
        let (Some(h), Some(f0)) = (nid(c.harmonic), nid(c.carrier)) else { continue };
        let mut properties = HashMap::from([("k".to_string(), serde_json::json!(c.k)), ("offset_hz".to_string(), serde_json::json!(c.offset_hz)), ("tolerance_hz".to_string(), serde_json::json!(c.tolerance_hz)), ("judged".to_string(), serde_json::json!(run_judge))]);
        let mut edge_type = EMEdgeType::HarmonicCandidateOf;
        if run_judge {
            let describe = |id: u64| analysis.detected_signals.iter().find(|s| s.signal_id == id).map(|s| format!("centre {:.6} MHz, bandwidth {:.3} kHz, {:.1} dBm, modulation {}, protocol {}, detected at {} s UTC", s.center_freq_hz / 1e6, s.bandwidth_hz / 1e3, s.power_dbm, not_stated::shown(&s.modulation), s.protocol_hint.as_deref().unwrap_or("not stated"), s.timestamp_utc)).unwrap_or_default();
            let q = format!("Two detected radio signals. Signal A (lower): {}. Signal B (higher): {}. B's centre is {:.1} Hz from {} times A's centre; the two bandwidths allow {:.1} Hz. Two unrelated transmitters can sit at an integer ratio: a harmonic is normally weaker than its carrier, present at the same time, and carries the same modulation with its bandwidth scaled by no more than the harmonic number. On this evidence, is B harmonic {} of A?", describe(c.carrier), describe(c.harmonic), c.offset_hz, c.k, c.tolerance_hz, c.k);
            let ex = executor;
            let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
            properties.insert("judgement".to_string(), judge::verdict_record("em:harmonic_of", "integer frequency ratio within the stated bandwidths", &q, yes));
            if !yes { continue; }
            edge_type = EMEdgeType::HarmonicOf;
        }
        edges.push(EMGraphEdge { edge_id, from_node: h, to_node: f0, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
        edge_id += 1;
    }

    // ── EMITTERS ──
    let emitter_node_ids: Vec<(u64, u64)> = analysis.emitters.iter().map(|em| {
        let eid = node_id;
        nodes.push(EMGraphNode {
            node_id: eid, node_type: EMNodeType::SignalEmitterNode,
            content: format!("Emitter {}: signals={} mobility={} id={}",
                shown_type(&em.emitter_class, run_judge), em.signal_ids.len(), shown_type(&em.mobility, run_judge), em.identifier.as_deref().filter(|i| !not_stated::is_unknown_label(i)).map(|i| format!("{i:?}")).unwrap_or_else(|| "not stated".to_string())),
            location: em.location,
            emitter_class: if not_stated::is_stated(&em.emitter_class) { Some(format!("{:?}", em.emitter_class)) } else { None },
            mobility: if not_stated::is_stated(&em.mobility) { Some(format!("{:?}", em.mobility)) } else { None },
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Emitter/{}", project_id, graph_id, em.emitter_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["emitter".to_string()]; if not_stated::is_stated(&em.emitter_class) { kw.push(format!("{:?}", em.emitter_class).to_lowercase()); } if let Some(ref id) = em.identifier { kw.push(id.to_lowercase()); } kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: eid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Emitter → signals (TransmitsTo via signal)
        for &sig_id in &em.signal_ids {
            if let Some(&(_, sig_nid)) = signal_node_ids.iter().find(|(id, _)| *id == sig_id) {
                edges.push(EMGraphEdge { edge_id, from_node: eid, to_node: sig_nid, edge_type: EMEdgeType::TransmitsTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // Emitter cross-modal: → geospatial (117)
        if em.location.is_some() {
            edges.push(EMGraphEdge { edge_id, from_node: eid, to_node: eid, edge_type: EMEdgeType::PlottedOnGeoMap, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
            edge_id += 1;
        }

        node_id += 1;
        (em.emitter_id, eid)
    }).collect();

    // ── PROPAGATION PATHS ──
    for path in &analysis.propagation_paths {
        let pid = node_id;
        nodes.push(EMGraphNode {
            node_id: pid, node_type: EMNodeType::PropagationPathNode,
            content: format!("PropPath [{:?}]: loss={:.1}dB delay={:.2}us multipath={} freq={:.0}MHz",
                path.propagation_mode, path.path_loss_db, path.delay_sec * 1e6,
                path.multipath_components.len(), path.frequency_hz / 1e6),
            freq_hz: Some(path.frequency_hz), power_dbm: Some(-path.path_loss_db),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/PropPath/{}", project_id, graph_id, path.path_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["propagation".into(), format!("{:?}", path.propagation_mode).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, detached, never slows
        // real graph construction.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let ev_project_id = project_id;
            let ev_graph_id = graph_id;
            let ev_node_id = pid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "electromagnetic",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "PropagationPathNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        if let Some(tx_id) = path.transmitter_id {
            if let Some(&(_, emitter_nid)) = emitter_node_ids.iter().find(|(id, _)| *id == tx_id) {
                edges.push(EMGraphEdge { edge_id, from_node: emitter_nid, to_node: pid, edge_type: EMEdgeType::PropagatesThrough, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── ANTENNA PATTERNS ──
    for ant in &analysis.antenna_patterns {
        let aid = node_id;
        nodes.push(EMGraphNode {
            node_id: aid, node_type: EMNodeType::AntennaPatternNode,
            content: format!("Antenna {}: gain={:.1}dBi E-bw={:.0}° H-bw={:?}° steer={:?} ({})",
                shown_type(&ant.antenna_type, run_judge), ant.gain_dbi, ant.beamwidth_e_deg, ant.beamwidth_h_deg, ant.steering_angle, ant.pattern_basis),
            freq_hz: Some(ant.frequency_hz),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Antenna/{}", project_id, graph_id, ant.pattern_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["antenna".to_string()]; if not_stated::is_stated(&ant.antenna_type) { k.push(format!("{:?}", ant.antenna_type).to_lowercase()); } k },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: aid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── INTERFERENCE EVENTS ──
    for ev in &analysis.interference_events {
        let eid = node_id;
        nodes.push(EMGraphNode {
            node_id: eid, node_type: EMNodeType::InterferenceEventNode,
            content: format!("Interference [{}]: sir={:.1}dB overlap={:.0}kHz impact={:?}",
                shown_type(&ev.interference_type, run_judge), ev.sir_db, ev.frequency_overlap_hz / 1e3, ev.impact),
            power_dbm: Some(ev.sir_db), timestamp_utc: Some(ev.timestamp_utc),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Interference/{}", project_id, graph_id, ev.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["interference".to_string()]; if not_stated::is_stated(&ev.interference_type) { k.push(format!("{:?}", ev.interference_type).to_lowercase()); } k },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: eid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Victim signal
        if let Some(&(_, victim_nid)) = signal_node_ids.iter().find(|(id, _)| *id == ev.victim_signal_id) {
            edges.push(EMGraphEdge { edge_id, from_node: eid, to_node: victim_nid, edge_type: EMEdgeType::VictimOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // Interferer signal
        if let Some(interferer_id) = ev.interferer_signal_id {
            if let Some(&(_, interferer_nid)) = signal_node_ids.iter().find(|(id, _)| *id == interferer_id) {
                edges.push(EMGraphEdge { edge_id, from_node: interferer_nid, to_node: eid, edge_type: EMEdgeType::InterfererOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── DoA ESTIMATES ──
    for doa in &analysis.doa_estimates {
        let did = node_id;
        nodes.push(EMGraphNode {
            node_id: did, node_type: EMNodeType::DoAEstimateNode,
            content: format!("DoA: az={:.1}° uncertainty={:?} el={:?} method={:?}",
                doa.azimuth_deg, doa.azimuth_uncertainty_deg, doa.elevation_deg, doa.method),
            azimuth_deg: Some(doa.azimuth_deg), timestamp_utc: Some(doa.timestamp_utc),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/DoA/{}", project_id, graph_id, doa.estimate_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["doa".into(), "direction-of-arrival".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&(_, sig_nid)) = signal_node_ids.iter().find(|(id, _)| *id == doa.signal_id) {
            edges.push(EMGraphEdge { edge_id, from_node: did, to_node: sig_nid, edge_type: EMEdgeType::DoAPointsTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: did, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── COVERAGE MAPS ──
    for cov in &analysis.coverage_maps {
        let cid = node_id;
        nodes.push(EMGraphNode {
            node_id: cid, node_type: EMNodeType::CoverageMapNode,
            content: format!("Coverage: {:.1}MHz area={:.1}km² threshold={:.1}dB model={}",
                cov.frequency_hz / 1e6, cov.covered_area_km2.unwrap_or(f32::NAN), cov.threshold_db.unwrap_or(f32::NAN), cov.model),
            freq_hz: Some(cov.frequency_hz),
            materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Coverage/{}", project_id, graph_id, cov.map_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["coverage".into(), "propagation".into()], hotness_score: 0.0, ..Default::default()
        });
        // Coverage → emitter
        if let Some(tx_id) = cov.transmitter_id {
            if let Some(&(_, em_nid)) = emitter_node_ids.iter().find(|(id, _)| *id == tx_id) {
                edges.push(EMGraphEdge { edge_id, from_node: cid, to_node: em_nid, edge_type: EMEdgeType::CoverageOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Coverage → geo map cross-modal
        edges.push(EMGraphEdge { edge_id, from_node: cid, to_node: cid, edge_type: EMEdgeType::PlottedOnGeoMap, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
        edge_id += 1;
        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): FREQUENCY ADJACENCY — nodes of the same kind sorted by their measured `freq_hz`; consecutive ones get `FrequencyAdjacentTo` (one edge per neighbouring pair, from the lower to the higher frequency). Derived only from the measured centre frequencies.
    {
        let mut by_kind: HashMap<String, Vec<(f64, u64)>> = HashMap::new();
        for n in &nodes { if let Some(f) = n.freq_hz { by_kind.entry(format!("{:?}", n.node_type)).or_default().push((f, n.node_id)); } }
        for (_, mut v) in by_kind { v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)); for w in v.windows(2) {
            edges.push(EMGraphEdge { edge_id, from_node: w[0].1, to_node: w[1].1, edge_type: EMEdgeType::FrequencyAdjacentTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `SameEmitterAs` between every pair of detected-signal nodes whose `emitter_id` is the same (exact id from the analysis' emitter association; signals without an emitter id get none). One edge per pair, emitter id on the edge.
    {
        let mut by_em: HashMap<u64, Vec<u64>> = HashMap::new();
        for sig in &analysis.detected_signals { if let Some(em) = sig.emitter_id { if let Some(&(_, sn)) = signal_node_ids.iter().find(|(id, _)| *id == sig.signal_id) { by_em.entry(em).or_default().push(sn); } } }
        for (em, v) in by_em { for i in 0..v.len() { for j in (i + 1)..v.len() {
            edges.push(EMGraphEdge { edge_id, from_node: v[i], to_node: v[j], edge_type: EMEdgeType::SameEmitterAs, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("emitter_id".into(), serde_json::json!(em)); p }, ..Default::default() }); edge_id += 1;
        } } }
    }

    // ReflectsFrom (2026-12-02): a multipath component that names its reflecting surface
    {
        let mut surface_nid: HashMap<String, u64> = HashMap::new();
        for path in &analysis.propagation_paths {
            let suffix = format!("/PropPath/{}", path.path_id);
            let Some(pn) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) else { continue };
            for mc in &path.multipath_components {
                let Some(surface) = mc.reflection_surface.as_ref().filter(|s| !s.is_empty()) else { continue };
                let sn = match surface_nid.get(surface) {
                    Some(&n) => n,
                    None => {
                        let n = node_id;
                        node_id += 1;
                        nodes.push(EMGraphNode { node_id: n, node_type: EMNodeType::GeographicLocationNode, content: format!("Reflecting surface {surface}"), materialized_path: Some(format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/Surface/{}", project_id, graph_id, surface)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["surface".into(), surface.to_lowercase()], hotness_score: 0.0, ..Default::default() });
                        surface_nid.insert(surface.clone(), n);
                        edges.push(EMGraphEdge { edge_id, from_node: root_id, to_node: n, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        edge_id += 1;
                        n
                    }
                };
                let mut properties = HashMap::new();
                properties.insert("relative_delay_sec".to_string(), serde_json::json!(mc.relative_delay_sec));
                properties.insert("relative_power_db".to_string(), serde_json::json!(mc.relative_power_db));
                edges.push(EMGraphEdge { edge_id, from_node: pn, to_node: sn, edge_type: EMEdgeType::ReflectsFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // STATED LINKS (2026-12-03); envelope correlation only NOMINATES and is judged
    {
        let by = |nodes: &Vec<EMGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<EMGraphNode>, edges: &mut Vec<EMGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: EMNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(EMGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(EMGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<EMGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: EMEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(EMGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let prop = |k: &str, v: serde_json::Value| -> HashMap<String, serde_json::Value> { [(k.to_string(), v)].into_iter().collect() };
        let l = &analysis.stated_links;
        for o in &l.obstructions {
            let Some(p) = by(&nodes, format!("/PropPath/{}", o.path_id)) else { continue };
            if o.obstacle.is_empty() { continue; }
            let on = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, EMNodeType::GeographicLocationNode, format!("Obstacle/{}", o.obstacle), format!("Obstacle {}", o.obstacle));
            link(&mut edges, &mut edge_id, p, on, EMEdgeType::ObstructedBy, HashMap::new());
        }
        for a in &l.pattern_of {
            let (Some(p), Some(e)) = (by(&nodes, format!("/Antenna/{}", a.pattern_id)), by(&nodes, format!("/Emitter/{}", a.emitter_id))) else { continue };
            link(&mut edges, &mut edge_id, p, e, EMEdgeType::AntennaPatternOf, HashMap::new());
        }
        for mp in &l.model_paths {
            let (Some(p), Some(m)) = (by(&nodes, format!("/PropPath/{}", mp.path_id)), analysis.propagation_models.iter().find(|m| m.model_id == mp.model_id)) else { continue };
            let mn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, EMNodeType::PropagationModelNode, format!("Model/{}", m.model_id), format!("Propagation model {:?} at {:.1} MHz", m.model_type, m.frequency_hz / 1e6));
            link(&mut edges, &mut edge_id, mn, p, EMEdgeType::PropagationModelOf, HashMap::new());
        }
        // TemporallyCorrelatedWith: per envelope, the envelope on the SAME time base and length with the strongest absolute Pearson correlation is nominated, then judged
        if run_judge {
            let pearson = |a: &[f32], b: &[f32]| -> Option<f64> {
                if a.len() != b.len() || a.len() < 3 { return None; }
                let n = a.len() as f64;
                let (ma, mb) = (a.iter().map(|x| *x as f64).sum::<f64>() / n, b.iter().map(|x| *x as f64).sum::<f64>() / n);
                let (sxy, sxx, syy) = a.iter().zip(b).fold((0.0f64, 0.0f64, 0.0f64), |acc, (x, y)| { let (dx, dy) = (*x as f64 - ma, *y as f64 - mb); (acc.0 + dx * dy, acc.1 + dx * dx, acc.2 + dy * dy) });
                (sxx > 0.0 && syy > 0.0).then(|| sxy / (sxx * syy).sqrt())
            };
            let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
            for a in &l.envelopes {
                let best = l.envelopes.iter()
                    .filter(|b| b.signal_id != a.signal_id && b.start_utc == a.start_utc && b.sample_interval_s == a.sample_interval_s)
                    .filter_map(|b| pearson(&a.values, &b.values).map(|r| (r, b.signal_id)))
                    .max_by(|x, y| x.0.abs().total_cmp(&y.0.abs()));
                let Some((r, other)) = best else { continue };
                if !asked.insert((a.signal_id.min(other), a.signal_id.max(other))) { continue; }
                let (Some(x), Some(y)) = (by(&nodes, format!("/Signal/{}", a.signal_id)), by(&nodes, format!("/Signal/{other}"))) else { continue };
                let describe = |id: u64| analysis.detected_signals.iter().find(|s| s.signal_id == id).map(|s| format!("{:.3} MHz, bandwidth {:.1} kHz, {:.1} dBm, modulation {}", s.center_freq_hz / 1e6, s.bandwidth_hz / 1e3, s.power_dbm, not_stated::shown(&s.modulation))).unwrap_or_default();
                let q = format!("Two radio signals on the same time base ({} samples every {} s). Signal A: {}. Signal B: {}. Their amplitude envelopes have Pearson correlation r = {:.4}. Are these two signals temporally correlated?", a.values.len(), a.sample_interval_s, describe(a.signal_id), describe(other), r);
                let ex = executor;
                let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                let record = judge::verdict_record("em:temporally_correlated", "strongest envelope correlation on the same time base", &q, yes);
                if yes {
                    let mut properties = prop("pearson_r", serde_json::json!(r));
                    properties.insert("judgement".to_string(), record);
                    link(&mut edges, &mut edge_id, x, y, EMEdgeType::TemporallyCorrelatedWith, properties);
                }
            }
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<EMGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<EMGraphNode>, edges: &mut Vec<EMGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: EMNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Electromagnetic/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(EMGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(EMGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<EMGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: EMEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(EMGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for d in analysis.stated_links.diffractions.iter().filter(|d| !d.edge.is_empty()) {
            let Some(p) = by(&nodes, format!("/PropPath/{}", d.path_id)) else { continue };
            let e = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, EMNodeType::GeographicLocationNode, format!("Edge/{}", d.edge), format!("Diffracting edge {}", d.edge));
            link(&mut edges, &mut edge_id, p, e, EMEdgeType::DiffractsAround, serde_json::json!("stated by the propagation model"));
        }
        // TDOALocalizes: a localization from at least three receivers locates its signal
        for t in analysis.tdoa_localizations.iter().filter(|t| t.sensor_ids.len() >= 3) {
            let Some(sig) = by(&nodes, format!("/Signal/{}", t.signal_id)) else { continue };
            let n = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, EMNodeType::TDOALocalizationNode, format!("TDOA/{}", t.localization_id), format!("TDOA localization {:?} CEP {} m from {} receivers", t.estimated_location, t.cep_m, t.sensor_ids.len()));
            link(&mut edges, &mut edge_id, n, sig, EMEdgeType::TDOALocalizes, serde_json::json!({ "method": t.method, "receivers": t.sensor_ids }));
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&EMGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("electromagnetic save_graph failed: file=assets/pipelines/modalities/electromagnetic/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(EMGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = EMGraph { graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("electromagnetic save_graph failed: file=assets/pipelines/modalities/electromagnetic/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("electromagnetic", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => EMModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => EMModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_em_graph(&mut final_graph).await {
        eprintln!("electromagnetic persist: graph built but ZSEI persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    EMModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: EMModalityAction) -> Result<EMModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: EMModalityOutput) -> EMModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = EMAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.detected_signals.as_ref().filter(|v| !v.is_empty()) { a.detected_signals.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.doa_estimate { a.doa_estimates.push(v.clone()); any = true; }
    if let Some(v) = &out.propagation_model { a.propagation_models.push(v.clone()); any = true; }
    if let Some(v) = &out.antenna_pattern { a.antenna_patterns.push(v.clone()); any = true; }
    if let Some(v) = &out.coverage_map { a.coverage_maps.push(v.clone()); any = true; }
    if let Some(v) = out.interference_events.as_ref().filter(|v| !v.is_empty()) { a.interference_events.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: EMModalityAction) -> Result<EMModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        EMModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(EMModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(EMModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        EMModalityAction::Analyze { data, detect_signals, classify_modulations, locate_emitters, model_propagation } => {
            let fail = |e: String| EMModalityOutput { success: false, error: Some(e), ..Default::default() };
            let not_run = if classify_modulations || locate_emitters || model_propagation { " | modulation, emitter location and propagation were asked for: not run by a file read" } else { "" };
            match &data {
                EMDataSource::IQFile { file_path, format, sample_rate_hz, center_freq_hz, threshold_db, .. } => {
                    let (iq, real, rate, note) = match read_iq(file_path, format, *sample_rate_hz) { Ok(v) => v, Err(e) => return Ok(fail(e)) };
                    let note = format!("{note}; centre {center_freq_hz} Hz{not_run}");
                    let analysis = match analyze_iq(&executor, &[iq], real, rate, *center_freq_hz, threshold_db.filter(|_| detect_signals), note).await { Ok(a) => a, Err(e) => return Ok(fail(e)) };
                    return Ok(EMModalityOutput { success: true, detected_signals: Some(analysis.detected_signals.clone()), analysis: Some(analysis), ..Default::default() });
                }
                EMDataSource::SpectrumFile { file_path, format: SpectrumFileFormat::CSV, threshold_db, .. } => {
                    let analysis = match analyze_spectrum_csv(&executor, file_path, threshold_db.filter(|_| detect_signals)) { Ok(a) => a, Err(e) => return Ok(fail(e)) };
                    return Ok(EMModalityOutput { success: true, detected_signals: Some(analysis.detected_signals.clone()), analysis: Some(analysis), ..Default::default() });
                }
                EMDataSource::SpectrumScan { file_path, .. } if file_path.to_lowercase().ends_with(".csv") => {
                    // a scan in CSV (rtl_power or frequency,power) is the same table; no threshold is stated for a scan, so no detection
                    let analysis = match analyze_spectrum_csv(&executor, file_path, None) { Ok(a) => a, Err(e) => return Ok(fail(e)) };
                    return Ok(EMModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
                }
                _ => {}
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            // 2026-12-16: an antenna pattern FILE is read (Measured_CSV, MSI Planet) and analysed by the same code as a supplied pattern; every other format still fails, saying so.
            if let EMDataSource::AntennaPattern { file_path, format, frequency_hz } = &data {
                let fmt = match format { AntennaDataFormat::Custom(s) => s.clone(), other => format!("{other:?}") };
                return Ok(match antenna::read_file(file_path, &fmt) {
                    Err(e) => EMModalityOutput { success: false, error: Some(e), ..Default::default() },
                    Ok(p) => {
                        let stated_freq = p.frequency_hz;
                        let mut notes = p.notes.clone();
                        if let Some(n) = &p.name { notes.insert(0, format!("antenna named in the file: {n}")); }
                        let freq = stated_freq.unwrap_or(*frequency_hz);
                        if stated_freq.is_none() { notes.push("the file states no frequency: the caller's frequency is used".to_string()); }
                        let data = AntennaPatternData { antenna_type: AntennaType::Unknown, gain_dbi: p.gain_dbi.unwrap_or(0.0), beamwidth_deg: p.beamwidth_e_deg.unwrap_or(0.0), element_count: 1, e_plane_data: p.e_plane, h_plane_data: p.h_plane };
                        match Box::pin(execute_action(EMModalityAction::AnalyzeAntennaPattern { pattern_data: data, frequency_hz: freq })).await {
                            Ok(mut out) => { out.notes.extend(notes); out }
                            Err(e) => EMModalityOutput { success: false, error: Some(e), ..Default::default() },
                        }
                    }
                });
            }
            let source_description = match &data {
                EMDataSource::IQFile { file_path, center_freq_hz, sample_rate_hz, .. } =>
                    format!("IQ: {} fc={:.1}MHz sr={:.1}MSPS", file_path, center_freq_hz / 1e6, sample_rate_hz / 1e6),
                EMDataSource::SpectrumFile { file_path, freq_start_hz, freq_end_hz, .. } =>
                    format!("Spectrum: {} {:.0}–{:.0}MHz", file_path, freq_start_hz / 1e6, freq_end_hz / 1e6),
                EMDataSource::SpectrumScan { file_path, scan_start_hz, scan_stop_hz, .. } =>
                    format!("Scan: {} {:.0}–{:.0}MHz", file_path, scan_start_hz / 1e6, scan_stop_hz / 1e6),
                EMDataSource::LiveSDR { endpoint, center_freq_hz, .. } =>
                    format!("LiveSDR: {} fc={:.1}MHz", endpoint, center_freq_hz / 1e6),
                EMDataSource::TDOAMeasurements { sensor_files, .. } =>
                    format!("TDOA: {} sensors", sensor_files.len()),
                EMDataSource::AntennaPattern { file_path, frequency_hz, .. } =>
                    format!("Antenna: {} {:.0}MHz", file_path, frequency_hz / 1e6),
                EMDataSource::ArrayCapture { element_files, center_freq_hz, .. } =>
                    format!("Array: {} elements fc={:.1}MHz", element_files.len(), center_freq_hz / 1e6),
            };
            return Ok(EMModalityOutput { success: false, error: Some(format!("{} — received: {}", "electromagnetic analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a electromagnetic analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        EMModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        EMModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        EMModalityAction::UpdateGraph { graph_id, new_captures, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();
            for cap in &new_captures {
                graph.nodes.push(EMGraphNode {
                    node_id: next_nid, node_type: EMNodeType::SpectrumSnapshotNode,
                    content: format!("Updated capture: {:.1}MHz bw={:.1}MHz peak={:.1}dB", cap.center_freq_hz / 1e6, cap.bandwidth_hz / 1e6, cap.peak_power_db),
                    freq_hz: Some(cap.center_freq_hz), bandwidth_hz: Some(cap.bandwidth_hz),
                    power_dbm: Some(cap.peak_power_db), timestamp_utc: Some(cap.timestamp_utc),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["spectrum".into(), "updated".into()], hotness_score: 0.0, ..Default::default()
                });
                graph.edges.push(EMGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: EMEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                next_eid += 1; next_nid += 1;
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} new captures → {} new nodes", new_captures.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(EMModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        // 2026-12-03 CORRECTNESS: the "periodogram" here was the power of each TIME sample, and the sample index was reported as a frequency. Now a real Hann-windowed FFT
        // periodogram of the whole block (zero-padded to a power of two), bins ordered from −rate/2 to +rate/2. Noise floor = MEDIAN bin power (the old minimum of a spectrum
        // is arbitrarily low); a signal is a run of bins above floor + the caller's threshold. Levels are relative dB (uncalibrated).
        EMModalityAction::DetectSignals { iq_data, sample_rate_hz, center_freq_hz, detector_type, threshold_db } => {
            if iq_data.len() < 8 || !(sample_rate_hz > 0.0) { return Ok(EMModalityOutput { success: false, error: Some("signal detection needs at least 8 IQ samples and a positive sample rate".into()), ..Default::default() }); }
            let psd = periodogram_db(&iq_data);
            let n = psd.len();
            let bin_hz = sample_rate_hz / n as f64;
            let freq = |k: usize| center_freq_hz - sample_rate_hz / 2.0 + k as f64 * bin_hz;
            let (noise_floor, runs) = runs_above_median(&psd, threshold_db);
            let block = emfeatures::Block::new(&iq_data);
            let signals: Vec<DetectedSignal> = runs.into_iter().map(|(start, end)| {
                let peak = (start..end).max_by(|&a, &b| psd[a].total_cmp(&psd[b])).unwrap_or(start);
                let bandwidth = (end - start) as f64 * bin_hz;
                let measured = emfeatures::measure(&block, sample_rate_hz, &psd, start, end);
                DetectedSignal {
                    signal_id: executor.generate_id(),
                    center_freq_hz: (freq(start) + freq(end - 1)) / 2.0, bandwidth_hz: bandwidth,
                    power_dbm: psd[peak], snr_db: psd[peak] - noise_floor,
                    burst_type: BurstType::Continuous, modulation: ModulationType::Unknown,
                    occupied_bandwidth_hz: bandwidth, peak_freq_hz: freq(peak),
                    timestamp_utc: 0.0,
                    duration_sec: measured.duration_sec.map(|d| d as f32),
                    features: SignalFeatures { spectral_flatness: measured.spectral_flatness, am_index: measured.am_index, fm_deviation_hz: measured.fm_deviation_hz, ..Default::default() },
                    ..Default::default()
                }
            }).collect();
            let basis = serde_json::json!({ "method": "Hann-windowed FFT periodogram of the whole block", "fft_size": n, "bin_hz": bin_hz, "noise_floor_db": noise_floor, "noise_floor_rule": "median bin power",
                "threshold_db_above_floor": threshold_db, "levels": "relative dB, uncalibrated (the field name says dBm)", "burst_type": "not measured (a single block)", "detector_requested": format!("{detector_type:?}") });
            Ok(EMModalityOutput { success: true, detected_signals: Some(signals), query_result: Some(basis), ..Default::default() })
        }

        EMModalityAction::AnalyzeSigMF { meta_path, threshold_db } => {
            let fail = |e: String| EMModalityOutput { success: false, error: Some(e), ..Default::default() };
            let meta = match std::fs::read_to_string(&meta_path).map_err(|e| format!("cannot read {meta_path}: {e}")).and_then(|t| sigmf::parse_meta(&t)) { Ok(m) => m, Err(e) => return Ok(fail(e)) };
            let Some(stem) = meta_path.strip_suffix(".sigmf-meta") else { return Ok(fail("the metadata file must end in .sigmf-meta".into())) };
            let data_path = format!("{stem}.sigmf-data");
            let all = match std::fs::read(&data_path).map_err(|e| format!("cannot read {data_path}: {e}")).and_then(|b| sigmf::samples(&meta.datatype, &b)) { Ok(s) => s, Err(e) => return Ok(fail(e)) };
            if all.len() % meta.channels != 0 { return Ok(fail(format!("{data_path}: {} samples do not divide into {} channels", all.len(), meta.channels))); }
            let real = sigmf::is_real(&meta.datatype);
            let channels: Vec<Vec<(f32, f32)>> = (0..meta.channels).map(|c| all.iter().skip(c).step_by(meta.channels).copied().collect()).collect();
            // no stated centre frequency = frequencies are offsets from 0 (baseband), and the description says so
            let note = format!("SigMF {meta_path}: {} {} samples per channel × {} channel(s) at {} Hz, centre {}", all.len() / meta.channels, meta.datatype, meta.channels, meta.sample_rate_hz,
                meta.center_freq_hz.map(|f| format!("{f} Hz")).unwrap_or_else(|| "not stated (frequencies are offsets from 0)".to_string()));
            let analysis = match analyze_iq(&executor, &channels, real, meta.sample_rate_hz, meta.center_freq_hz.unwrap_or(0.0), Some(threshold_db), note).await { Ok(a) => a, Err(e) => return Ok(fail(e)) };
            Ok(EMModalityOutput { success: true, detected_signals: Some(analysis.detected_signals.clone()), analysis: Some(analysis), ..Default::default() })
        }

        EMModalityAction::EstimateDoA { signal_id, array_data, element_positions_m, freq_hz, method } => {
            let mut notes = Vec::new();
            let positions = if element_positions_m.is_empty() && freq_hz > 0.0 {
                notes.push("element positions not stated: a half-wavelength line array is assumed".to_string());
                (0..array_data.len()).map(|i| [(i as f64 * 299_792_458.0 / freq_hz / 2.0) as f32, 0.0, 0.0]).collect()
            } else {
                element_positions_m
            };
            if !matches!(method, DoAMethod::Bartlett) { notes.push(format!("{method:?} is not built: the estimate is Bartlett beamforming")); }
            Ok(match bartlett_azimuth(&array_data, &positions, freq_hz) {
                Ok(azimuth_deg) => EMModalityOutput {
                    success: true,
                    doa_estimate: Some(DoAEstimate {
                        estimate_id: executor.generate_id(), signal_id,
                        azimuth_deg, elevation_deg: None, azimuth_uncertainty_deg: None,
                        method: DoAMethod::Bartlett, timestamp_utc: 0.0,
                    }),
                    notes,
                    ..Default::default()
                },
                Err(e) => EMModalityOutput { success: false, error: Some(e), ..Default::default() },
            })
        }

        EMModalityAction::ModelPropagation { transmitter, mut environment, frequency_hz, max_range_m, model, receiver_height_m, judge: judge_environment } => {
            // call-site row 136: an environment described in words is picked among the declared ones and voted on; no pick leaves it as the caller wrote it (and a model that needs one says so)
            let mut environment_note: Option<String> = None;
            if judge_environment {
                if let PropagationEnvironment::Custom(words) = &environment {
                    let evidence = format!("a radio propagation environment described as {words:?}; transmitter antenna height {} m; frequency {:.1} MHz", transmitter.antenna_height_m, frequency_hz / 1e6);
                    let ex = &executor;
                    if let Some(name) = judge::pick_declared("em:propagation_environment", &evidence, &["OpenArea", "SuburbanMacro", "UrbanMicro", "UrbanMacro", "DenseUrban", "Indoor", "Tunnel", "Maritime", "Aeronautical"], |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await {
                        if let Ok(picked) = serde_json::from_value::<PropagationEnvironment>(serde_json::json!(name)) {
                            environment_note = Some(format!("environment {words:?} judged to be {name}"));
                            environment = picked;
                        }
                    }
                }
            }
            let ranges = (1..=100).map(|i| max_range_m / 100.0 * i as f32);
            let mut tl_vs_range: Vec<(f32, f32)> = Vec::new();
            let mut why = String::new();
            let mut notes = std::collections::BTreeSet::new();
            notes.extend(environment_note);
            for d in ranges {
                match path_loss_in(&model, Some(&environment), d, frequency_hz, transmitter.antenna_height_m, receiver_height_m) {
                    Ok((l, n)) => { tl_vs_range.push((d, l)); notes.extend(n); }
                    Err(e) => why = e,
                }
            }
            if tl_vs_range.is_empty() {
                return Ok(EMModalityOutput { success: false, error: Some(why), ..Default::default() });
            }
            let breakpoint_m = match (&model, receiver_height_m) {
                (PropagationModel::Two_Ray, Some(hr)) => Some(4.0 * transmitter.antenna_height_m * hr * (frequency_hz as f32 / 299_792_458.0)),
                _ => None,
            };
            Ok(EMModalityOutput {
                success: true,
                notes: notes.into_iter().collect(),
                propagation_model: Some(PropagationModelResult {
                    model_id: executor.generate_id(),
                    model_type: model,
                    frequency_hz,
                    environment,
                    path_loss_vs_range_db: tl_vs_range, // only ranges inside the model's validity
                    breakpoint_m,
                }),
                ..Default::default()
            })
        }

        EMModalityAction::AnalyzeAntennaPattern { pattern_data, frequency_hz } => {
            // 2026-12-06 (register: a dropped value behind a false basis). The synthesis was said to be made "from the declared gain
            // and beamwidth" and used the gain alone: `n_exp` — the exponent a cosine^n pattern needs to have the declared 3 dB
            // beamwidth — was computed and never read, so every synthesised pattern was a plain cosine with a 90° beamwidth
            // whatever was declared. Now the exponent is the declared beamwidth's own (a beamwidth of 180° or more has no cosine^n
            // pattern: the plain cosine is used and said), the pattern is gain_dbi + 20·n·log10|cos θ| with no sample below the
            // declared gain minus 40 dB, and the two ratios a cosine^n pattern does not have (sidelobe level, front-to-back) are
            // absent for it rather than read off that floor. The beamwidth of a plane is the width of the run of samples within
            // 3 dB of the peak that holds the peak, between the interpolated crossings on each side, read around the circle when
            // the samples cover it — it was the span from the first to the last sample within 3 dB, which for a main lobe at 0° is
            // the whole circle.
            fn forward(a: f32, b: f32) -> f32 {
                // the angle from `a` to `b` in the rising direction, in [0, 360)
                (b - a).rem_euclid(360.0)
            }
            /// The 3 dB beamwidth of a plane of (angle in degrees, gain in dB) samples taken in rising order of angle: the width of
            /// the run of samples within 3 dB of the peak that holds the peak, between the crossings interpolated between the last
            /// sample inside the run and the first beyond it on each side. The samples are read around the circle when they cover it,
            /// else along the sector they cover. A beam that runs off the covered sector, or that is the whole circle, has no
            /// measurable width, and the reason is returned in its place.
            fn beamwidth_of(plane: &[(f32, f32)]) -> Result<f32, &'static str> {
                let n = plane.len();
                if n < 3 {
                    return Err("fewer than 3 samples");
                }
                if plane.iter().any(|(_, g)| g.is_nan()) {
                    return Err("a sample carries no gain value");
                }
                let peak = plane.iter().map(|(_, g)| *g).fold(f32::NEG_INFINITY, f32::max);
                let threshold = peak - 3.0;
                let Some(p) = plane.iter().position(|(_, g)| *g == peak) else {
                    return Err("no sample holds the peak");
                };
                let angles: Vec<f32> = plane.iter().map(|(a, _)| a.rem_euclid(360.0)).collect();
                // the spacing of the samples: the middle one of the rising steps between neighbours
                let mut steps: Vec<f32> = (0..n - 1).map(|i| forward(angles[i], angles[i + 1])).collect();
                steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let step = steps[(n - 1) / 2].max(1e-3);
                // the samples cover the circle when the step from the last round to the first is an ordinary spacing
                let circular = forward(angles[n - 1], angles[0]) <= 1.5 * step;
                // the 3 dB crossing between two neighbouring samples `i` and `j`, on the way from i to j
                let crossing = |i: usize, j: usize| -> f32 {
                    let frac = ((threshold - plane[i].1) / (plane[j].1 - plane[i].1)).clamp(0.0, 1.0);
                    (angles[i] + frac * forward(angles[i], angles[j])).rem_euclid(360.0)
                };
                // to the rising side of the peak: the last sample within 3 dB, then the first beyond it
                let mut r = p;
                let right = loop {
                    let nx = if r + 1 < n {
                        r + 1
                    } else if circular {
                        0
                    } else {
                        return Err("the beam runs off the end of the covered sector");
                    };
                    if plane[nx].1 < threshold {
                        break crossing(r, nx);
                    }
                    if nx == p {
                        return Err("no sample is more than 3 dB below the peak: the beam is the whole circle");
                    }
                    r = nx;
                };
                // to the falling side of the peak: likewise
                let mut l = p;
                let left = loop {
                    let px = if l > 0 {
                        l - 1
                    } else if circular {
                        n - 1
                    } else {
                        return Err("the beam runs off the start of the covered sector");
                    };
                    if plane[px].1 < threshold {
                        break crossing(px, l);
                    }
                    if px == p {
                        return Err("no sample is more than 3 dB below the peak: the beam is the whole circle");
                    }
                    l = px;
                };
                Ok(forward(left, right))
            }

            let n_e = pattern_data.e_plane_data.len();
            let n_h = pattern_data.h_plane_data.len();

            // no E-plane samples: the pattern is synthesised. The exponent of the cosine^n pattern with the declared 3 dB
            // beamwidth is the one for which cos^n(bw/2) = 10^(-3/20).
            let half_beamwidth = pattern_data.beamwidth_deg * std::f32::consts::PI / 180.0 / 2.0;
            let n_exp: Option<f32> = (half_beamwidth > 0.0 && half_beamwidth < std::f32::consts::FRAC_PI_2)
                .then(|| (-0.15 * std::f32::consts::LN_10) / half_beamwidth.cos().ln());
            let synthesised = n_e == 0;
            let e_plane: Vec<(f32, f32)> = if n_e > 0 {
                pattern_data.e_plane_data.clone()
            } else {
                (0..=360u32)
                    .map(|deg_u| {
                        let theta_rad = deg_u as f32 * std::f32::consts::PI / 180.0;
                        let gain = pattern_data.gain_dbi
                            + 20.0 * n_exp.unwrap_or(1.0) * theta_rad.cos().abs().max(1e-6).log10();
                        (deg_u as f32, gain.max(pattern_data.gain_dbi - 40.0))
                    })
                    .collect()
            };

            // no H-plane data = no H plane (was a copy of the E plane, "assume symmetric")
            let h_plane: Vec<(f32, f32)> = if n_h > 0 { pattern_data.h_plane_data.clone() } else { Vec::new() };

            // Derived metrics from a MEASURED E plane
            let max_gain = e_plane.iter().map(|(_, g)| *g).fold(f32::NEG_INFINITY, f32::max);
            // front-to-back: samples within 5 deg of 0 and within 10 deg of 180; absent when either is missing
            let front_to_back = {
                let front = e_plane.iter().find(|(a, _)| *a < 5.0 || *a > 355.0).map(|(_, g)| *g);
                let back = e_plane.iter().find(|(a, _)| (a - 180.0).abs() < 10.0).map(|(_, g)| *g);
                front.zip(back).map(|(f, b)| (f - b).abs())
            };
            // the 30–150 deg sidelobe window (a stated convention of this measure), absent when no sample falls in it
            let sidelobe = e_plane
                .iter()
                .filter(|(a, _)| *a > 30.0 && *a < 150.0)
                .map(|(_, g)| *g)
                .reduce(f32::max)
                .map(|s| max_gain - s);
            // a cosine^n pattern has no sidelobe and no finite front-to-back ratio: the two are absent for it
            let (sidelobe, front_to_back) = if synthesised { (None, None) } else { (sidelobe, front_to_back) };
            let pattern_basis = if synthesised {
                match n_exp {
                    Some(n) => format!(
                        "SYNTHESISED: a cosine^{n:.3} pattern from the declared gain and 3 dB beamwidth (not a measurement); no sample below the declared gain minus 40 dB; a synthesised pattern has no sidelobe level or front-to-back ratio"
                    ),
                    None => format!(
                        "SYNTHESISED: a plain cosine pattern from the declared gain (not a measurement) — a declared beamwidth of {} deg has no cosine^n pattern, so the declared beamwidth is not used; no sample below the declared gain minus 40 dB",
                        pattern_data.beamwidth_deg
                    ),
                }
            } else {
                "measured E-plane samples".to_string()
            };

            // E-plane and H-plane beamwidth (3 dB points); where a plane's cannot be measured the E plane keeps the caller's
            // declared beamwidth and the reason is returned with it, and the H plane states none.
            let kind = if synthesised { "synthesised " } else { "" };
            let (bw_e, bw_e_source) = match beamwidth_of(&e_plane) {
                Ok(w) => (w, format!("measured between the 3 dB crossings of the {kind}E-plane samples")),
                Err(r) => (
                    pattern_data.beamwidth_deg,
                    format!("the declared beamwidth (not measurable from the {kind}E-plane samples: {r})"),
                ),
            };
            let (bw_h, bw_h_source) = match beamwidth_of(&h_plane) {
                Ok(w) => (Some(w), format!("measured between the 3 dB crossings of the H-plane samples")),
                Err(r) => (None, format!("not measurable from the H-plane samples: {r}")),
            };

            Ok(EMModalityOutput {
                success: true,
                antenna_pattern: Some(AntennaPattern {
                    pattern_id: executor.generate_id(),
                    antenna_type: pattern_data.antenna_type,
                    frequency_hz,
                    gain_dbi: max_gain.max(pattern_data.gain_dbi),
                    beamwidth_e_deg: bw_e,
                    beamwidth_h_deg: bw_h,
                    pattern_basis: pattern_basis.to_string(),
                    sidelobe_level_db: sidelobe,
                    front_to_back_db: front_to_back,
                    polarization: None,
                    gain_pattern_e_plane: e_plane,
                    gain_pattern_h_plane: h_plane,
                    is_steerable: pattern_data.element_count > 1,
                    steering_angle: None,
                }),
                query_result: Some(serde_json::json!({
                    "e_plane": if synthesised { "synthesised".to_string() } else { format!("measured, {n_e} samples") },
                    "h_plane": if n_h > 0 { format!("measured, {n_h} samples") } else { "absent: no H-plane samples supplied".to_string() },
                    "cosine_exponent": n_exp,
                    "declared_beamwidth_deg": pattern_data.beamwidth_deg,
                    "beamwidth_e_deg": bw_e,
                    "beamwidth_e_source": bw_e_source,
                    "beamwidth_h_deg": bw_h,
                    "beamwidth_h_source": bw_h_source,
                    "sidelobe_level_db": sidelobe,
                    "front_to_back_db": front_to_back,
                    "absent_because_synthesised": if synthesised { vec!["sidelobe_level_db", "front_to_back_db"] } else { vec![] },
                })),
                ..Default::default()
            })
        }

        EMModalityAction::DetectInterference { graph_id, target_signal_id, threshold_db } => {
            let graph = executor.load_graph(graph_id)?;

            // Find the target signal node
            let target_node = graph.nodes.iter().find(|n| n.node_id == target_signal_id && matches!(n.node_type, EMNodeType::DetectedSignalNode));
            if target_node.and_then(|n| n.freq_hz.zip(n.bandwidth_hz).zip(n.power_dbm)).is_none() {
                return Ok(EMModalityOutput { success: false, error: Some(format!("signal {target_signal_id} is not a detected signal with a stated frequency, bandwidth and power")), ..Default::default() });
            }

            let target_freq = target_node.and_then(|n| n.freq_hz).unwrap_or(0.0);
            let target_bw = target_node.and_then(|n| n.bandwidth_hz).unwrap_or(0.0);
            let target_power = target_node.and_then(|n| n.power_dbm).unwrap_or(f32::NAN); // checked above

            // Find candidate interferers: signals near the target frequency
            let mut interference_events: Vec<InterferenceEvent> = graph.nodes.iter()
                .filter(|n| {
                    n.node_id != target_signal_id
                        && matches!(n.node_type, EMNodeType::DetectedSignalNode)
                        && n.freq_hz.map(|f| (f - target_freq).abs() < target_bw * 2.0).unwrap_or(false)
                })
                .filter_map(|interferer| {
                    let if_power = interferer.power_dbm?;
                    let if_freq = interferer.freq_hz?;
                    let if_bw = interferer.bandwidth_hz.unwrap_or(0.0);

                    // Frequency overlap
                    let target_lo = target_freq - target_bw / 2.0;
                    let target_hi = target_freq + target_bw / 2.0;
                    let if_lo = if_freq - if_bw / 2.0;
                    let if_hi = if_freq + if_bw / 2.0;
                    let overlap_hz = (target_hi.min(if_hi) - target_lo.max(if_lo)).max(0.0);

                    if overlap_hz <= 0.0 && (if_freq - target_freq).abs() > target_bw { return None; }

                    let sir_db = target_power - if_power;
                    if sir_db > threshold_db { return None; } // not significant

                    let interference_type = if overlap_hz > 0.0 {
                        InterferenceType::Co_Channel
                    } else if (if_freq - target_freq).abs() < target_bw * 1.5 {
                        InterferenceType::Adjacent_Channel
                    } else {
                        InterferenceType::Intermodulation
                    };

                    let impact = if sir_db < -20.0 { InterferenceImpact::LossOfSignal }
                        else if sir_db < -10.0 { InterferenceImpact::Severe }
                        else if sir_db < 0.0 { InterferenceImpact::Moderate }
                        else if sir_db < 10.0 { InterferenceImpact::Marginal }
                        else { InterferenceImpact::None };

                    Some(InterferenceEvent {
                        event_id: executor.generate_id(),
                        victim_signal_id: target_signal_id,
                        interferer_signal_id: Some(interferer.node_id),
                        interference_type,
                        sir_db,
                        frequency_overlap_hz: overlap_hz,
                        duration_sec: None,
                        timestamp_utc: interferer.timestamp_utc.unwrap_or(0.0),
                        impact,
                    })
                })
                .collect();

            Ok(EMModalityOutput {
                success: true,
                interference_events: Some(interference_events),
                ..Default::default()
            })
        }

        EMModalityAction::ComputeCoverage { transmitter, area_extent, resolution_m, frequency_hz, model, receiver_height_m, threshold_dbm } => {
            // Compute path loss grid over geographic extent
            let lat_span = area_extent.max_lat - area_extent.min_lat;
            let lon_span = area_extent.max_lon - area_extent.min_lon;
            let lat_m = lat_span * 111000.0;
            let lon_m = lon_span * 111000.0 * (((area_extent.min_lat + area_extent.max_lat) / 2.0) * std::f64::consts::PI / 180.0).cos();
            let rows = (lat_m / resolution_m as f64).ceil() as usize;
            let cols = (lon_m / resolution_m as f64).ceil() as usize;
            let rows = rows.clamp(1, 500);
            let cols = cols.clamp(1, 500);

            let tx_lat = transmitter.location[0];
            let tx_lon = transmitter.location[1];
            let eirp_dbm = transmitter.power_dbm + transmitter.antenna_gain_dbi;
            let mut why = String::new();
            let mut notes = std::collections::BTreeSet::new();
            let mut path_loss_grid: Vec<Vec<Option<f32>>> = Vec::with_capacity(rows);
            let mut covered_cells = 0u32;

            for row in 0..rows {
                let mut row_data = Vec::with_capacity(cols);
                for col in 0..cols {
                    let lat = area_extent.max_lat - (row as f64 / rows as f64) * lat_span;
                    let lon = area_extent.min_lon + (col as f64 / cols as f64) * lon_span;

                    // Distance to transmitter
                    let dlat_m = (lat - tx_lat) * 111000.0;
                    let dlon_m = (lon - tx_lon) * 111000.0 * (tx_lat * std::f64::consts::PI / 180.0).cos();
                    let dist_m = (dlat_m * dlat_m + dlon_m * dlon_m).sqrt() as f32;

                    let loss = path_loss_noted(&model, dist_m.max(1.0), frequency_hz, transmitter.antenna_height_m, receiver_height_m).map_err(|e| why = e).ok().map(|(l, n)| { notes.extend(n); l });
                    if loss.zip(threshold_dbm).is_some_and(|(l, t)| eirp_dbm - l > t) { covered_cells += 1; }
                    row_data.push(loss);
                }
                path_loss_grid.push(row_data);
            }

            if path_loss_grid.iter().flatten().all(|c| c.is_none()) {
                return Ok(EMModalityOutput { success: false, error: Some(why), ..Default::default() });
            }
            let covered_area_km2 = threshold_dbm.map(|_| covered_cells as f32 * (resolution_m / 1000.0).powi(2));

            Ok(EMModalityOutput {
                success: true,
                notes: notes.into_iter().collect(),
                coverage_map: Some(CoverageMap {
                    map_id: executor.generate_id(),
                    transmitter_id: transmitter.transmitter_id,
                    frequency_hz,
                    area_extent,
                    resolution_m,
                    path_loss_grid_db: path_loss_grid,
                    covered_area_km2,
                    threshold_db: threshold_dbm,
                    model: format!("{:?}", model),
                }),
                ..Default::default()
            })
        }

        EMModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                EMGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming_edges": incoming, "outgoing_edges": outgoing })
                }
                EMGraphQuery::SignalsByModulation { modulation } => {
                    let signals: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::DetectedSignalNode))
                        .filter(|n| n.modulation.as_deref().map(|m| m.to_lowercase().contains(&modulation.to_lowercase())).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "signals": signals, "count": signals.len() })
                }
                EMGraphQuery::EmittersByClass { emitter_class } => {
                    let emitters: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::SignalEmitterNode))
                        .filter(|n| n.emitter_class.as_deref().map(|c| c.to_lowercase().contains(&emitter_class.to_lowercase())).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "emitters": emitters, "count": emitters.len() })
                }
                EMGraphQuery::InterferenceEvents => {
                    let events: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::InterferenceEventNode | EMNodeType::InterferenceSourceNode))
                        .collect();
                    serde_json::json!({ "interference_events": events, "count": events.len() })
                }
                EMGraphQuery::OccupiedBands { freq_start_hz, freq_end_hz } => {
                    let bands: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::FrequencyBandNode))
                        .filter(|n| n.freq_hz.map(|f| f >= freq_start_hz && f <= freq_end_hz).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "occupied_bands": bands, "count": bands.len() })
                }
                EMGraphQuery::PropagationPaths => {
                    let paths: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::PropagationPathNode))
                        .collect();
                    serde_json::json!({ "propagation_paths": paths, "count": paths.len() })
                }
                EMGraphQuery::AntennaPatterns => {
                    let patterns: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, EMNodeType::AntennaPatternNode))
                        .collect();
                    serde_json::json!({ "antenna_patterns": patterns, "count": patterns.len() })
                }
                EMGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                            && matches!(e.edge_type,
                                EMEdgeType::PlottedOnGeoMap |
                                EMEdgeType::PropagationThrough3D |
                                EMEdgeType::LinkQualityToControl |
                                EMEdgeType::PhysicalLayerOf |
                                EMEdgeType::InterferesWithRadar
                            ))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links, "count": links.len() })
                }
                EMGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                EMGraphQuery::AllNodes => {
                    serde_json::json!({ "nodes": graph.nodes, "count": graph.nodes.len() })
                }
                EMGraphQuery::AllEdges => {
                    serde_json::json!({ "edges": graph.edges, "count": graph.edges.len() })
                }
            };
            Ok(EMModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        EMModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(EMModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        EMModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();

            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                EMSemanticHook::OnGraphCreated | EMSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(EMGraphEdge {
                                edge_id: next_eid,
                                from_node: from,
                                to_node: to,
                                edge_type: etype,
                                weight: 1.0,
                                provenance: EdgeProvenance::DerivedFromHook,
                                version: 1,
                                properties: {
                                    let mut p = HashMap::new();
                                    p.insert("reason".into(), serde_json::json!(reason));
                                    p
                                },
                                ..Default::default()
                            });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                EMSemanticHook::OnEdgeCompletion => {
                    // Verify all edge endpoints exist; remove dangling edges
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                    // Update hotness scores based on degree
                    let mut deg: HashMap<u64, u32> = HashMap::new();
                    for e in &graph.edges {
                        *deg.entry(e.from_node).or_insert(0) += 1;
                        *deg.entry(e.to_node).or_insert(0) += 1;
                    }
                    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
                    for n in &mut graph.nodes {
                        if let Some(&d) = deg.get(&n.node_id) {
                            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.1) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
                        }
                    }
                }
                EMSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(EMModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    // Register cross-modal link in ZSEI global index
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
            Ok(EMModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        EMModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The survey formats (GeoJSON, KML, emitter tables, SigMF, HDF5, Wigle, GNSS …) need positions and
            // samples the stored graph does not hold: they still fail below, by name.
            if matches!(format, EMExportFormat::GraphML | EMExportFormat::Cytoscape_JSON | EMExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { EMExportFormat::GraphML => graph_export::View::GraphML, EMExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("electromagnetic", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => EMModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => EMModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(EMModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no positions or samples for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let graph = executor.load_graph(graph_id)?;
            let ext = match &format {
                EMExportFormat::GeoJSON  => "geojson",
                EMExportFormat::KML      => "kml",
                EMExportFormat::CSV      => "csv",
                EMExportFormat::SigMF    => "sigmf-meta",
                EMExportFormat::HDF5     => "h5",
                EMExportFormat::WigleCSV => "csv",
                EMExportFormat::GNSS_XML => "xml",
                EMExportFormat::Custom(s) => "dat",
                EMExportFormat::GraphML => "graphml", EMExportFormat::Cytoscape_JSON => "json", EMExportFormat::TSV_Network => "tsv",
            };
            let export_path = format!("/tmp/em_export_{}_{:?}.{}", graph_id, format, ext);

            // NOT IMPLEMENTED: no file is written; success is false (the path below is never created).
            // Target formats (future): GeoJSON/KML/CSV/SigMF/HDF5.
            // GeoJSON: emitter nodes with location → FeatureCollection
            // KML: coverage maps + emitter placemarks
            // CSV: signal table with freq/power/modulation/protocol columns
            // SigMF: signal metadata annotation file
            // HDF5: PSD arrays, coverage grids, raw processed data

            let _ = &export_path;
            Ok(EMModalityOutput { success: false, graph_id: Some(graph_id), error: Some("ExportProduct is not implemented: no file was written".to_string()), ..Default::default() })
        }

        EMModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("electromagnetic", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(EMModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(EMModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        EMModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();

            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success

            for op in operations {
                match op {
                    EMOperation::ReClassifySignals => {
                        // Pull all DetectedSignalNode nodes, re-run LLM classification
                        // 2026-11-26: only signals with EVERY measurement present go to the classifier; missing values were filled with invented
                        // numbers (0 Hz, -100 dBm, 0 dB SNR, t=0). Skipped signals are counted and reported, never classified on made-up inputs.
                        let all_sig: Vec<&EMGraphNode> = graph.nodes.iter().filter(|n| matches!(n.node_type, EMNodeType::DetectedSignalNode)).collect();
                        let signal_nodes: Vec<DetectedSignal> = all_sig.iter()
                            .filter_map(|n| Some(DetectedSignal {
                                signal_id: n.node_id,
                                center_freq_hz: n.freq_hz?,
                                bandwidth_hz: n.bandwidth_hz?,
                                power_dbm: n.power_dbm?,
                                snr_db: n.snr_db?,
                                timestamp_utc: n.timestamp_utc?,
                                ..Default::default()
                            }))
                            .collect();
                        if signal_nodes.len() < all_sig.len() {
                            not_done.push(format!("ReClassifySignals: {} of {} signals skipped — a measurement (frequency, bandwidth, power, SNR or time) is missing; no value is invented", all_sig.len() - signal_nodes.len(), all_sig.len()));
                        }

                        let classifications = executor.classify_signals_llm(&signal_nodes).await;
                        for (sig_id, modulation, protocol) in classifications {
                            if let Some(node) = graph.nodes.iter_mut().find(|n| n.node_id == sig_id) {
                                node.modulation = Some(modulation.clone());
                                node.protocol = if protocol.is_empty() { None } else { Some(protocol) };
                                node.version += 1;
                                node.version_notes.push(VersionNote {
                                    version: node.version,
                                    note: format!("Re-classified: {}", modulation),
                                    step_index: None,
                                    timestamp: now.clone(),
                                    change_type: ChangeType::EnrichedBySemantic,
                                });
                            }
                        }
                    }

                    EMOperation::ReLocalizeEmitters => {
                        // 2026-11-26: despite its name this does NOT localize (no TDOA / AoA solver exists here): it re-runs the model's emitter
                        // CLASSIFICATION only. Reported so the caller does not read it as a localization.
                        not_done.push("ReLocalizeEmitters: localization is not performed (no TDOA / AoA solver); only the emitter class was re-assigned by the model".to_string());
                        // Pull emitter nodes and re-run LLM emitter classification
                        let emitter_nodes: Vec<SignalEmitter> = graph.nodes.iter()
                            .filter(|n| matches!(n.node_type, EMNodeType::SignalEmitterNode))
                            // 2026-12-16: the judge must SEE the evidence. This record was only an id and a location; it now carries what the node stores (position, power, times)
                            // and the signals its TransmitsTo edges reach; mobility is now a stored node field.
                            .map(|n| SignalEmitter {
                                emitter_id: n.node_id,
                                location: n.location,
                                transmit_power_dbm: n.power_dbm,
                                first_seen_utc: n.timestamp_utc,
                                last_seen_utc: n.timestamp_utc,
                                signal_ids: graph.edges.iter().filter(|e| e.from_node == n.node_id && matches!(e.edge_type, EMEdgeType::TransmitsTo)).map(|e| e.to_node).collect(),
                                // the stored field, read as the declared type (absent = Unknown)
                                mobility: n.mobility.as_deref().and_then(|m| serde_json::from_value::<EmitterMobility>(serde_json::json!(m)).ok()).unwrap_or(EmitterMobility::Unknown),
                                ..Default::default()
                            })
                            .collect();

                        let classifications = executor.classify_emitters_llm(&emitter_nodes).await;
                        for (em_id, em_class) in classifications {
                            if let Some(node) = graph.nodes.iter_mut().find(|n| n.node_id == em_id) {
                                node.emitter_class = Some(em_class.clone());
                                node.version += 1;
                                node.version_notes.push(VersionNote {
                                    version: node.version,
                                    note: format!("Re-classified emitter: {}", em_class),
                                    step_index: None,
                                    timestamp: now.clone(),
                                    change_type: ChangeType::EnrichedBySemantic,
                                });
                            }
                        }
                    }

                    EMOperation::ComputeInterference => {
                        // For every DetectedSignalNode, compare frequencies and add
                        // InterferesWith edges where signals overlap in frequency
                        let signal_nodes: Vec<(u64, f64, f64)> = graph.nodes.iter()
                            .filter(|n| matches!(n.node_type, EMNodeType::DetectedSignalNode))
                            .filter_map(|n| Some((n.node_id, n.freq_hz?, n.bandwidth_hz.unwrap_or(0.0))))
                            .collect();

                        let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                        for i in 0..signal_nodes.len() {
                            for j in (i + 1)..signal_nodes.len() {
                                let (id_a, freq_a, bw_a) = signal_nodes[i];
                                let (id_b, freq_b, bw_b) = signal_nodes[j];
                                let lo_a = freq_a - bw_a / 2.0;
                                let hi_a = freq_a + bw_a / 2.0;
                                let lo_b = freq_b - bw_b / 2.0;
                                let hi_b = freq_b + bw_b / 2.0;
                                let overlap = (hi_a.min(hi_b) - lo_a.max(lo_b)).max(0.0);
                                if overlap > 0.0 {
                                    // Check not already present
                                    let already = graph.edges.iter().any(|e|
                                        matches!(e.edge_type, EMEdgeType::InterferesWith)
                                        && ((e.from_node == id_a && e.to_node == id_b)
                                            || (e.from_node == id_b && e.to_node == id_a))
                                    );
                                    if !already {
                                        graph.edges.push(EMGraphEdge {
                                            edge_id: next_eid,
                                            from_node: id_a, to_node: id_b,
                                            edge_type: EMEdgeType::InterferesWith,
                                            weight: (overlap / bw_a.min(bw_b)).clamp(0.0, 1.0) as f32,
                                            provenance: EdgeProvenance::DerivedFromHook,
                                            version: 1,
                                            properties: {
                                                let mut p = HashMap::new();
                                                p.insert("overlap_hz".into(), serde_json::json!(overlap));
                                                p
                                            },
                                            ..Default::default()
                                        });
                                        next_eid += 1;
                                    }
                                }
                            }
                        }
                    }

                    EMOperation::UpdateCoverage { transmitter_id } => {
                        // 2026-11-26: the previous body only wrote "Coverage updated" as a version note ("In production: … re-run ComputeCoverage").
                        // The stored node does not carry the TransmitterSpec ComputeCoverage needs: honest report.
                        not_done.push(format!("UpdateCoverage({transmitter_id}): not done — the stored transmitter node lacks the TransmitterSpec; run ComputeCoverage with the spec (the previous body only wrote a version note)"));
                    }
                    EMOperation::CrossLinkToGeo { geo_graph_id } => { let _ = (&geo_graph_id,); not_done.push("CrossLinkToGeo: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                }
            }

            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(EMModalityOutput {
                success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) },
                graph_id: Some(graph_id),
                graph: Some(graph),
                ..Default::default()
            })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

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
        eprintln!("Usage: em_sensing --input '<json>'");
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
    // RAW-DATA DESIGN LADDER (2026-10-16): an `Analyze` call with no `data`
    // field at all is a text-only mention with nothing real to analyze (the
    // orchestrator detected this modality in prompt text, no attached data
    // file) — a deliberate honest refusal here, not an accidental
    // type-mismatch parse error. A call that DOES include `data` but with a
    // malformed/unrecognized shape still falls through to the normal parse
    // error below, since that's a real, reportable input problem, not "no
    // data provided."
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        if probe.get("type").and_then(|t| t.as_str()) == Some("Analyze") && probe.get("data").is_none() {
            println!("{}", serde_json::json!({"success": false, "error": "No raw electromagnetic data provided — this call appears to be a text-only mention with no attached data file; real electromagnetic analysis requires an actual data file"}));
            std::process::exit(1);
        }
    }
    let input: EMModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {}", e)}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!(
            "{}",
            serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())
        ),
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
        let a = results_as_analysis(EMModalityOutput { success: true, detected_signals: Some(vec![DetectedSignal::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.detected_signals.len(), 1);
        assert!(results_as_analysis(EMModalityOutput { success: false, detected_signals: Some(vec![DetectedSignal::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(EMModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod propagation_and_doa_tests {
    use super::*;
    #[test]
    fn models_answer_inside_their_validity_only() {
        // free space at 1 km, 2.4 GHz: the textbook 100.05 dB
        assert!((path_loss_db(&PropagationModel::FreeSpace, 1000.0, 2.4e9, 30.0, None).unwrap() - 100.05).abs() < 0.05);
        // Okumura-Hata 900 MHz, 30 m / 1.5 m, 1 km: 126.4 dB
        assert!((path_loss_db(&PropagationModel::Okumura_Hata, 1000.0, 900e6, 30.0, Some(1.5)).unwrap() - 126.4).abs() < 0.1);
        let (_, below) = path_loss_noted(&PropagationModel::Okumura_Hata, 500.0, 900e6, 30.0, Some(1.5)).unwrap();
        assert!(below.iter().any(|n| n.starts_with("extrapolated")), "below 1 km is said: {below:?}");
        let (_, assumed) = path_loss_noted(&PropagationModel::Okumura_Hata, 1000.0, 900e6, 30.0, None).unwrap();
        assert!(assumed.iter().any(|n| n.contains("1.5 m")), "the reference height is said: {assumed:?}");
        assert!(path_loss_db(&PropagationModel::Terrain_Following, 1000.0, 900e6, 30.0, Some(1.5)).is_err());
    }
    #[test]
    fn a_plane_wave_from_thirty_degrees_is_found() {
        let (f, d) = (1e9, 299_792_458.0 / 1e9 / 2.0);
        let data: Vec<Vec<(f32, f32)>> = (0..4).map(|e| {
            let phase = std::f64::consts::TAU * f / 299_792_458.0 * (e as f64 * d) * 30f64.to_radians().sin();
            vec![(phase.cos() as f32, phase.sin() as f32)]
        }).collect();
        let pos: Vec<[f32; 3]> = (0..4).map(|e| [(e as f64 * d) as f32, 0.0, 0.0]).collect();
        assert!((bartlett_azimuth(&data, &pos, f).unwrap() - 30.0).abs() < 0.2);
        assert!(bartlett_azimuth(&data, &pos[..2], f).is_err());
    }
}
