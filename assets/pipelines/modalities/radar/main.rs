//! ActiveRadarSensing — Pipeline #124
//!
//! Active EM ranging pipeline: chirp/pulse signals, range-Doppler maps,
//! SAR imaging, polarimetry, velocity (Doppler), material reflection signatures.
//!
//! DISTINCT FROM:
//!   - Passive EM (118): receives only; radar CONTROLS the source and measures return.
//!     This enables: known source → precise range, controlled freq → material resonance,
//!     known timing → velocity extraction via Doppler. Not recoverable from passive EM.
//!   - 3D Geometry (109): visual/geometric; radar provides all-weather ranging,
//!     penetrates obscurants, gives velocity directly via Doppler shift.
//!   - Hyperspectral (126): spectral reflectance; radar gives range/velocity/backscatter.
//!
//! CROSS-LINKS:
//!   109 (3D)       → radar point clouds feed 3D scene reconstruction
//!   117 (Geo)      → target tracks on geospatial map, weather overlays
//!   118 (EM)       → interference patterns, spectrum coordination
//!   126 (Hyper)    → material signatures cross-validated with spectral
//!   106 (Chem)     → material identification via RCS and reflection properties
//!   122 (Control)  → tracking feeds control systems for guidance
//!
//! STORAGE: ZSEI containers under /Modalities/Radar/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

mod cells; // 2026-12-16: peak cells of the range-Doppler map
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/graph_export.rs"]
mod graph_export; // 2026-12-05: GraphML / Cytoscape JSON / TSV views of a stored graph (ExportProduct)
#[path = "../../shared/link_handler.rs"]
mod link_handler;
mod vitals;   // 2026-12-14: breathing and pulse from a raw FMCW capture

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

