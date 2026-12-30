//! ThermalSensing — Pipeline #114
//!
//! Thermal infrared imaging and analysis: temperature mapping, heat source
//! detection, material state identification, anomaly detection, thermal
//! gradient analysis, and emissivity characterization.
//!
//! DISTINCT FROM:
//!   - Image (102): RGB measures reflected visible light; thermal measures
//!     emitted IR radiation (8–14 µm LWIR, 3–5 µm MWIR). No visible light
//!     required. Temperature is derived, not color.
//!   - Hyperspectral (126): HSI covers reflectance across hundreds of bands;
//!     thermal is emission-based single/few-band, physics is Planck's law.
//!
//! CROSS-LINKS:
//!   102 (Image)   → visual + thermal overlay (same scene)
//!   109 (3D)      → thermal texture mapped onto 3D geometry
//!   111 (Bio)     → metabolic heat signatures, fever/hypothermia
//!   113 (Haptic)  → contact heat transfer
//!   115 (Depth)   → thermal + depth → thermally-aware 3D
//!   117 (Geo)     → thermal maps on geographic canvas
//!   118 (EM)      → thermal emissivity correlates with spectral
//!   121 (Kine)    → friction heat from joints
//!   122 (Control) → thermal feedback in control loops
//!   124 (Radar)   → radar + thermal target fusion
//!   126 (Hyper)   → emissivity cross-validates spectral
//!
//! STORAGE: ZSEI containers under /Modalities/Thermal/