#[path = "../../shared/capture.rs"]
mod capture;
mod real;   // 2026-11-26: native handlers (see the dispatch hook in main())

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RadarModalityAction {
    /// K14: native per-span measurement (see the K14 block at the end of this file).
    Measure { detections: Vec<RadarDetection>, items: Vec<MeasureSpan> },
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze raw radar data: produce RadarAnalysisResult
    Analyze {
        data: RadarDataSource,
        extract_targets: bool,
        extract_weather: bool,
        extract_velocity: bool,
        extract_sar: bool,
        extract_polarimetry: bool,
    },
    /// Create a graph from an analysis result
    CreateGraph {
        analysis: RadarAnalysisResult,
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
    /// Update an existing graph with new measurements
    UpdateGraph {
        graph_id: u64,
        new_measurements: Vec<RadarMeasurement>,
        project_id: u64,
    },
    /// Compress a raw chirp pulse → range profile
    ProcessPulse {
        raw_pulse: Vec<f32>,
        carrier_freq_hz: f64,
        bandwidth_hz: f64,
        pulse_duration_us: f32,
        sample_rate_hz: f64,
    },
    /// Form a SAR image from collected pulses along a flight path
    FormSARImage {
        pulses: Vec<RawPulse>,
        platform_positions: Vec<PlatformPosition>,
        scene_center: (f64, f64, f64),
        resolution_m: f32,
    },
    /// Track targets across multiple range-Doppler frames
    TrackTargets {
        graph_id: u64,
        new_detections: Vec<RadarDetection>,
        frame_timestamp: f64,
    },
    /// Beamform across an antenna array
    BeamformArray {
        element_data: Vec<Vec<f32>>,
        element_positions: Vec<(f32, f32, f32)>,
        steering_angles: Vec<(f32, f32)>,
        wavelength_m: f32,
    },
    /// Extract weather/precipitation data from radar returns
    ProcessWeather {
        reflectivity_dbz: Vec<Vec<f32>>,
        doppler_velocity: Vec<Vec<f32>>,
        dual_pol_data: Option<DualPolData>,
        range_resolution_m: f32,
        azimuth_resolution_deg: f32,
    },
    /// Query an existing graph
    QueryGraph {
        graph_id: u64,
        query: RadarGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks manually
    TriggerSemanticHook {
        graph_id: u64,
        hook: RadarSemanticHook,
    },
    /// Export radar products to standard formats
    ExportProduct {
        graph_id: u64,
        format: RadarExportFormat,
    },
    /// Stream to UI session
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: RadarDisplayMode,
    },
    /// AGI-first headless processing (no rendering)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<RadarOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarDataSource {
    /// Raw IQ data file
    RawIQFile {
        file_path: String,
        sample_rate_hz: f64,
        carrier_freq_hz: f64,
        channels: u32,
        /// how the samples are laid out in frames; without it the raw file cannot be read
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<vitals::FrameLayout>,
    },
    /// Range-Doppler map (already processed)
    RangeDopplerFile {
        file_path: String,
        range_resolution_m: f32,
        velocity_resolution_ms: f32,
        max_range_m: f32,
        max_velocity_ms: f32,
    },
    /// SAR scene file (TIFF, SLC, GRD)
    SARFile {
        file_path: String,
        format: SARFormat,
        polarization: Vec<Polarization>,
        orbit: OrbitType,
    },
    /// Weather radar (NEXRAD, ODIM, etc.)
    WeatherRadarFile {
        file_path: String,
        format: WeatherRadarFormat,
        elevation_angles: Vec<f32>,
    },
    /// Real-time stream (network socket / hardware interface)
    LiveStream {
        endpoint: String,
        radar_mode: RadarOperatingMode,
    },
    /// Multiple files forming a coherent dataset
    MultiFile {
        files: Vec<RadarDataSource>,
        coherent: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SARFormat {
    SLC,
    GRD,
    CEOS,
    GeoTIFF,
    Sentinel1,
    TerraSAR,
    NISAR,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WeatherRadarFormat {
    NEXRAD,
    ODIM,
    Rainbow5,
    IRIS,
    CfRadial,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum Polarization {
    HH,
    #[default]
    VV,
    HV,
    VH,
    HHVV,
    Quad,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrbitType {
    Ascending,
    Descending,
    Geostationary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarOperatingMode {
    SAR,          // synthetic aperture
    ISAR,         // inverse SAR
    RangeDoppler, // standard tracking
    PhaseArray,   // electronically steered
    WeatherSurveillance,
    GroundPenetrating,
    AltimeterMode,
    Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A target and the range profile it was detected in
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RadarDetectionLink {
    pub target_id: u64,
    pub profile_id: u64,
}

/// Product lineage. `relation` is DerivedFrom, VersionOf or RefinesTo; `from` / `to` name products as `Target/<id>`, `Track/<id>`, `SAR/<id>`, `RangeProfile/<id>` or `RDM`
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RadarLineage {
    pub relation: String,
    pub from: String,
    pub to: String,
    pub basis: String,
}

/// A target a SAR image forms an image of
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RadarImageOf {
    pub image_id: u64,
    pub target_id: u64,
}

/// Relationships stated by a reader / processor
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RadarStatedLinks {
    pub detections: Vec<RadarDetectionLink>,
    pub lineage: Vec<RadarLineage>,
    pub images_of: Vec<RadarImageOf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarAnalysisResult {
    pub analysis_id: u64,
    /// breathing and pulse of the person in a raw capture (range, displacement, windowed rates)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vital_signs: Option<serde_json::Value>,

    // RADAR PARAMETERS
    pub carrier_freq_hz: f64,
    pub bandwidth_hz: f64,
    pub pulse_duration_us: f32,
    pub prf_hz: f32, // pulse repetition frequency
    pub operating_mode: Option<RadarOperatingMode>,
    pub polarizations: Vec<Polarization>,

    // PROCESSED PRODUCTS
    pub range_doppler_map: Option<RangeDopplerMap>,
    pub sar_images: Vec<SARImageResult>,
    /// 2026-12-16: antenna beam patterns and interference sources, each as the source states it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beam_patterns: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interference_sources: Vec<serde_json::Value>,
    pub pulse_compressed_profiles: Vec<RangeProfile>,

    // DETECTIONS AND TRACKS
    pub targets: Vec<RadarTarget>,
    pub target_tracks: Vec<TargetTrack>,
    pub clutter_regions: Vec<ClutterRegion>,

    // WEATHER (if applicable)
    pub weather_patterns: Vec<WeatherPattern>,
    pub precipitation_cells: Vec<PrecipitationCell>,

    // MATERIAL/POLARIMETRY
    pub material_signatures: Vec<RadarMaterialSignature>,
    pub polarimetric_decompositions: Vec<PolarimetricDecomposition>,

    // GEOMETRY
    pub velocity_vectors: Vec<VelocityVector>,
    pub point_cloud_3d: Vec<RadarPoint3D>, // from SAR/ISAR reconstruction

    // METADATA
    pub source_description: String,
    pub platform_data: Option<PlatformData>,
    pub processing_notes: Vec<String>,
    /// 2026-12-03: relationships the input STATES that no other field carries (see `RadarStatedLinks`)
    #[serde(default)]
    pub stated_links: RadarStatedLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RangeDopplerMap {
    pub map_id: u64,
    pub range_bins: u32,
    pub doppler_bins: u32,
    pub range_resolution_m: f32,
    pub velocity_resolution_ms: f32,
    pub max_unambiguous_range_m: f32,
    pub max_unambiguous_velocity_ms: f32,
    /// Row-major: [range_bin][doppler_bin] = power_db
    pub power_map_db: Vec<Vec<f32>>,
    /// Optional: complex amplitude (for coherent processing)
    pub complex_amplitude: Option<Vec<Vec<(f32, f32)>>>,
    pub detection_threshold_db: f32,
    pub noise_floor_db: f32,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SARImageResult {
    pub image_id: u64,
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub range_resolution_m: f32,
    pub azimuth_resolution_m: f32,
    /// Geographic extent [min_lat, min_lon, max_lat, max_lon]
    pub geo_extent: Option<[f64; 4]>,
    pub orbit_direction: Option<OrbitType>,
    pub look_direction: LookDirection,
    pub incidence_angle_deg: f32,
    pub polarization: Polarization,
    /// Path to SAR image (not inlined — can be very large)
    pub image_file_path: Option<String>,
    pub detected_features: Vec<SARFeature>,
    pub calibration_applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LookDirection {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SARFeature {
    pub feature_id: u64,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub feature_type: SARFeatureType,
    pub rcs_dbsm: f32,
    pub extent_pixels: (u32, u32),
    pub geo_location: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SARFeatureType {
    BrightScatterer,
    DistributedTarget,
    LinearFeature, // road, runway, coastline
    Urban,
    Vessel,
    Aircraft,
    Vehicle,
    Infrastructure,
    Shadow,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RangeProfile {
    pub profile_id: u64,
    pub pulse_index: u32,
    pub range_samples: Vec<f32>, // power in dB per range bin
    pub range_resolution_m: f32,
    pub peak_range_m: Option<f32>,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarTarget {
    pub target_id: u64,
    pub range_m: f32,
    // 2026-12-03: what a detector did not measure is ABSENT (a single-channel CFAR measures no angle and no calibrated RCS)
    #[serde(default)]
    pub azimuth_deg: Option<f32>,
    #[serde(default)]
    pub elevation_deg: Option<f32>,
    #[serde(default)]
    pub rcs_dbsm: Option<f32>,           // radar cross section
    #[serde(default)]
    pub radial_velocity_ms: Option<f32>, // positive = moving away
    pub snr_db: f32,
    pub polarization_response: Option<PolarimetricResponse>,
    pub geo_location: Option<(f64, f64, f64)>, // lat, lon, alt
    pub track_id: Option<u64>,
    pub classification: TargetClassification,
    /// seconds; absent when the source states no time (2026-12-03)
    #[serde(default)]
    pub detection_timestamp: Option<f64>,
    /// Inferred material from RCS and frequency response
    pub material_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TargetClassification {
    Aircraft,
    Vessel,
    GroundVehicle,
    Drone,
    Missile,
    Weather,
    Clutter,
    Unknown,
    Custom(String),
}

impl Default for TargetClassification {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PolarimetricResponse {
    pub hh_db: f32,
    pub vv_db: f32,
    pub hv_db: f32,
    pub vh_db: f32,
    pub phase_hh_vv: f32,
    pub copol_correlation: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TargetTrack {
    pub track_id: u64,
    pub target_ids: Vec<u64>, // detections associated with this track
    pub track_state: TrackState,
    pub positions: Vec<TrackPosition>,
    pub velocity_ms: (f32, f32, f32), // 3D velocity vector
    pub course_deg: f32,
    pub speed_ms: f32,
    pub predicted_position: Option<(f64, f64, f64)>,
    pub first_detection: f64,
    pub last_update: f64,
    pub quality: TrackQuality,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TrackState {
    #[default]
    Tentative,
    Confirmed,
    Coasting,
    Dropped,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TrackQuality {
    #[default]
    Low,
    Medium,
    High,
    Firm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackPosition {
    pub timestamp: f64,
    /// 2026-11-26: geodetic position needs the SENSOR's own position and heading, which this action does not receive — absent (None), never derived from azimuth
    /// (the previous lat = azimuth/360, lon = azimuth/180 were fabricated numbers)
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    /// height RELATIVE TO THE SENSOR = range · sin(elevation) (2026-11-26; the previous value was the elevation ANGLE written as metres)
    pub alt_m: f32,
    pub range_m: f32,
    pub azimuth_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClutterRegion {
    pub region_id: u64,
    pub range_min_m: f32,
    pub range_max_m: f32,
    pub azimuth_min_deg: f32,
    pub azimuth_max_deg: f32,
    pub mean_rcs_db: f32,
    pub clutter_type: ClutterType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ClutterType {
    #[default]
    Ground,
    Sea,
    Rain,
    Chaff,
    Angels,
    Multipath,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WeatherPattern {
    pub pattern_id: u64,
    pub reflectivity_dbz: f32,                     // Z — rain rate proxy
    pub radial_velocity_ms: Option<f32>,           // from Doppler; absent when the gate states none
    pub spectrum_width_ms: Option<f32>,            // turbulence indicator; needs pulse samples
    pub differential_reflectivity_db: Option<f32>, // ZDR — dual-pol
    pub specific_diff_phase_deg_km: Option<f32>,   // KDP — rain rate
    pub correlation_coefficient: Option<f32>,      // RhoHV — hydrometeor type
    pub precipitation_type: PrecipitationType,
    pub center_location: (f64, f64),
    pub extent_km: (f32, f32),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PrecipitationType {
    #[default]
    Unknown,
    Rain,
    Snow,
    Hail,
    MixedPhase,
    Drizzle,
    GraupelSmallHail,
    BiologicalScatter,
    GroundClutter,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PrecipitationCell {
    pub cell_id: u64,
    pub center: (f64, f64),
    pub top_altitude_m: f32,
    pub base_altitude_m: f32,
    pub max_reflectivity_dbz: f32,
    pub estimated_rain_rate_mmhr: f32,
    pub vil_kg_m2: f32,                   // vertically integrated liquid
    pub storm_motion: Option<(f32, f32)>, // (speed_ms, direction_deg)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarMaterialSignature {
    pub signature_id: u64,
    pub target_id: u64,
    pub hh_rcs_dbsm: f32,
    pub vv_rcs_dbsm: f32,
    pub hv_rcs_dbsm: f32,
    pub vh_rcs_dbsm: f32,
    pub differential_reflectivity_db: f32,
    pub depolarization_ratio: f32,
    pub frequency_response: Vec<(f64, f32)>, // (freq_hz, rcs_db) across frequencies
    pub inferred_material: Option<String>,
    pub material_confidence_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PolarimetricDecomposition {
    pub decomp_id: u64,
    pub method: DecompositionMethod,
    pub pixel_location: Option<(u32, u32)>,
    pub geo_location: Option<(f64, f64)>,
    pub components: HashMap<String, f32>, // component_name → power
    pub dominant_mechanism: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DecompositionMethod {
    #[default]
    Pauli,
    Cloude,
    Freeman,
    Yamaguchi,
    Entropy,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VelocityVector {
    pub vector_id: u64,
    pub location: (f64, f64, f64),
    pub velocity_3d: (f32, f32, f32), // (vx, vy, vz) in m/s
    pub speed_ms: f32,
    pub source: VelocitySource,
    pub associated_target_id: Option<u64>,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VelocitySource {
    #[default]
    Doppler,
    TrackedTarget,
    InSAR,
    Estimate,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarPoint3D {
    pub point_id: u64,
    pub x: f32,
    pub y: f32,
    pub z: f32, // metric coordinates
    pub intensity_db: f32,
    pub geo: Option<(f64, f64, f64)>,
    pub source_sar_image_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlatformData {
    pub platform_type: String, // "spaceborne", "airborne", "ground"
    pub altitude_m: f32,
    pub speed_ms: f32,
    pub heading_deg: f32,
    pub position: (f64, f64, f64),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarMeasurement {
    pub timestamp: f64,
    pub detections: Vec<RadarDetection>,
    pub range_doppler_map: Option<RangeDopplerMap>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarDetection {
    pub range_m: f32,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub rcs_dbsm: f32,
    pub velocity_ms: f32,
    pub snr_db: f32,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RawPulse {
    pub pulse_index: u32,
    pub iq_data: Vec<(f32, f32)>,
    pub timestamp: f64,
    pub platform_position: Option<PlatformPosition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlatformPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DualPolData {
    pub hh: Vec<Vec<f32>>,
    pub vv: Vec<Vec<f32>>,
    pub hv: Vec<Vec<f32>>,
    pub vh: Vec<Vec<f32>>,
    /// what hh/vv/hv/vh hold: "db" or "linear_power". Unstated = no ratio is formed.
    #[serde(default)]
    pub units: Option<String>,
}

/// ZDR of one gate: horizontal over vertical co-polar power, in dB.
fn zdr_db(d: &DualPolData, r: usize, a: usize) -> Option<f32> {
    let (h, v) = (*d.hh.get(r)?.get(a)?, *d.vv.get(r)?.get(a)?);
    match d.units.as_deref()? {
        "db" => Some(h - v),
        "linear_power" if h > 0.0 && v > 0.0 => Some(10.0 * (h / v).log10()),
        _ => None,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RadarNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default]
    RadarScene, // root node — entire radar dataset
    RangeDopplerCell,              // single cell in range-Doppler space
    RangeDopplerMap,               // full range-Doppler frame
    RadarTarget,                   // detected point target
    TargetTrack,                   // multi-frame target trajectory
    SARImagePatch,                 // patch of a SAR image
    SARScene,                      // full SAR scene/image
    SARFeatureNode,                // detected SAR feature (bright scatterer, etc.)
    VelocityVector,                // Doppler-derived velocity
    WeatherCell,                   // weather/precipitation region
    ClutterRegion,                 // identified clutter
    MaterialSignature,             // radar material/backscatter signature
    PolarimetricDecompositionNode, // result of polarimetric analysis
    RadarPoint3D,                  // 3D reconstruction point from radar
    RangeProfile,                  // single compressed pulse → range profile
    PulseSequence,                 // collection of pulses
    BeamPattern,                   // antenna beam characteristics
    InterferenceSource,            // detected interference
    PlatformNode,                  // radar platform position/trajectory
    GeographicLocation,            // geo-referenced position
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarGraphNode {
    pub node_id: u64,
    pub node_type: RadarNodeType,
    pub content: String, // human-readable description

    // RADAR-SPECIFIC PAYLOAD
    pub range_m: Option<f32>,
    pub azimuth_deg: Option<f32>,
    pub elevation_deg: Option<f32>,
    pub rcs_dbsm: Option<f32>,
    pub radial_velocity_ms: Option<f32>,
    pub timestamp: Option<f64>,
    pub geo_location: Option<(f64, f64, f64)>,
    pub classification: Option<String>,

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
    pub provenance: EdgeProvenance,
    pub source_chunk_index: Option<u32>,
    pub source_start_char: Option<usize>,
    pub source_end_char: Option<usize>,
    /// 2026-11-25: structured evidence on a node (F10 `candidate_track`); absent when empty
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, serde_json::Value>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RadarEdgeType {
    // ── STRUCTURAL ──
    #[default]
    Contains,
    Precedes, // temporal ordering
    PartOf,

    // ── RADAR-SPECIFIC ──
    DetectedAtRange,               // target detected at specific range/azimuth
    MovingWithVelocity,            // target has measured velocity
    ReflectsWithMaterialSignature, // backscatter matches material signature
    InterferesWith,                // source interferes with measurements
    TracksTarget,                  // track is associated with target
    FormsImageOf,                  // SAR image shows scene/target
    DerivedFromPulse,              // range profile derived from pulse
    LocatedAt,                     // geo-referenced position
    AssociatedWeather,             // target is within weather cell
    ComposedOf,                    // decomposition: SAR scene → features

    // ── CROSS-MODAL ──
    /// Links radar point cloud node → 3D geometry node (109)
    ContributesTo3DGeometry,
    /// Links velocity vector → kinematic model (121)
    FeedsKinematicModel,
    /// Links target track → geospatial map (117)
    PlottedOnGeoMap,
    /// Links material signature → spectral signature (126)
    MaterialCrossValidatedWith,
    /// Links material signature → chemistry node (106)
    IdentifiesChemicalComposition,
    /// Passive EM interference (118)
    InterferesWithEM,
    /// Control system target data (122)
    ProvidesToControlSystem,

    // ── UNIVERSAL SEMANTIC (Section B.1) ──
    Performs,
    Affects,
    Implies,
    Contradicts,
    Elaborates,
    Summarizes,
    Supports,
    TemporalPrecedes,
    TemporalFollows,
    CausedBy,
    Enables,
    Prevents,
    FunctionalRole,
    InstanceOf,
    DerivedFrom,
    VersionOf,
    RefinesTo,
    ForkedFrom,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: RadarEdgeType,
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
pub struct RadarGraph {
    pub graph_id: u64,
    pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<RadarGraphNode>,
    pub edges: Vec<RadarGraphEdge>,
    pub root_node_id: u64,
    pub state: GraphStateType,
    pub state_history: Vec<GraphStateTransition>,
    pub created_at: String,
    pub updated_at: String,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    #[serde(default)]
    pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>,
    #[serde(default)]
    pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// QUERY TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarGraphQuery {
    NodeDetail {
        node_id: u64,
    },
    TracksInRegion {
        lat_min: f64,
        lat_max: f64,
        lon_min: f64,
        lon_max: f64,
    },
    TargetsByClassification {
        classification: String,
    },
    VelocityVectorsAbove {
        speed_ms: f32,
    },
    WeatherCellsAbove {
        reflectivity_dbz: f32,
    },
    MaterialSignatures,
    SARFeaturesInRegion {
        pixel_x_min: u32,
        pixel_x_max: u32,
        pixel_y_min: u32,
        pixel_y_max: u32,
    },
    CrossModalLinks {
        node_id: u64,
    },
    AGIActivity,
    AllNodes,
    AllEdges,
}

// ─────────────────────────────────────────────────────────────────────────────
// SEMANTIC HOOKS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink {
        target_modality: String,
        target_graph_id: u64,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// EXPORT / DISPLAY TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarExportFormat {
    GeoTIFF,  // SAR/RDM as georeferenced image
    KML,      // target tracks as KML
    GeoJSON,  // targets/tracks as GeoJSON
    CfRadial, // weather radar standard
    NEXRAD,   // NEXRAD level 2/3
    CSV,      // target detections as CSV
    NPZ,      // NumPy arrays (scientific processing)
    ASTERIX,  // ATC data format
    CoTXML,   // Cursor-on-Target (military)
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need pulses, plots or positions the graph does not hold.
    GraphML,
    Cytoscape_JSON,
    TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarDisplayMode {
    RangeDopplerWaterfall,     // scrolling RDM display
    SARImage,                  // SAR scene viewer
    TargetTable,               // tabular target list
    TrackDisplay,              // geographic track overlay
    BeamVisualization,         // beam pattern / steering
    WeatherOverlay,            // weather on a map
    PolarimetricDecomposition, // Pauli/etc. color coding
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RadarOperation {
    ReprocessPulse { pulse_id: u64 },
    UpdateTrack { track_id: u64 },
    ExportTargets,
    RefineWeatherCells,
    CrossMatchWith3D { graph_id_3d: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadarModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<serde_json::Value>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<RadarGraph>,
    pub analysis: Option<RadarAnalysisResult>,
    pub pulse_result: Option<RangeProfile>,
    pub sar_image: Option<SARImageResult>,
    pub track_updates: Option<Vec<TargetTrack>>,
    pub beamformed_data: Option<Vec<Vec<f32>>>,
    pub weather_result: Option<Vec<WeatherPattern>>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
    /// Set by the LinkToModality action (shared/link_handler.rs); None for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_result: Option<serde_json::Value>,
    pub error: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SHARED TYPES (mirrors Section B definitions)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProvisionalStatus {
    #[default]
    Planned,
    Generating,
    Generated,
    Validated,
    Finalized,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionNote {
    pub version: u32,
    pub note: String,
    pub step_index: Option<u32>,
    pub timestamp: String,
    pub change_type: ChangeType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType {
    #[default]
    Created,
    Updated,
    CrossLinked,
    EnrichedBySemantic,
    EnrichedByHook,
    RolledBack,
    Finalized,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default]
    Unknown,
    DerivedFromPrompt,
    DerivedFromChunk(u32),
    DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64),
    DerivedFromFile(String),
    DerivedFromAMT,
    DerivedFromBlueprint(u32),
    DerivedFromMethodology(u64),
    DerivedFromCrossModal,
    DerivedFromHook,
    VersionOf(u32),
    ForkedFrom(u64),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType {
    #[default]
    Created,
    SemanticEnriched,
    CrossLinked,
    Stable,
    Updated,
    ReValidating,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition {
    pub from: GraphStateType,
    pub to: GraphStateType,
    pub timestamp: String,
    pub triggered_by_step: Option<u32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR (simplified stub — real implementation calls ZSEI)
// ─────────────────────────────────────────────────────────────────────────────

struct PipelineExecutor {
    zsei_path: String,
    prompt_pipeline_path: String,
}

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH")
                .or_else(|_| env::var("OZONE_PROMPT_PIPELINE"))
                .unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({
            "action": "Prompt","call_site":"radar:llm_zero_shot",
            "prompt": prompt,
            "max_tokens": max_tokens,
            "temperature": 0.05,
            "system_prompt": "Radar signal analysis. Return only valid JSON."
        });

        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input")
            .arg(input.to_string())
            .output()
            .map_err(|e| format!("LLM call failed: {}", e))
            .and_then(|output| {
                serde_json::from_slice(&output.stdout)
                    .map_err(|e| format!("LLM parse failed: {}", e))
            });
        capture::capture_zero_shot_call("radar", "llm_zero_shot", prompt, &result);

        result.and_then(|r| r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string()))
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/radar_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, graph: &RadarGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/radar_{}.json", graph.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/radar_graph_{}.json", self.zsei_path, graph.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/radar_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, graph_id: u64) -> Result<RadarGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/radar_{}.json", graph_id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/radar_graph_{}.json", self.zsei_path, graph_id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", graph_id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
    }

    fn now_iso8601(&self) -> String {
        format!("{}", self.generate_id())
    }

    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently

    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    /// Zero-shot: infer target classifications from RDM detections
    async fn infer_target_classifications(&self, targets: &[RadarTarget]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_target_classifications_proposed(targets).await;
        crate::judge::vote_labels("radar:target_class", proposed, |x| crate::judge::evidence_for(targets, "target_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_target_classifications_proposed(&self, targets: &[RadarTarget]) -> Vec<(u64, String)> {
        if targets.is_empty() {
            return vec![];
        }

        let target_list: Vec<serde_json::Value> = targets
            .iter()
            .map(|t| {
                serde_json::json!({
                    "target_id": t.target_id,
                    "range_m": t.range_m,
                    "rcs_dbsm": t.rcs_dbsm,
                    "radial_velocity_ms": t.radial_velocity_ms,
                    "azimuth_deg": t.azimuth_deg,
                    "elevation_deg": t.elevation_deg,
                    "snr_db": t.snr_db,
                    "polarization_response": t.polarization_response,
                })
            })
            .collect();

        let prompt = format!(
            r#"
Classify each radar target based on its measured parameters.
Use: Aircraft, Vessel, GroundVehicle, Drone, Missile, Weather, Clutter, Unknown.

Targets:
{}

Return ONLY valid JSON array:
[{{"target_id": N, "classification": "...", "reasoning": "brief reason"}}]"#,
            serde_json::to_string_pretty(&target_list).unwrap_or_default()
        );

        match self.llm_zero_shot(&prompt, 600).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<serde_json::Value>>(&json_str)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|v| {
                        let id = v["target_id"].as_u64()?;
                        let cls = v["classification"].as_str()?.to_string();
                        Some((id, cls))
                    })
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    /// Zero-shot: infer semantic relationships between graph nodes
    async fn infer_semantic_relationships(
        &self,
        nodes: &[RadarGraphNode],
    ) -> Vec<(u64, u64, RadarEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[RadarGraphNode]) -> (Vec<(u64, u64, RadarEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("radar:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(
        &self,
        nodes: &[RadarGraphNode],
    ) -> (Vec<(u64, u64, RadarEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 {
            return (vec![], semantic_relations::Validated::default());
        }

        let node_summaries: Vec<serde_json::Value> = nodes
            .iter()
            .map(|n| {
                serde_json::json!({
                    "node_id": n.node_id,
                    "type": format!("{:?}", n.node_type),
                    "content": n.content.to_string(),
                    "range_m": n.range_m,
                    "velocity_ms": n.radial_velocity_ms,
                })
            })
            .collect();

        let prompt = format!(
            r#"
Analyze these radar graph nodes and identify semantic relationships not already captured structurally.

Nodes:
{}

Available relationship types: Affects, Implies, CausedBy, Enables, Prevents, Performs,
TemporalPrecedes, PartOf, FunctionalRole, InstanceOf, DerivedFrom, InterferesWith,
DetectedAtRange, MovingWithVelocity, ReflectsWithMaterialSignature, TracksTarget

Also give each item "relation" (one of the relationship types above, exactly as written) and "evidence" (a short reason naming what the two nodes share).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "TypeName", "evidence": "brief"}}]"#,
            serde_json::to_string_pretty(&node_summaries).unwrap_or_default()
        );

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_node_id"], "to": v["to_node_id"],
                    "relation": v["relation"], "evidence": v["evidence"],
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted = Self::accepted_edge_keys(&validated);
                let legacy: Vec<(u64, u64, RadarEdgeType, String)> = items
                    .iter()
                    .filter_map(|v| {
                        let from = v["from_node_id"].as_u64()?;
                        let to = v["to_node_id"].as_u64()?;
                        let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                        if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                        let edge_str = v["edge_type"].as_str().unwrap_or("Affects");
                        let reason = v["reason"].as_str().unwrap_or("").to_string();
                        let edge = map_edge_type_str(edge_str);
                        Some((from, to, edge, reason))
                    })
                    .collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    /// Zero-shot: infer material identities from radar signatures
    async fn infer_material_identities(
        &self,
        signatures: &[RadarMaterialSignature],
    ) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_material_identities_proposed(signatures).await;
        crate::judge::vote_labels("radar:material", proposed, |x| crate::judge::evidence_for(signatures, "signature_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_material_identities_proposed(
        &self,
        signatures: &[RadarMaterialSignature],
    ) -> Vec<(u64, String)> {
        if signatures.is_empty() {
            return vec![];
        }

        let sig_list: Vec<serde_json::Value> = signatures
            .iter()
            .map(|s| {
                serde_json::json!({
                    "signature_id": s.signature_id,
                    "hh_rcs_dbsm": s.hh_rcs_dbsm,
                    "vv_rcs_dbsm": s.vv_rcs_dbsm,
                    "hv_rcs_dbsm": s.hv_rcs_dbsm,
                    "differential_reflectivity_db": s.differential_reflectivity_db,
                    "depolarization_ratio": s.depolarization_ratio,
                    "frequency_response_count": s.frequency_response.len(),
                })
            })
            .collect();

        let prompt = format!(
            r#"
Identify likely material types from these radar backscatter signatures.
Consider: metal, composite, wood, vegetation, water, concrete, soil, foam, etc.

Signatures:
{}

Return ONLY valid JSON array:
[{{"signature_id": N, "inferred_material": "material_name", "reasoning": "brief explanation"}}]"#,
            serde_json::to_string_pretty(&sig_list).unwrap_or_default()
        );

        match self.llm_zero_shot(&prompt, 500).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<serde_json::Value>>(&json_str)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|v| {
                        let id = v["signature_id"].as_u64()?;
                        let mat = v["inferred_material"].as_str()?.to_string();
                        Some((id, mat))
                    })
                    .collect()
            }
            Err(_) => vec![],
        }
    }
}

fn map_edge_type_str(s: &str) -> RadarEdgeType {
    match s {
        "DetectedAtRange" => RadarEdgeType::DetectedAtRange,
        "MovingWithVelocity" => RadarEdgeType::MovingWithVelocity,
        "ReflectsWithMaterialSignature" => RadarEdgeType::ReflectsWithMaterialSignature,
        "InterferesWith" => RadarEdgeType::InterferesWith,
        "TracksTarget" => RadarEdgeType::TracksTarget,
        "FormsImageOf" => RadarEdgeType::FormsImageOf,
        "DerivedFromPulse" => RadarEdgeType::DerivedFromPulse,
        "LocatedAt" => RadarEdgeType::LocatedAt,
        "AssociatedWeather" => RadarEdgeType::AssociatedWeather,
        "ComposedOf" => RadarEdgeType::ComposedOf,
        "ContributesTo3DGeometry" => RadarEdgeType::ContributesTo3DGeometry,
        "FeedsKinematicModel" => RadarEdgeType::FeedsKinematicModel,
        "PlottedOnGeoMap" => RadarEdgeType::PlottedOnGeoMap,
        "MaterialCrossValidatedWith" => RadarEdgeType::MaterialCrossValidatedWith,
        "IdentifiesChemicalComposition" => RadarEdgeType::IdentifiesChemicalComposition,
        "Performs" => RadarEdgeType::Performs,
        "Affects" => RadarEdgeType::Affects,
        "Implies" => RadarEdgeType::Implies,
        "CausedBy" => RadarEdgeType::CausedBy,
        "Enables" => RadarEdgeType::Enables,
        "Prevents" => RadarEdgeType::Prevents,
        "TemporalPrecedes" => RadarEdgeType::TemporalPrecedes,
        "TemporalFollows" => RadarEdgeType::TemporalFollows,
        "PartOf" => RadarEdgeType::PartOf,
        "FunctionalRole" => RadarEdgeType::FunctionalRole,
        "InstanceOf" => RadarEdgeType::InstanceOf,
        "DerivedFrom" => RadarEdgeType::DerivedFrom,
        "VersionOf" => RadarEdgeType::VersionOf,
        "RefinesTo" => RadarEdgeType::RefinesTo,
        _ => RadarEdgeType::Affects,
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

impl HasNodeIdKeywords for RadarGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for RadarGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

async fn persist_radar_graph(graph: &mut RadarGraph) -> Result<(), String> {
    drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("radar".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Radar graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Radar", "created_at": now,
                "updated_at": now, "provenance": "radar-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["radar"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/radar_{}.json", new_id);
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

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: RadarAnalysisResult, project_id: u64, run_judge: bool) -> RadarModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("radar", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<RadarModalityOutput, String> {
    let pending = graph_enrich::read_pending("radar", graph_id)?;
    if !judge {
        return Ok(RadarModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let RadarModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<RadarModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a RadarModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("radar", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(
    executor: &PipelineExecutor,
    analysis: RadarAnalysisResult,
    project_id: u64,
    run_judge: bool,
    into_graph_id: Option<u64>,
) -> RadarModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("radar:precipitation_type_fill", &mut analysis.weather_patterns, "precipitation_type", &["Rain", "Snow", "Hail", "MixedPhase", "Drizzle", "GraupelSmallHail", "BiologicalScatter", "GroundClutter"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("sar_patches", "SARImagePatch"), ("beam_patterns", "BeamPattern"), ("interference_sources", "InterferenceSource"), ("polarimetric_decompositions", "PolarimetricDecompositionNode")]);
    let mut supplied = supplied_records::records(&analysis, &["operating_mode", "polarimetric_decompositions", "polarizations", "precipitation_cells", "carrier_freq_hz", "prf_hz", "vital_signs", "bandwidth_hz", "pulse_duration_us", "processing_notes"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    for sar in &analysis.sar_images { for f in &sar.detected_features { supplied.push(("sar_patches".to_string(), serde_json::json!({ "image_id": sar.image_id, "feature": f }))); } }
    supplied.extend(analysis.beam_patterns.iter().map(|v| ("beam_patterns".to_string(), v.clone())));
    supplied.extend(analysis.interference_sources.iter().map(|v| ("interference_sources".to_string(), v.clone())));
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<RadarGraphNode> = Vec::new();
    let mut edges: Vec<RadarGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT NODE (Scene) ──
    let root_id = node_id;
    nodes.push(RadarGraphNode {
        node_id: root_id,
        node_type: RadarNodeType::RadarScene,
        content: format!(
            "Radar scene: {} targets, {} tracks, {} SAR images",
            analysis.targets.len(),
            analysis.target_tracks.len(),
            analysis.sar_images.len()
        ),
        materialized_path: Some(format!(
            "/Modalities/Radar/Project_{}/Graph_{}",
            project_id, graph_id
        )),
        provisional: false,
        provisional_status: ProvisionalStatus::Finalized,
        version: 1,
        version_notes: vec![VersionNote {
            version: 1,
            note: "Initial graph creation".into(),
            step_index: None,
            timestamp: now.clone(),
            change_type: ChangeType::Created,
        }],
        keywords: vec!["radar".into(), "scene".into()],
        hotness_score: 0.0,
        provenance: EdgeProvenance::DerivedFromPrompt,
        ..Default::default()
    });
    node_id += 1;

    // ── PLATFORM NODE ──
    if let Some(ref platform) = analysis.platform_data {
        let plat_id = node_id;
        nodes.push(RadarGraphNode {
            node_id: plat_id,
            node_type: RadarNodeType::PlatformNode,
            content: format!(
                "Platform: {} alt={:.0}m spd={:.1}m/s hdg={:.1}°",
                platform.platform_type,
                platform.altitude_m,
                platform.speed_ms,
                platform.heading_deg
            ),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/Platform",
                project_id, graph_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Finalized,
            version: 1,
            keywords: vec!["platform".into(), platform.platform_type.clone()],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: plat_id,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // ── RANGE-DOPPLER MAP NODE ──
    if let Some(ref rdm) = analysis.range_doppler_map {
        let rdm_id = node_id;
        nodes.push(RadarGraphNode {
            node_id: rdm_id,
            node_type: RadarNodeType::RangeDopplerMap,
            content: format!(
                "RDM: {}×{} bins, range_res={:.1}m vel_res={:.2}m/s",
                rdm.range_bins,
                rdm.doppler_bins,
                rdm.range_resolution_m,
                rdm.velocity_resolution_ms
            ),
            range_m: Some(rdm.max_unambiguous_range_m),
            timestamp: Some(rdm.timestamp),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/RDM",
                project_id, graph_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Finalized,
            version: 1,
            keywords: vec!["range-doppler".into(), "map".into()],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: rdm_id,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
        // PEAK CELLS (2026-12-16): the grid stays one node; a cell is a node only where it is a peak at or above the threshold the map states (cells.rs)
        for pk in cells::peaks(&rdm.power_map_db, rdm.detection_threshold_db) {
            let cid = node_id;
            let properties = HashMap::from([("range_bin".to_string(), serde_json::json!(pk.range_bin)), ("doppler_bin".to_string(), serde_json::json!(pk.doppler_bin)), ("power_db".to_string(), serde_json::json!(pk.power_db)), ("threshold_db".to_string(), serde_json::json!(rdm.detection_threshold_db))]);
            nodes.push(RadarGraphNode { node_id: cid, node_type: RadarNodeType::RangeDopplerCell, content: format!("Peak cell: range bin {} doppler bin {} at {} dB (map threshold {} dB)", pk.range_bin, pk.doppler_bin, pk.power_db, rdm.detection_threshold_db),
                materialized_path: Some(format!("/Modalities/Radar/Project_{}/Graph_{}/RDM/Cell/{}-{}", project_id, graph_id, pk.range_bin, pk.doppler_bin)), provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["range-doppler".into(), "peak-cell".into()], hotness_score: 0.0, provenance: EdgeProvenance::DerivedFromPrompt, properties, ..Default::default() });
            edges.push(RadarGraphEdge { edge_id, from_node: rdm_id, to_node: cid, edge_type: RadarEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            node_id += 1;
        }
    }

    // ── TARGET NODES ──
    let target_node_ids: Vec<(u64, u64)> = analysis
        .targets
        .iter()
        .map(|target| {
            let tid = node_id;
            nodes.push(RadarGraphNode {
                node_id: tid,
                node_type: RadarNodeType::RadarTarget,
                content: format!(
                    "Target {}: range={:.0}m vel={:?}m/s rcs={:?}dBsm az={:?}°",
                    not_stated::shown(&target.classification),
                    target.range_m,
                    target.radial_velocity_ms,
                    target.rcs_dbsm,
                    target.azimuth_deg
                ),
                range_m: Some(target.range_m),
                azimuth_deg: target.azimuth_deg,
                elevation_deg: target.elevation_deg,
                rcs_dbsm: target.rcs_dbsm,
                radial_velocity_ms: target.radial_velocity_ms,
                timestamp: target.detection_timestamp,
                geo_location: target.geo_location,
                classification: if not_stated::is_stated(&target.classification) { Some(format!("{:?}", target.classification)) } else { None },   // 2026-12-16: not stated = absent
                materialized_path: Some(format!(
                    "/Modalities/Radar/Project_{}/Graph_{}/Target/{}",
                    project_id, graph_id, target.target_id
                )),
                provisional: false,
                provisional_status: ProvisionalStatus::Validated,
                version: 1,
                keywords: { let mut k = vec!["target".to_string()]; if not_stated::is_stated(&target.classification) { k.push(format!("{:?}", target.classification).to_lowercase()); } k },
                hotness_score: 0.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                ..Default::default()
            });
            // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
            // pattern as 3D/main.rs's first real producer): best-effort
            // report of this real target node as it's added.
            {
                let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
                let pid = project_id;
                let gid = graph_id;
                let nid = tid;
                tokio::spawn(async move {
                    let client = reqwest::Client::new();
                    if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                        .json(&serde_json::json!({
                            "project_id": pid,
                            "modality": "radar",
                            "graph_id": gid,
                            "node_id": nid,
                            "related_node_id": null,
                            "node_type": "RadarTarget",
                            "operation": "node_created",
                        }))
                        .timeout(std::time::Duration::from_secs(2))
                        .send().await;
                });
            }
            node_id += 1;
            (target.target_id, tid)
        })
        .collect();

    // target → root
    for (_, tid) in &target_node_ids {
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: *tid,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
    }

    // ── LOCATED AT (2026-12-01, relationship ledger): a target whose detection carries a MEASURED geo position gets a GeographicLocation node
    //    (lat / lon / alt exactly as measured — no geocoding, nothing defaulted) and `target —LocatedAt→ location`. No position → no node, no edge. ──
    for (target, (_, tid)) in analysis.targets.iter().zip(target_node_ids.iter()) {
        let Some(geo) = target.geo_location else { continue };
        let gid_node = node_id;
        nodes.push(RadarGraphNode {
            node_id: gid_node,
            node_type: RadarNodeType::GeographicLocation,
            content: format!("Position lat={:.6} lon={:.6} alt={:.1}m", geo.0, geo.1, geo.2),
            geo_location: Some(geo),
            materialized_path: Some(format!("/Modalities/Radar/Project_{}/Graph_{}/Target/{}/Location", project_id, graph_id, target.target_id)),
            provisional: false,
            provisional_status: ProvisionalStatus::Validated,
            version: 1,
            keywords: vec!["location".into(), "geo".into()],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: *tid,
            to_node: gid_node,
            edge_type: RadarEdgeType::LocatedAt,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // ── VELOCITY VECTOR NODES ──
    let vel_node_ids: Vec<(u64, u64)> = analysis
        .velocity_vectors
        .iter()
        .map(|v| {
            let vid = node_id;
            nodes.push(RadarGraphNode {
                node_id: vid,
                node_type: RadarNodeType::VelocityVector,
                content: format!("Velocity: speed={:.1}m/s source={:?}", v.speed_ms, v.source),
                radial_velocity_ms: Some(v.speed_ms),
                timestamp: Some(v.timestamp),
                geo_location: Some(v.location),
                materialized_path: Some(format!(
                    "/Modalities/Radar/Project_{}/Graph_{}/Velocity/{}",
                    project_id, graph_id, v.vector_id
                )),
                provisional: false,
                provisional_status: ProvisionalStatus::Validated,
                version: 1,
                keywords: vec!["velocity".into(), "doppler".into()],
                hotness_score: 0.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                ..Default::default()
            });
            node_id += 1;
            (v.vector_id, vid)
        })
        .collect();

    // velocity → associated target
    for (vec_data, (_, vel_nid)) in analysis.velocity_vectors.iter().zip(vel_node_ids.iter()) {
        if let Some(assoc_target_id) = vec_data.associated_target_id {
            if let Some((_, target_nid)) = target_node_ids
                .iter()
                .find(|(tid, _)| *tid == assoc_target_id)
            {
                edges.push(RadarGraphEdge {
                    edge_id,
                    from_node: *target_nid,
                    to_node: *vel_nid,
                    edge_type: RadarEdgeType::MovingWithVelocity,
                    weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt,
                    version: 1,
                    properties: {
                        let mut p = HashMap::new();
                        p.insert("speed_ms".into(), serde_json::json!(vec_data.speed_ms));
                        p
                    },
                    ..Default::default()
                });
                edge_id += 1;
            }
        }
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: *vel_nid,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
    }

    // ── TRACK NODES ──
    let track_node_ids: Vec<(u64, u64)> = analysis
        .target_tracks
        .iter()
        .map(|track| {
            let trid = node_id;
            nodes.push(RadarGraphNode {
                node_id: trid,
                node_type: RadarNodeType::TargetTrack,
                content: format!(
                    "Track {}: {:?} state={:?} spd={:.1}m/s crs={:.1}°",
                    track.track_id,
                    track.quality,
                    track.track_state,
                    track.speed_ms,
                    track.course_deg
                ),
                materialized_path: Some(format!(
                    "/Modalities/Radar/Project_{}/Graph_{}/Track/{}",
                    project_id, graph_id, track.track_id
                )),
                provisional: false,
                provisional_status: ProvisionalStatus::Validated,
                version: 1,
                keywords: vec![
                    "track".into(),
                    format!("{:?}", track.track_state).to_lowercase(),
                ],
                hotness_score: 0.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                ..Default::default()
            });
            node_id += 1;
            (track.track_id, trid)
        })
        .collect();

    // track → associated targets (TracksTarget edges)
    for (track_data, (_, track_nid)) in analysis.target_tracks.iter().zip(track_node_ids.iter()) {
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: *track_nid,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;

        // 2026-12-16: the track's own detections in time order, from their stated times; a detection with no stated time takes no part
        let mut timed: Vec<(f64, u64)> = track_data.target_ids.iter().filter_map(|id| {
            let at = analysis.targets.iter().find(|t| t.target_id == *id)?.detection_timestamp.filter(|t| t.is_finite())?;
            let nid = target_node_ids.iter().find(|(d, _)| d == id)?.1;
            Some((at, nid))
        }).collect();
        timed.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in timed.windows(2) {
            if w[0].0 == w[1].0 { continue; }
            let properties = HashMap::from([("track_id".to_string(), serde_json::json!(track_data.track_id)), ("seconds".to_string(), serde_json::json!(w[1].0 - w[0].0))]);
            edges.push(RadarGraphEdge { edge_id, from_node: w[0].1, to_node: w[1].1, edge_type: RadarEdgeType::Precedes, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }

        for assoc_detection_id in &track_data.target_ids {
            if let Some((_, target_nid)) = target_node_ids
                .iter()
                .find(|(did, _)| did == assoc_detection_id)
            {
                edges.push(RadarGraphEdge {
                    edge_id,
                    from_node: *track_nid,
                    to_node: *target_nid,
                    edge_type: RadarEdgeType::TracksTarget,
                    weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt,
                    version: 1,
                    ..Default::default()
                });
                edge_id += 1;
            }
        }
    }

    // ── SAR IMAGE NODES ──
    for sar in &analysis.sar_images {
        let sar_id = node_id;
        nodes.push(RadarGraphNode {
            node_id: sar_id,
            node_type: RadarNodeType::SARScene,
            content: format!(
                "SAR image {}×{}px range_res={:.2}m az_res={:.2}m pol={:?}",
                sar.width_pixels,
                sar.height_pixels,
                sar.range_resolution_m,
                sar.azimuth_resolution_m,
                sar.polarization
            ),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/SAR/{}",
                project_id, graph_id, sar.image_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Validated,
            version: 1,
            keywords: vec![
                "sar".into(),
                "image".into(),
                format!("{:?}", sar.polarization).to_lowercase(),
            ],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: sar_id,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;

        // SAR features
        for feat in &sar.detected_features {
            let feat_node_id = node_id;
            nodes.push(RadarGraphNode {
                node_id: feat_node_id,
                node_type: RadarNodeType::SARFeatureNode,
                content: format!(
                    "SAR feature {} rcs={:.1}dBsm px=({},{})",
                    not_stated::shown(&feat.feature_type), feat.rcs_dbsm, feat.pixel_x, feat.pixel_y
                ),
                rcs_dbsm: Some(feat.rcs_dbsm),
                // 2026-12-06: the measured pixel position is kept as data, not only in the content text (SARFeaturesInRegion reads it)
                properties: HashMap::from([
                    ("pixel_x".to_string(), serde_json::json!(feat.pixel_x)),
                    ("pixel_y".to_string(), serde_json::json!(feat.pixel_y)),
                    ("extent_pixels".to_string(), serde_json::json!([feat.extent_pixels.0, feat.extent_pixels.1])),
                ]),
                geo_location: feat.geo_location.map(|(lat, lon)| (lat, lon, 0.0)),
                materialized_path: Some(format!(
                    "/Modalities/Radar/Project_{}/Graph_{}/SAR/{}/Feature/{}",
                    project_id, graph_id, sar.image_id, feat.feature_id
                )),
                provisional: false,
                provisional_status: ProvisionalStatus::Validated,
                version: 1,
                keywords: { let mut k = vec!["sar-feature".to_string()]; if not_stated::is_stated(&feat.feature_type) { k.push(format!("{:?}", feat.feature_type).to_lowercase()); } k },
                hotness_score: 0.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                ..Default::default()
            });
            edges.push(RadarGraphEdge {
                edge_id,
                from_node: sar_id,
                to_node: feat_node_id,
                edge_type: RadarEdgeType::ComposedOf,
                weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                version: 1,
                ..Default::default()
            });
            edge_id += 1;
            node_id += 1;
        }
        node_id += 1;
    }

    // ── WEATHER NODES ──
    for weather in &analysis.weather_patterns {
        let wid = node_id;
        nodes.push(RadarGraphNode {
            node_id: wid,
            node_type: RadarNodeType::WeatherCell,
            content: format!(
                "Weather {}: Z={:.1}dBZ vel={}m/s",
                shown_type(&weather.precipitation_type, run_judge), weather.reflectivity_dbz, weather.radial_velocity_ms.map_or("not stated".to_string(), |v| v.to_string())
            ),
            radial_velocity_ms: weather.radial_velocity_ms,
            // 2026-12-06: the measured reflectivity is kept as data, not only in the content text (WeatherCellsAbove reads it)
            properties: { let mut m = HashMap::from([("reflectivity_dbz".to_string(), serde_json::json!(weather.reflectivity_dbz))]); if not_stated::is_stated(&weather.precipitation_type) { m.insert("precipitation_type".to_string(), serde_json::json!(format!("{:?}", weather.precipitation_type))); } m },
            geo_location: Some((weather.center_location.0, weather.center_location.1, 0.0)),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/Weather/{}",
                project_id, graph_id, weather.pattern_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Validated,
            version: 1,
            keywords: { let mut k = vec!["weather".to_string()]; if not_stated::is_stated(&weather.precipitation_type) { k.push(format!("{:?}", weather.precipitation_type).to_lowercase()); } k },
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: wid,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // 2026-12-16: the model's target classes (infer_target_classifications: proposed, then voted strength-N) go BESIDE the stated `classification`, never over it; only with judging on.
    if run_judge {
        for (target_id, label) in executor.infer_target_classifications(&analysis.targets).await {
            let Some(&(_, nid)) = target_node_ids.iter().find(|(tid, _)| *tid == target_id) else { continue };
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == nid) {
                n.properties.insert("judged_class".to_string(), serde_json::json!(label));
                n.properties.insert("judged_class_basis".to_string(), serde_json::json!("model-proposed and confirmed by the strength-N yes/no (site radar:target_class); the stated classification is unchanged"));
            }
        }
    }
    let material_labels: HashMap<u64, String> = if run_judge { executor.infer_material_identities(&analysis.material_signatures).await.into_iter().collect() } else { HashMap::new() };

    // ── MATERIAL SIGNATURE NODES ──
    for sig in &analysis.material_signatures {
        let sid = node_id;
        nodes.push(RadarGraphNode {
            node_id: sid,
            node_type: RadarNodeType::MaterialSignature,
            content: format!(
                "Material sig: HH={:.1}dBsm VV={:.1}dBsm material={:?}",
                sig.hh_rcs_dbsm, sig.vv_rcs_dbsm, sig.inferred_material
            ),
            rcs_dbsm: Some(sig.hh_rcs_dbsm),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/Material/{}",
                project_id, graph_id, sig.signature_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Validated,
            version: 1,
            keywords: vec!["material".into(), "signature".into()],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        if let Some(label) = material_labels.get(&sig.signature_id) {
            if let Some(n) = nodes.last_mut() {
                n.properties.insert("judged_material".to_string(), serde_json::json!(label));
                n.properties.insert("judged_material_basis".to_string(), serde_json::json!("model-proposed and confirmed by the strength-N yes/no (site radar:material); the stated inferred_material is unchanged"));
            }
        }
        // Link material → target
        if let Some((_, target_nid)) = target_node_ids
            .iter()
            .find(|(tid, _)| *tid == sig.target_id)
        {
            edges.push(RadarGraphEdge {
                edge_id,
                from_node: *target_nid,
                to_node: sid,
                edge_type: RadarEdgeType::ReflectsWithMaterialSignature,
                weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt,
                version: 1,
                ..Default::default()
            });
            edge_id += 1;
        }
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: sid,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // ── 3D RADAR POINT CLOUD NODES ──
    if !analysis.point_cloud_3d.is_empty() {
        let pcl_root_id = node_id;
        nodes.push(RadarGraphNode {
            node_id: pcl_root_id,
            node_type: RadarNodeType::RadarPoint3D,
            content: format!(
                "Radar 3D point cloud: {} points",
                analysis.point_cloud_3d.len()
            ),
            materialized_path: Some(format!(
                "/Modalities/Radar/Project_{}/Graph_{}/PointCloud",
                project_id, graph_id
            )),
            provisional: false,
            provisional_status: ProvisionalStatus::Validated,
            version: 1,
            keywords: vec!["point-cloud".into(), "3d-reconstruction".into()],
            hotness_score: 0.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            ..Default::default()
        });
        edges.push(RadarGraphEdge {
            edge_id,
            from_node: root_id,
            to_node: pcl_root_id,
            edge_type: RadarEdgeType::Contains,
            weight: 1.0,
            provenance: EdgeProvenance::DerivedFromPrompt,
            version: 1,
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // CLUTTER REGIONS (2026-12-03): in the analysis, never graphed. `InterferesWith` is JUDGED: a target inside a region's range and azimuth interval is nominated.
    {
        for region in &analysis.clutter_regions {
            let rn = node_id;
            node_id += 1;
            nodes.push(RadarGraphNode { node_id: rn, node_type: RadarNodeType::ClutterRegion, content: format!("Clutter {} range {:.0}-{:.0}m azimuth {:.1}-{:.1}deg mean RCS {:.1}dB", not_stated::shown(&region.clutter_type), region.range_min_m, region.range_max_m, region.azimuth_min_deg, region.azimuth_max_deg, region.mean_rcs_db), materialized_path: Some(format!("/Modalities/Radar/Project_{}/Graph_{}/Clutter/{}", project_id, graph_id, region.region_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["radar".into(), "clutter".into()], hotness_score: 0.0, provenance: EdgeProvenance::DerivedFromPrompt, ..Default::default() });
            edges.push(RadarGraphEdge { edge_id, from_node: root_id, to_node: rn, edge_type: RadarEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            if !run_judge { continue; }
            for t in &analysis.targets {
                // an interval whose minimum exceeds its maximum wraps through north
                let Some(az) = t.azimuth_deg else { continue }; // no measured angle = cannot be placed in the region
                let in_azimuth = if region.azimuth_min_deg <= region.azimuth_max_deg { az >= region.azimuth_min_deg && az <= region.azimuth_max_deg } else { az >= region.azimuth_min_deg || az <= region.azimuth_max_deg };
                if !in_azimuth || t.range_m < region.range_min_m || t.range_m > region.range_max_m { continue; }
                let suffix = format!("/Target/{}", t.target_id);
                let Some(tn) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) else { continue };
                let q = format!(
                    "A radar target at range {:.0} m, azimuth {:.1} deg, RCS {:?} dBsm (None = not measured), SNR {:.1} dB lies inside a clutter region of type {} (range {:.0}-{:.0} m, azimuth {:.1}-{:.1} deg, \
                     mean RCS {:.1} dB). Does this clutter interfere with the measurement of this target?",
                    t.range_m, az, t.rcs_dbsm, t.snr_db, not_stated::shown(&region.clutter_type), region.range_min_m, region.range_max_m, region.azimuth_min_deg, region.azimuth_max_deg, region.mean_rcs_db);
                let ex = executor;
                let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                let record = judge::verdict_record("radar:interferes_with", "target inside the clutter region", &q, yes);
                if yes {
                    let mut properties = HashMap::new();
                    properties.insert("judgement".to_string(), record);
                    edges.push(RadarGraphEdge { edge_id, from_node: rn, to_node: tn, edge_type: RadarEdgeType::InterferesWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
    }

    // RANGE PROFILES (2026-12-03): in the analysis, never graphed. Each states the pulse it came from.
    {
        let mut pulse_nid: HashMap<u32, u64> = HashMap::new();
        let new_node = |nodes: &mut Vec<RadarGraphNode>, node_id: &mut u64, node_type: RadarNodeType, content: String, path: String| -> u64 {
            let id = *node_id;
            *node_id += 1;
            nodes.push(RadarGraphNode { node_id: id, node_type, content, materialized_path: Some(format!("/Modalities/Radar/Project_{}/Graph_{}/{}", project_id, graph_id, path)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["radar".into()], hotness_score: 0.0, provenance: EdgeProvenance::DerivedFromPrompt, ..Default::default() });
            id
        };
        let link = |edges: &mut Vec<RadarGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: RadarEdgeType| {
            edges.push(RadarGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
        };
        for profile in &analysis.pulse_compressed_profiles {
            let pn = new_node(&mut nodes, &mut node_id, RadarNodeType::RangeProfile, format!("Range profile {} resolution={:.2}m peak={:?}m", profile.profile_id, profile.range_resolution_m, profile.peak_range_m), format!("RangeProfile/{}", profile.profile_id));
            link(&mut edges, &mut edge_id, root_id, pn, RadarEdgeType::Contains);
            let pulse = match pulse_nid.get(&profile.pulse_index) {
                Some(&n) => n,
                None => {
                    let n = new_node(&mut nodes, &mut node_id, RadarNodeType::PulseSequence, format!("Pulse {}", profile.pulse_index), format!("Pulse/{}", profile.pulse_index));
                    link(&mut edges, &mut edge_id, root_id, n, RadarEdgeType::Contains);
                    pulse_nid.insert(profile.pulse_index, n);
                    n
                }
            };
            link(&mut edges, &mut edge_id, pn, pulse, RadarEdgeType::DerivedFromPulse);
        }
    }

    // STATED LINKS (2026-12-03): target → range profile it was detected in; product lineage. A name that matches no node gives no edge.
    {
        let by = |nodes: &Vec<RadarGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        let link = |edges: &mut Vec<RadarGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: RadarEdgeType, basis: &str| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(basis));
            edges.push(RadarGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for d in &analysis.stated_links.detections {
            let (Some(t), Some(p)) = (by(&nodes, format!("/Target/{}", d.target_id)), by(&nodes, format!("/RangeProfile/{}", d.profile_id))) else { continue };
            link(&mut edges, &mut edge_id, t, p, RadarEdgeType::DetectedAtRange, "stated detection in this range profile");
        }
        for r in &analysis.stated_links.lineage {
            let (Some(a), Some(b)) = (by(&nodes, format!("/{}", r.from)), by(&nodes, format!("/{}", r.to))) else { continue };
            // an unknown relation name gives no edge
            if r.relation == "DerivedFrom" { link(&mut edges, &mut edge_id, a, b, RadarEdgeType::DerivedFrom, &r.basis); }
            if r.relation == "VersionOf" { link(&mut edges, &mut edge_id, a, b, RadarEdgeType::VersionOf, &r.basis); }
            if r.relation == "RefinesTo" { link(&mut edges, &mut edge_id, a, b, RadarEdgeType::RefinesTo, &r.basis); }
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<RadarGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<RadarGraphNode>, edges: &mut Vec<RadarGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: RadarNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Radar/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(RadarGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(RadarGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: RadarEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<RadarGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: RadarEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(RadarGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for f in &analysis.stated_links.images_of {
            let (Some(img), Some(t)) = (by(&nodes, format!("/SAR/{}", f.image_id)), by(&nodes, format!("/Target/{}", f.target_id))) else { continue };
            link(&mut edges, &mut edge_id, img, t, RadarEdgeType::FormsImageOf, serde_json::json!("stated by the analysis"));
        }
        // AssociatedWeather: a target whose position lies within a weather pattern's stated extent (centre read as latitude, longitude) is NOMINATED, a yes/no decides
        if run_judge {
            for w in &analysis.weather_patterns {
                for t in &analysis.targets {
                    let Some((lat, lon, _)) = t.geo_location else { continue };
                    let north_km = (lat - w.center_location.0) * 110.54;
                    let east_km = (lon - w.center_location.1) * 111.32 * w.center_location.0.to_radians().cos();
                    if north_km.abs() > w.extent_km.1 as f64 / 2.0 || east_km.abs() > w.extent_km.0 as f64 / 2.0 { continue; }
                    let (Some(tn), Some(wn)) = (by(&nodes, format!("/Target/{}", t.target_id)), by(&nodes, format!("/Weather/{}", w.pattern_id))) else { continue };
                    let q = format!("A radar target at range {:.0} m lies {:.1} km north and {:.1} km east of the centre of a weather pattern of precipitation type {} ({:.1} dBZ, extent {:?} km). Is this target return associated with that weather?", t.range_m, north_km, east_km, not_stated::shown(&w.precipitation_type), w.reflectivity_dbz, w.extent_km);
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("radar:associated_weather", "target inside the weather pattern extent", &q, yes);
                    if yes { link(&mut edges, &mut edge_id, tn, wn, RadarEdgeType::AssociatedWeather, record); }
                }
            }
        }
    }

    // ── ZSEI HOOK 1: OnGraphCreated ──
    // (graph container registration happens in persist_radar_graph)
    // Register in /Modalities/Radar root container
    // F10 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): TRACKING FEEDBACK (evidence only). For every track (targets sharing a track_id, ordered by detection time) the next
    // range is PREDICTED from the last detection with its measured radial velocity (constant-velocity, positive = receding). An UNTRACKED detection whose time falls in
    // (last_t, last_t + 2 × the track's median Δt] and whose range is within the track's own gate (3 × the median |prediction residual| along the track, data-derived; tracks
    // with < 3 detections have no gate and nominate nothing) is listed on the target node as `candidate_track` — for review, never re-assigned automatically.
    {
        let mut tracks: HashMap<u64, Vec<&RadarTarget>> = HashMap::new();
        for t in &analysis.targets { if let Some(tid) = t.track_id { tracks.entry(tid).or_default().push(t); } }
        let mut cands: HashMap<u64, Vec<serde_json::Value>> = HashMap::new();
        for (tid, mut v) in tracks {
            v.retain(|t| t.detection_timestamp.is_some() && t.radial_velocity_ms.is_some()); // the prediction needs both measured
            v.sort_by(|a, b| a.detection_timestamp.partial_cmp(&b.detection_timestamp).unwrap_or(std::cmp::Ordering::Equal));
            if v.len() < 3 { continue; }
            let time = |t: &RadarTarget| t.detection_timestamp.unwrap_or_default(); // present: retained above
            let speed = |t: &RadarTarget| t.radial_velocity_ms.unwrap_or_default() as f64;
            let mut res: Vec<f64> = v.windows(2).map(|w| { let dt = time(w[1]) - time(w[0]); ((w[0].range_m as f64 + speed(w[0]) * dt) - w[1].range_m as f64).abs() }).collect();
            let mut dts: Vec<f64> = v.windows(2).map(|w| time(w[1]) - time(w[0])).collect();
            res.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); dts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let (gate, mdt) = (3.0 * res[res.len() / 2], dts[dts.len() / 2]); let last = v[v.len() - 1];
            for u in analysis.targets.iter().filter(|u| u.track_id.is_none()) {
                let Some(ut) = u.detection_timestamp else { continue };
                let dt = ut - time(last); if !(dt > 0.0 && dt <= 2.0 * mdt) { continue; }
                let pred = last.range_m as f64 + speed(last) * dt; let r = (u.range_m as f64 - pred).abs();
                if r <= gate { cands.entry(u.target_id).or_default().push(serde_json::json!({"track_id": tid, "predicted_range_m": pred, "residual_m": r, "gate_m": gate, "basis": "constant radial velocity from the last detection; gate = 3 × median track residual"})); }
            }
        }
        for n in nodes.iter_mut() { if let Some(path) = n.materialized_path.as_deref() { if let Some(id) = path.rsplit("/Target/").nth(0).filter(|_| path.contains("/Target/")).and_then(|x| x.parse::<u64>().ok()) { if let Some(c) = cands.get(&id) { n.properties.insert("candidate_track".to_string(), serde_json::json!(c)); } } } }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): TIME ORDER of the radar graph, derived from the nodes' own measured timestamps: for every node kind with >= 2 timestamped nodes, consecutive nodes of that kind (by timestamp) get `Precedes` and the stored inverse `TemporalFollows` (inbound reachability). `TemporalPrecedes` is the same relation as `Precedes` under another name and is reserved (not duplicated); `PartOf` is carried by `TracksTarget`/Contains.
    {
        let mut by_kind: HashMap<String, Vec<(f64, u64)>> = HashMap::new();
        for n in &nodes { if let Some(t) = n.timestamp { by_kind.entry(format!("{:?}", n.node_type)).or_default().push((t, n.node_id)); } }
        for (_, mut v) in by_kind { v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)); for w in v.windows(2) {
            edges.push(RadarGraphEdge { edge_id, from_node: w[0].1, to_node: w[1].1, edge_type: RadarEdgeType::Precedes, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            edges.push(RadarGraphEdge { edge_id, from_node: w[1].1, to_node: w[0].1, edge_type: RadarEdgeType::TemporalFollows, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } }
    }

    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&RadarGraph {
        zero_shot_relations: vec![],
        zero_shot_rejected: vec![],
        graph_id,
        project_id,
        source_description: analysis.source_description.clone(),
        nodes: nodes.clone(),
        edges: edges.clone(),
        root_node_id: root_id,
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition {
            from: GraphStateType::Created,
            to: GraphStateType::Created,
            timestamp: now.clone(),
            triggered_by_step: None,
        }],
        created_at: now.clone(),
        updated_at: now.clone(),
        version: 1,
        version_notes: vec![VersionNote {
            version: 1,
            note: format!(
                "Graph created: {} targets, {} tracks, {} SAR images",
                analysis.targets.len(),
                analysis.target_tracks.len(),
                analysis.sar_images.len()
            ),
            step_index: None,
            timestamp: now.clone(),
            change_type: ChangeType::Created,
        }],
    });
    if let Err(e) = created_save {
        eprintln!("radar create_graph: initial save_graph failed for graph {}: {e}", graph_id);
        save_error.get_or_insert(format!("initial save_graph: {e}"));
    }

    // ── ZSEI HOOK 2: OnInferRelationships ──
    // LLM zero-shot: discover additional semantic relationships
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the
    // edges this block makes.
    let (inferred_edges, zs) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    for (from_id, to_id, edge_type, reason) in inferred_edges {
        if nodes.iter().any(|n| n.node_id == from_id) && nodes.iter().any(|n| n.node_id == to_id) {
            edges.push(RadarGraphEdge {
                edge_id,
                from_node: from_id,
                to_node: to_id,
                edge_type,
                weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook,
                version: 1,
                properties: {
                    let mut p = HashMap::new();
                    p.insert("inferred_reason".into(), serde_json::json!(reason));
                    p
                },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── ZSEI HOOK 3: OnEdgeCompletion ──
    // Update hotness_scores on nodes with high edge degree
    let mut edge_counts: HashMap<u64, u32> = HashMap::new();
    for edge in &edges {
        *edge_counts.entry(edge.from_node).or_insert(0) += 1;
        *edge_counts.entry(edge.to_node).or_insert(0) += 1;
    }
    let max_edges = edge_counts.values().copied().max().unwrap_or(1) as f32;
    for node in &mut nodes {
        if let Some(&count) = edge_counts.get(&node.node_id) {
            let _ = count as f32 / max_edges; /* 2026-11-26: graph degree (x 0.2) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }

    // Save final graph
    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = RadarGraph {
        zero_shot_relations: zs_accepted,
        zero_shot_rejected: zs_rejected,
        graph_id,
        project_id,
        source_description: analysis.source_description.clone(),
        nodes: nodes.clone(),
        edges: edges.clone(),
        root_node_id: root_id,
        state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition {
            from: GraphStateType::Created,
            to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
            timestamp: now.clone(),
            triggered_by_step: None,
        }],
        created_at: now.clone(),
        updated_at: now.clone(),
        version: 1,
        version_notes: vec![VersionNote {
            version: 1,
            note: if run_judge {
                format!("Semantic enrichment complete: {} nodes, {} edges", nodes.len(), edges.len())
            } else {
                format!("{}: {} nodes, {} edges", graph_enrich::STRUCTURAL_NOTE, nodes.len(), edges.len())
            },
            step_index: None,
            timestamp: now.clone(),
            change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created },
        }],
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }

    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("radar create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("radar", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => RadarModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => RadarModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_radar_graph(&mut final_graph).await {
        eprintln!("radar persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }

    RadarModalityOutput {
        success: true,
        graph_id: Some(final_graph.graph_id),
        graph: Some(final_graph),
        save_error,
        ..Default::default()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS PIPELINE
// ─────────────────────────────────────────────────────────────────────────────

async fn analyze_radar_data(
    executor: &PipelineExecutor,
    data: RadarDataSource,
    extract_targets: bool,
    extract_weather: bool,
    extract_velocity: bool,
    extract_sar: bool,
    extract_polarimetry: bool,
) -> RadarModalityOutput {
    if let RadarDataSource::RawIQFile { file_path, sample_rate_hz, carrier_freq_hz, channels, frame: Some(layout) } = &data {
        return match vitals::analyze(file_path, *sample_rate_hz, *carrier_freq_hz, *channels as usize, layout) {
            Ok(v) => RadarModalityOutput { success: true, analysis: Some(RadarAnalysisResult {
                analysis_id: executor.generate_id(), carrier_freq_hz: *carrier_freq_hz, prf_hz: (layout.chirps_per_frame as f64 / layout.frame_period_s) as f32,
                source_description: format!("RawIQ: {file_path}"), vital_signs: Some(v), ..Default::default() }), ..Default::default() },
            Err(e) => RadarModalityOutput { success: false, error: Some(e), ..Default::default() },
        };
    }
    // HONESTY (audit X3): used to return a description-only analysis with `success: true`; an analysis that did not run FAILS.
    // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
    // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
    let source_description = match &data {
        RadarDataSource::RawIQFile {
            file_path,
            carrier_freq_hz,
            sample_rate_hz,
            ..
        } => format!(
            "Raw IQ: {} fc={:.3}GHz fs={:.1}MHz",
            file_path,
            carrier_freq_hz / 1e9,
            sample_rate_hz / 1e6
        ),
        RadarDataSource::RangeDopplerFile {
            file_path,
            range_resolution_m,
            velocity_resolution_ms,
            ..
        } => format!(
            "RDM: {} rr={:.1}m vr={:.2}m/s",
            file_path, range_resolution_m, velocity_resolution_ms
        ),
        RadarDataSource::SARFile {
            file_path, format, ..
        } => format!("SAR: {} {:?}", file_path, format),
        RadarDataSource::WeatherRadarFile {
            file_path, format, ..
        } => format!("Weather radar: {} {:?}", file_path, format),
        RadarDataSource::LiveStream {
            endpoint,
            radar_mode,
        } => format!("Live stream: {} {:?}", endpoint, radar_mode),
        RadarDataSource::MultiFile { files, .. } => {
            format!("Multi-file dataset: {} files", files.len())
        }
    };
    return RadarModalityOutput { success: false, error: Some(format!("{} — received: {}", "radar analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a radar analysis provider (MCP) to enable it", source_description)), ..Default::default() };
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: RadarModalityAction) -> Result<RadarModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: RadarModalityOutput) -> RadarModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = RadarAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.pulse_result { a.pulse_compressed_profiles.push(v.clone()); any = true; }
    if let Some(v) = &out.sar_image { a.sar_images.push(v.clone()); any = true; }
    if let Some(v) = out.track_updates.as_ref().filter(|v| !v.is_empty()) { a.target_tracks.extend(v.iter().cloned()); any = true; }
    if let Some(v) = out.weather_result.as_ref().filter(|v| !v.is_empty()) { a.weather_patterns.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: RadarModalityAction) -> Result<RadarModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        RadarModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(RadarModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(RadarModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        RadarModalityAction::Measure { detections, items } => Ok(RadarModalityOutput { success: true, measured: Some(measure_radar(&detections, &items)), ..Default::default() }),
        RadarModalityAction::Analyze {
            data,
            extract_targets,
            extract_weather,
            extract_velocity,
            extract_sar,
            extract_polarimetry,
        } => Ok(analyze_radar_data(
            &executor,
            data,
            extract_targets,
            extract_weather,
            extract_velocity,
            extract_sar,
            extract_polarimetry,
        )
        .await),

        RadarModalityAction::CreateGraph {
            analysis,
            project_id,
            judge: run_judge,
        } => Ok(create_graph(&executor, analysis, project_id, run_judge).await),
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        RadarModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        RadarModalityAction::UpdateGraph {
            graph_id,
            new_measurements,
            project_id,
        } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let initial_nodes = graph.nodes.len();

            // Add new detection nodes
            let mut next_node_id = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_edge_id = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;

            for measurement in &new_measurements {
                for detection in &measurement.detections {
                    graph.nodes.push(RadarGraphNode {
                        node_id: next_node_id,
                        node_type: RadarNodeType::RadarTarget,
                        content: format!(
                            "Updated detection: range={:.0}m vel={:.1}m/s rcs={:.1}dBsm",
                            detection.range_m, detection.velocity_ms, detection.rcs_dbsm
                        ),
                        range_m: Some(detection.range_m),
                        azimuth_deg: Some(detection.azimuth_deg),
                        rcs_dbsm: Some(detection.rcs_dbsm),
                        radial_velocity_ms: Some(detection.velocity_ms),
                        timestamp: Some(detection.timestamp),
                        provisional: false,
                        provisional_status: ProvisionalStatus::Validated,
                        version: 1,
                        keywords: vec!["target".into(), "updated".into()],
                        hotness_score: 0.0,
                        provenance: EdgeProvenance::DerivedFromPrompt,
                        ..Default::default()
                    });
                    graph.edges.push(RadarGraphEdge {
                        edge_id: next_edge_id,
                        from_node: graph.root_node_id,
                        to_node: next_node_id,
                        edge_type: RadarEdgeType::Contains,
                        weight: 1.0,
                        provenance: EdgeProvenance::DerivedFromPrompt,
                        version: 1,
                        ..Default::default()
                    });
                    next_edge_id += 1;
                    next_node_id += 1;
                }
            }

            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!(
                    "Updated with {} new measurements ({} new nodes)",
                    new_measurements.len(),
                    graph.nodes.len() - initial_nodes
                ),
                step_index: None,
                timestamp: now,
                change_type: ChangeType::Updated,
            });

            executor.save_graph(&graph)?;
            Ok(RadarModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                ..Default::default()
            })
        }

        RadarModalityAction::ProcessPulse {
            raw_pulse,
            carrier_freq_hz,
            bandwidth_hz,
            pulse_duration_us,
            sample_rate_hz,
        } => {
            let _ = (&raw_pulse, carrier_freq_hz, bandwidth_hz, pulse_duration_us, sample_rate_hz);
            // HONEST: the previous body returned a tapered |x| envelope labelled as pulse compression (not a matched
            // filter). Use RangeDopplerCfar, which does a real range FFT / matched processing on explicit IQ.
            Err("PulseCompression is not implemented; use RangeDopplerCfar (explicit IQ, wavelength, PRI)".to_string())
        }

        RadarModalityAction::FormSARImage {
            pulses,
            platform_positions,
            scene_center,
            resolution_m,
        } => {
            let _ = (&pulses, &platform_positions, &scene_center, resolution_m);
            // HONEST: no SAR formation algorithm exists here; the previous body returned an image record with
            // invented extent/incidence/polarization and no pixels.
            Err("FormSARImage is not implemented (no back-projection / omega-k)".to_string())
        }

        RadarModalityAction::TrackTargets {
            graph_id,
            new_detections,
            frame_timestamp,
        } => {
            let graph = executor.load_graph(graph_id)?;
            // Tracks are created Tentative from new detections only: NO association/filtering (JPDA/MHT/Kalman) is performed
            let tracks: Vec<TargetTrack> = new_detections
                .iter()
                .map(|det| TargetTrack {
                    track_id: executor.generate_id(),
                    target_ids: vec![],
                    track_state: TrackState::Tentative,
                    positions: vec![TrackPosition {
                        timestamp: frame_timestamp,
                        lat: None,
                        lon: None,
                        alt_m: det.range_m * det.elevation_deg.to_radians().sin(),
                        range_m: det.range_m,
                        azimuth_deg: det.azimuth_deg,
                    }],
                    velocity_ms: (det.velocity_ms, 0.0, 0.0),
                    course_deg: det.azimuth_deg,
                    speed_ms: det.velocity_ms.abs(),
                    predicted_position: None,
                    first_detection: frame_timestamp,
                    last_update: frame_timestamp,
                    quality: TrackQuality::Low,
                })
                .collect();

            Ok(RadarModalityOutput {
                success: true,
                track_updates: Some(tracks),
                ..Default::default()
            })
        }

        RadarModalityAction::BeamformArray {
            element_data,
            element_positions,
            steering_angles,
            wavelength_m,
        } => {
            // Delay-and-sum beamforming
            let n_elements = element_data.len();
            let n_angles = steering_angles.len();
            let n_samples = element_data.first().map(|e| e.len()).unwrap_or(0);
            let mut beamformed = vec![vec![0.0f32; n_samples]; n_angles];

            for (ai, (az_deg, el_deg)) in steering_angles.iter().enumerate() {
                let az_rad = az_deg * std::f32::consts::PI / 180.0;
                let el_rad = el_deg * std::f32::consts::PI / 180.0;
                let steering_vec: Vec<f32> = element_positions
                    .iter()
                    .map(|(x, y, z)| {
                        let phase = 2.0 * std::f32::consts::PI / wavelength_m
                            * (x * az_rad.cos() * el_rad.cos()
                                + y * az_rad.sin() * el_rad.cos()
                                + z * el_rad.sin());
                        phase
                    })
                    .collect();

                for si in 0..n_samples {
                    let sum: f32 = element_data
                        .iter()
                        .zip(steering_vec.iter())
                        .map(|(elem, phase)| {
                            let v = elem.get(si).copied().unwrap_or(0.0);
                            v * phase.cos()
                        })
                        .sum::<f32>()
                        / n_elements as f32;
                    beamformed[ai][si] = sum;
                }
            }

            Ok(RadarModalityOutput {
                success: true,
                beamformed_data: Some(beamformed),
                ..Default::default()
            })
        }

        RadarModalityAction::ProcessWeather {
            reflectivity_dbz,
            doppler_velocity,
            dual_pol_data,
            range_resolution_m,
            azimuth_resolution_deg,
        } => {
            let mut weather_patterns = Vec::new();
            // CFAR-style threshold for precipitation cells
            let threshold_dbz = 20.0f32;
            for (ri, row) in reflectivity_dbz.iter().enumerate() {
                for (ai, &z) in row.iter().enumerate() {
                    if z > threshold_dbz {
                        let velocity = doppler_velocity.get(ri).and_then(|r| r.get(ai)).copied();
                        let lat = ri as f64 * range_resolution_m as f64 / 111000.0;
                        let lon = ai as f64 * azimuth_resolution_deg as f64;
                        weather_patterns.push(WeatherPattern {
                            pattern_id: executor.generate_id(),
                            reflectivity_dbz: z,
                            radial_velocity_ms: velocity,
                            spectrum_width_ms: None,
                            differential_reflectivity_db: dual_pol_data.as_ref().and_then(|d| zdr_db(d, ri, ai)),
                            specific_diff_phase_deg_km: None,
                            correlation_coefficient: None, // needs complex (I/Q) samples per channel
                            precipitation_type: if z > 50.0 {
                                PrecipitationType::Hail
                            } else if z > 35.0 {
                                PrecipitationType::Rain
                            } else {
                                PrecipitationType::Drizzle
                            },
                            center_location: (lat, lon),
                            extent_km: (range_resolution_m / 1000.0, azimuth_resolution_deg),
                        });
                    }
                }
            }
            Ok(RadarModalityOutput {
                success: true,
                weather_result: Some(weather_patterns),
                ..Default::default()
            })
        }

        RadarModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                RadarGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph
                        .edges
                        .iter()
                        .filter(|e| e.to_node == node_id)
                        .collect();
                    let outgoing: Vec<_> = graph
                        .edges
                        .iter()
                        .filter(|e| e.from_node == node_id)
                        .collect();
                    serde_json::json!({ "node": node, "incoming_edges": incoming, "outgoing_edges": outgoing })
                }
                RadarGraphQuery::TracksInRegion {
                    lat_min,
                    lat_max,
                    lon_min,
                    lon_max,
                } => {
                    let tracks: Vec<_> = graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(n.node_type, RadarNodeType::TargetTrack))
                        .filter(|n| {
                            n.geo_location
                                .map(|(lat, lon, _)| {
                                    lat >= lat_min
                                        && lat <= lat_max
                                        && lon >= lon_min
                                        && lon <= lon_max
                                })
                                .unwrap_or(false)
                        })
                        .collect();
                    serde_json::json!({ "tracks": tracks })
                }
                RadarGraphQuery::TargetsByClassification { classification } => {
                    let targets: Vec<_> = graph
                        .nodes
                        .iter()
                        .filter(|n| n.classification.as_deref() == Some(&classification))
                        .collect();
                    serde_json::json!({ "targets": targets })
                }
                RadarGraphQuery::VelocityVectorsAbove { speed_ms } => {
                    let vels: Vec<_> = graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(n.node_type, RadarNodeType::VelocityVector))
                        .filter(|n| {
                            n.radial_velocity_ms
                                .map(|v| v.abs() > speed_ms)
                                .unwrap_or(false)
                        })
                        .collect();
                    serde_json::json!({ "velocity_vectors": vels })
                }
                RadarGraphQuery::WeatherCellsAbove { reflectivity_dbz } => {
                    // 2026-12-06 (register: an ignored input): the threshold was never read — every weather cell was returned. A cell is kept
                    // when its stated reflectivity is at or above the threshold; a cell of a graph built before the value was kept as data
                    // states none and is counted, never taken as above or below.
                    let (cells, _below): (Vec<_>, Vec<_>) = graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(n.node_type, RadarNodeType::WeatherCell))
                        .partition(|n| n.properties.get("reflectivity_dbz").and_then(|v| v.as_f64()).map_or(false, |z| z >= reflectivity_dbz as f64));
                    let not_stated = graph.nodes.iter().filter(|n| matches!(n.node_type, RadarNodeType::WeatherCell) && !n.properties.contains_key("reflectivity_dbz")).count();
                    serde_json::json!({ "weather_cells": cells, "reflectivity_dbz_min": reflectivity_dbz, "cells_above": cells.len(), "cells_without_stated_reflectivity": not_stated })
                }
                RadarGraphQuery::MaterialSignatures => {
                    let sigs: Vec<_> = graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(n.node_type, RadarNodeType::MaterialSignature))
                        .collect();
                    serde_json::json!({ "material_signatures": sigs })
                }
                RadarGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                RadarGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
                RadarGraphQuery::CrossModalLinks { node_id } => {
                    let cross: Vec<_> = graph
                        .edges
                        .iter()
                        .filter(|e| {
                            (e.from_node == node_id || e.to_node == node_id)
                                && matches!(
                                    e.edge_type,
                                    RadarEdgeType::ContributesTo3DGeometry
                                        | RadarEdgeType::FeedsKinematicModel
                                        | RadarEdgeType::PlottedOnGeoMap
                                        | RadarEdgeType::MaterialCrossValidatedWith
                                        | RadarEdgeType::IdentifiesChemicalComposition
                                        | RadarEdgeType::InterferesWithEM
                                        | RadarEdgeType::ProvidesToControlSystem
                                )
                        })
                        .collect();
                    serde_json::json!({ "links": cross })
                }
                RadarGraphQuery::SARFeaturesInRegion {
                    pixel_x_min,
                    pixel_x_max,
                    pixel_y_min,
                    pixel_y_max,
                } => {
                    // 2026-12-06 (register: an ignored input): the bounds were never read — every SAR feature was returned. A feature is
                    // kept when its stated pixel lies inside the bounds; a feature of a graph built before the position was kept as data
                    // states none and is counted.
                    let (features, _outside): (Vec<_>, Vec<_>) = graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(n.node_type, RadarNodeType::SARFeatureNode))
                        .partition(|n| n.properties.get("pixel_x").and_then(|v| v.as_u64()).zip(n.properties.get("pixel_y").and_then(|v| v.as_u64()))
                            .map_or(false, |(x, y)| x >= pixel_x_min as u64 && x <= pixel_x_max as u64 && y >= pixel_y_min as u64 && y <= pixel_y_max as u64));
                    let not_stated = graph.nodes.iter().filter(|n| matches!(n.node_type, RadarNodeType::SARFeatureNode) && (!n.properties.contains_key("pixel_x") || !n.properties.contains_key("pixel_y"))).count();
                    serde_json::json!({
                        "sar_features": features,
                        "bounds": { "pixel_x": [pixel_x_min, pixel_x_max], "pixel_y": [pixel_y_min, pixel_y_max] },
                        "features_inside": features.len(),
                        "features_without_stated_position": not_stated,
                    })
                }
                RadarGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) })
            };
            Ok(RadarModalityOutput {
                success: true,
                query_result: Some(result),
                ..Default::default()
            })
        }

        RadarModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(RadarModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                ..Default::default()
            })
        }

        RadarModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                RadarSemanticHook::OnGraphCreated | RadarSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        // no self-loop, and no second copy of an edge already there
                        if from == to || graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) { continue; }
                        if graph.nodes.iter().any(|n| n.node_id == from)
                            && graph.nodes.iter().any(|n| n.node_id == to)
                        {
                            graph.edges.push(RadarGraphEdge {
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
                RadarSemanticHook::OnEdgeCompletion => {
                    // Verify endpoints, update hotness
                    let valid_ids: std::collections::HashSet<u64> =
                        graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| {
                        valid_ids.contains(&e.from_node) && valid_ids.contains(&e.to_node)
                    });
                }
                RadarSemanticHook::OnCrossModalityLink {
                    target_modality,
                    target_graph_id,
                } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(RadarModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    // Register cross-modal edge in ZSEI global index
                    graph.state = GraphStateType::CrossLinked;
                    graph.version_notes.push(VersionNote {
                        version: graph.version + 1,
                        note: format!(
                            "Cross-linked to {} (graph {})",
                            target_modality, target_graph_id
                        ),
                        step_index: None,
                        timestamp: now.clone(),
                        change_type: ChangeType::CrossLinked,
                    });
                    graph.version += 1;
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(RadarModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                ..Default::default()
            })
        }

        RadarModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The radar formats (GeoTIFF, KML, GeoJSON, CfRadial, NEXRAD, detection tables, NPZ, ASTERIX, CoT …) need
            // pulses, plots or positions the stored graph does not hold: they still fail below, by name.
            if matches!(format, RadarExportFormat::GraphML | RadarExportFormat::Cytoscape_JSON | RadarExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { RadarExportFormat::GraphML => graph_export::View::GraphML, RadarExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("radar", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => RadarModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => RadarModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(RadarModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no pulses, plots or positions for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let graph = executor.load_graph(graph_id)?;
            let export_path = format!("/tmp/radar_export_{}_{:?}.dat", graph_id, format);
            // NOT IMPLEMENTED: no file is written.
            let _ = (&graph, &export_path);
            Err("ExportProduct is not implemented: no file was written".to_string())
        }

        RadarModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("radar", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(RadarModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(RadarModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        RadarModalityAction::HeadlessProcess {
            graph_id,
            operations,
        } => {
            let mut graph = executor.load_graph(graph_id)?;
            // Execute operations without rendering
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    RadarOperation::ExportTargets => { not_done.push("ExportTargets: not implemented (its body was empty; it used to count as success)".to_string()); }
                    RadarOperation::UpdateTrack { track_id } => { let _ = (&track_id,); not_done.push("UpdateTrack: not implemented (its body was empty; it used to count as success)".to_string()); }
                    RadarOperation::ReprocessPulse { pulse_id } => { let _ = (&pulse_id,); not_done.push("ReprocessPulse: not implemented (its body was empty; it used to count as success)".to_string()); }
                    RadarOperation::RefineWeatherCells => { not_done.push("RefineWeatherCells: not implemented (its body was empty; it used to count as success)".to_string()); }
                    RadarOperation::CrossMatchWith3D { graph_id_3d } => { let _ = (&graph_id_3d,); not_done.push("CrossMatchWith3D: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                }
            }
            executor.save_graph(&graph)?;
            Ok(RadarModalityOutput {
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
        eprintln!("Usage: radar_sensing --input '<json>'");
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
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): real.rs WIRED — its native handler (RangeDopplerCfar) was written (c5af961) but the module was never declared, so the
    // action this crate's own messages point to could not run. It answers only its own action types; everything else falls through to the typed dispatch.
    if let Some(out) = real::try_handle(&input_json) { println!("{}", cfar_with_analysis(&out)); return; }
    // RAW-DATA DESIGN LADDER (2026-10-16): `data: RadarDataSource` is a
    // required, non-Option field with no "no data" variant, so a text-only
    // mention of radar (no real attached data file) would otherwise fail
    // the strongly-typed parse below with a raw, low-level serde error
    // ("missing field `data`") — technically honest, never fabricates
    // success, but an accidental side effect rather than a deliberate
    // response. Refuse cleanly instead, before the generic parse runs.
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let is_analyze = probe.get("type").and_then(|t| t.as_str()) == Some("Analyze");
        let has_data = probe.get("data").map(|d| !d.is_null()).unwrap_or(false);
        if is_analyze && !has_data {
            println!(
                "{}",
                serde_json::json!({"success": false, "error": "No raw radar data provided — this call appears to be a text-only mention with no attached data file; real radar analysis requires an actual data file"})
            );
            std::process::exit(1);
        }
    }
    let input: RadarModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({"success": false, "error": format!("Parse error: {}", e)})
            );
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(output) => {
            println!(
                "{}",
                serde_json::to_string(&output)
                    .unwrap_or_else(|_| r#"{"success":false,"error":"serialize error"}"#.into())
            );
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

// ===== K14 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): native per-span `Measure` — same contract as the audio/EEG Measure: spans in, measured descriptors out, `too_short`/`empty`/`invalid` reported (never padded, never invented). =====
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureSpan { pub id: String, pub start_s: f64, pub end_s: f64 }
#[allow(dead_code)]
fn mz_q(v: &mut Vec<f64>, p: f64) -> serde_json::Value { if v.is_empty() { return serde_json::Value::Null; } v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); serde_json::json!(v[(((v.len() - 1) as f64) * p) as usize]) }

/// The native CFAR output also as a `CreateGraph`-ready analysis (2026-12-03). Only what was measured: a target per detection that has a RANGE (needs sample rate and chirp slope),
/// with SNR and — when wavelength and PRI were given — radial velocity; azimuth, elevation, RCS and time are absent. Range profiles (one per chirp, power per range bin) when
/// sample rate, slope and PRI are given; a profile's timestamp is seconds from the first chirp. A detection comes from the Doppler transform over ALL chirps, so it is linked to
/// no single profile. The output is returned unchanged when it is not a successful CFAR result.
fn cfar_with_analysis(out: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(out) else { return out.to_string() };
    if v["success"] != serde_json::Value::Bool(true) { return out.to_string(); }
    let number = |x: &serde_json::Value| x.as_f64().map(|n| n as f32);
    let targets: Vec<RadarTarget> = v["graph"]["nodes"].as_array().cloned().unwrap_or_default().iter()
        .filter(|n| n["kind"] == "RadarDetection" || n["type"] == "RadarDetection")
        .filter_map(|n| {
            let a = &n["attributes"];
            Some((number(&a["range_m"])?, number(&a["snr_db"])?, number(&a["radial_velocity_mps"])))
        })
        .enumerate()
        .map(|(i, (range_m, snr_db, velocity))| RadarTarget { target_id: i as u64 + 1, range_m, snr_db, radial_velocity_ms: velocity, ..Default::default() })
        .collect();
    let spacing = v["range_profiles"]["bin_spacing_m"].as_f64();
    let pri = v["range_profiles"]["pri_s"].as_f64();
    let mut profiles: Vec<RangeProfile> = Vec::new();
    if let (Some(spacing), Some(pri)) = (spacing, pri) {
        for (i, row) in v["range_profiles"]["power_db"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let samples: Vec<f32> = row.as_array().map(|r| r.iter().filter_map(number).collect()).unwrap_or_default();
            let peak = samples.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| (k as f64 * spacing) as f32);
            profiles.push(RangeProfile { profile_id: i as u64 + 1, pulse_index: i as u32, range_samples: samples, range_resolution_m: spacing as f32, peak_range_m: peak, timestamp: i as f64 * pri });
        }
    }
    if let Some(o) = v.as_object_mut() { o.remove("range_profiles"); }
    if !targets.is_empty() || !profiles.is_empty() {
        let analysis = RadarAnalysisResult { source_description: "native range-Doppler CA-CFAR (RangeDopplerCfar); azimuth, elevation, RCS and detection time not measured".to_string(), targets, pulse_compressed_profiles: profiles, ..Default::default() };
        v["analysis"] = serde_json::to_value(analysis).unwrap_or(serde_json::Value::Null);
    }
    v.to_string()
}

#[cfg(test)]
mod cfar_analysis_tests {
    use super::*;
    #[test]
    fn targets_carry_only_measured_values_and_profiles_their_pulse() {
        let out = serde_json::json!({ "success": true, "graph": { "nodes": [ { "kind": "RadarDetection", "attributes": { "range_m": 12.5, "snr_db": 20.0, "radial_velocity_mps": -1.5 } }, { "kind": "RadarDetection", "attributes": { "snr_db": 9.0 } } ] },
            "range_profiles": { "bin_spacing_m": 2.0, "pri_s": 0.001, "power_db": [[0.0, 3.0, 1.0], [5.0, 0.0, 0.0]] } });
        let v: serde_json::Value = serde_json::from_str(&cfar_with_analysis(&out.to_string())).unwrap();
        let a: RadarAnalysisResult = serde_json::from_value(v["analysis"].clone()).unwrap();
        assert_eq!(a.targets.len(), 1, "a detection without a range is not a target");
        assert_eq!((a.targets[0].range_m, a.targets[0].radial_velocity_ms, a.targets[0].azimuth_deg, a.targets[0].rcs_dbsm), (12.5, Some(-1.5), None, None));
        assert_eq!(a.pulse_compressed_profiles.iter().map(|p| (p.pulse_index, p.peak_range_m)).collect::<Vec<_>>(), vec![(0, Some(2.0)), (1, Some(0.0))]);
        assert!(v.get("range_profiles").is_none());
        assert_eq!(cfar_with_analysis("{\"success\":false}"), "{\"success\":false}");
    }
}

/// Radar spans (detections inside [start, end) by detection timestamp): count and rate, range / radial-velocity / RCS / SNR quantiles (p10, p50, p90, min, max), azimuth extent.
fn measure_radar(dets: &[RadarDetection], items: &[MeasureSpan]) -> serde_json::Value {
    let mut out = Vec::new();
    for it in items {
        let d: Vec<&RadarDetection> = dets.iter().filter(|x| x.timestamp >= it.start_s && x.timestamp < it.end_s).collect();
        if d.is_empty() { out.push(serde_json::json!({ "id": it.id, "status": "empty", "n": 0 })); continue; }
        let col = |f: &dyn Fn(&RadarDetection) -> f64| -> serde_json::Value { let mut v: Vec<f64> = d.iter().map(|x| f(x)).filter(|x| x.is_finite()).collect(); let (lo, hi) = (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)); serde_json::json!({ "min": lo, "p10": mz_q(&mut v, 0.1), "p50": mz_q(&mut v, 0.5), "p90": mz_q(&mut v, 0.9), "max": hi }) };
        let (az_lo, az_hi) = (d.iter().map(|x| x.azimuth_deg as f64).fold(f64::INFINITY, f64::min), d.iter().map(|x| x.azimuth_deg as f64).fold(f64::NEG_INFINITY, f64::max));
        let dur = (it.end_s - it.start_s).max(1e-9);
        out.push(serde_json::json!({ "id": it.id, "status": "ok", "n": d.len(), "detections_per_s": d.len() as f64 / dur, "range_m": col(&|x| x.range_m as f64), "radial_velocity_ms": col(&|x| x.velocity_ms as f64), "rcs_dbsm": col(&|x| x.rcs_dbsm as f64), "snr_db": col(&|x| x.snr_db as f64), "azimuth_deg": { "min": az_lo, "max": az_hi } }));
    }
    serde_json::json!({ "spans": out, "method": "quantiles over the detections of each span (nearest-rank), no filtering beyond finite values" })
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(RadarModalityOutput { success: true, pulse_result: Some(RangeProfile::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.pulse_compressed_profiles.len(), 1);
        assert!(results_as_analysis(RadarModalityOutput { success: false, pulse_result: Some(RangeProfile::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(RadarModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod zdr_tests {
    #[test]
    fn zdr_is_formed_only_from_stated_units() {
        let d = |u: Option<&str>, h: f32, v: f32| super::DualPolData { hh: vec![vec![h]], vv: vec![vec![v]], hv: vec![], vh: vec![], units: u.map(str::to_string) };
        assert_eq!(super::zdr_db(&d(Some("db"), 42.0, 40.5), 0, 0), Some(1.5));
        assert!((super::zdr_db(&d(Some("linear_power"), 100.0, 10.0), 0, 0).unwrap() - 10.0).abs() < 1e-5, "ten times the power is 10 dB");
        assert_eq!(super::zdr_db(&d(None, 42.0, 40.5), 0, 0), None);
        assert_eq!(super::zdr_db(&d(Some("db"), 1.0, 1.0), 1, 0), None, "no such gate");
    }
}