#[path = "../../shared/exif.rs"]
mod exif;
#[path = "../../shared/nan_null.rs"]
mod nan_null;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/graph_export.rs"]
mod graph_export; // 2026-12-05: GraphML / Cytoscape JSON / TSV views of a stored graph (ExportProduct)
#[path = "../../shared/link_handler.rs"]
mod link_handler;
mod flir;   // 2026-12-14: native FLIR radiometric JPEG reader (counts + calibration → kelvin)

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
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
mod region_links; // 2026-12-16: contact and containment between grid regions
mod real;   // 2026-11-26: native handlers (see the dispatch hook in main())

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ThermalModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    Analyze {
        data: ThermalDataSource,
        detect_hotspots: bool,
        detect_coldspots: bool,
        compute_gradients: bool,
        classify_materials: bool,
        detect_anomalies: bool,
    },
    CreateGraph {
        analysis: ThermalAnalysisResult,
        project_id: u64,
        /// judge nominated relationships (the host sets it)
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
    UpdateGraph {
        graph_id: u64,
        new_frames: Vec<ThermalFrame>,
        project_id: u64,
    },
    /// Compute emissivity map from known temperature reference
    ComputeEmissivity {
        graph_id: u64,
        reference_temps: Vec<TempReference>,
    },
    /// Detect thermal anomalies against a background model
    DetectAnomalies {
        graph_id: u64,
        method: ThermalAnomalyMethod,
        threshold_kelvin: f32,
        /// 2026-12-16: judge the anomaly TYPE a stored hotspot class does not state (strength-N yes/no on a declared pick; the host sets it for the thermal pipeline).
        #[serde(default)]
        judge: bool,
    },
    /// Track thermal evolution across a time series
    AnalyzeTemporalTrend {
        graph_id: u64,
        region_of_interest: Option<PixelRegion>,
        trend_window_secs: f32,
    },
    /// Fuse thermal with visible image
    FuseWithVisible {
        thermal_graph_id: u64,
        visible_image_path: String,
        fusion_method: ThermalFusionMethod,
    },
    /// Compute heat flux / thermal power estimate
    ComputeHeatFlux {
        graph_id: u64,
        emissivity_map: Option<Vec<Vec<f32>>>,
    },
    QueryGraph { graph_id: u64, query: ThermalGraphQuery },
    GetGraph { graph_id: u64 },
    TriggerSemanticHook { graph_id: u64, hook: ThermalSemanticHook },
    ExportProduct { graph_id: u64, format: ThermalExportFormat },
    StreamToUI { graph_id: u64, session_id: String, display_mode: ThermalDisplayMode },
    HeadlessProcess { graph_id: u64, operations: Vec<ThermalOperation> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalDataSource {
    /// Single thermal image (TIFF, FLIR radiometric JPEG, PNG-16bit)
    ThermalImageFile {
        file_path: String,
        format: ThermalFileFormat,
        sensor: Option<ThermalSensor>,
        calibration: Option<ThermalCalibration>,
    },
    /// FLIR radiometric file with embedded metadata
    FLIRRadiometric {
        file_path: String,
        extract_embedded_metadata: bool,
    },
    /// Raw ADC values (sensor-native)
    RawADC {
        file_path: String,
        width: u32,
        height: u32,
        bit_depth: u32,
        radiometric_coefficients: RadiometricCoefficients,
    },
    /// Time-series sequence of thermal frames
    ThermalVideoFile {
        file_path: String,
        format: ThermalVideoFormat,
        fps: f32,
    },
    /// Airborne / satellite thermal (Landsat TIRS, ASTER TIR, ECOSTRESS)
    SatelliteThermal {
        file_path: String,
        sensor: SatelliteThermalSensor,
        band_assignments: Vec<ThermalBandAssignment>,
        atmospheric_correction_applied: bool,
    },
    /// Contact / probe temperature log (thermocouples, RTDs, IR pyrometers)
    TemperatureLog {
        file_path: String,
        format: TempLogFormat,
        sensor_positions: Vec<TempSensorPosition>,
    },
    /// CFD / FEM simulation thermal output
    SimulationOutput {
        file_path: String,
        format: SimulationThermalFormat,
        time_steps: Vec<f32>,
    },
    /// Live stream from thermal camera
    LiveStream {
        endpoint: String,
        camera_model: Option<String>,
        frame_rate_hz: f32,
    },
    /// Multi-spectral thermal (MWIR + LWIR simultaneously)
    MultiSpectralThermal {
        lwir_path: String,
        mwir_path: Option<String>,
        swir_path: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalFileFormat {
    FLIR_JPG, FLIR_R, TIFF_16bit, TIFF_32bit_Float,
    PNG_16bit, HDF5, NetCDF, ENVI_BSQ, CSV_Grid, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalVideoFormat { FLIR_SEQ, AVI, MP4_Gray16, HDF5_Stack, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SatelliteThermalSensor { Landsat8_TIRS, Landsat9_TIRS2, ASTER_TIR, ECOSTRESS, MODIS_LST, VIIRS_LST, Sentinel3_SLSTR, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TempLogFormat { CSV, JSON, Modbus_Log, LabView_TDMS, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SimulationThermalFormat { Fluent_CAS, OpenFOAM, ANSYS_RST, FEniCS_HDF5, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalSensor {
    pub manufacturer: String,
    pub model: String,
    #[serde(deserialize_with = "crate::nan_null::pair", default)]
    pub spectral_range_um: (f32, f32),   // e.g. (8.0, 14.0) for LWIR
    pub resolution: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub pixel_pitch_um: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub netd_mk: f32,                    // noise equivalent temperature difference in mK
    pub detector_type: ThermalDetectorType,
    #[serde(deserialize_with = "crate::nan_null::pair", default)]
    pub fov_deg: (f32, f32),             // horizontal, vertical
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub focal_length_mm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalDetectorType {
    #[default] Microbolometer_VOx, Microbolometer_aSi, InSb, MCT_HgCdTe,
    QWIP, InGaAs, Thermopile, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalCalibration {
    pub calibration_date: String,
    pub reference_blackbody_temp_k: Vec<f32>,
    pub polynomial_coefficients: Vec<f64>,   // ADC → temperature polynomial
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub atmospheric_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub relative_humidity_percent: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub object_distance_m: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub emissivity_assumed: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub reflected_temp_k: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RadiometricCoefficients {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub planck_r1: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub planck_r2: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub planck_b: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub planck_f: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub planck_o: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub atmospheric_trans: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub emissivity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalBandAssignment {
    pub band_number: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub center_wavelength_um: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub bandwidth_um: f32,
    pub temperature_range_k: (f32, f32),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TempSensorPosition {
    pub sensor_id: String,
    pub location_description: String,
    pub pixel_x: Option<u32>,
    pub pixel_y: Option<u32>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 3]>,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A thermal bridge between two material zones
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThermalBridge {
    pub zone_a: u64,
    pub zone_b: u64,
    pub delta_k: Option<f32>,
    pub basis: String,
}

/// Heat flowing from a zone through a named boundary
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThermalFluxThrough {
    pub zone_id: u64,
    pub boundary: String,
    pub flux_w_per_m2: Option<f32>,
    pub basis: String,
}

/// Two cold regions the source states are adjacent
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThermalColdAdjacency {
    pub coldspot_a: u64,
    pub coldspot_b: u64,
    pub basis: String,
}

/// Relationships stated by a reader / processor
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThermalStatedLinks {
    pub bridges: Vec<ThermalBridge>,
    pub flux_through: Vec<ThermalFluxThrough>,
    pub adjacent_cold: Vec<ThermalColdAdjacency>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalAnalysisResult {
    /// a temperature log as read: one series per sensor column, values in the file's own unit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_log: Option<serde_json::Value>,
    /// calibration constants read from the file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration_constants: Option<serde_json::Value>,
    /// hot and cold regions of the temperature grid as a graph (native region finder: nodes and edges)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_graph: Option<serde_json::Value>,
    pub analysis_id: u64,
    pub source_description: String,

    // IMAGE PARAMETERS
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub spectral_band: ThermalBand,
    pub spatial_resolution_m: Option<f32>,
    pub geo_extent: Option<GeoExtent>,
    pub acquisition_time: Option<String>,
    pub sensor_info: Option<ThermalSensor>,

    // TEMPERATURE STATISTICS
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub std_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub median_temp_k: f32,
    pub temperature_histogram: Vec<(f32, u32)>,   // (temp_k, pixel_count)

    // DETECTED FEATURES
    pub hotspots: Vec<ThermalHotspot>,
    pub coldspots: Vec<ThermalColdspot>,
    pub thermal_gradients: Vec<ThermalGradient>,
    pub isothermal_contours: Vec<IsothermalContour>,

    // MATERIAL / SURFACE
    pub material_zones: Vec<ThermalMaterialZone>,
    pub emissivity_map: Option<EmissivityMap>,
    pub land_surface_temp: Option<LandSurfaceTemp>,

    // ANOMALIES
    pub anomalies: Vec<ThermalAnomaly>,

    // TEMPORAL (if video / time series)
    pub temporal_frames: Vec<ThermalFrameSummary>,
    pub temporal_trends: Vec<TemporalTrend>,

    // HEAT FLUX
    pub heat_flux_map: Option<HeatFluxMap>,
    pub heat_sources: Vec<HeatSource>,

    // BIOLOGICAL (if applicable)
    pub biological_signatures: Vec<BiologicalThermalSignature>,

    // METADATA
    pub atmospheric_correction_applied: bool,
    pub emissivity_correction_applied: bool,
    pub processing_notes: Vec<String>,
    /// 2026-12-03: relationships the input STATES that no other field carries (see `ThermalStatedLinks`)
    #[serde(default)]
    pub stated_links: ThermalStatedLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalBand {
    #[default] LWIR,          // 8–14 µm
    MWIR,                      // 3–5 µm
    SWIR,                      // 1–3 µm
    NearIR,                    // 0.7–1 µm
    MultiSpectralTIR,          // multiple TIR bands
    Broadband,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoExtent {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_lat: f64, pub max_lat: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_lon: f64, pub max_lon: f64,
}

// ── HOTSPOTS / COLDSPOTS ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalHotspot {
    pub hotspot_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub background_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub delta_t_k: f32,            // above background
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 2]>,
    pub area_pixels: u32,
    pub area_m2: Option<f32>,
    pub shape: ThermalRegionShape,
    pub classification: HotspotClass,
    pub estimated_power_w: Option<f32>,
    pub thermal_signature_id: Option<u64>,
    pub timestamp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HotspotClass {
    #[default] Unknown, IndustrialEquipment, ElectricalFault, Fire, Combustion,
    BiologicalMetabolism, FrictionHeat, ChemicalReaction, SolarReflection,
    GeothermalVent, VehicleEngine, PowerLine, Building_HVAC, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalColdspot {
    pub coldspot_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub background_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub delta_t_k: f32,            // below background (negative value)
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 2]>,
    pub area_pixels: u32,
    pub area_m2: Option<f32>,
    pub classification: ColdspotClass,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ColdspotClass {
    #[default] Unknown, Water, Shadow, Vegetation, IceSnow, UndergroundFeature,
    CoolAirInfiltration, EvaporativeCooling, Insulation, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalRegionShape { #[default] Circular, Elongated, Irregular, Linear, Diffuse }

// ── GRADIENTS / ISOTHERMS ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalGradient {
    pub gradient_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub gradient_magnitude_k_per_m: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub gradient_direction_deg: f32,    // 0=right, 90=up
    pub start_pixel: (u32, u32),
    pub end_pixel: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub end_temp_k: f32,
    pub physical_interpretation: Option<String>,  // e.g. "thermal bridge", "insulation edge"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IsothermalContour {
    pub contour_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub temperature_k: f32,
    pub pixel_chain: Vec<(u32, u32)>,   // ordered pixel boundary
    pub area_enclosed_pixels: u32,
    pub area_enclosed_m2: Option<f32>,
    pub is_closed: bool,
}

// ── MATERIALS / EMISSIVITY ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalMaterialZone {
    pub zone_id: u64,
    pub material_class: ThermalMaterialClass,
    pub inferred_material: Option<String>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub emissivity_estimate: f32,
    pub thermal_diffusivity: Option<f64>,  // m²/s
    pub representative_pixel: (u32, u32),
    pub area_pixels: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub temp_stability: f32,               // 0=volatile, 1=stable
    pub cross_modal_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalMaterialClass {
    #[default] Unknown, Metal_High_Emissivity, Metal_Low_Emissivity, Concrete,
    Asphalt, Vegetation, Water, Soil_Dry, Soil_Wet, Rock, Wood, Plastic,
    Glass, Ceramic, Organic_Tissue, Insulation, Paint_Coated, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EmissivityMap {
    pub map_id: u64,
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub emissivity_grid: Vec<Vec<f32>>,    // 0.0–1.0 per pixel
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_emissivity: f32,
    pub method: EmissivityMethod,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EmissivityMethod {
    #[default] Assumed_Uniform, Temperature_Reference, NDVI_Based,
    MaterialClassification, MultiAngle, LibraryBased,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LandSurfaceTemp {
    pub lst_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_lst_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_lst_k: f32, pub max_lst_k: f32,
    pub urban_heat_island_delta_k: Option<f32>,
    pub lst_grid: Vec<Vec<f32>>,           // corrected LST per pixel
    pub retrieval_algorithm: String,       // "Single Channel", "Split Window", etc.
}

// ── ANOMALIES ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalAnomaly {
    pub anomaly_id: u64,
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 2]>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub anomaly_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub background_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub delta_t_k: f32,
    #[serde(default)]
    pub anomaly_score: Option<f32>,        // absent: exceeding the threshold is yes/no (the old ratio was always 1.0)
    pub anomaly_type: ThermalAnomalyType,
    pub possible_cause: Option<String>,
    pub timestamp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalAnomalyType {
    #[default] Unknown, Subsurface, Electrical, Mechanical, Biological,
    Environmental, Construction_Defect, Leak, Fire_Precursor, Custom(String),
}

/// 2026-12-16: a stored hotspot class name that STATES an anomaly type (READ, not judged). Any other class says nothing about the type.
fn anomaly_type_of_class_name(class: &str) -> Option<ThermalAnomalyType> {
    match class.trim() {
        "ElectricalFault" => Some(ThermalAnomalyType::Electrical),
        "BiologicalMetabolism" => Some(ThermalAnomalyType::Biological),
        "Fire" | "Combustion" => Some(ThermalAnomalyType::Fire_Precursor),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalAnomalyMethod {
    GlobalThreshold,
    LocalAdaptive { window_size_pixels: u32 },
    StatisticalMAD,    // median absolute deviation
    RXDetector,
    DeepLearning,
}

// ── TEMPORAL ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalFrameSummary {
    pub frame_index: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_temp_k: f32,
    pub hotspot_count: u32,
    pub anomaly_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TemporalTrend {
    pub trend_id: u64,
    pub region: Option<PixelRegion>,
    pub time_series_k: Vec<(f32, f32)>,    // (time_sec, temp_k)
    pub trend_type: ThermalTrendType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub rate_k_per_sec: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub r_squared: f32,
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalTrendType {
    #[default] Stable, Heating, Cooling, Oscillating, Step_Change, Cyclic
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PixelRegion {
    pub x_min: u32, pub x_max: u32,
    pub y_min: u32, pub y_max: u32,
    pub description: Option<String>,
}

// ── HEAT FLUX ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeatFluxMap {
    pub map_id: u64,
    pub width_pixels: u32, pub height_pixels: u32,
    pub flux_grid_w_per_m2: Vec<Vec<f32>>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_flux_w_per_m2: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_flux_w_per_m2: f32,
    pub total_power_estimate_w: Option<f32>,
    pub stefan_boltzmann_used: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeatSource {
    pub source_id: u64,
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 2]>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub temperature_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub estimated_power_w: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub area_m2: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub emissivity: f32,
    pub source_class: HotspotClass,
}

// ── BIOLOGICAL ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologicalThermalSignature {
    pub signature_id: u64,
    pub organism_type: BiologicalOrganismType,
    pub core_temp_k: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub surface_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub ambient_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub delta_t_k: f32,
    pub heat_loss_estimate_w: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub symmetry_score: f32,             // bilateral thermal symmetry (0=asymmetric, 1=symmetric)
    pub pixel_location: (u32, u32),
    pub body_region: Option<String>,     // "head", "thorax", "extremity", etc.
    pub medical_note: Option<String>,    // "possible fever", "inflammation indicator", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BiologicalOrganismType {
    #[default] Unknown, Human, Animal, Plant, Insect, Custom(String)
}

// ── MISC TYPES ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TempReference {
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub known_temp_k: f32,
    pub material: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalFusionMethod { Alpha_Blend, Colormapped_Overlay, Edge_Enhanced, Bilateral_Fusion }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalFrame {
    pub frame_index: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_temp_k: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_temp_k: f32,
    pub hotspot_count: u32,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    /// One region of the temperature grid (hot / cold connected components and the grid they sit in).
    RegionNode,
    #[default] ThermalScene,             // root
    ThermalImageNode,                    // a single thermal frame
    HotspotNode,                         // thermal hotspot
    ColdspotNode,                        // thermal coldspot
    ThermalGradientNode,                 // spatial thermal gradient
    IsothermalContourNode,               // isotherm at specific temperature
    MaterialZoneNode,                    // thermally-characterized material region
    EmissivityZoneNode,                  // local emissivity estimate
    ThermalAnomalyNode,                  // anomalous thermal feature
    HeatSourceNode,                      // identified heat source
    TemporalTrendNode,                   // temperature trend over time
    BiologicalSignatureNode,             // biological thermal pattern
    LandSurfaceTempNode,                 // satellite-derived LST region
    HeatFluxNode,                        // heat flux measurement
    GeographicLocationNode,              // geo-referenced region
    CrossModalRef,                       // cross-modal placeholder
    /// 2026-12-03: a named boundary heat flows through
    BoundaryNode,
    /// fork H 2026-12-03: one temporal frame of the field
    FrameNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalGraphNode {
    pub node_id: u64,
    pub node_type: ThermalNodeType,
    pub content: String,

    // THERMAL-SPECIFIC
    pub temperature_k: Option<f32>,
    pub delta_t_k: Option<f32>,
    pub area_pixels: Option<u32>,
    pub area_m2: Option<f32>,
    pub pixel_location: Option<(u32, u32)>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_location: Option<[f64; 2]>,
    pub emissivity: Option<f32>,
    pub thermal_class: Option<String>,
    pub timestamp: Option<f64>,
    // Set by the fusion with a visible image since 2026-12-06 (`fuse_with_visible`): where the node lands in the visible image
    // under the LATEST fusion (the two images are taken to cover one field of view — nothing states a registration), and the
    // visible light there (colour 0–1, luminance 0–1). None when the latest fusion did not carry the node, whether or not an
    // earlier one had: an earlier fusion's reference node and edges stay in the graph, these fields state the latest.
    #[serde(default)]
    pub visible_pixel: Option<(u32, u32)>,
    #[serde(default)]
    #[serde(deserialize_with = "crate::nan_null::maybe")]
    pub visible_rgb: Option<[f32; 3]>,
    #[serde(default)]
    pub visible_luminance: Option<f32>,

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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub hotness_score: f32,
    pub source_chunk_index: Option<u32>,
    pub source_start_char: Option<usize>,
    pub source_end_char: Option<usize>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThermalEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── THERMAL-SPECIFIC ──
    EmitsHeat,                     // source emits thermal energy
    ThermallyCoupledTo,            // thermally in contact / conducts heat
    IndicatesMaterialState,        // temperature indicates material phase/state
    AffectsBiologicalProcess,      // temperature affects biology
    CausesExpansion,               // thermal expansion
    CausesContraction,             // thermal contraction
    ThermalBridgeTo,               // thermal bridge between two zones
    AdjacentColdRegion,            // hotspot bordered by cold region
    AdjacentRegion,                // 2026-12-16: two grid regions share 4-neighbour boundary cells (measured on the masks)
    RegionBoxEncloses,             // 2026-12-16: one grid region's bounding box holds the other's
    GradientBetween,               // gradient connects two zones
    IsothermEncloses,              // isotherm encloses a region
    AnomalyRelativeTo,             // anomaly relative to background
    HeatFluxThrough,               // heat flows through boundary
    TemporallyPrecedes,            // earlier frame of same region
    EvolutionOf,                   // temporal evolution of hotspot

    // ── CROSS-MODAL ──
    /// Thermal texture on 3D surface (109)
    ThermalSurface3D,
    /// Visible image overlay (102)
    FusedWithVisible,
    /// Biological thermal signature → biology graph (111)
    LinkedToBiology,
    /// Emissivity correlates with hyperspectral (126)
    EmissivityCorrelatesWithHSI,
    /// Thermal on geospatial map (117)
    PlottedOnGeoMap,
    /// Friction heat from kinematics (121)
    GeneratedByFriction,
    /// Thermal feedback to control system (122)
    FeedbackToControl,
    /// Target thermal signature → radar fusion (124)
    CrossFusedWithRadar,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: ThermalEdgeType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
pub struct ThermalGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<ThermalGraphNode>,
    pub edges: Vec<ThermalGraphEdge>,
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
pub enum ThermalGraphQuery {
    NodeDetail { node_id: u64 },
    HotspotsAbove { threshold_k: f32 },
    ColdspotsBelow { threshold_k: f32 },
    AnomaliesByType { anomaly_type: String },
    MaterialZones,
    BiologicalSignatures,
    TemporalTrends,
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalExportFormat {
    GeoTIFF_Temperature,   // temperature values as float GeoTIFF
    GeoTIFF_Colormap,      // false-color PNG/TIFF
    GeoJSON,               // hotspots/anomalies as vector features
    CSV,                   // tabular hotspot/anomaly list
    NetCDF,                // scientific arrays
    KML,                   // Google Earth
    FLIR_CSV,              // FLIR-compatible export
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need pixels and frames the graph does not hold.
    GraphML,
    Cytoscape_JSON,
    TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalDisplayMode {
    PseudoColor,           // rainbow/iron/hot colormap
    Grayscale,             // raw 16-bit
    IsothermOverlay,       // colored contours
    AnomalyMap,            // anomaly score overlay
    HeatFluxMap,           // W/m² visualization
    TemporalTimelapse,     // animated frames
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThermalOperation {
    RecomputeAnomalies { method: ThermalAnomalyMethod, threshold_k: f32 },
    UpdateEmissivity { reference_points: Vec<TempReference> },
    CrossLinkWithVisible { image_path: String },
    ExportHotspotReport,
    ComputeHeatBalance,
    CrossValidateWithHSI { hsi_graph_id: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<ThermalGraph>,
    pub analysis: Option<ThermalAnalysisResult>,
    pub emissivity_map: Option<EmissivityMap>,
    pub anomaly_map: Option<Vec<ThermalAnomaly>>,
    pub heat_flux_map: Option<HeatFluxMap>,
    pub temporal_trend: Option<Vec<TemporalTrend>>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"thermal:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Thermal imaging analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = (|| {
            let out = std::process::Command::new(&self.prompt_pipeline_path)
                .arg("--input").arg(input.to_string())
                .output().map_err(|e| e.to_string())?;
            serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
        })();
        capture::capture_zero_shot_call("thermal", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/thermal_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &ThermalGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/thermal_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/thermal_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/thermal_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<ThermalGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/thermal_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/thermal_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently

    fn kelvin_to_celsius(k: f32) -> f32 { k - 273.15 }
    fn celsius_to_kelvin(c: f32) -> f32 { c + 273.15 }

    /// Stefan-Boltzmann radiated power estimate: P = ε·σ·A·T⁴
    fn estimate_radiated_power(emissivity: f32, area_m2: f32, temp_k: f32) -> f32 {
        let sigma: f32 = 5.670374419e-8;
        emissivity * sigma * area_m2 * temp_k.powi(4)
    }
}

impl PipelineExecutor {
    async fn classify_hotspots_llm(&self, hotspots: &[ThermalHotspot], context: &str) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_hotspots_llm_proposed(hotspots, context).await;
        crate::judge::vote_labels("thermal:hotspot_class", proposed, |x| crate::judge::evidence_for(hotspots, "hotspot_id", x.0).map(|e| (e, format!("{} (context: {context})", x.1))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_hotspots_llm_proposed(&self, hotspots: &[ThermalHotspot], context: &str) -> Vec<(u64, String)> {
        if hotspots.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = hotspots.iter().map(|h| serde_json::json!({
            "hotspot_id": h.hotspot_id,
            "peak_temp_c": Self::kelvin_to_celsius(h.peak_temp_k),
            "delta_t_k": h.delta_t_k,
            "area_pixels": h.area_pixels,
            "shape": format!("{:?}", h.shape),
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (27 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 48;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each thermal hotspot in this context: {}

Hotspots (temperatures in °C, delta_T above background in K):
{list_json}

Classification options:
IndustrialEquipment, ElectricalFault, Fire, Combustion, BiologicalMetabolism,
FrictionHeat, ChemicalReaction, SolarReflection, GeothermalVent,
VehicleEngine, PowerLine, Building_HVAC, Unknown

Return ONLY valid JSON array:
[{{"hotspot_id": N, "classification": "ClassName", "reasoning": "brief"}}]"#,
                        context);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < hotspots.len() {
            let mut out = Box::pin(self.classify_hotspots_llm_proposed(&hotspots[..fit], context)).await;
            out.extend(Box::pin(self.classify_hotspots_llm_proposed(&hotspots[fit..], context)).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || hotspots.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if hotspots.len() > 1 => {
                            let mid = hotspots.len() / 2;
                            let mut both = Box::pin(self.classify_hotspots_llm_proposed(&hotspots[..mid], context)).await;
                            both.extend(Box::pin(self.classify_hotspots_llm_proposed(&hotspots[mid..], context)).await);
                            return both;
                        }
                        _ => Vec::new(),
                })
                    .into_iter().filter_map(|v| Some((v["hotspot_id"].as_u64()?, v["classification"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn classify_material_zones_llm(&self, zones: &[ThermalMaterialZone]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_material_zones_llm_proposed(zones).await;
        crate::judge::vote_labels("thermal:material_zone", proposed, |x| crate::judge::evidence_for(zones, "zone_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_material_zones_llm_proposed(&self, zones: &[ThermalMaterialZone]) -> Vec<(u64, String)> {
        if zones.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = zones.iter().map(|z| serde_json::json!({
            "zone_id": z.zone_id,
            "mean_temp_c": Self::kelvin_to_celsius(z.mean_temp_k),
            "emissivity_estimate": z.emissivity_estimate,
            "temp_stability": z.temp_stability,
            "area_pixels": z.area_pixels,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (26 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 40;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Identify the most likely material for each thermal zone based on temperature and emissivity.

Zones:
{list_json}

Material options:
Metal_High_Emissivity, Metal_Low_Emissivity, Concrete, Asphalt, Vegetation,
Water, Soil_Dry, Soil_Wet, Rock, Wood, Plastic, Glass, Ceramic, Organic_Tissue,
Insulation, Paint_Coated, Unknown

Return ONLY valid JSON array:
[{{"zone_id": N, "inferred_material": "MaterialClass", "reasoning": "brief"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < zones.len() {
            let mut out = Box::pin(self.classify_material_zones_llm_proposed(&zones[..fit])).await;
            out.extend(Box::pin(self.classify_material_zones_llm_proposed(&zones[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || zones.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if zones.len() > 1 => {
                            let mid = zones.len() / 2;
                            let mut both = Box::pin(self.classify_material_zones_llm_proposed(&zones[..mid])).await;
                            both.extend(Box::pin(self.classify_material_zones_llm_proposed(&zones[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                })
                    .into_iter().filter_map(|v| Some((v["zone_id"].as_u64()?, v["inferred_material"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_semantic_relationships(&self, nodes: &[ThermalGraphNode]) -> Vec<(u64, u64, ThermalEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[ThermalGraphNode]) -> (Vec<(u64, u64, ThermalEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("thermal:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[ThermalGraphNode]) -> (Vec<(u64, u64, ThermalEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "temp_k": n.temperature_k, "delta_t": n.delta_t_k,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these thermal graph nodes.

Nodes: {}

Types: EmitsHeat, ThermallyCoupledTo, IndicatesMaterialState, AffectsBiologicalProcess,
CausesExpansion, CausesContraction, ThermalBridgeTo, GradientBetween, IsothermEncloses, AnomalyRelativeTo,
HeatFluxThrough, TemporallyPrecedes, Affects, CausedBy, Enables, DerivedFrom

Also give each item "relation" (one of the Types above, exactly as written) and "evidence" (a short reason naming what the two nodes share).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "TypeName", "evidence": "brief"}}]"#,
            serde_json::to_string_pretty(&node_list).unwrap_or_default());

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
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted = Self::accepted_edge_keys(&validated);
                let legacy: Vec<(u64, u64, ThermalEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_thermal_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    async fn interpret_biological_signatures_llm(&self, sigs: &[BiologicalThermalSignature]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.interpret_biological_signatures_llm_proposed(sigs).await;
        crate::judge::vote_labels("thermal:biological_signature", proposed, |x| crate::judge::evidence_for(sigs, "signature_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn interpret_biological_signatures_llm_proposed(&self, sigs: &[BiologicalThermalSignature]) -> Vec<(u64, String)> {
        if sigs.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = sigs.iter().map(|s| serde_json::json!({
            "signature_id": s.signature_id,
            "organism_type": not_stated::shown(&s.organism_type),
            "surface_temp_c": Self::kelvin_to_celsius(s.surface_temp_k),
            "ambient_temp_c": Self::kelvin_to_celsius(s.ambient_temp_k),
            "delta_t_k": s.delta_t_k,
            "symmetry_score": s.symmetry_score,
            "body_region": s.body_region,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (30 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 48;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Interpret these biological thermal signatures for medical or veterinary significance.

Signatures:
{list_json}

Consider: fever (>38.5°C for humans), hypothermia (<35°C), inflammation (asymmetric hotspot),
good circulation (symmetric, normal delta_T), poor circulation (cold extremities).

Return ONLY valid JSON array:
[{{"signature_id": N, "medical_note": "interpretation"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < sigs.len() {
            let mut out = Box::pin(self.interpret_biological_signatures_llm_proposed(&sigs[..fit])).await;
            out.extend(Box::pin(self.interpret_biological_signatures_llm_proposed(&sigs[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || sigs.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if sigs.len() > 1 => {
                            let mid = sigs.len() / 2;
                            let mut both = Box::pin(self.interpret_biological_signatures_llm_proposed(&sigs[..mid])).await;
                            both.extend(Box::pin(self.interpret_biological_signatures_llm_proposed(&sigs[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                })
                    .into_iter().filter_map(|v| Some((v["signature_id"].as_u64()?, v["medical_note"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn detect_anomalies_adaptive(&self, analysis: &ThermalAnalysisResult, threshold_k: f32) -> Vec<ThermalAnomaly> {
        // Simplified local adaptive detector: compare each hotspot to local neighborhood mean
        let mut anomalies = Vec::new();
        let background_k = analysis.mean_temp_k;

        for hotspot in &analysis.hotspots {
            let delta = hotspot.peak_temp_k - background_k;
            if delta.abs() > threshold_k {
                                anomalies.push(ThermalAnomaly {
                    anomaly_id: hotspot.hotspot_id + 10_000_000,
                    pixel_location: hotspot.pixel_location,
                    geo_location: hotspot.geo_location,
                    anomaly_temp_k: hotspot.peak_temp_k,
                    background_temp_k: background_k,
                    delta_t_k: delta,
                    anomaly_score: None,
                    anomaly_type: match hotspot.classification {
                        HotspotClass::ElectricalFault => ThermalAnomalyType::Electrical,
                        HotspotClass::BiologicalMetabolism => ThermalAnomalyType::Biological,
                        HotspotClass::Fire | HotspotClass::Combustion => ThermalAnomalyType::Fire_Precursor,
                        _ => ThermalAnomalyType::Unknown,
                    },
                    possible_cause: (if not_stated::is_stated(&hotspot.classification) { Some(format!("{:?}", hotspot.classification)) } else { None }),
                    timestamp: hotspot.timestamp,
                });
            }
        }
        anomalies
    }
}

fn map_thermal_edge_str(s: &str) -> ThermalEdgeType {
    match s {
        "EmitsHeat"                  => ThermalEdgeType::EmitsHeat,
        "ThermallyCoupledTo"         => ThermalEdgeType::ThermallyCoupledTo,
        "IndicatesMaterialState"     => ThermalEdgeType::IndicatesMaterialState,
        "AffectsBiologicalProcess"   => ThermalEdgeType::AffectsBiologicalProcess,
        "CausesExpansion"            => ThermalEdgeType::CausesExpansion,
        "CausesContraction"          => ThermalEdgeType::CausesContraction,
        "ThermalBridgeTo"            => ThermalEdgeType::ThermalBridgeTo,
        "GradientBetween"            => ThermalEdgeType::GradientBetween,
        "IsothermEncloses"           => ThermalEdgeType::IsothermEncloses,
        "AnomalyRelativeTo"          => ThermalEdgeType::AnomalyRelativeTo,
        "HeatFluxThrough"            => ThermalEdgeType::HeatFluxThrough,
        "TemporallyPrecedes"         => ThermalEdgeType::TemporallyPrecedes,
        "EvolutionOf"                => ThermalEdgeType::EvolutionOf,
        "ThermalSurface3D"           => ThermalEdgeType::ThermalSurface3D,
        "FusedWithVisible"           => ThermalEdgeType::FusedWithVisible,
        "LinkedToBiology"            => ThermalEdgeType::LinkedToBiology,
        "EmissivityCorrelatesWithHSI"=> ThermalEdgeType::EmissivityCorrelatesWithHSI,
        "PlottedOnGeoMap"            => ThermalEdgeType::PlottedOnGeoMap,
        "GeneratedByFriction"        => ThermalEdgeType::GeneratedByFriction,
        "FeedbackToControl"          => ThermalEdgeType::FeedbackToControl,
        "CrossFusedWithRadar"        => ThermalEdgeType::CrossFusedWithRadar,
        "Affects"                    => ThermalEdgeType::Affects,
        "CausedBy"                   => ThermalEdgeType::CausedBy,
        "Enables"                    => ThermalEdgeType::Enables,
        "Prevents"                   => ThermalEdgeType::Prevents,
        "TemporalPrecedes"           => ThermalEdgeType::TemporalPrecedes,
        "DerivedFrom"                => ThermalEdgeType::DerivedFrom,
        "PartOf"                     => ThermalEdgeType::PartOf,
        "FunctionalRole"             => ThermalEdgeType::FunctionalRole,
        _                            => ThermalEdgeType::Affects,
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

impl HasNodeIdKeywords for ThermalGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for ThermalGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

async fn persist_thermal_graph(graph: &mut ThermalGraph) -> Result<(), String> {
    drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("thermal".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Thermal graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Thermal", "created_at": now,
                "updated_at": now, "provenance": "thermal-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["thermal"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/thermal_{}.json", new_id);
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

/// A temperature over a range, as a colour from blue through cyan, green and yellow to red (2026-12-06).
fn temperature_colour(t: f32, tmin: f32, tmax: f32) -> [u8; 3] {
    let u = if tmax > tmin { ((t - tmin) / (tmax - tmin)).clamp(0.0, 1.0) } else { 0.5 };
    let stops: [[f32; 3]; 5] = [[0.0, 0.0, 1.0], [0.0, 0.8, 1.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let at = u * 4.0;
    let i = (at.floor() as usize).min(3);
    let f = at - i as f32;
    let mix = |a: usize| (stops[i][a] + (stops[i + 1][a] - stops[i][a]) * f).clamp(0.0, 1.0);
    [(mix(0) * 255.0) as u8, (mix(1) * 255.0) as u8, (mix(2) * 255.0) as u8]
}

/// A disk — or only its rim — on an RGB image, blended into it with `alpha` (2026-12-06).
fn draw_disk(canvas: &mut image::RgbImage, cx: u32, cy: u32, radius: u32, colour: [u8; 3], alpha: f32, ring: bool) {
    let (w, h) = (canvas.width(), canvas.height());
    let outer = (radius as i64) * (radius as i64);
    let rim = radius.saturating_sub(2);
    let inner = (rim as i64) * (rim as i64);
    for dy in -(radius as i64)..=(radius as i64) {
        for dx in -(radius as i64)..=(radius as i64) {
            let d2 = dx * dx + dy * dy;
            if d2 > outer || (ring && d2 < inner) {
                continue;
            }
            let (x, y) = (cx as i64 + dx, cy as i64 + dy);
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                continue;
            }
            let p = canvas.get_pixel_mut(x as u32, y as u32);
            for a in 0..3 {
                p.0[a] = (p.0[a] as f32 * (1.0 - alpha) + colour[a] as f32 * alpha).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The visible image's own edges lifted: where the brightness changes sharply (a Sobel magnitude of 96 or more, of a possible
/// 1,442) the pixel is lightened (2026-12-06).
fn lift_edges(canvas: &mut image::RgbImage) {
    let (w, h) = (canvas.width(), canvas.height());
    if w < 3 || h < 3 {
        return;
    }
    // the luminance of every pixel, read first: the canvas is changed only after this is complete
    let mut gray: Vec<f32> = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let p = canvas.get_pixel(x, y);
            gray.push(0.2126 * p.0[0] as f32 + 0.7152 * p.0[1] as f32 + 0.0722 * p.0[2] as f32);
        }
    }
    let g = |x: i64, y: i64| -> f32 {
        gray[(y.clamp(0, h as i64 - 1) * w as i64 + x.clamp(0, w as i64 - 1)) as usize]
    };
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let gx = -g(x - 1, y - 1) - 2.0 * g(x - 1, y) - g(x - 1, y + 1) + g(x + 1, y - 1) + 2.0 * g(x + 1, y) + g(x + 1, y + 1);
            let gy = -g(x - 1, y - 1) - 2.0 * g(x, y - 1) - g(x + 1, y - 1) + g(x - 1, y + 1) + 2.0 * g(x, y + 1) + g(x + 1, y + 1);
            if (gx * gx + gy * gy).sqrt() >= 96.0 {
                let p = canvas.get_pixel_mut(x as u32, y as u32);
                for a in 0..3 {
                    p.0[a] = (p.0[a] as f32 * 0.5 + 127.5) as u8;
                }
            }
        }
    }
}

/// Fuse a thermal graph with a visible image (2026-12-06; used by `FuseWithVisible` and by the headless `CrossLinkWithVisible`).
///
/// What the graph holds is the thermal FEATURES — where in the thermal image each hotspot, cold spot, gradient, zone, anomaly,
/// signature and heat source is — not the thermal pixels. So the fusion is this: the visible image is read; the thermal image's
/// size is taken from the root node's text, or from the extent of the spatial nodes when the graph does not state it; the two
/// images are taken to cover one field of view (nothing states a registration), by which every spatial node that falls inside
/// the visible image is carried to its pixel in it (those outside are counted, and their visible fields are cleared); and the
/// visible light there is sampled onto the node (its visible pixel, colour and luminance — the fields of the LATEST fusion; an
/// earlier fusion's reference node and edges stay in the graph).
/// With a fusion method given, an overlay is written next to the visible image: the visible image with every carried node drawn
/// at its pixel, coloured by its temperature over the scene's range (a rim where the node states none) — `Alpha_Blend` blends the
/// markers into it, `Colormapped_Overlay` draws them solid, `Edge_Enhanced` lifts the visible image's own edges first.
/// `Bilateral_Fusion` needs the thermal pixel grid and is refused with the reason. The graph gains one reference node carrying
/// the image's identity and the registration, joined from the root and from every carried node. Where the visible image is
/// partly transparent, a pixel's light is its colour by its coverage (none is stated where nothing is visible), and the overlay
/// composites the image over black.
fn fuse_with_visible(graph: &mut ThermalGraph, visible_image_path: &str, method: Option<ThermalFusionMethod>) -> Result<serde_json::Value, String> {
    // refused first, before anything is read or placed, so that the reason given is the method's own
    if matches!(method, Some(ThermalFusionMethod::Bilateral_Fusion)) {
        return Err(
            "Bilateral_Fusion needs the thermal pixel grid and the visible pixels together, and the graph holds the thermal features, not its pixels: no bilateral fusion was made (Alpha_Blend and Colormapped_Overlay place the features over the visible image; Edge_Enhanced lifts the visible edges first)".to_string(),
        );
    }
    let rgba = image::open(visible_image_path)
        .map_err(|e| format!("the visible image '{visible_image_path}' could not be read: {e}"))?
        .into_rgba8();
    let (vw, vh) = (rgba.width(), rgba.height());
    if vw == 0 || vh == 0 {
        return Err(format!("the visible image '{visible_image_path}' is empty"));
    }
    let partly_transparent = rgba.pixels().any(|p| p.0[3] != 255);

    // the thermal image's size: the root node's text (`Thermal scene: W×Hpx …`)
    let from_text: Option<(u32, u32)> = graph.nodes.iter().find(|n| n.node_id == graph.root_node_id)
        .and_then(|n| n.content.strip_prefix("Thermal scene: "))
        .and_then(|head| {
            let end = head.find("px")?;
            let mut parts = head[..end].split('×');
            let w = parts.next()?.trim().parse::<u32>().ok()?;
            let h = parts.next()?.trim().parse::<u32>().ok()?;
            Some((w, h))
        });
    // else the extent of the spatial nodes, a node's area taken as a square about its pixel
    let mut extent = (0u32, 0u32);
    for n in &graph.nodes {
        if let Some((x, y)) = n.pixel_location {
            let r = n.area_pixels.map(|a| (a as f64).sqrt().round() as u32).unwrap_or(0);
            extent = (extent.0.max(x.saturating_add(r).saturating_add(1)), extent.1.max(y.saturating_add(r).saturating_add(1)));
        }
    }
    let (tw, th, size_basis) = match from_text {
        Some((w, h)) if w > 0 && h > 0 => (w as f64, h as f64, "the thermal image's size as the root node's text states it"),
        _ if extent.0 > 0 && extent.1 > 0 => (
            extent.0 as f64, extent.1 as f64,
            "this graph does not state the thermal image's size: the extent of its spatial nodes is taken, so the thermal image may be larger",
        ),
        _ => return Err("the graph states neither the thermal image's size nor any node with a pixel location: nothing can be carried into the visible image".to_string()),
    };

    // the registration: a thermal pixel's centre is carried to the centre of its visible pixel, both images over one field of view
    let (sx, sy) = (vw as f64 / tw, vh as f64 / th);
    let to_visible = |x: u32, y: u32| -> Option<(u32, u32)> {
        let u = (x as f64 + 0.5) * sx - 0.5;
        let v = (y as f64 + 0.5) * sy - 0.5;
        if u < 0.0 || v < 0.0 || u >= vw as f64 || v >= vh as f64 { None } else { Some((u.floor() as u32, v.floor() as u32)) }
    };
    // the visible light at a pixel: over it and its eight neighbours, each pixel's colour weighted by its coverage, and the
    // luminance of that colour; the third value is the mean coverage (1 for an opaque image, 0 where nothing is visible)
    let sample = |u: u32, v: u32| -> ([f32; 3], f32, f32) {
        let mut s = [0f64; 3];
        let mut n = 0u64;
        let mut cover = 0f64;
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let (x, y) = (u as i64 + dx, v as i64 + dy);
                if x < 0 || y < 0 || x >= vw as i64 || y >= vh as i64 {
                    continue;
                }
                let p = rgba.get_pixel(x as u32, y as u32);
                let a = p.0[3] as f64 / 255.0;
                for c in 0..3 {
                    s[c] += a * p.0[c] as f64 / 255.0;
                }
                cover += a;
                n += 1;
            }
        }
        if cover <= 0.0 {
            return ([0.0; 3], 0.0, 0.0);
        }
        let c = [s[0] / cover, s[1] / cover, s[2] / cover];
        let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        ([c[0] as f32, c[1] as f32, c[2] as f32], lum as f32, (cover / n.max(1) as f64) as f32)
    };

    // Every spatial node is carried into the visible image first on paper. The graph is changed only after all of them are
    // placed and the overlay, if any, is written: a fusion that cannot be made leaves the graph as it was stored.
    // An item: the node, its thermal pixel, its temperature (None when it states none), and — when it falls inside the visible
    // image — its visible pixel with the light sampled there (colour, luminance, coverage).
    type Placed = ((u32, u32), [f32; 3], f32, f32);
    let plan: Vec<(u64, (u32, u32), Option<f32>, Option<Placed>)> = graph.nodes.iter()
        .filter_map(|n| n.pixel_location.map(|at| (n.node_id, at, n.temperature_k)))
        .map(|(id, (x, y), temperature)| {
            let placed = to_visible(x, y).map(|(u, v)| {
                let (colour, luminance, coverage) = sample(u, v);
                ((u, v), colour, luminance, coverage)
            });
            (id, (x, y), temperature, placed)
        })
        .collect();
    let outside = plan.iter().filter(|p| p.3.is_none()).count();
    if outside == plan.len() {
        return Err(format!(
            "none of the graph's {} spatial node(s) falls inside the visible image under this registration (thermal {}×{} px, visible {}×{} px)",
            plan.len(), tw, th, vw, vh
        ));
    }

    // the overlay, when a fusion method is given
    let mut overlay: Option<String> = None;
    let mut overlay_marks: Option<String> = None;
    if let Some(method) = &method {
        // the visible image as an RGB canvas: where it is partly transparent, its colour by its coverage (over black)
        let mut canvas = image::RgbImage::from_fn(vw, vh, |x, y| {
            let p = rgba.get_pixel(x, y);
            let a = p.0[3] as f32 / 255.0;
            image::Rgb([
                (p.0[0] as f32 * a).round() as u8,
                (p.0[1] as f32 * a).round() as u8,
                (p.0[2] as f32 * a).round() as u8,
            ])
        });
        if matches!(method, ThermalFusionMethod::Edge_Enhanced) {
            lift_edges(&mut canvas);
        }
        // the carried nodes' temperatures that are finite numbers decide the colour range; a node stating none, or a number
        // that is not finite, is drawn as a rim
        let temps: Vec<f32> = plan.iter().filter_map(|p| if p.3.is_some() { p.2.filter(|t| t.is_finite()) } else { None }).collect();
        let (tmin, tmax) = temps.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), t| (a.min(*t), b.max(*t)));
        // the marker's radius: 1.5 % of the image's shorter side, from 3 to 24 pixels (a drawing parameter, named in the result)
        let radius = ((vw.min(vh) as f64 * 0.015).round() as u32).clamp(3, 24);
        let alpha = if matches!(method, ThermalFusionMethod::Alpha_Blend) { 0.5f32 } else { 1.0 };
        for (_, _, temperature, placed) in &plan {
            let Some(((u, v), _, _, _)) = placed else { continue };
            match temperature {
                Some(t) if t.is_finite() => draw_disk(&mut canvas, *u, *v, radius, temperature_colour(*t, tmin, tmax), alpha, false),
                _ => draw_disk(&mut canvas, *u, *v, radius, [255, 0, 255], alpha, true),
            }
        }
        let path = format!("{visible_image_path}.thermal_overlay.png");
        image::DynamicImage::ImageRgb8(canvas)
            .save_with_format(&path, image::ImageFormat::Png)
            .map_err(|e| format!("the overlay could not be written to '{path}': {e}"))?;
        overlay = Some(path);
        overlay_marks = Some(format!(
            "a disk of radius {radius} px at each carried node: coloured by its temperature over the carried nodes' finite temperatures (blue to red), a magenta rim where the node states none or a number that is not finite"
        ));
    }

    // the plan applied: every spatial node states its visible pixel, and the light there where any is visible
    for (id, _, _, placed) in &plan {
        let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *id) else { continue };
        match placed {
            None => {
                n.visible_pixel = None;
                n.visible_rgb = None;
                n.visible_luminance = None;
            }
            Some(((u, v), colour, luminance, coverage)) => {
                n.visible_pixel = Some((*u, *v));
                n.visible_rgb = if *coverage > 0.0 { Some(*colour) } else { None };
                n.visible_luminance = if *coverage > 0.0 { Some(*luminance) } else { None };
            }
        }
    }
    let node_of = |id: u64| graph.nodes.iter().find(|n| n.node_id == id);
    let carried: Vec<serde_json::Value> = plan.iter()
        .filter_map(|(id, at, temperature, placed)| placed.as_ref().map(|((u, v), _, _, coverage)| {
            let n = node_of(*id);
            serde_json::json!({
                "node": id, "kind": n.map(|n| format!("{:?}", n.node_type)), "thermal_pixel": [at.0, at.1], "visible_pixel": [u, v],
                "temperature_k": temperature, "visible_luminance": n.and_then(|n| n.visible_luminance), "visible_rgb": n.and_then(|n| n.visible_rgb),
                "visible_coverage": coverage,
            })
        }))
        .collect();

    // the reference node: the visible image's identity and the registration; the root and every carried node are joined to it
    // an earlier fusion's reference node and edges stay in the graph; the nodes' visible fields state this one
    let earlier = graph.nodes.iter()
        .filter(|n| matches!(n.node_type, ThermalNodeType::CrossModalRef) && n.content.starts_with("FusedWithVisible:"))
        .count();
    let ref_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
    graph.nodes.push(ThermalGraphNode {
        node_id: ref_nid, node_type: ThermalNodeType::CrossModalRef,
        content: format!(
            "FusedWithVisible: {} — {}×{} px; thermal {}×{} px over one field of view; {} node(s) carried into it",
            visible_image_path, vw, vh, tw, th, carried.len()
        ),
        materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/FusedVisible/{}", graph.project_id, graph.graph_id, ref_nid)),
        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
        keywords: vec!["fusion".into(), "visible".into()], hotness_score: 0.0, ..Default::default()
    });
    let method_name = method.map(|m| format!("{m:?}"));
    let mut root_properties = HashMap::new();
    root_properties.insert("visible_path".to_string(), serde_json::json!(visible_image_path));
    root_properties.insert("visible_size".to_string(), serde_json::json!([vw, vh]));
    root_properties.insert("thermal_size".to_string(), serde_json::json!([tw, th]));
    root_properties.insert("thermal_size_basis".to_string(), serde_json::json!(size_basis));
    root_properties.insert("scale".to_string(), serde_json::json!([sx, sy]));
    root_properties.insert("method".to_string(), serde_json::json!(method_name.clone()));
    if let Some(p) = &overlay {
        root_properties.insert("overlay".to_string(), serde_json::json!(p));
    }
    graph.edges.push(ThermalGraphEdge {
        edge_id: next_eid, from_node: graph.root_node_id, to_node: ref_nid,
        edge_type: ThermalEdgeType::FusedWithVisible, weight: 1.0,
        provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: root_properties, ..Default::default()
    });
    next_eid += 1;
    for (id, _, _, placed) in &plan {
        let Some(((u, v), _, _, _)) = placed else { continue };
        let mut properties = HashMap::new();
        properties.insert("visible_pixel".to_string(), serde_json::json!([u, v]));
        graph.edges.push(ThermalGraphEdge {
            edge_id: next_eid, from_node: *id, to_node: ref_nid,
            edge_type: ThermalEdgeType::FusedWithVisible, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties, ..Default::default()
        });
        next_eid += 1;
    }
    graph.state = GraphStateType::CrossLinked;

    Ok(serde_json::json!({
        "visible_image": visible_image_path,
        "visible_size": [vw, vh],
        "visible_alpha": if partly_transparent { "partly transparent: a pixel's light is its colour by its coverage, and the overlay composites the image over black" } else { "opaque: every pixel fully covers" },
        "thermal_size": [tw, th],
        "thermal_size_basis": size_basis,
        "registration": "the two images taken to cover one field of view about the same axis: nothing states a registration, so a parallax between the cameras is not corrected",
        "scale_visible_per_thermal_pixel": [sx, sy],
        "method": method_name,
        "nodes_carried": carried.len(),
        "nodes_outside_the_visible_image": outside,
        "each_node": carried,
        "overlay": overlay,
        "overlay_marks": overlay_marks,
        "earlier_fusions_in_the_graph": earlier,
        "earlier_fusions": if earlier > 0 {
            serde_json::json!(format!("{earlier} earlier fusion(s) with a visible image are in this graph: their reference nodes and edges remain, and the nodes' visible fields state this one"))
        } else {
            serde_json::Value::Null
        },
        "reference_node": ref_nid,
        "basis": "the visible image was read and every spatial node of the graph that falls inside it under the registration above was carried into it (the others are counted); the thermal pixel grid is not in the graph, so no per-pixel fusion of the two images was made",
    }))
}

/// Headerless sensor counts (little-endian, 8 or 9..16 bits per sample in two bytes) turned into kelvin by the stated Planck constants,
/// emissivity and atmospheric transmission (the object signal is what remains after those two).
fn analyze_raw_adc(executor: &PipelineExecutor, path: &str, width: u32, height: u32, bits: u32, c: &RadiometricCoefficients, regions: bool) -> Result<ThermalAnalysisResult, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let n = width as usize * height as usize;
    let size = if bits <= 8 { 1 } else if bits <= 16 { 2 } else { return Err(format!("bit depth {bits} is not read")) };
    if n == 0 || bytes.len() != n * size { return Err(format!("{path}: {} bytes, but {width}×{height} samples of {size} byte(s) need {}", bytes.len(), n * size)); }
    let missing: Vec<&str> = [("planck_r1", c.planck_r1 > 0.0), ("planck_r2", c.planck_r2 > 0.0), ("planck_b", c.planck_b > 0.0), ("emissivity", c.emissivity > 0.0 && c.emissivity <= 1.0), ("atmospheric_trans", c.atmospheric_trans > 0.0)].iter().filter(|x| !x.1).map(|x| x.0).collect();
    if !missing.is_empty() { return Err(format!("sensor parameters missing or out of range: {} (none is assumed)", missing.join(", "))); }
    let temps: Vec<f32> = (0..n).map(|i| {
        let v = if size == 1 { bytes[i] as f64 } else { u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]) as f64 };
        let object = v / c.emissivity as f64 / c.atmospheric_trans as f64;
        (c.planck_b as f64 / (c.planck_r1 as f64 / (c.planck_r2 as f64 * (object + c.planck_o as f64)) + c.planck_f as f64).ln()) as f32
    }).collect();
    thermal_statistics(executor, format!("Raw ADC: {path} {width}×{height} {bits} bit; reflected and atmospheric emission are not subtracted (their temperatures are not stated)"), width, height, temps, Some(serde_json::to_value(c).map_err(|e| e.to_string())?), regions)
}

/// CSV: the first column is the time (any text), every other column one sensor. An unreadable value is absent in its place, never filled.
fn read_temperature_log(path: &str, positions: &[TempSensorPosition]) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let split = |l: &str| l.split(|c| c == ',' || c == ';' || c == '\t').map(|c| c.trim().to_string()).collect::<Vec<_>>();
    let header = split(lines.next().ok_or_else(|| format!("{path}: empty"))?);
    if header.len() < 2 { return Err(format!("{path}: a log needs a time column and at least one sensor column")); }
    let mut times = Vec::new();
    let mut series: Vec<Vec<Option<f64>>> = vec![Vec::new(); header.len() - 1];
    for (n, line) in lines.enumerate() {
        let cells = split(line);
        if cells.len() != header.len() { return Err(format!("{path}: row {} has {} cells, the header {}", n + 1, cells.len(), header.len())); }
        times.push(cells[0].clone());
        for (k, v) in series.iter_mut().enumerate() { v.push(cells[k + 1].parse::<f64>().ok().filter(|x| x.is_finite())); }
    }
    if times.is_empty() { return Err(format!("{path}: no data row")); }
    let sensors: Vec<serde_json::Value> = header[1..].iter().zip(series).map(|(name, v)| {
        let have: Vec<f64> = v.iter().flatten().copied().collect();
        let stats = (!have.is_empty()).then(|| serde_json::json!({ "min": have.iter().cloned().fold(f64::INFINITY, f64::min), "max": have.iter().cloned().fold(f64::NEG_INFINITY, f64::max), "mean": have.iter().sum::<f64>() / have.len() as f64 }));
        let at = positions.iter().find(|p| &p.sensor_id == name);
        serde_json::json!({ "sensor": name, "location": at.map(|p| p.location_description.clone()), "values": v, "unreadable": v.len() - have.len(), "statistics": stats })
    }).collect();
    Ok(serde_json::json!({ "time_column": header[0], "times": times, "sensors": sensors, "unit": "as written in the file (the log states none to this reader)" }))
}

/// Temperatures of a FLIR radiometric JPEG, their statistics, and (asked for) the hot / cold regions.
fn analyze_flir(executor: &PipelineExecutor, path: &str, regions: bool) -> Result<ThermalAnalysisResult, String> {
    let f = flir::read(path)?;
    let mut out = thermal_statistics(executor, format!("FLIR Radiometric: {path}"), f.width, f.height, f.temps_k, Some(f.constants), regions)?;
    // the camera and capture time the file's own EXIF states (2026-12-14: both were left empty); quantities it does not state stay unknown
    let tags = exif::parse_exif(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?);
    let tag = |k: &str| tags.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let sensor_info = (tag("make").is_some() || tag("model").is_some()).then(|| ThermalSensor {
        manufacturer: tag("make").unwrap_or_default(), model: tag("model").unwrap_or_default(), resolution: (out.width_pixels, out.height_pixels),
        spectral_range_um: (f32::NAN, f32::NAN), pixel_pitch_um: f32::NAN, netd_mk: f32::NAN, fov_deg: (f32::NAN, f32::NAN), focal_length_mm: f32::NAN, ..Default::default() });
    out.acquisition_time = tag("datetime_original").or_else(|| tag("datetime"));
    // 2026-12-15: a position the file STATES (EXIF GPS) is the scene's location: a zero-area extent; absent when the file states none (never guessed)
    if let (Some(la), Some(lo)) = (tags.get("gps_latitude").and_then(|v| v.as_f64()), tags.get("gps_longitude").and_then(|v| v.as_f64())) {
        out.geo_extent = Some(GeoExtent { min_lat: la, max_lat: la, min_lon: lo, max_lon: lo });
    }
    out.sensor_info = sensor_info;
    Ok(out)
}

/// Statistics, 1 K histogram and (asked for) the hot / cold region graph of a temperature grid in kelvin.
fn thermal_statistics(executor: &PipelineExecutor, source: String, width: u32, height: u32, temps_k: Vec<f32>, constants: Option<serde_json::Value>, regions: bool) -> Result<ThermalAnalysisResult, String> {
    let n = temps_k.len();
    let finite: Vec<f64> = temps_k.iter().map(|&t| t as f64).filter(|t| t.is_finite()).collect();
    if finite.len() != n || n == 0 { return Err(format!("{source}: {} of {n} pixels have no temperature (counts outside the calibration)", n - finite.len())); }
    let mean = finite.iter().sum::<f64>() / n as f64;
    let mut sorted = finite.clone();
    sorted.sort_by(f64::total_cmp);
    let mut histogram: std::collections::BTreeMap<i64, u32> = Default::default();
    for t in &finite { *histogram.entry(t.floor() as i64).or_insert(0) += 1; }
    let region_graph = if regions {
        let grid: Vec<Vec<f32>> = temps_k.chunks(width as usize).map(<[f32]>::to_vec).collect();
        let request = serde_json::json!({ "type": "ComputeGridRegions", "grid": grid, "unit": "K", "grid_id": source });
        real::try_handle(&request.to_string()).and_then(|s| serde_json::from_str(&s).ok())
    } else { None };
    Ok(ThermalAnalysisResult {
        analysis_id: executor.generate_id(),
        source_description: source,
        width_pixels: width,
        height_pixels: height,
        min_temp_k: sorted[0] as f32,
        max_temp_k: sorted[n - 1] as f32,
        mean_temp_k: mean as f32,
        std_temp_k: (finite.iter().map(|t| (t - mean).powi(2)).sum::<f64>() / n as f64).sqrt() as f32,
        median_temp_k: if n % 2 == 1 { sorted[n / 2] as f32 } else { ((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0) as f32 },
        temperature_histogram: histogram.into_iter().map(|(k, c)| (k as f32, c)).collect(),
        calibration_constants: constants,
        region_graph,
        ..Default::default()
    })
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: ThermalAnalysisResult, project_id: u64, run_judge: bool) -> ThermalModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("thermal", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<ThermalModalityOutput, String> {
    let pending = graph_enrich::read_pending("thermal", graph_id)?;
    if !judge {
        return Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let ThermalModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<ThermalModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a ThermalModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("thermal", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: ThermalAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> ThermalModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("thermal:classification_fill", &mut analysis.hotspots, "classification", &["IndustrialEquipment", "ElectricalFault", "Fire", "Combustion", "BiologicalMetabolism", "FrictionHeat", "ChemicalReaction", "SolarReflection", "GeothermalVent", "VehicleEngine", "PowerLine", "Building_HVAC"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("thermal:source_class_fill", &mut analysis.heat_sources, "source_class", &["IndustrialEquipment", "ElectricalFault", "Fire", "Combustion", "BiologicalMetabolism", "FrictionHeat", "ChemicalReaction", "SolarReflection", "GeothermalVent", "VehicleEngine", "PowerLine", "Building_HVAC"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("thermal:classification_fill", &mut analysis.coldspots, "classification", &["Water", "Shadow", "Vegetation", "IceSnow", "UndergroundFeature", "CoolAirInfiltration", "EvaporativeCooling", "Insulation"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("thermal:material_class_fill", &mut analysis.material_zones, "material_class", &["Metal_High_Emissivity", "Metal_Low_Emissivity", "Concrete", "Asphalt", "Vegetation", "Water", "Soil_Dry", "Soil_Wet", "Rock", "Wood", "Plastic", "Glass", "Ceramic", "Organic_Tissue", "Insulation", "Paint_Coated"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("thermal:anomaly_type_fill", &mut analysis.anomalies, "anomaly_type", &["Subsurface", "Electrical", "Mechanical", "Biological", "Environmental", "Construction_Defect", "Leak", "Fire_Precursor"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("thermal:organism_type_fill", &mut analysis.biological_signatures, "organism_type", &["Human", "Animal", "Plant", "Insect"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let region_graph = analysis.region_graph.clone();
    supplied_records::typed(&[("emissivity_map", "EmissivityZoneNode"), ("geo_extent", "GeographicLocationNode")]);
    let supplied = supplied_records::records(&analysis, &["acquisition_time", "geo_extent", "sensor_info", "temperature_histogram", "calibration_constants", "emissivity_map", "temperature_log", "spatial_resolution_m", "std_temp_k", "median_temp_k", "atmospheric_correction_applied", "emissivity_correction_applied", "processing_notes"]);
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<ThermalGraphNode> = Vec::new();
    let mut edges: Vec<ThermalGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(ThermalGraphNode {
        node_id: root_id, node_type: ThermalNodeType::ThermalScene,
        content: format!("Thermal scene: {}×{}px {:?} T={:.1}–{:.1}°C hotspots={} anomalies={}",
            analysis.width_pixels, analysis.height_pixels, analysis.spectral_band,
            PipelineExecutor::kelvin_to_celsius(analysis.min_temp_k),
            PipelineExecutor::kelvin_to_celsius(analysis.max_temp_k),
            analysis.hotspots.len(), analysis.anomalies.len()),
        temperature_k: Some(analysis.mean_temp_k),
        materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["thermal".into(), "infrared".into(), format!("{:?}", analysis.spectral_band).to_lowercase()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── HOTSPOT NODES ──
    let hotspot_node_ids: Vec<(u64, u64)> = analysis.hotspots.iter().map(|hs| {
        let hid = node_id;
        let power_w = PipelineExecutor::estimate_radiated_power(
            0.9, hs.area_m2.unwrap_or(0.01), hs.peak_temp_k
        );
        nodes.push(ThermalGraphNode {
            node_id: hid, node_type: ThermalNodeType::HotspotNode,
            content: format!("Hotspot {}: peak={:.1}°C +{:.1}K area={}px power≈{:.1}W", shown_type(&hs.classification, run_judge), PipelineExecutor::kelvin_to_celsius(hs.peak_temp_k), hs.delta_t_k, hs.area_pixels, power_w),
            temperature_k: Some(hs.peak_temp_k),
            delta_t_k: Some(hs.delta_t_k),
            area_pixels: Some(hs.area_pixels), area_m2: hs.area_m2,
            pixel_location: Some(hs.pixel_location), geo_location: hs.geo_location,
            thermal_class: (if not_stated::is_stated(&hs.classification) { Some(format!("{:?}", hs.classification)) } else { None }),
            timestamp: hs.timestamp,
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Hotspot/{}", project_id, graph_id, hs.hotspot_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["hotspot".into()]; if not_stated::is_stated(&hs.classification) { __kw.push(format!("{:?}", hs.classification).to_lowercase()); } __kw },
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
            let ev_node_id = hid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "thermal",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "HotspotNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: hid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (hs.hotspot_id, hid)
    }).collect();

    // ── COLDSPOT NODES ──
    for cs in &analysis.coldspots {
        let cid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: cid, node_type: ThermalNodeType::ColdspotNode,
            content: format!("Coldspot {}: min={:.1}°C {:.1}K below bg area={}px", shown_type(&cs.classification, run_judge), PipelineExecutor::kelvin_to_celsius(cs.min_temp_k), cs.delta_t_k.abs(), cs.area_pixels),
            temperature_k: Some(cs.min_temp_k), delta_t_k: Some(cs.delta_t_k),
            area_pixels: Some(cs.area_pixels), area_m2: cs.area_m2,
            pixel_location: Some(cs.pixel_location), geo_location: cs.geo_location,
            thermal_class: (if not_stated::is_stated(&cs.classification) { Some(format!("{:?}", cs.classification)) } else { None }),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Coldspot/{}", project_id, graph_id, cs.coldspot_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["coldspot".into()]; if not_stated::is_stated(&cs.classification) { __kw.push(format!("{:?}", cs.classification).to_lowercase()); } __kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── GRADIENT NODES ──
    for grad in &analysis.thermal_gradients {
        let gid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: gid, node_type: ThermalNodeType::ThermalGradientNode,
            content: format!("Gradient: {:.2}K/m dir={:.0}° T={:.1}°C→{:.1}°C{}",
                grad.gradient_magnitude_k_per_m, grad.gradient_direction_deg,
                PipelineExecutor::kelvin_to_celsius(grad.start_temp_k),
                PipelineExecutor::kelvin_to_celsius(grad.end_temp_k),
                grad.physical_interpretation.as_deref().filter(|i| !not_stated::is_unknown_label(i)).map(|i| format!(" interp={i:?}")).unwrap_or_default()),   // 2026-12-16: not stated = left out
            temperature_k: Some((grad.start_temp_k + grad.end_temp_k) / 2.0),
            delta_t_k: Some(grad.end_temp_k - grad.start_temp_k),
            pixel_location: Some(grad.start_pixel),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Gradient/{}", project_id, graph_id, grad.gradient_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["gradient".into(), "thermal-boundary".into()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: gid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── ISOTHERM NODES ──
    for iso in analysis.isothermal_contours.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let iid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: iid, node_type: ThermalNodeType::IsothermalContourNode,
            content: format!("Isotherm: T={:.1}°C area={}px closed={}", PipelineExecutor::kelvin_to_celsius(iso.temperature_k), iso.area_enclosed_pixels, iso.is_closed),
            temperature_k: Some(iso.temperature_k), area_pixels: Some(iso.area_enclosed_pixels), area_m2: iso.area_enclosed_m2,
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Isotherm/{}", project_id, graph_id, iso.contour_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["isotherm".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: iid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── MATERIAL ZONE NODES ──
    let mat_node_ids: Vec<(u64, u64)> = analysis.material_zones.iter().map(|mz| {
        let mid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: mid, node_type: ThermalNodeType::MaterialZoneNode,
            content: format!("MaterialZone {}: mat={:?} T={:.1}°C ε={:.2} stability={:.2}", shown_type(&mz.material_class, run_judge), mz.inferred_material.as_deref().unwrap_or("?"), PipelineExecutor::kelvin_to_celsius(mz.mean_temp_k), mz.emissivity_estimate, mz.temp_stability),
            temperature_k: Some(mz.mean_temp_k), emissivity: Some(mz.emissivity_estimate),
            area_pixels: Some(mz.area_pixels), pixel_location: Some(mz.representative_pixel),
            thermal_class: (if not_stated::is_stated(&mz.material_class) { Some(format!("{:?}", mz.material_class)) } else { None }),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/MaterialZone/{}", project_id, graph_id, mz.zone_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["material-zone".into()]; if not_stated::is_stated(&mz.material_class) { kw.push(format!("{:?}",mz.material_class).to_lowercase()); }; if let Some(ref m) = mz.inferred_material { kw.push(m.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: mid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Material zone → indicates material state
        edges.push(ThermalGraphEdge { edge_id, from_node: mid, to_node: root_id, edge_type: ThermalEdgeType::IndicatesMaterialState, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cross-modal: material → hyperspectral emissivity (126)
        edges.push(ThermalGraphEdge {
            edge_id, from_node: mid, to_node: mid,
            edge_type: ThermalEdgeType::EmissivityCorrelatesWithHSI, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("hyperspectral")); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
        (mz.zone_id, mid)
    }).collect();

    // ── ANOMALY NODES ──
    for anomaly in &analysis.anomalies {
        let aid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: aid, node_type: ThermalNodeType::ThermalAnomalyNode,
            content: format!("ThermalAnomaly {}: T={:.1}°C ΔT={:.1}K{}", shown_type(&anomaly.anomaly_type, run_judge), PipelineExecutor::kelvin_to_celsius(anomaly.anomaly_temp_k), anomaly.delta_t_k, anomaly.possible_cause.as_deref().filter(|c| !not_stated::is_unknown_label(c)).map(|c| format!(" cause={c:?}")).unwrap_or_default()),   // 2026-12-16: not stated = left out
            temperature_k: Some(anomaly.anomaly_temp_k), delta_t_k: Some(anomaly.delta_t_k),
            pixel_location: Some(anomaly.pixel_location), geo_location: anomaly.geo_location,
            thermal_class: (if not_stated::is_stated(&anomaly.anomaly_type) { Some(format!("{:?}", anomaly.anomaly_type)) } else { None }),
            timestamp: anomaly.timestamp,
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Anomaly/{}", project_id, graph_id, anomaly.anomaly_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["anomaly".into()]; if not_stated::is_stated(&anomaly.anomaly_type) { __kw.push(format!("{:?}", anomaly.anomaly_type).to_lowercase()); } __kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: aid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        edges.push(ThermalGraphEdge { edge_id, from_node: aid, to_node: root_id, edge_type: ThermalEdgeType::AnomalyRelativeTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── BIOLOGICAL SIGNATURE NODES ──
    for bio in &analysis.biological_signatures {
        let bid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: bid, node_type: ThermalNodeType::BiologicalSignatureNode,
            content: format!("BioSig {}: surface={:.1}°C ΔT={:.1}K symmetry={:.2} region={:?} note={:?}", shown_type(&bio.organism_type, run_judge), PipelineExecutor::kelvin_to_celsius(bio.surface_temp_k), bio.delta_t_k, bio.symmetry_score, bio.body_region.as_deref().unwrap_or("?"), bio.medical_note.as_deref().unwrap_or("none")),
            temperature_k: Some(bio.surface_temp_k), delta_t_k: Some(bio.delta_t_k),
            pixel_location: Some(bio.pixel_location),
            thermal_class: (if not_stated::is_stated(&bio.organism_type) { Some(format!("{:?}", bio.organism_type)) } else { None }),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/BioSig/{}", project_id, graph_id, bio.signature_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["biological".into()]; if not_stated::is_stated(&bio.organism_type) { __kw.push(format!("{:?}", bio.organism_type).to_lowercase()); } __kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: bid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Bio thermal → biology modality cross-link (111)
        edges.push(ThermalGraphEdge {
            edge_id, from_node: bid, to_node: bid,
            edge_type: ThermalEdgeType::LinkedToBiology, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("biology")); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
    }

    // 2026-12-16: model labels (proposed, then voted strength-N) go BESIDE what the source states, never over it; only with judging on. The thermal node has no property map, so the label rides in the content and a keyword.
    // The analysis states no scene context, so none is invented: the hotspot classifier gets the empty context.
    if run_judge {
        let mut notes: Vec<(u64, String, String)> = Vec::new();
        for (hs_id, label) in executor.classify_hotspots_llm(&analysis.hotspots, "").await {
            if let Some(&(_, nid)) = hotspot_node_ids.iter().find(|(id, _)| *id == hs_id) { notes.push((nid, format!(" | judged hotspot class: {label}; model-proposed and confirmed by the strength-N yes/no (site thermal:hotspot_class), the stated classification is unchanged"), format!("judged-hotspot-class:{}", label.to_lowercase()))); }
        }
        for (zone_id, label) in executor.classify_material_zones_llm(&analysis.material_zones).await {
            if let Some(&(_, nid)) = mat_node_ids.iter().find(|(id, _)| *id == zone_id) { notes.push((nid, format!(" | judged material: {label}; model-proposed and confirmed by the strength-N yes/no (site thermal:material_zone), the stated inferred_material is unchanged"), format!("judged-material:{}", label.to_lowercase()))); }
        }
        for (sig_id, label) in executor.interpret_biological_signatures_llm(&analysis.biological_signatures).await {
            let suffix = format!("/BioSig/{sig_id}");
            if let Some(nid) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) { notes.push((nid, format!(" | judged biological interpretation: {label}; model-proposed and confirmed by the strength-N yes/no (site thermal:biological_signature)"), "judged-biological-interpretation".to_string())); }
        }
        for (nid, text, kw) in notes {
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == nid) { n.content.push_str(&text); n.keywords.push(kw); }
        }
    }

    // ── HEAT SOURCE NODES ──
    for hs in &analysis.heat_sources {
        let hsid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: hsid, node_type: ThermalNodeType::HeatSourceNode,
            content: format!("HeatSource: T={:.1}°C P={:.1}W A={:.3}m² ε={:.2} class={}", PipelineExecutor::kelvin_to_celsius(hs.temperature_k), hs.estimated_power_w, hs.area_m2, hs.emissivity, shown_type(&hs.source_class, run_judge)),
            temperature_k: Some(hs.temperature_k), emissivity: Some(hs.emissivity),
            area_m2: Some(hs.area_m2), pixel_location: Some(hs.pixel_location), geo_location: hs.geo_location,
            thermal_class: (if not_stated::is_stated(&hs.source_class) { Some(format!("{:?}", hs.source_class)) } else { None }),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/HeatSource/{}", project_id, graph_id, hs.source_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["heat-source".into()]; if not_stated::is_stated(&hs.source_class) { __kw.push(format!("{:?}", hs.source_class).to_lowercase()); } __kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: hsid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        edges.push(ThermalGraphEdge { edge_id, from_node: hsid, to_node: root_id, edge_type: ThermalEdgeType::EmitsHeat, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── TEMPORAL TREND NODES ──
    for trend in &analysis.temporal_trends {
        let tid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: tid, node_type: ThermalNodeType::TemporalTrendNode,
            content: format!("TemporalTrend {:?}: rate={:.3}K/s R²={:.2} {}", trend.trend_type, trend.rate_k_per_sec, trend.r_squared, trend.interpretation),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/Trend/{}", project_id, graph_id, trend.trend_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["trend".into(), format!("{:?}", trend.trend_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: tid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── LAND SURFACE TEMP NODE ──
    if let Some(ref lst) = analysis.land_surface_temp {
        let lstid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: lstid, node_type: ThermalNodeType::LandSurfaceTempNode,
            content: format!("LST: mean={:.1}°C range={:.1}–{:.1}°C UHI={:?}°C algo={}",
                PipelineExecutor::kelvin_to_celsius(lst.mean_lst_k),
                PipelineExecutor::kelvin_to_celsius(lst.min_lst_k),
                PipelineExecutor::kelvin_to_celsius(lst.max_lst_k),
                lst.urban_heat_island_delta_k, lst.retrieval_algorithm),
            temperature_k: Some(lst.mean_lst_k),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/LST", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["land-surface-temperature".into(), "lst".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: lstid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        // LST → geospatial cross-modal
        edges.push(ThermalGraphEdge { edge_id: edge_id + 1, from_node: lstid, to_node: lstid, edge_type: ThermalEdgeType::PlottedOnGeoMap, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
        edge_id += 2; node_id += 1;
    }

    // ── HEAT FLUX MAP NODE ──
    if let Some(ref hf) = analysis.heat_flux_map {
        let hfid = node_id;
        nodes.push(ThermalGraphNode {
            node_id: hfid, node_type: ThermalNodeType::HeatFluxNode,
            content: format!("HeatFlux: mean={:.1}W/m² max={:.1}W/m² total≈{:?}W",
                hf.mean_flux_w_per_m2, hf.max_flux_w_per_m2, hf.total_power_estimate_w.map(|p| format!("{:.0}", p)).unwrap_or_else(|| "?".into())),
            materialized_path: Some(format!("/Modalities/Thermal/Project_{}/Graph_{}/HeatFlux", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["heat-flux".into(), "radiometry".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThermalGraphEdge { edge_id, from_node: root_id, to_node: hfid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── HOTSPOT → MATERIAL ZONE thermal coupling ──
    for (hs_id, hs_nid) in &hotspot_node_ids {
        // Find the hottest material zone and couple to it
        if let Some(&(_, mat_nid)) = mat_node_ids.first() {
            edges.push(ThermalGraphEdge {
                edge_id, from_node: *hs_nid, to_node: mat_nid,
                edge_type: ThermalEdgeType::ThermallyCoupledTo, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
            });
            edge_id += 1;
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): TIME ORDER — for every node kind with >= 2 timestamped nodes, consecutive nodes (by timestamp) get `TemporallyPrecedes` ("earlier frame of the same region/kind"). Spatial ones (AdjacentColdRegion, IsothermEncloses, GradientBetween) need the region geometry / gradient products and stay in the triage.
    {
        let mut by_kind: HashMap<String, Vec<(f64, u64)>> = HashMap::new();
        for n in &nodes { if let Some(t) = n.timestamp { by_kind.entry(format!("{:?}", n.node_type)).or_default().push((t, n.node_id)); } }
        for (_, mut v) in by_kind { v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)); for w in v.windows(2) {
            edges.push(ThermalGraphEdge { edge_id, from_node: w[0].1, to_node: w[1].1, edge_type: ThermalEdgeType::TemporallyPrecedes, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } }
    }

    // STATED LINKS (2026-12-03)
    {
        let by = |nodes: &Vec<ThermalGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<ThermalGraphNode>, edges: &mut Vec<ThermalGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: ThermalNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Thermal/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(ThermalGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(ThermalGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<ThermalGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ThermalEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(ThermalGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let prop = |k: &str, v: serde_json::Value| -> HashMap<String, serde_json::Value> { [(k.to_string(), v)].into_iter().collect() };
        for b in &analysis.stated_links.bridges {
            let (Some(x), Some(y)) = (by(&nodes, format!("/MaterialZone/{}", b.zone_a)), by(&nodes, format!("/MaterialZone/{}", b.zone_b))) else { continue };
            let mut properties = prop("basis", serde_json::json!(b.basis));
            properties.insert("delta_k".to_string(), serde_json::json!(b.delta_k));
            link(&mut edges, &mut edge_id, x, y, ThermalEdgeType::ThermalBridgeTo, properties);
        }
        for f in &analysis.stated_links.flux_through {
            let Some(z) = by(&nodes, format!("/MaterialZone/{}", f.zone_id)) else { continue };
            if f.boundary.is_empty() { continue; }
            let bn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThermalNodeType::BoundaryNode, format!("Boundary/{}", f.boundary), format!("Boundary {}", f.boundary));
            let mut properties = prop("basis", serde_json::json!(f.basis));
            properties.insert("flux_w_per_m2".to_string(), serde_json::json!(f.flux_w_per_m2));
            link(&mut edges, &mut edge_id, z, bn, ThermalEdgeType::HeatFluxThrough, properties);
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<ThermalGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<ThermalGraphNode>, edges: &mut Vec<ThermalGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: ThermalNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Thermal/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(ThermalGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(ThermalGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<ThermalGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ThermalEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(ThermalGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for a in &analysis.stated_links.adjacent_cold {
            let (Some(x), Some(y)) = (by(&nodes, format!("/Coldspot/{}", a.coldspot_a)), by(&nodes, format!("/Coldspot/{}", a.coldspot_b))) else { continue };
            link(&mut edges, &mut edge_id, x, y, ThermalEdgeType::AdjacentColdRegion, serde_json::json!(a.basis));
        }
        // the regions of the field as (path, pixel, mean temperature)
        let regions: Vec<(String, (u32, u32), f32)> = analysis.hotspots.iter().map(|h| (format!("/Hotspot/{}", h.hotspot_id), h.pixel_location, h.mean_temp_k))
            .chain(analysis.coldspots.iter().map(|c| (format!("/Coldspot/{}", c.coldspot_id), c.pixel_location, c.mean_temp_k))).collect();
        // IsothermEncloses: a CLOSED contour's pixel chain contains a region's pixel (ray casting, exact on the stated geometry)
        for iso in analysis.isothermal_contours.iter().filter(|i| i.is_closed && i.pixel_chain.len() >= 3) {
            let Some(cn) = by(&nodes, format!("/Isotherm/{}", iso.contour_id)) else { continue };
            for (path, p, _) in &regions {
                let (px, py) = (p.0 as f64, p.1 as f64);
                let mut inside = false;
                let mut j = iso.pixel_chain.len() - 1;
                for i in 0..iso.pixel_chain.len() {
                    let (xi, yi) = (iso.pixel_chain[i].0 as f64, iso.pixel_chain[i].1 as f64);
                    let (xj, yj) = (iso.pixel_chain[j].0 as f64, iso.pixel_chain[j].1 as f64);
                    if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi { inside = !inside; }
                    j = i;
                }
                if !inside { continue; }
                if let Some(rn) = by(&nodes, path.clone()) { link(&mut edges, &mut edge_id, cn, rn, ThermalEdgeType::IsothermEncloses, serde_json::json!("the region's pixel lies inside the closed contour")); }
            }
        }
        // EvolutionOf: each temporal frame follows the previous one in time (the same scene observed again)
        let mut frames: Vec<&ThermalFrameSummary> = analysis.temporal_frames.iter().collect();
        frames.sort_by(|a, b| a.timestamp_sec.total_cmp(&b.timestamp_sec));
        let mut previous: Option<u64> = None;
        for f in frames {
            let fnode = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThermalNodeType::FrameNode, format!("Frame/{}", f.frame_index), format!("Frame {} t={}s mean={:.2}K max={:.2}K", f.frame_index, f.timestamp_sec, f.mean_temp_k, f.max_temp_k));
            if let Some(p) = previous { link(&mut edges, &mut edge_id, fnode, p, ThermalEdgeType::EvolutionOf, serde_json::json!("the next frame in time")); }
            previous = Some(fnode);
        }
        // GradientBetween: the region nearest to each end of a gradient is NOMINATED; a yes/no decides that the gradient runs between those two regions
        if run_judge {
            let nearest = |p: (u32, u32)| regions.iter().min_by_key(|r| { let (dx, dy) = (r.1 .0 as i64 - p.0 as i64, r.1 .1 as i64 - p.1 as i64); dx * dx + dy * dy });
            for g in &analysis.thermal_gradients {
                let (Some(a), Some(b)) = (nearest(g.start_pixel), nearest(g.end_pixel)) else { continue };
                if a.0 == b.0 { continue; }
                let (Some(x), Some(y)) = (by(&nodes, a.0.clone()), by(&nodes, b.0.clone())) else { continue };
                let q = format!("A temperature gradient of {:.2} K/m runs from pixel {:?} ({:.2} K) to pixel {:?} ({:.2} K). The nearest region to its start is at pixel {:?} (mean {:.2} K), to its end at pixel {:?} (mean {:.2} K). Does this gradient run between these two regions?", g.gradient_magnitude_k_per_m, g.start_pixel, g.start_temp_k, g.end_pixel, g.end_temp_k, a.1, a.2, b.1, b.2);
                let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("thermal:gradient_between", "nearest region to each end of the gradient", &q, yes);
                if yes { link(&mut edges, &mut edge_id, x, y, ThermalEdgeType::GradientBetween, record); }
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&ThermalGraph { zero_shot_relations: vec![], zero_shot_rejected: vec![], graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }] });
    if let Err(e) = created_save {
        eprintln!("thermal create_graph: initial save_graph failed for graph {}: {e}", graph_id);
        save_error.get_or_insert(format!("initial save_graph: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(ThermalGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }


    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    // Remove cross-modal self-loops that served as placeholders — replace with metadata in properties
    edges.retain(|e| e.from_node != e.to_node || matches!(e.edge_type, ThermalEdgeType::EmissivityCorrelatesWithHSI | ThermalEdgeType::LinkedToBiology | ThermalEdgeType::PlottedOnGeoMap | ThermalEdgeType::ThermalSurface3D | ThermalEdgeType::FusedWithVisible | ThermalEdgeType::GeneratedByFriction | ThermalEdgeType::FeedbackToControl | ThermalEdgeType::CrossFusedWithRadar));

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = ThermalGraph { zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected, graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }] };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }
    if let Some(regions) = region_graph.as_ref().map(|r| &r["graph"]) {
        let first = final_graph.nodes.len();
        match supplied_records::draw_regions(&mut final_graph.nodes, &mut final_graph.edges, final_graph.root_node_id, regions, "RegionNode") {
            Err(e) => { save_error.get_or_insert(format!("regions not drawn: {e}")); }
            // 2026-12-16: the relations measured on the masks, between the nodes just drawn (they were computed and dropped here)
            Ok(drawn) if final_graph.nodes.len() - first == drawn => {
                let ids: Vec<u64> = final_graph.nodes[first..].iter().map(|n| n.node_id).collect();
                let (links, unread) = region_links::of(regions, &ids);
                let mut next = final_graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                for (from, to, kind, measured) in links {
                    let edge_type = match kind { region_links::Kind::Adjacent => ThermalEdgeType::AdjacentRegion, region_links::Kind::BoxEncloses => ThermalEdgeType::RegionBoxEncloses };
                    let properties = HashMap::from([("measured".to_string(), measured)]);
                    final_graph.edges.push(ThermalGraphEdge { edge_id: next, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                    next += 1;
                }
                if !unread.is_empty() { save_error.get_or_insert(format!("{} region relation(s) named a region with no node or an unknown kind", unread.len())); }
            }
            Ok(drawn) => { save_error.get_or_insert(format!("region relations not drawn: {drawn} regions but {} nodes", final_graph.nodes.len() - first)); }
        }
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("thermal create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("thermal", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => ThermalModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => ThermalModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_thermal_graph(&mut final_graph).await {
        eprintln!("thermal persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }
    ThermalModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error, ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: ThermalModalityAction) -> Result<ThermalModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: ThermalModalityOutput) -> ThermalModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = ThermalAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.emissivity_map { a.emissivity_map = Some(v.clone()); any = true; }
    if let Some(v) = out.anomaly_map.as_ref().filter(|v| !v.is_empty()) { a.anomalies.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.heat_flux_map { a.heat_flux_map = Some(v.clone()); any = true; }
    if let Some(v) = out.temporal_trend.as_ref().filter(|v| !v.is_empty()) { a.temporal_trends.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: ThermalModalityAction) -> Result<ThermalModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        ThermalModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(ThermalModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(ThermalModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        ThermalModalityAction::Analyze { data, detect_hotspots, detect_coldspots, compute_gradients, classify_materials, detect_anomalies } => {
            if let ThermalDataSource::RawADC { file_path, width, height, bit_depth, radiometric_coefficients } = &data {
                let analysis = analyze_raw_adc(&executor, file_path, *width, *height, *bit_depth, radiometric_coefficients, detect_hotspots || detect_coldspots)?;
                return Ok(ThermalModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
            }
            if let ThermalDataSource::TemperatureLog { file_path, format: TempLogFormat::CSV, sensor_positions } = &data {
                let log = read_temperature_log(file_path, sensor_positions)?;
                let analysis = ThermalAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("temperature log: {file_path}"), temperature_log: Some(log), ..Default::default() };
                return Ok(ThermalModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
            }
            if let ThermalDataSource::FLIRRadiometric { file_path, .. } = &data {
                let analysis = analyze_flir(&executor, file_path, detect_hotspots || detect_coldspots)?;
                return Ok(ThermalModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                ThermalDataSource::ThermalImageFile { file_path, format, sensor, .. } =>
                    format!("ThermalImage: {} {:?} sensor={:?}", file_path, format, sensor.as_ref().map(|s| &s.model)),
                ThermalDataSource::FLIRRadiometric { file_path, .. } =>
                    format!("FLIR Radiometric: {}", file_path),
                ThermalDataSource::RawADC { file_path, width, height, bit_depth, .. } =>
                    format!("Raw ADC: {} {}×{} {}bit", file_path, width, height, bit_depth),
                ThermalDataSource::ThermalVideoFile { file_path, fps, .. } =>
                    format!("Thermal Video: {} {:.1}fps", file_path, fps),
                ThermalDataSource::SatelliteThermal { file_path, sensor, .. } =>
                    format!("Satellite: {} {:?}", file_path, sensor),
                ThermalDataSource::TemperatureLog { file_path, sensor_positions, .. } =>
                    format!("TempLog: {} {} sensors", file_path, sensor_positions.len()),
                ThermalDataSource::SimulationOutput { file_path, time_steps, .. } =>
                    format!("Simulation: {} {} time steps", file_path, time_steps.len()),
                ThermalDataSource::LiveStream { endpoint, .. } =>
                    format!("LiveStream: {}", endpoint),
                ThermalDataSource::MultiSpectralThermal { lwir_path, mwir_path, .. } =>
                    format!("MultiSpectral: LWIR={} MWIR={:?}", lwir_path, mwir_path),
            };
            return Ok(ThermalModalityOutput { success: false, error: Some(format!("{} — received: {}", "thermal analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a thermal analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        ThermalModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        ThermalModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        ThermalModalityAction::UpdateGraph { graph_id, new_frames, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();
            for frame in &new_frames {
                graph.nodes.push(ThermalGraphNode {
                    node_id: next_nid, node_type: ThermalNodeType::ThermalImageNode,
                    content: format!("Frame {}: t={:.1}s mean={:.1}°C max={:.1}°C hotspots={}",
                        frame.frame_index, frame.timestamp_sec,
                        PipelineExecutor::kelvin_to_celsius(frame.mean_temp_k),
                        PipelineExecutor::kelvin_to_celsius(frame.max_temp_k),
                        frame.hotspot_count),
                    temperature_k: Some(frame.mean_temp_k), timestamp: Some(frame.timestamp_sec as f64),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["frame".into(), "thermal".into()], hotness_score: 0.0, ..Default::default()
                });
                graph.edges.push(ThermalGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ThermalEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                next_eid += 1; next_nid += 1;
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} new frames → {} new nodes", new_frames.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThermalModalityAction::ComputeEmissivity { graph_id, reference_temps } => {
            let graph = executor.load_graph(graph_id)?;
            // At a reference pixel of known temperature, ε = (T_read / T_true)^4, reflected ambient neglected (stated). T_read is the
            // graph's own reading at that pixel; a reference with no reading is left out. Nothing is assumed (was 0.95, or an invented curve).
            let values: Vec<f32> = reference_temps.iter().filter_map(|r| {
                let read = graph.nodes.iter().find(|n| n.pixel_location == Some(r.pixel_location))?.temperature_k?;
                emissivity_from_reading(read, r.known_temp_k)
            }).collect();
            if values.is_empty() {
                return Ok(ThermalModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("emissivity not computed: none of the {} reference pixels has a temperature reading in the graph that is at or below its known temperature", reference_temps.len())), ..Default::default() });
            }
            let mean_emissivity = values.iter().sum::<f32>() / values.len() as f32;
            let em_map = EmissivityMap {
                map_id: executor.generate_id(),
                width_pixels: 0, height_pixels: 0,
                emissivity_grid: Vec::new(),
                mean_emissivity,
                method: EmissivityMethod::Temperature_Reference,
            };
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), emissivity_map: Some(em_map), ..Default::default() })
        }

        ThermalModalityAction::DetectAnomalies { graph_id, method, threshold_kelvin, judge } => {
            let graph = executor.load_graph(graph_id)?;
            // Extract analysis summary from root node
            let root = graph.nodes.iter().find(|n| matches!(n.node_type, ThermalNodeType::ThermalScene));
            let readings: Vec<f32> = graph.nodes.iter().filter_map(|n| n.temperature_k).collect();
            // the scene's own temperature, else the median of its readings; never an assumed room temperature
            let Some(background_k) = root.and_then(|n| n.temperature_k).or_else(|| median_k(&readings)) else {
                return Ok(ThermalModalityOutput { success: false, graph_id: Some(graph_id), error: Some("anomalies not assessed: the graph holds no temperature reading".into()), ..Default::default() });
            };
            let hotspot_nodes: Vec<&ThermalGraphNode> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::HotspotNode)).collect();

            let mut anomalies: Vec<ThermalAnomaly> = hotspot_nodes.iter().filter_map(|n| {
                let temp_k = n.temperature_k?;
                let delta = temp_k - background_k;
                if delta.abs() > threshold_kelvin {
                    Some(ThermalAnomaly {
                        anomaly_id: executor.generate_id(),
                        pixel_location: n.pixel_location.unwrap_or((0, 0)),
                        geo_location: n.geo_location,
                        anomaly_temp_k: temp_k, background_temp_k: background_k,
                        delta_t_k: delta, anomaly_score: None,
                        // READ: a stored hotspot class that names an anomaly type is that type (the same mapping the in-memory path uses)
                        anomaly_type: n.thermal_class.as_deref().and_then(anomaly_type_of_class_name).unwrap_or(ThermalAnomalyType::Unknown),
                        possible_cause: n.thermal_class.clone(), timestamp: n.timestamp,
                    })
                } else { None }
            }).collect();
            // JUDGE (rule nominates, judge decides): what the stored class does not decide is picked among the declared types and voted (site thermal:anomaly_type).
            // No judging, no pick or a NO leaves it Unknown (a row goes to the review store); the stated class stays in possible_cause.
            if judge {
                let ex = &executor;
                for a in anomalies.iter_mut().filter(|a| matches!(a.anomaly_type, ThermalAnomalyType::Unknown)) {
                    let evidence = format!("thermal anomaly: peak {:.2} K against a background of {:.2} K (difference {:+.2} K); hotspot class stored on the node: {}", a.anomaly_temp_k, a.background_temp_k, a.delta_t_k, a.possible_cause.as_deref().filter(|c| !not_stated::is_unknown_label(c)).unwrap_or("not stated"));
                    let variants = ["Subsurface", "Electrical", "Mechanical", "Biological", "Environmental", "Construction_Defect", "Leak", "Fire_Precursor"];
                    if let Some(name) = crate::judge::pick_declared("thermal:anomaly_type", &evidence, &variants, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await {
                        if let Ok(ty) = serde_json::from_value::<ThermalAnomalyType>(serde_json::json!(name)) { a.anomaly_type = ty; }
                    }
                }
            }

            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), anomaly_map: Some(anomalies), ..Default::default() })
        }

        ThermalModalityAction::AnalyzeTemporalTrend { graph_id, region_of_interest, trend_window_secs } => {
            let graph = executor.load_graph(graph_id)?;
            let frame_nodes: Vec<&ThermalGraphNode> = graph.nodes.iter()
                .filter(|n| matches!(n.node_type, ThermalNodeType::ThermalImageNode) && n.timestamp.is_some())
                .collect();

            if frame_nodes.len() < 2 {
                return Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), temporal_trend: Some(vec![]), ..Default::default() });
            }

            let time_series: Vec<(f32, f32)> = frame_nodes.iter()
                .filter_map(|n| Some((n.timestamp? as f32, n.temperature_k?)))
                .collect();

            // Linear regression
            let n = time_series.len() as f32;
            let sum_t: f32 = time_series.iter().map(|(t, _)| t).sum();
            let sum_temp: f32 = time_series.iter().map(|(_, temp)| temp).sum();
            let sum_tt: f32 = time_series.iter().map(|(t, _)| t * t).sum();
            let sum_t_temp: f32 = time_series.iter().map(|(t, temp)| t * temp).sum();
            let denom = n * sum_tt - sum_t * sum_t;
            let rate = if denom.abs() > 1e-10 { (n * sum_t_temp - sum_t * sum_temp) / denom } else { 0.0 };
            let mean_temp = sum_temp / n;
            let ss_res: f32 = time_series.iter().map(|(t, temp)| {
                let predicted = mean_temp + rate * (t - sum_t / n);
                (temp - predicted).powi(2)
            }).sum();
            let ss_tot: f32 = time_series.iter().map(|(_, temp)| (temp - mean_temp).powi(2)).sum();
            let r_squared = if ss_tot > 1e-10 { 1.0 - ss_res / ss_tot } else { 1.0 };

            let trend_type = if rate.abs() < 0.001 { ThermalTrendType::Stable }
                else if rate > 0.0 { ThermalTrendType::Heating }
                else { ThermalTrendType::Cooling };

            let trend = TemporalTrend {
                trend_id: executor.generate_id(),
                region: region_of_interest,
                time_series_k: time_series,
                trend_type: trend_type.clone(),
                rate_k_per_sec: rate,
                r_squared,
                interpretation: format!("{:?} at {:.4}K/s (R²={:.3})", trend_type, rate, r_squared),
            };
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), temporal_trend: Some(vec![trend]), ..Default::default() })
        }

        ThermalModalityAction::FuseWithVisible { thermal_graph_id, visible_image_path, fusion_method } => {
            // 2026-12-06 (register: an echo). This added a node holding the image's path and marked the graph cross-linked: the
            // image was never read. The fusion is `fuse_with_visible` — the visible image read, every spatial node carried into
            // it by the registration, the visible light there sampled onto the node, and an overlay written for the method named.
            // A fusion that cannot be made leaves the graph as it was stored.
            let mut graph = executor.load_graph(thermal_graph_id)?;
            let now = executor.now_iso8601();
            let summary = match fuse_with_visible(&mut graph, &visible_image_path, Some(fusion_method)) {
                Ok(summary) => summary,
                Err(e) => {
                    return Ok(ThermalModalityOutput {
                        success: false,
                        error: Some(format!("FuseWithVisible (graph {thermal_graph_id}): {e}")),
                        graph_id: Some(thermal_graph_id),
                        ..Default::default()
                    });
                }
            };
            let overlay = summary["overlay"].as_str().map(|s| s.to_string());
            graph.version += 1;
            graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("Fused with visible image: {} node(s) carried into it, the two images taken over one field of view (no registration is stated)", summary["nodes_carried"]),
                step_index: None, timestamp: now, change_type: ChangeType::CrossLinked,
            });
            executor.save_graph(&graph)?;
            Ok(ThermalModalityOutput {
                success: true,
                graph_id: Some(thermal_graph_id),
                graph: Some(graph),
                query_result: Some(summary),
                export_path: overlay,
                ..Default::default()
            })
        }

        ThermalModalityAction::ComputeHeatFlux { graph_id, emissivity_map } => {
            let graph = executor.load_graph(graph_id)?;
            let root_temp = graph.nodes.iter().find(|n| matches!(n.node_type, ThermalNodeType::ThermalScene)).and_then(|n| n.temperature_k);
            let cells: Vec<f32> = emissivity_map.iter().flatten().flatten().copied().filter(|e| e.is_finite() && *e > 0.0 && *e <= 1.0).collect();
            let (Some(root_temp), false) = (root_temp, cells.is_empty()) else {
                return Ok(ThermalModalityOutput { success: false, graph_id: Some(graph_id), error: Some("heat flux not computed: it needs the scene's temperature in the graph and an emissivity_map with values in (0, 1]; neither is assumed".into()), ..Default::default() });
            };
            let mean_emissivity = cells.iter().sum::<f32>() / cells.len() as f32;
            let sigma: f32 = 5.670374419e-8;
            let mean_flux = mean_emissivity * sigma * root_temp.powi(4);
            let hf_map = HeatFluxMap {
                map_id: executor.generate_id(),
                width_pixels: 1, height_pixels: 1,
                flux_grid_w_per_m2: vec![vec![mean_flux]],
                mean_flux_w_per_m2: mean_flux, max_flux_w_per_m2: mean_flux,
                total_power_estimate_w: None, stefan_boltzmann_used: true,
            };
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), heat_flux_map: Some(hf_map), ..Default::default() })
        }

        ThermalModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                ThermalGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                ThermalGraphQuery::HotspotsAbove { threshold_k } => {
                    let hs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::HotspotNode) && n.temperature_k.map(|t| t >= threshold_k).unwrap_or(false)).collect();
                    serde_json::json!({ "hotspots": hs, "count": hs.len() })
                }
                ThermalGraphQuery::ColdspotsBelow { threshold_k } => {
                    let cs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::ColdspotNode) && n.temperature_k.map(|t| t <= threshold_k).unwrap_or(false)).collect();
                    serde_json::json!({ "coldspots": cs })
                }
                ThermalGraphQuery::AnomaliesByType { anomaly_type } => {
                    let anoms: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::ThermalAnomalyNode) && n.thermal_class.as_deref().map(|c| c.to_lowercase().contains(&anomaly_type.to_lowercase())).unwrap_or(false)).collect();
                    serde_json::json!({ "anomalies": anoms })
                }
                ThermalGraphQuery::MaterialZones => {
                    let mz: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::MaterialZoneNode)).collect();
                    serde_json::json!({ "material_zones": mz })
                }
                ThermalGraphQuery::BiologicalSignatures => {
                    let bio: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::BiologicalSignatureNode)).collect();
                    serde_json::json!({ "biological_signatures": bio })
                }
                ThermalGraphQuery::TemporalTrends => {
                    let trends: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThermalNodeType::TemporalTrendNode)).collect();
                    serde_json::json!({ "trends": trends })
                }
                ThermalGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, ThermalEdgeType::ThermalSurface3D | ThermalEdgeType::FusedWithVisible | ThermalEdgeType::LinkedToBiology | ThermalEdgeType::EmissivityCorrelatesWithHSI | ThermalEdgeType::PlottedOnGeoMap | ThermalEdgeType::GeneratedByFriction | ThermalEdgeType::FeedbackToControl | ThermalEdgeType::CrossFusedWithRadar)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                ThermalGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                ThermalGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                ThermalGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(ThermalModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        ThermalModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThermalModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                ThermalSemanticHook::OnGraphCreated | ThermalSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        // no self-loop, and no second copy of an edge already there
                        if from == to || graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) { continue; }
                        if valid.contains(&from) && valid.contains(&to) && from != to {
                            graph.edges.push(ThermalGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                ThermalSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                ThermalSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(ThermalModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThermalModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The frame and table formats (GeoTIFF, NetCDF, FLIR tables, hotspot lists …) need pixels, frames or a
            // schema the stored graph does not hold: they still fail below, by name.
            if matches!(format, ThermalExportFormat::GraphML | ThermalExportFormat::Cytoscape_JSON | ThermalExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { ThermalExportFormat::GraphML => graph_export::View::GraphML, ThermalExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("thermal", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => ThermalModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => ThermalModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(ThermalModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no pixels or frames for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let ext = match &format {
                ThermalExportFormat::GeoTIFF_Temperature => "tif",
                ThermalExportFormat::GeoTIFF_Colormap => "png",
                ThermalExportFormat::GeoJSON => "geojson",
                ThermalExportFormat::CSV => "csv",
                ThermalExportFormat::NetCDF => "nc",
                ThermalExportFormat::KML => "kml",
                ThermalExportFormat::FLIR_CSV => "csv",
                ThermalExportFormat::Custom(_) => "dat",
                ThermalExportFormat::GraphML => "graphml", ThermalExportFormat::Cytoscape_JSON => "json", ThermalExportFormat::TSV_Network => "tsv",
            };
            let export_path = format!("/tmp/thermal_export_{}.{}", graph_id, ext);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(ThermalModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        ThermalModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("thermal", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(ThermalModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(ThermalModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        ThermalModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            let mut done: Vec<serde_json::Value> = Vec::new(); // 2026-12-06: what the operations did, each with its result
            for op in operations {
                match op {
                    ThermalOperation::RecomputeAnomalies { method, threshold_k } => { let _ = (&method, &threshold_k,); not_done.push("RecomputeAnomalies: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    ThermalOperation::UpdateEmissivity { reference_points } => { let _ = (&reference_points,); not_done.push("UpdateEmissivity: not done — the stored graph holds RESULTS, not the source data / model this needs; run the thermal analysis with the radiometric frame (the previous body only wrote a version note claiming the work)".to_string()); }
                    ThermalOperation::CrossLinkWithVisible { image_path } => {
                        // 2026-12-06 (register: an echo): a reference node holding the path was added and the graph marked
                        // cross-linked, and nothing was fused. The fusion `FuseWithVisible` makes is made here, without an
                        // overlay (the operation states no method).
                        match fuse_with_visible(&mut graph, &image_path, None) {
                            Ok(summary) => done.push(serde_json::json!({ "operation": "CrossLinkWithVisible", "result": summary })),
                            Err(e) => not_done.push(format!("CrossLinkWithVisible: not done — {e}")),
                        }
                    }
                    ThermalOperation::ExportHotspotReport => { not_done.push("ExportHotspotReport: not implemented (its body was empty; it used to count as success)".to_string()); }
                    ThermalOperation::ComputeHeatBalance => { not_done.push("ComputeHeatBalance: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    ThermalOperation::CrossValidateWithHSI { hsi_graph_id } => { let _ = (&hsi_graph_id,); not_done.push("CrossValidateWithHSI: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                }
            }
            // the stored graph is touched only when an operation did something (a fusion that could not be made leaves it as stored)
            if !done.is_empty() {
                graph.updated_at = now;
                executor.save_graph(&graph)?;
            }
            Ok(ThermalModalityOutput {
                success: not_done.is_empty(),
                error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) },
                graph_id: Some(graph_id),
                graph: Some(graph),
                // 2026-12-06: what the operations did, each with its result (an operation that did nothing is in the error)
                query_result: if done.is_empty() { None } else { Some(serde_json::json!({ "done": done })) },
                ..Default::default()
            })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

/// E10 §A 63 (2026-12-01): the 0.5 %-of-tiles detail rule only NOMINATES "zone A is a detail (PartOf) of zone B". Each nomination is judged
/// strength-N yes/no with the measured evidence (both zones' value class, mean, tiles, area share, shared boundary). A NO keeps the zone on
/// its own (the PartOf row stays, marked `rejected`, for review — never dropped); each row carries its verdict record.
async fn judge_tile_zone_details(out: String) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&out) else { return out };
    let zones = v["zones"].clone();
    let adjacency = v["adjacency"].clone();
    let executor = PipelineExecutor::new();
    let ex = &executor;
    if let Some(rows) = v.get_mut("part_of").and_then(|p| p.as_array_mut()) {
        for row in rows.iter_mut() {
            let (Some(i), Some(j)) = (row["zone"].as_u64(), row["of"].as_u64()) else { continue };
            let (zi, zj) = (&zones[i as usize], &zones[j as usize]);
            let shared = adjacency.as_array().and_then(|a| a.iter().find(|e| {
                let (a, b) = (e["a"].as_u64(), e["b"].as_u64());
                (a == Some(i) && b == Some(j)) || (a == Some(j) && b == Some(i))
            })).and_then(|e| e["shared_tile_edges"].as_u64()).unwrap_or(0);
            let q = format!(
                "Measured field (e.g. a thermal image) split into tile zones by value class relative to this field. Zone A: {} values, mean {:.4}, \
                 {} tiles ({:.2}% of the field). Zone B: {} values, mean {:.4}, {} tiles ({:.2}% of the field). They share {} tile edges. Is zone A \
                 a DETAIL that belongs to zone B (a small part of the same region, not a separate feature of its own)?",
                zi["value_class"].as_str().unwrap_or("?"), zi["mean_value"].as_f64().unwrap_or(f64::NAN), zi["tiles"], zi["area_share"].as_f64().unwrap_or(0.0) * 100.0,
                zj["value_class"].as_str().unwrap_or("?"), zj["mean_value"].as_f64().unwrap_or(f64::NAN), zj["tiles"], zj["area_share"].as_f64().unwrap_or(0.0) * 100.0,
                shared);
            let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
            row["judgement"] = judge::verdict_record("thermal:detail_zone", "zone under 0.5 % of tiles → the neighbour with the most shared boundary (legacy rule)", &q, yes);
            if !yes { row["rejected"] = serde_json::json!(true); }
        }
    }
    v.to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; } else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() { eprintln!("Usage: thermal_sensing --input '<json>'"); std::process::exit(1); }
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
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): real.rs WIRED — its native handler (ComputeGridRegions) was written (c5af961) but the module was never declared, so the
    // action this crate's own messages point to could not run. It answers only its own action types; everything else falls through to the typed dispatch.
    if let Some(out) = real::try_handle(&input_json) {
        // E10 §A 63: `"judge": true` runs the detail-zone JUDGEMENT SITE over ComputeTileZones' PartOf nominations
        let want_judge = serde_json::from_str::<serde_json::Value>(&input_json).ok()
            .map(|v| v.get("type").and_then(|t| t.as_str()) == Some("ComputeTileZones") && v.get("judge").and_then(|j| j.as_bool()).unwrap_or(false))
            .unwrap_or(false);
        let out = if want_judge {
            match tokio::runtime::Runtime::new() {
                Ok(rt) => rt.block_on(judge_tile_zone_details(out)),
                Err(e) => { eprintln!("thermal: no async runtime for the judgement site ({e}); the PartOf rows stay unjudged nominations"); out }
            }
        } else { out };
        println!("{}", out);
        return;
    }
    // RAW-DATA DESIGN LADDER (2026-10-16): see radar/main.rs for the full
    // rationale — refuse a text-only thermal mention (no real data source)
    // cleanly, before the generic parse produces a raw serde error.
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let is_analyze = probe.get("type").and_then(|t| t.as_str()) == Some("Analyze");
        let has_data = probe.get("data").map(|d| !d.is_null()).unwrap_or(false);
        if is_analyze && !has_data {
            println!(
                "{}",
                serde_json::json!({"success":false,"error":"No raw thermal data provided — this call appears to be a text-only mention with no attached data file; real thermal analysis requires an actual data file"})
            );
            std::process::exit(1);
        }
    }
    let input: ThermalModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":format!("Parse error: {}",e)})); std::process::exit(1); }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())),
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":e})); std::process::exit(1); }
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
        let a = results_as_analysis(ThermalModalityOutput { success: true, emissivity_map: Some(EmissivityMap::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.emissivity_map.is_some(), true);
        assert!(results_as_analysis(ThermalModalityOutput { success: false, emissivity_map: Some(EmissivityMap::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(ThermalModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

/// ε = (T_read / T_true)^4; None when the reading exceeds the known temperature (not an emissivity) or either is not positive.
fn emissivity_from_reading(read_k: f32, true_k: f32) -> Option<f32> {
    (read_k > 0.0 && true_k > 0.0 && read_k <= true_k).then(|| (read_k / true_k).powi(4))
}

fn median_k(values: &[f32]) -> Option<f32> {
    let mut v: Vec<f32> = values.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    (n > 0).then(|| if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

#[cfg(test)]
mod reading_tests {
    #[test]
    fn emissivity_and_median() {
        assert!((super::emissivity_from_reading(300.0, 400.0).unwrap() - 0.31640625).abs() < 1e-6);
        assert!(super::emissivity_from_reading(401.0, 400.0).is_none());
        assert_eq!(super::median_k(&[3.0, 1.0, 2.0, 4.0]), Some(2.5));
        assert_eq!(super::median_k(&[]), None);
    }
}

/// SUPERSEDED 2026-12-13, kept and uncalled: the curve that stood in for an emissivity measurement (no reading entered it).
#[allow(dead_code)]
fn emissivity_curve_superseded(known_temp_k: f32) -> f32 {
    (1.0 - (known_temp_k / 373.15 - 1.0).abs() * 0.1).clamp(0.7, 1.0)
}
