//! HapticSensing — Pipeline #113
//!
//! Contact mechanics, pressure distribution, vibration spectroscopy,
//! texture classification, force-torque sensing, grip analysis,
//! tactile array processing, and deformation mapping.
//!
//! DISTINCT FROM:
//!   - IMU (116): measures inertial forces (acceleration, rotation) of a
//!     moving platform. Haptic measures CONTACT forces at a surface — normal
//!     pressure, shear, vibration from physical interaction.
//!   - Audio (103): airborne acoustic waves. Haptic vibration is
//!     structure-borne, transmitted through solid contact — different physics,
//!     different sensors (piezoelectric, capacitive tactile arrays, FSRs).
//!   - Depth (115): geometric surface measurement. Haptic measures the
//!     mechanical response of contact — force, texture, compliance.
//!
//! CROSS-LINKS:
//!   109 (3D)      → contact geometry on object surfaces
//!   113 itself    → cross-contact-point relationships
//!   114 (Thermal) → thermal + haptic combined for material identification
//!   115 (Depth)   → depth maps of deformation under load
//!   121 (Kine)    → gripper/fingertip contact in kinematics
//!   122 (Control) → force feedback into control systems
//!   126 (Hyper)   → surface material from spectral + tactile fusion
//!
//! STORAGE: ZSEI containers under /Modalities/Haptic/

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
mod real;   // 2026-11-26: native handlers (see the dispatch hook in main())

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HapticModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze haptic sensor data — produces HapticAnalysisResult
    Analyze {
        data: HapticDataSource,
        extract_contact_events: bool,
        extract_texture: bool,
        extract_force_profiles: bool,
        extract_vibration: bool,
        classify_material: bool,
    },
    /// Create a graph from analysis result
    CreateGraph {
        analysis: HapticAnalysisResult,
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
    /// Update graph with new contact measurements
    UpdateGraph {
        graph_id: u64,
        new_contacts: Vec<ContactEvent>,
        project_id: u64,
    },
    /// Classify surface texture from raw tactile scan
    ClassifyTexture {
        tactile_scan: TactileScan,
        method: TextureClassificationMethod,
        reference_library: Option<Vec<TextureReference>>,
        /// E10 §A 47: judge "is this surface the reference material?" (default false: the nearest-Ra nomination, labelled)
        #[serde(default)]
        judge: bool,
    },
    /// Compute contact geometry from pressure map
    ComputeContactGeometry {
        pressure_map: PressureMap,
        #[serde(deserialize_with = "crate::inline_or_file")]
        sensor_geometry: SensorGeometry,
        object_compliance: Option<f32>,    // Pa^-1
    },
    /// Analyze vibration spectrum from accelerometer/piezo
    AnalyzeVibration {
        time_series: Vec<f32>,
        sample_rate_hz: f32,
        sensor_type: VibrationSensorType,
        contact_force_n: Option<f32>,
    },
    /// Analyze force-torque measurement sequence
    AnalyzeForceTorque {
        ft_sequence: Vec<FTSample>,
        task_context: FTTaskContext,
    },
    /// Compute slip detection from shear force trend
    DetectSlip {
        shear_force_n: Vec<f32>,
        normal_force_n: Vec<f32>,
        sample_rate_hz: f32,
        friction_model: FrictionModel,
    },
    /// Model material compliance from indentation data
    ModelCompliance {
        force_n: Vec<f32>,
        displacement_mm: Vec<f32>,
        indenter_radius_mm: f32,
        contact_model: ContactModel,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: HapticGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: HapticSemanticHook,
    },
    /// Export haptic products
    ExportProduct {
        graph_id: u64,
        format: HapticExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: HapticDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<HapticOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticDataSource {
    /// Raw tactile array data (e.g., SynTouch BioTac, Digit, TacLink, GelSight)
    TactileArrayFile {
        file_path: String,
        format: TactileFileFormat,
        sensor_model: TactileSensorModel,
        array_rows: u32,
        array_cols: u32,
        sample_rate_hz: f32,
    },
    /// Force-torque sensor sequence (ATI, Robotiq, etc.)
    ForceTorqueFile {
        file_path: String,
        format: FTFileFormat,
        sensor_model: String,
        sample_rate_hz: f32,
        gravity_compensation: bool,
    },
    /// Single force-sensitive resistor (FSR) or load cell
    FSRFile {
        file_path: String,
        sample_rate_hz: f32,
        max_force_n: f32,
        calibration_polynomial: Vec<f32>,
    },
    /// Piezoelectric vibration sensor (contact microphone, accelerometer at contact)
    PiezoFile {
        file_path: String,
        format: PiezoFileFormat,
        sample_rate_hz: f32,
        sensitivity_mv_per_ms2: f32,
    },
    /// GelSight or FingerVision (optical tactile sensor) — produces images
    OpticalTactileFile {
        file_path: String,
        frame_rate_hz: f32,
        pixel_size_um: f32,
        gel_height_um: f32,
    },
    /// Multi-modal glove (flex sensors + IMU + pressure)
    GloveFile {
        file_path: String,
        sensor_count: u32,
        has_imu: bool,
        has_pressure: bool,
        sample_rate_hz: f32,
    },
    /// Structured CSV / HDF5 with multiple haptic modalities
    MultiModalFile {
        file_path: String,
        channels: Vec<HapticChannel>,
        sample_rate_hz: f32,
    },
    /// Live stream from haptic hardware
    LiveStream {
        endpoint: String,
        sensor_type: TactileSensorModel,
        sample_rate_hz: f32,
    },
    /// Raw in-memory data
    RawData {
        pressure_maps: Vec<PressureMap>,
        force_torque: Vec<FTSample>,
        vibration: Vec<f32>,
        sample_rate_hz: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TactileFileFormat { CSV, HDF5, ROS_Bag, NPZ, Binary_F32, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FTFileFormat { CSV, HDF5, ROS_Bag, ATI_NetFT, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PiezoFileFormat { WAV, CSV, Binary_F32, HDF5, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TactileSensorModel {
    #[default] Unknown,
    SynTouch_BioTac, SynTouch_NumaTac,
    DIGIT, DIGIT_360, GelSight_Mini, GelSight_Svelte,
    TacLink, XELA_Sensor, FingerVision,
    ATI_Nano17, ATI_Mini45, Robotiq_FT300,
    OptoForce, Bota_SensONE,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HapticChannel {
    pub channel_name: String,
    pub channel_type: HapticChannelType,
    pub unit: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub range_min: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub range_max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HapticChannelType {
    #[default] Pressure, ShearX, ShearY, NormalForce,
    Torque, Vibration, Temperature, Impedance, Compliance,
}

// ─────────────────────────────────────────────────────────────────────────────
// CORE DATA STRUCTURES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PressureMap {
    pub map_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    pub rows: u32,
    pub cols: u32,
    /// Row-major: pressures in Pa or normalized 0–1
    pub pressure_values: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_pressure: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_pressure: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_area_mm2: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub center_of_pressure: Option<[f32; 2]>,   // (row, col) sub-pixel
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sensor_pitch_mm: f32,                   // distance between taxels
    pub is_normalized: bool,
}

impl PressureMap {
    pub fn get(&self, row: usize, col: usize) -> f32 {
        self.pressure_values.get(row * self.cols as usize + col).copied().unwrap_or(0.0)
    }

    pub fn contact_taxel_count(&self, threshold: f32) -> u32 {
        self.pressure_values.iter().filter(|&&v| v > threshold).count() as u32
    }

    pub fn compute_center_of_pressure(&self) -> Option<[f32; 2]> {
        let total: f32 = self.pressure_values.iter().sum();
        if total < 1e-8 { return None; }
        let mut row_sum = 0.0f32;
        let mut col_sum = 0.0f32;
        for r in 0..self.rows as usize {
            for c in 0..self.cols as usize {
                let p = self.get(r, c);
                row_sum += p * r as f32;
                col_sum += p * c as f32;
            }
        }
        Some([row_sum / total, col_sum / total])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TactileScan {
    pub scan_id: u64,
    pub sensor_model: TactileSensorModel,
    pub frames: Vec<PressureMap>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sample_rate_hz: f32,
    pub scan_velocity_mm_per_sec: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub normal_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub scan_direction: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FTSample {
    pub sample_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub force_x_n: f32, pub force_y_n: f32, pub force_z_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub torque_x_nm: f32, pub torque_y_nm: f32, pub torque_z_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_torque_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub contact_point: Option<[f32; 3]>,
    pub wrench_in_world: bool,
}

impl FTSample {
    pub fn compute_totals(&mut self) {
        self.total_force_n = (self.force_x_n.powi(2) + self.force_y_n.powi(2) + self.force_z_n.powi(2)).sqrt();
        self.total_torque_nm = (self.torque_x_nm.powi(2) + self.torque_y_nm.powi(2) + self.torque_z_nm.powi(2)).sqrt();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SensorGeometry {
    pub rows: u32, pub cols: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub pitch_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_area_mm2: f32,
    pub sensor_shape: SensorShape,
    pub curvature_radius_mm: Option<f32>,
    pub sensor_frame_transform: Option<[[f32; 4]; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SensorShape { #[default] Flat, Cylindrical, Spherical, Fingertip, Custom }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VibrationSensorType { #[default] Piezoelectric, MEMS_Accelerometer, LaserDoppler, Capacitive }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FrictionModel { #[default] Coulomb, StribeckCurve, LuGre, Maxwell_Slip }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ContactModel { #[default] Hertz, Boussinesq, JKR, DMT, MaugisD, Hunt_Crossley }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FTTaskContext {
    #[default] Unknown, GraspAndLift, Insertion, Screwing, Sliding, PercussionTapping,
    Polishing, Cutting, SoftTissueManipulation, AssemblyMating, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TextureClassificationMethod {
    #[default] SpectralSignature, LocalBinaryPattern, GaborFilter, CNN_Features, KNN_Reference, SVM, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TextureReference {
    pub texture_id: u64,
    pub material_name: String,
    pub surface_finish: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub roughness_ra_um: f32,
    pub feature_vector: Vec<f32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A slip and the contact (surface) it slid on
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HapticSlideOn {
    pub slip_id: u64,
    pub contact_event_id: u64,
}

/// A deformation map and the contact that deformed it
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HapticDeformsUnder {
    pub map_id: u64,
    pub contact_event_id: u64,
}

/// Relationships stated by a reader / processor
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HapticStatedLinks {
    pub slides: Vec<HapticSlideOn>,
    pub deformations: Vec<HapticDeformsUnder>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HapticAnalysisResult {
    /// what a sensor file states, measured in the file's own units (tactile frames, force-resistor series, vibration)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<serde_json::Value>,
    pub analysis_id: u64,
    pub source_description: String,
    pub sensor_model: TactileSensorModel,

    // CONTACT EVENTS
    pub contact_events: Vec<ContactEvent>,
    pub contact_sequence: Vec<ContactPhase>,

    // PRESSURE / FORCE
    pub pressure_maps: Vec<PressureMap>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_pressure_pa: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_contact_pressure_pa: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_contact_area_mm2: f32,
    pub pressure_distribution: PressureDistribution,

    // FORCE-TORQUE
    pub ft_sequence: Vec<FTSample>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_torque_nm: f32,
    /// mean Fz: the sensor's z axis is taken as the contact normal
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_normal_force_n: f32,
    /// mean force magnitude √(Fx² + Fy² + Fz²)
    #[serde(default)]
    #[serde(deserialize_with = "crate::nan_null::one")]
    pub mean_total_force_n: f32,
    pub force_profiles: Vec<ForceProfile>,
    pub torque_profiles: Vec<TorqueProfile>,

    // SHEAR / SLIP
    pub shear_force_vectors: Vec<ShearVector>,
    pub slip_events: Vec<SlipEvent>,
    pub friction_coefficient: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub slip_ratio: f32,

    // VIBRATION / TEXTURE
    pub vibration_events: Vec<VibrationEvent>,
    pub vibration_spectra: Vec<VibrationSpectrum>,
    pub texture_descriptors: Vec<TextureDescriptor>,
    pub texture_classification: Option<TextureClassification>,
    pub roughness_ra_um: Option<f32>,
    pub roughness_rz_um: Option<f32>,

    // COMPLIANCE / MATERIAL
    pub material_stiffness_n_per_mm: Option<f32>,
    pub compliance_model: Option<ComplianceModelResult>,
    pub material_identification: Vec<MaterialCandidate>,

    // DEFORMATION
    pub deformation_maps: Vec<DeformationMap>,

    // CONTACT GEOMETRY
    pub contact_geometry: Option<ContactGeometry>,

    // GRIP ANALYSIS (for multi-finger / multi-contact)
    pub grip_analysis: Option<GripAnalysis>,

    // METADATA
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sample_rate_hz: f32,
    pub processing_notes: Vec<String>,
    /// 2026-12-03: relationships the input STATES that no other field carries (see `HapticStatedLinks`)
    #[serde(default)]
    pub stated_links: HapticStatedLinks,
}

// ─────────────────────────────────────────────────────────────────────────────
// CONTACT STRUCTURES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContactEvent {
    pub event_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub end_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    pub contact_type: ContactType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub impulse_ns: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_area_mm2: f32,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub center_of_pressure: Option<[f32; 2]>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub contact_location_world: Option<[f32; 3]>,
    pub object_surface_id: Option<u64>,
    pub pre_contact_velocity_ms: Option<f32>,
    pub impact_force_n: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub normal_direction: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ContactType {
    #[default] Unknown, InitialContact, SlidingContact, RollingContact, GraspContact,
    TappingImpact, GlidingStroke, PunchingIndentation, VibrotactileStimulation,
    Palpation,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContactPhase {
    pub phase_id: u64,
    pub phase_type: ContactPhaseType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub end_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_force_n: f32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ContactPhaseType {
    #[default] Approach, InitialContact, LoadIncrease, SteadyState,
    Slip, Regrasp, Unloading, Release, PostContact,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PressureDistribution {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub uniformity_index: f32,          // 0=concentrated, 1=perfectly uniform
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_to_mean_ratio: f32,
    pub contact_ellipse_major_mm: Option<f32>,
    pub contact_ellipse_minor_mm: Option<f32>,
    pub eccentricity: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub skewness: [f32; 2],             // (row_skew, col_skew) of pressure distribution
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ForceProfile {
    pub profile_id: u64,
    pub axis: ForceAxis,
    pub timestamps_sec: Vec<f32>,
    pub values_n: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub rms_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub impulse_ns: f32,
    pub rise_time_sec: Option<f32>,
    pub fall_time_sec: Option<f32>,
    pub profile_type: ForceProfileType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ForceAxis { #[default] Normal, ShearX, ShearY, Total, TorqueX, TorqueY, TorqueZ }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ForceProfileType { #[default] Generic, GraspLift, Impact, Insertion, Scanning, Sinusoidal, Step }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TorqueProfile {
    pub profile_id: u64,
    pub axis: ForceAxis,
    pub timestamps_sec: Vec<f32>,
    pub values_nm: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_nm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShearVector {
    pub vector_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub shear_x_n: f32, pub shear_y_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub normal_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub shear_magnitude_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub direction_deg: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub friction_utilization: f32,      // ratio: shear/mu*normal, 0–1 (1 = about to slip)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SlipEvent {
    pub slip_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    pub slip_type: SlipType,
    pub slip_velocity_mm_per_sec: Option<f32>,
    pub slip_direction_deg: Option<f32>,
    pub pre_slip_friction_coeff: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub normal_force_at_slip_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub shear_force_at_slip_n: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SlipType { #[default] Unknown, TranslationalSlip, RotationalSlip, IncipientSlip }

// ─────────────────────────────────────────────────────────────────────────────
// VIBRATION & TEXTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VibrationEvent {
    pub event_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    pub trigger: VibrationTrigger,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_amplitude: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub rms_amplitude: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub dominant_freq_hz: f32,
    pub contact_force_n: Option<f32>,
    pub associated_texture_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VibrationTrigger {
    #[default] Unknown, SurfaceTexture, SlipOnset, Impact, ExternalActuator,
    MachineVibration, ToolContact, FluidFlow,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VibrationSpectrum {
    pub spectrum_id: u64,
    pub method: SpectrumMethod,
    pub freq_bins_hz: Vec<f32>,
    pub power_db: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_freq_hz: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_power_db: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub bandwidth_hz: f32,
    pub contact_force_n: Option<f32>,
    pub scan_velocity_mm_per_sec: Option<f32>,
    pub surface_texture_signature: bool,
    /// 2026-12-02: the rule behind the flag
    #[serde(default)]
    pub surface_texture_basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SpectrumMethod { #[default] FFT, Welch, STFT, CWT, Hilbert_Huang }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TextureDescriptor {
    pub descriptor_id: u64,
    pub method: TextureClassificationMethod,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub roughness_ra_um: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub roughness_rz_um: f32,
    pub spatial_period_mm: Option<f32>,
    pub dominant_direction_deg: Option<f32>,
    pub anisotropy_ratio: Option<f32>,
    pub feature_vector: Vec<f32>,
    pub spectral_centroid_hz: Option<f32>,
    pub spectral_bandwidth_hz: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TextureClassification {
    pub classification_id: u64,
    pub material_name: String,
    pub surface_finish: String,
    pub roughness_class: RoughnessClass,
    pub method: TextureClassificationMethod,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub match_score: f32,
    pub top_candidates: Vec<(String, f32)>,
    /// E10 §A 47 (2026-12-01): the reference-material judgements made (nearest |ΔRa| first, until one is judged a match); empty = not judged
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judgements: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RoughnessClass {
    #[default] Unknown, VerySmooth, Smooth, MediumSmooth, Medium,
    MediumRough, Rough, VeryRough, Sandpaper, Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// COMPLIANCE & MATERIAL
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ComplianceModelResult {
    pub model_id: u64,
    pub contact_model: ContactModel,
    pub youngs_modulus_pa: Option<f64>,
    pub poissons_ratio: Option<f32>,
    /// 2026-12-02: says when the ratio above is assumed rather than measured
    #[serde(default)]
    pub poissons_ratio_basis: String,
    pub hardness_mpa: Option<f32>,
    /// 2026-12-02: absent when no fit was possible (was a literal 1000 N/m).
    #[serde(default)]
    pub stiffness_n_per_m: Option<f32>,
    /// Not measured from quasi-static force / displacement data: always absent (was a literal 0.05).
    #[serde(default)]
    pub damping_coefficient: Option<f32>,
    pub contact_radius_mm: Option<f32>,
    /// R² of the fit actually made; absent when there is none (was a literal 0.9 / 0.0).
    #[serde(default)]
    pub goodness_of_fit_r2: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaterialCandidate {
    pub candidate_id: u64,
    pub material_name: String,
    pub category: MaterialCategory,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub match_score: f32,
    pub supporting_evidence: Vec<String>,
    pub youngs_modulus_estimate_pa: Option<f64>,
    pub hardness_estimate_mpa: Option<f32>,
    pub roughness_estimate_ra_um: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MaterialCategory {
    #[default] Unknown, Metal, Plastic, Rubber, Foam, Fabric, Wood,
    Glass, Ceramic, SoftTissue, Food, Paper, Composite, Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// DEFORMATION & GEOMETRY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeformationMap {
    pub map_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    pub rows: u32, pub cols: u32,
    pub displacement_mm: Vec<f32>,          // per-taxel deformation depth
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_deformation_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_deformation_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sensor_pitch_mm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContactGeometry {
    pub geometry_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_area_mm2: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_ellipse_major_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_ellipse_minor_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_ellipse_angle_deg: f32,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub center_of_pressure: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub normal_direction: [f32; 3],
    pub contact_polygon_mm: Vec<[f32; 2]>,
    pub edge_contacts: Vec<EdgeContact>,
    pub curvature_estimate_mm: Option<f32>,
    pub contact_type: ContactGeometryType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ContactGeometryType { #[default] FullFace, Edge, Corner, Pinch, Wrap, LineContact }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EdgeContact {
    pub edge_id: u64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub location: [f32; 2],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub orientation_deg: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub force_concentration: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRIP ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GripAnalysis {
    pub analysis_id: u64,
    pub grasp_type: GraspType,
    pub num_contact_points: u32,
    pub contact_points: Vec<ContactPoint>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub grip_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub grip_stability: f32,                // 0–1, higher = more stable
    pub force_closure: bool,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub grasp_quality_metric: f32,
    pub object_pose_estimate: Option<ObjectPoseEstimate>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub slip_margin: f32,                   // how far from slip (0–1)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraspType {
    #[default] Unknown, Pinch, Power, Tripod, Palmar, Lateral, Tip,
    Hook, Spherical, Cylindrical, Enveloping, Bimanual,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContactPoint {
    pub point_id: u64,
    pub finger_id: Option<u32>,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub location_world: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub normal_force_n: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub shear_force_n: f32,
    pub friction_coefficient: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub contact_area_mm2: f32,
    pub is_slipping: bool,
    pub tactile_pattern: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ObjectPoseEstimate {
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub position: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub orientation_quat: [f32; 4],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub position_uncertainty_mm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub orientation_uncertainty_deg: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HapticNodeType {
    /// one force / torque reading of a sensor at a time (the sequence a file or stream gives), joined to the next by Precedes
    ForceTorqueSample,
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] HapticScene,             // root
    ContactEventNode,                   // single contact occurrence
    PressureMapNode,                    // taxel pressure frame
    ContactPhaseNode,                   // phase in contact sequence
    ForceProfileNode,                   // force vs time curve
    TorqueProfileNode,                  // torque vs time curve
    ShearVectorNode,                    // shear force measurement
    SlipEventNode,                      // slip detection
    VibrationEventNode,                 // vibration burst
    VibrationSpectrumNode,              // frequency spectrum of vibration
    TextureDescriptorNode,              // texture feature set
    TextureClassificationNode,          // classified surface texture
    MaterialCandidateNode,              // identified material
    ComplianceModelNode,                // material stiffness model
    DeformationMapNode,                 // surface deformation
    ContactGeometryNode,                // geometric contact description
    GripAnalysisNode,                   // multi-finger grasp analysis
    ContactPointNode,                   // individual fingertip contact
    SensorGeometryNode,                 // physical sensor description
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HapticGraphNode {
    pub node_id: u64,
    pub node_type: HapticNodeType,
    pub content: String,

    // HAPTIC-SPECIFIC
    pub force_n: Option<f32>,
    pub pressure_pa: Option<f32>,
    pub contact_area_mm2: Option<f32>,
    pub timestamp_sec: Option<f64>,
    pub duration_sec: Option<f32>,
    pub roughness_ra_um: Option<f32>,
    pub material_name: Option<String>,
    pub stiffness_n_per_mm: Option<f32>,
    pub friction_coefficient: Option<f32>,
    pub dominant_freq_hz: Option<f32>,
    /// 2026-12-16: the analysis values this node carries that no typed field above holds (a grip's stability, force closure, quality, slip margin and object pose; a contact point's finger, shear force and slip state), as stated
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, serde_json::Value>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub location_world: Option<[f32; 3]>,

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
pub enum HapticEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── HAPTIC-SPECIFIC ──
    EmitsTexture,               // surface emits tactile texture signal
    FeelsForce,                 // contact point experiences this force
    CausesVibration,            // contact/slip causes vibration
    CausesSlip,                 // force profile causes slip
    CharacterizesMaterial,      // vibration/texture characterizes material
    IndicatesCompliance,        // deformation indicates compliance
    GripContains,               // grip analysis contains contact point
    PhaseFollows,               // contact phase follows another
    CorrelatesWithNormal,       // shear correlated with normal force
    SlidesOn,                   // sliding contact on surface
    IdentifiesMaterial,         // texture → material identification
    DeformsUnder,               // deformation occurs under force
    ContactLocatedAt,           // contact event at world position

    // ── CROSS-MODAL ──
    /// Contact geometry links to 3D surface node (109)
    CorrelatesWithSurface3D,
    /// Vibration correlates with audio/sound event (103/110)
    CorrelatesSoundEvent,
    /// Contact temperature correlates with thermal data (114)
    CorrelatesWithThermal,
    /// Force feedback to control system (122)
    FeedsControlSystem,
    /// Fingertip kinematics link (121)
    LinksToKinematicChain,
    /// Material identified cross-validated with spectral (126)
    MaterialCrossValidatedWithSpectral,
    /// Deformation map fused with depth sensor (115)
    DeformationFusedWithDepth,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HapticGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: HapticEdgeType,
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
pub struct HapticGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<HapticGraphNode>,
    pub edges: Vec<HapticGraphEdge>,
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
// QUERY / HOOKS / DISPLAY / EXPORT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticGraphQuery {
    NodeDetail { node_id: u64 },
    ContactEvents,
    SlipEvents,
    MaterialCandidates,
    VibrationSpectra,
    TextureClassifications,
    ForceProfiles,
    GripAnalysis,
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticExportFormat {
    CSV, HDF5, JSON, ROS_Bag, NPZ, Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The sample formats above need samples the graph does not hold.
    GraphML, Cytoscape_JSON, TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticDisplayMode {
    PressureHeatmap, ForceTimeSeries, VibrationWaterfall,
    TextureMap, ContactGeometry, MaterialSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HapticOperation {
    ReClassifyTexture,
    ReComputeCompliance,
    CrossLinkTo3D { graph_id_3d: u64 },
    CrossLinkToControl { control_graph_id: u64 },
    DetectAllSlipEvents,
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HapticModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<HapticGraph>,
    pub analysis: Option<HapticAnalysisResult>,
    pub texture_classification: Option<TextureClassification>,
    pub contact_geometry: Option<ContactGeometry>,
    pub vibration_spectrum: Option<VibrationSpectrum>,
    pub slip_events: Option<Vec<SlipEvent>>,
    pub compliance_model: Option<ComplianceModelResult>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"haptic:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Haptic sensor analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = (|| {
            let out = std::process::Command::new(&self.prompt_pipeline_path)
                .arg("--input").arg(input.to_string())
                .output().map_err(|e| e.to_string())?;
            serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
        })();
        capture::capture_zero_shot_call("haptic", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/haptic_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &HapticGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/haptic_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/haptic_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/haptic_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<HapticGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/haptic_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/haptic_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    /// LLM zero-shot: identify material from haptic features
    async fn identify_material_llm(&self, analysis: &HapticAnalysisResult) -> Vec<MaterialCandidate> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.identify_material_llm_proposed(analysis).await;
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("haptic:material", proposed, |x| Some((evidence.clone(), format!("material {} ({})", x.material_name, not_stated::shown(&x.category)))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn identify_material_llm_proposed(&self, analysis: &HapticAnalysisResult) -> Vec<MaterialCandidate> {
        let summary = serde_json::json!({
            "peak_force_n": analysis.peak_force_n,
            "mean_normal_force_n": analysis.mean_normal_force_n,
            "max_contact_area_mm2": analysis.max_contact_area_mm2,
            "roughness_ra_um": analysis.roughness_ra_um,
            "roughness_rz_um": analysis.roughness_rz_um,
            "stiffness_n_per_mm": analysis.material_stiffness_n_per_mm,
            "friction_coefficient": analysis.friction_coefficient,
            "vibration_events_count": analysis.vibration_events.len(),
            "dominant_vibration_freq_hz": analysis.vibration_spectra.first().map(|s| s.peak_freq_hz),
            "slip_ratio": analysis.slip_ratio,
            "texture_roughness_class": analysis.texture_classification.as_ref().filter(|t| not_stated::is_stated(&t.roughness_class)).map(|t| format!("{:?}", t.roughness_class)),
        });

        let prompt = format!(r#"
Based on these haptic measurement features, identify likely materials.
Consider: stiffness, roughness, friction, vibration signature, contact area.

Haptic features:
{}

Return ONLY valid JSON array of material candidates (most likely first):
[{{
  "material_name": "...",
  "category": "Metal|Plastic|Rubber|Foam|Fabric|Wood|Glass|Ceramic|SoftTissue|Food|Paper|Composite|Unknown",
  "match_score": 0.0-1.0,
  "supporting_evidence": ["reason1", "reason2"],
  "youngs_modulus_estimate_pa": null_or_number,
  "hardness_estimate_mpa": null_or_number,
  "roughness_estimate_ra_um": null_or_number
}}]"#, serde_json::to_string_pretty(&summary).unwrap_or_default());

        match self.llm_zero_shot(&prompt, 700).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<serde_json::Value>>(&json_str)
                    .unwrap_or_default()
                    .into_iter()
                    .enumerate()
                    .filter_map(|(_i, v)| {
                        // 2026-12-16: a proposal that names no material is not a candidate (it used to become one called "Unknown")
                        let name = match v["material_name"].as_str().filter(|n| !not_stated::is_unknown_label(n)) { Some(n) => n.to_string(), None => { judge::record_unresolved("haptic:material_candidate_no_name", &v.to_string(), "the model named no material name, so there is nothing to vote on; the proposal is kept here for review, not dropped"); return None; } };
                        Some(MaterialCandidate {
                        candidate_id: self.generate_id(),
                        material_name: name,
                        category: match v["category"].as_str().unwrap_or("Unknown") {
                            "Metal" => MaterialCategory::Metal, "Plastic" => MaterialCategory::Plastic,
                            "Rubber" => MaterialCategory::Rubber, "Foam" => MaterialCategory::Foam,
                            "Fabric" => MaterialCategory::Fabric, "Wood" => MaterialCategory::Wood,
                            "Glass" => MaterialCategory::Glass, "Ceramic" => MaterialCategory::Ceramic,
                            "SoftTissue" => MaterialCategory::SoftTissue, "Food" => MaterialCategory::Food,
                            "Paper" => MaterialCategory::Paper, "Composite" => MaterialCategory::Composite,
                            _ => MaterialCategory::Unknown,
                        },
                        match_score: v["match_score"].as_f64().map(|x| x as f32).unwrap_or(f32::NAN),   /* 2026-11-26: a missing score is absent (NaN → null), not a default 0.5 */
                        supporting_evidence: v["supporting_evidence"].as_array()
                            .map(|arr| arr.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                            .unwrap_or_default(),
                        youngs_modulus_estimate_pa: v["youngs_modulus_estimate_pa"].as_f64(),
                        hardness_estimate_mpa: v["hardness_estimate_mpa"].as_f64().map(|v| v as f32),
                        roughness_estimate_ra_um: v["roughness_estimate_ra_um"].as_f64().map(|v| v as f32),
                    }) })
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    /// LLM zero-shot: infer contact type from force profile shape
    async fn classify_contact_events_llm(&self, events: &[ContactEvent]) -> Vec<(u64, ContactType)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_contact_events_llm_proposed(events).await;
        crate::judge::vote_labels("haptic:contact_type", proposed, |x| crate::judge::evidence_for(events, "event_id", x.0).map(|e| (e, format!("{:?}", x.1))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_contact_events_llm_proposed(&self, events: &[ContactEvent]) -> Vec<(u64, ContactType)> {
        if events.is_empty() { return vec![]; }
        // 2026-11-27: was `.take(20)` — items past 20 were NEVER sent (a silent cut). Now BATCHES of 20 (a prompt size, not a cap): every item is processed.
        let list: Vec<serde_json::Value> = events.iter().map(|ev| serde_json::json!({
            "event_id": ev.event_id,
            "duration_sec": ev.duration_sec,
            "peak_force_n": ev.peak_force_n,
            "impulse_ns": ev.impulse_ns,
            "contact_area_mm2": ev.contact_area_mm2,
            "pre_contact_velocity_ms": ev.pre_contact_velocity_ms,
            "impact_force_n": ev.impact_force_n,
        })).collect();
        // E9 (2026-12-01): batch size = the READING window's fit of these prompt items (shared/window_batch.rs), not a fixed 20 (each item
        // is classified on its own, so batches are safe; split and recursed in order — every item is sent).
        // one answer of the shape the prompt requests (29 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 48;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each contact event type:
InitialContact, SlidingContact, RollingContact, GraspContact, TappingImpact,
GlidingStroke, PunchingIndentation, VibrotactileStimulation, Palpation, Unknown.

Events: {list_json}
Return ONLY valid JSON array:
[{{"event_id": N, "contact_type": "TypeName", "reasoning": "brief"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < events.len() { let mut out = Box::pin(self.classify_contact_events_llm_proposed(&events[..fit])).await; out.extend(Box::pin(self.classify_contact_events_llm_proposed(&events[fit..])).await); return out; }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || events.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if events.len() > 1 => {
                            let mid = events.len() / 2;
                            let mut both = Box::pin(self.classify_contact_events_llm_proposed(&events[..mid])).await;
                            both.extend(Box::pin(self.classify_contact_events_llm_proposed(&events[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["event_id"].as_u64()?;
                        let ct = match v["contact_type"].as_str().unwrap_or("Unknown") {
                            "InitialContact"       => ContactType::InitialContact,
                            "SlidingContact"       => ContactType::SlidingContact,
                            "RollingContact"       => ContactType::RollingContact,
                            "GraspContact"         => ContactType::GraspContact,
                            "TappingImpact"        => ContactType::TappingImpact,
                            "GlidingStroke"        => ContactType::GlidingStroke,
                            "PunchingIndentation"  => ContactType::PunchingIndentation,
                            "VibrotactileStimulation"=>ContactType::VibrotactileStimulation,
                            "Palpation"            => ContactType::Palpation,
                            _                      => ContactType::Unknown,
                        };
                        Some((id, ct))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    /// LLM zero-shot: classify texture from vibration spectrum features
    async fn classify_texture_llm(&self, descriptors: &[TextureDescriptor]) -> Option<TextureClassification> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<TextureClassification> = self.classify_texture_llm_proposed(descriptors).await.into_iter().collect();
        let evidence = serde_json::to_string(descriptors).unwrap_or_default();
        crate::judge::vote_labels("haptic:texture", proposed, |x| Some((evidence.clone(), format!("material {}, surface finish {}", x.material_name, x.surface_finish))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.into_iter().next()
    }

    async fn classify_texture_llm_proposed(&self, descriptors: &[TextureDescriptor]) -> Option<TextureClassification> {
        if descriptors.is_empty() { return None; }
        let desc = descriptors.first().unwrap();
        let summary = serde_json::json!({
            "roughness_ra_um": desc.roughness_ra_um,
            "roughness_rz_um": desc.roughness_rz_um,
            "spatial_period_mm": desc.spatial_period_mm,
            "dominant_direction_deg": desc.dominant_direction_deg,
            "anisotropy_ratio": desc.anisotropy_ratio,
            "spectral_centroid_hz": desc.spectral_centroid_hz,
            "spectral_bandwidth_hz": desc.spectral_bandwidth_hz,
        });

        let prompt = format!(r#"
Classify a surface texture from these haptic/vibration features.
Ra (roughness average) and Rz (mean roughness depth) are in micrometers.

Features: {}

Return ONLY valid JSON:
{{
  "material_name": "e.g., fine sandpaper|polished aluminum|rubber|felt|glass|wood|cotton",
  "surface_finish": "e.g., mirror-polished|ground|milled|as-cast|knitted",
  "roughness_class": "VerySmooth|Smooth|MediumSmooth|Medium|MediumRough|Rough|VeryRough|Sandpaper",
  "match_score": 0.0-1.0,
  "top_candidates": [["name1", 0.9], ["name2", 0.6]]
}}"#, serde_json::to_string_pretty(&summary).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_object(&raw);
                serde_json::from_str::<serde_json::Value>(&json_str).ok().and_then(|v| {
                    // 2026-12-16: a reply that names no material is no classification (it used to be one called "Unknown")
                    let material = match v["material_name"].as_str().filter(|n| !not_stated::is_unknown_label(n)) { Some(n) => n.to_string(), None => { judge::record_unresolved("haptic:texture_no_material", &v.to_string(), "the model named no material name, so there is nothing to vote on; the proposal is kept here for review, not dropped"); return None; } };
                    Some(TextureClassification {
                        judgements: Vec::new(),
                        classification_id: self.generate_id(),
                        material_name: material,
                        surface_finish: v["surface_finish"].as_str().filter(|n| !not_stated::is_unknown_label(n)).unwrap_or("not stated").to_string(),
                        roughness_class: match v["roughness_class"].as_str().unwrap_or("Unknown") {
                            "VerySmooth"   => RoughnessClass::VerySmooth,
                            "Smooth"       => RoughnessClass::Smooth,
                            "MediumSmooth" => RoughnessClass::MediumSmooth,
                            "Medium"       => RoughnessClass::Medium,
                            "MediumRough"  => RoughnessClass::MediumRough,
                            "Rough"        => RoughnessClass::Rough,
                            "VeryRough"    => RoughnessClass::VeryRough,
                            "Sandpaper"    => RoughnessClass::Sandpaper,
                            _              => RoughnessClass::Unknown,
                        },
                        method: TextureClassificationMethod::SpectralSignature,
                        match_score: v["match_score"].as_f64().map(|x| x as f32).unwrap_or(f32::NAN),   /* 2026-11-26: a missing score is absent (NaN → null), not a default 0.5 */
                        top_candidates: v["top_candidates"].as_array()
                            .unwrap_or(&vec![])
                            .iter()
                            .filter_map(|pair| {
                                let arr = pair.as_array()?;
                                let name = arr.get(0)?.as_str()?.to_string();
                                let score = arr.get(1)?.as_f64()? as f32;
                                Some((name, score))
                            })
                            .collect(),
                    })
                })
            }
            Err(_) => None,
        }
    }

    /// LLM zero-shot: infer semantic relationships between haptic graph nodes
    async fn infer_semantic_relationships(&self, nodes: &[HapticGraphNode]) -> Vec<(u64, u64, HapticEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[HapticGraphNode]) -> (Vec<(u64, u64, HapticEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("haptic:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[HapticGraphNode]) -> (Vec<(u64, u64, HapticEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "force_n": n.force_n, "roughness_ra_um": n.roughness_ra_um,
            "dominant_freq_hz": n.dominant_freq_hz,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these haptic graph nodes.

Nodes: {}

Available types: EmitsTexture, FeelsForce, CausesVibration, CausesSlip, CharacterizesMaterial,
IndicatesCompliance, SlidesOn, IdentifiesMaterial, DeformsUnder, ContactLocatedAt,
Affects, CausedBy, Enables, TemporalPrecedes, DerivedFrom, PartOf

Also give each item "relation" (one of: {}) and "evidence" (a phrase copied exactly from the content of one of the two nodes).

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
                let entities: Vec<String> = node_list.iter().map(|v| v["node_id"].to_string()).collect();
                let source: String = node_list.iter()
                    .map(|v| format!("{} {}", v["node_id"], v["content"].as_str().unwrap_or("")))
                    .collect::<Vec<_>>().join("\n");
                let validated = semantic_relations::validate_mapped(&proposal, &entities, &source);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                    .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                    .collect();
                let legacy: Vec<(u64, u64, HapticEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_haptic_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    /// Compute vibration spectrum via FFT (Cooley-Tukey, power-of-2 only here)
    fn compute_fft_spectrum(&self, signal: &[f32], sample_rate_hz: f32) -> VibrationSpectrum {
        let n = signal.len();
        let spectrum_id = self.generate_id();

        // Plain O(n^2) DFT (exact, slow for long signals)
        let half_n = n / 2;
        let freq_resolution = sample_rate_hz / n as f32;
        let mut power_db: Vec<f32> = Vec::with_capacity(half_n);
        let mut freq_bins: Vec<f32> = Vec::with_capacity(half_n);

        for k in 0..half_n {
            let mut re = 0.0f32;
            let mut im = 0.0f32;
            for (t, &x) in signal.iter().enumerate() {
                let angle = 2.0 * std::f32::consts::PI * k as f32 * t as f32 / n as f32;
                re += x * angle.cos();
                im -= x * angle.sin();
            }
            let power = (re * re + im * im) / n as f32;
            power_db.push(if power > 1e-12 { 10.0 * power.log10() } else { -120.0 });
            freq_bins.push(k as f32 * freq_resolution);
        }

        let (peak_idx, &peak_power) = power_db.iter().enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or((0, &-120.0));
        let peak_freq = freq_bins.get(peak_idx).copied().unwrap_or(0.0);

        // Bandwidth: -3dB points
        let threshold = peak_power - 3.0;
        let low_idx = power_db.iter().position(|&p| p >= threshold).unwrap_or(0);
        let high_idx = power_db.iter().rposition(|&p| p >= threshold).unwrap_or(half_n.saturating_sub(1));
        let bandwidth = freq_bins.get(high_idx).copied().unwrap_or(0.0) - freq_bins.get(low_idx).copied().unwrap_or(0.0);

        VibrationSpectrum {
            spectrum_id, method: SpectrumMethod::FFT,
            freq_bins_hz: freq_bins, power_db,
            peak_freq_hz: peak_freq, peak_power_db: peak_power,
            bandwidth_hz: bandwidth,
            contact_force_n: None, scan_velocity_mm_per_sec: None,
            surface_texture_signature: peak_freq > 50.0 && peak_freq < 2000.0,
            surface_texture_basis: "spectral peak between 50 and 2000 Hz (a frequency-band rule, not an identification)".to_string(),
        }
    }

    /// Compute roughness Ra from vibration/surface profile signal
    fn compute_roughness_ra(&self, profile: &[f32]) -> (f32, f32) {
        if profile.is_empty() { return (0.0, 0.0); }
        let mean = profile.iter().sum::<f32>() / profile.len() as f32;
        let ra = profile.iter().map(|&v| (v - mean).abs()).sum::<f32>() / profile.len() as f32;
        let peaks: Vec<f32> = profile.iter().copied().collect();
        let max = peaks.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let min = peaks.iter().cloned().fold(f32::INFINITY, f32::min);
        let rz = max - min;
        (ra * 1000.0, rz * 1000.0) // convert to micrometers assuming mm input
    }

    /// Hertz contact mechanics: Young's modulus from force-displacement
    fn fit_hertz_compliance(&self, force_n: &[f32], displacement_mm: &[f32], indenter_radius_mm: f32) -> ComplianceModelResult {
        // Hertz: F = (4/3) * E* * sqrt(R) * d^(3/2)
        // E* = effective modulus; linearize: F^(2/3) = (4/3)^(2/3) * (E*)^(2/3) * R^(1/3) * d
        let n = force_n.len().min(displacement_mm.len());
        if n < 3 {
            return ComplianceModelResult { model_id: self.generate_id(), contact_model: ContactModel::Hertz, ..Default::default() };
        }

        // Least-squares fit: F = k * d^(3/2) → log(F) = log(k) + 1.5 * log(d)
        let log_pairs: Vec<(f32, f32)> = force_n.iter().zip(displacement_mm.iter())
            .filter(|(&f, &d)| f > 1e-6 && d > 1e-6)
            .map(|(&f, &d)| (d.ln(), f.ln()))
            .collect();

        if log_pairs.len() < 3 {
            return ComplianceModelResult { model_id: self.generate_id(), contact_model: ContactModel::Hertz, ..Default::default() };
        }

        let n_fit = log_pairs.len() as f32;
        let sum_x: f32 = log_pairs.iter().map(|(x, _)| x).sum();
        let sum_y: f32 = log_pairs.iter().map(|(_, y)| y).sum();
        let sum_xx: f32 = log_pairs.iter().map(|(x, _)| x * x).sum();
        let sum_xy: f32 = log_pairs.iter().map(|(x, y)| x * y).sum();
        let slope = (n_fit * sum_xy - sum_x * sum_y) / (n_fit * sum_xx - sum_x * sum_x + 1e-12);
        let intercept = (sum_y - slope * sum_x) / n_fit;
        let k = intercept.exp(); // F = k * d^slope (in units consistent with input)

        // E* from k: k = (4/3) * E* * sqrt(R) → E* = 3k / (4 * sqrt(R_mm * 1e-3))
        let r_m = indenter_radius_mm as f64 * 1e-3;
        let e_star_pa = 3.0 * k as f64 / (4.0 * r_m.sqrt()) * 1e3; // account for mm→m on displacement

        // R² goodness of fit
        let y_mean = sum_y / n_fit;
        let ss_tot: f32 = log_pairs.iter().map(|(_, y)| (y - y_mean).powi(2)).sum();
        let ss_res: f32 = log_pairs.iter().map(|(x, y)| (y - (slope * x + intercept)).powi(2)).sum();
        let r2 = 1.0 - ss_res / (ss_tot + 1e-12);

        // Stiffness at mean displacement: k_linear = dF/dd = 1.5 * k * d^(0.5)
        let mean_d = displacement_mm.iter().sum::<f32>() / n as f32;
        let linear_stiffness_n_per_mm = 1.5 * k * mean_d.sqrt();

        ComplianceModelResult {
            model_id: self.generate_id(),
            contact_model: ContactModel::Hertz,
            youngs_modulus_pa: Some(e_star_pa),
            poissons_ratio: Some(0.3),
            poissons_ratio_basis: "ASSUMED 0.3 (not measured by indentation)".to_string(),
            stiffness_n_per_m: Some(linear_stiffness_n_per_mm * 1000.0),
            damping_coefficient: None,
            contact_radius_mm: Some((3.0 * force_n.last().copied().unwrap_or(1.0) as f64 * r_m / (4.0 * e_star_pa)).cbrt() as f32 * 1000.0),
            goodness_of_fit_r2: Some(r2.clamp(-1.0, 1.0)),
            hardness_mpa: None,
        }
    }

    /// Detect slip events from shear/normal force ratio exceeding friction limit
    fn detect_slip_events(&self, shear_n: &[f32], normal_n: &[f32], sample_rate_hz: f32, model: &FrictionModel) -> Vec<SlipEvent> {
        let n = shear_n.len().min(normal_n.len());
        if n < 2 { return vec![]; }

        // Estimate static friction coefficient from first stable portion
        let stable_samples: Vec<f32> = shear_n.iter().zip(normal_n.iter())
            .take(n / 4)
            .filter(|(_, &fn_)| fn_ > 0.1)
            .map(|(&fs, &fn_)| fs.abs() / fn_)
            .collect();
        if stable_samples.is_empty() { return vec![]; } // no loaded stable samples: the friction coefficient is unknown (was 0.5)
        let mu_static = stable_samples.iter().copied().fold(0.0f32, f32::max);

        let mut slip_events = Vec::new();
        let mut in_slip = false;
        let mut slip_start = 0usize;

        for i in 1..n {
            let fn_ = normal_n[i];
            let fs = shear_n[i];
            let limit = match model {
                FrictionModel::Coulomb => mu_static * fn_,
                FrictionModel::StribeckCurve => {
                    let v_est = (fs - shear_n[i-1]).abs() * sample_rate_hz;
                    mu_static * fn_ * (1.0 / (1.0 + v_est / 10.0))
                }
                _ => mu_static * fn_,
            };

            let slipping = fs.abs() > limit && fn_ > 0.05;
            if slipping && !in_slip { in_slip = true; slip_start = i; }
            else if !slipping && in_slip {
                in_slip = false;
                let duration = (i - slip_start) as f32 / sample_rate_hz;
                if duration > 0.002 { // filter < 2ms glitches
                    slip_events.push(SlipEvent {
                        slip_id: self.generate_id(),
                        start_time_sec: slip_start as f64 / sample_rate_hz as f64,
                        duration_sec: duration,
                        slip_type: SlipType::Unknown, // one shear channel cannot tell translation from rotation
                        slip_velocity_mm_per_sec: None, // a force difference is not a velocity
                        slip_direction_deg: None, // the shear/normal angle is not a direction on the surface
                        pre_slip_friction_coeff: Some(mu_static),
                        normal_force_at_slip_n: normal_n[slip_start],
                        shear_force_at_slip_n: shear_n[slip_start],
                    });
                }
            }
        }
        slip_events
    }
}

fn map_haptic_edge_str(s: &str) -> HapticEdgeType {
    match s {
        "EmitsTexture"              => HapticEdgeType::EmitsTexture,
        "FeelsForce"                => HapticEdgeType::FeelsForce,
        "CausesVibration"           => HapticEdgeType::CausesVibration,
        "CausesSlip"                => HapticEdgeType::CausesSlip,
        "CharacterizesMaterial"     => HapticEdgeType::CharacterizesMaterial,
        "IndicatesCompliance"       => HapticEdgeType::IndicatesCompliance,
        "GripContains"              => HapticEdgeType::GripContains,
        "PhaseFollows"              => HapticEdgeType::PhaseFollows,
        "CorrelatesWithNormal"      => HapticEdgeType::CorrelatesWithNormal,
        "SlidesOn"                  => HapticEdgeType::SlidesOn,
        "IdentifiesMaterial"        => HapticEdgeType::IdentifiesMaterial,
        "DeformsUnder"              => HapticEdgeType::DeformsUnder,
        "ContactLocatedAt"          => HapticEdgeType::ContactLocatedAt,
        "CorrelatesWithSurface3D"   => HapticEdgeType::CorrelatesWithSurface3D,
        "CorrelatesSoundEvent"      => HapticEdgeType::CorrelatesSoundEvent,
        "CorrelatesWithThermal"     => HapticEdgeType::CorrelatesWithThermal,
        "FeedsControlSystem"        => HapticEdgeType::FeedsControlSystem,
        "LinksToKinematicChain"     => HapticEdgeType::LinksToKinematicChain,
        "Affects"                   => HapticEdgeType::Affects,
        "CausedBy"                  => HapticEdgeType::CausedBy,
        "Enables"                   => HapticEdgeType::Enables,
        "Prevents"                  => HapticEdgeType::Prevents,
        "TemporalPrecedes"          => HapticEdgeType::TemporalPrecedes,
        "TemporalFollows"           => HapticEdgeType::TemporalFollows,
        "DerivedFrom"               => HapticEdgeType::DerivedFrom,
        "PartOf"                    => HapticEdgeType::PartOf,
        "SimilarTo"                 => HapticEdgeType::SimilarTo,
        _                           => HapticEdgeType::Affects,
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

impl HasNodeIdKeywords for HapticGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for HapticGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

async fn persist_haptic_graph(graph: &mut HapticGraph) -> Result<(), String> {
    drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("haptic".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Haptic graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Haptic", "created_at": now,
                "updated_at": now, "provenance": "haptic-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["haptic"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/haptic_{}.json", new_id);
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

/// A force / torque log: a header row naming `fx`, `fy`, `fz` (required), `tx`, `ty`, `tz` and `t` / `time` / `time_sec` (optional), then numeric rows; commas, semicolons or tabs.
/// Without a time column, time is the row number over the caller's sample rate. Torques with no column are 0 samples of nothing measured and are reported as such by the analysis.
fn force_torque_csv(text: &str, sample_rate_hz: f32) -> Result<Vec<(f64, [f32; 3], Option<[f32; 3]>)>, String> {
    let mut lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let split = |l: &str| -> Vec<String> {
        let cells: Vec<&str> = if l.contains([',', ';', '\t']) { l.split([',', ';', '\t']).collect() } else { l.split_whitespace().collect() };
        cells.into_iter().map(|x| x.trim().trim_matches('"').to_ascii_lowercase()).collect()
    };
    // a first row of numbers is data: the file then holds exactly fx fy fz tx ty tz, in that order
    let mut lines = lines.peekable();
    let first = split(lines.peek().ok_or("the file is empty")?.1);
    let headerless = first.iter().all(|c| c.parse::<f64>().is_ok());
    let header: Vec<String> = if headerless {
        if first.len() != 6 { return Err(format!("without a header the file must hold the six columns fx fy fz tx ty tz; it holds {}", first.len())); }
        ["fx", "fy", "fz", "tx", "ty", "tz"].map(String::from).to_vec()
    } else {
        lines.next();
        first
    };
    let col = |names: &[&str]| header.iter().position(|h| names.contains(&h.as_str()));
    let (Some(fx), Some(fy), Some(fz)) = (col(&["fx"]), col(&["fy"]), col(&["fz"])) else { return Err(format!("the header must name fx, fy and fz; it names: {}", header.join(", "))) };
    let torque = match (col(&["tx"]), col(&["ty"]), col(&["tz"])) { (Some(a), Some(b), Some(c)) => Some([a, b, c]), _ => None };
    let time = col(&["t", "time", "time_sec", "timestamp"]);
    if time.is_none() && !(sample_rate_hz > 0.0) { return Err("no time column and no sample rate: the samples cannot be placed in time".to_string()); }
    let mut out = Vec::new();
    for (row, (line, l)) in lines.enumerate() {
        let cells = split(l);
        if cells.len() != header.len() { return Err(format!("line {}: {} cells, expected {}", line + 1, cells.len(), header.len())); }
        let at = |c: usize| cells.get(c).and_then(|x| x.parse::<f64>().ok()).filter(|x| x.is_finite()).ok_or_else(|| format!("line {}: column {} is not a number", line + 1, c + 1));
        let t = match time { Some(c) => at(c)?, None => row as f64 / sample_rate_hz as f64 };
        let f = [at(fx)? as f32, at(fy)? as f32, at(fz)? as f32];
        let tq = match torque { Some([a, b, c]) => Some([at(a)? as f32, at(b)? as f32, at(c)? as f32]), None => None };
        out.push((t, f, tq));
    }
    if out.is_empty() { return Err("the file has a header and no sample".to_string()); }
    Ok(out)
}

/// Rise and fall time of a force trace's largest excursion from its first sample: the time from 10 % to 90 % of that excursion on the way
/// up to the peak, and from 90 % back to 10 % after it. None when the trace never gets there (it starts at the peak, or never returns).
fn rise_fall(times: &[f32], values: &[f32]) -> (Option<f32>, Option<f32>) {
    let Some(base) = values.first().copied() else { return (None, None) };
    let away: Vec<f32> = values.iter().map(|v| (v - base).abs()).collect();
    let Some((peak, top)) = away.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)) else { return (None, None) };
    if top <= 0.0 { return (None, None); }
    let last_below = |to: usize, level: f32| (0..to).rev().find(|i| away[*i] <= level);
    let rise = last_below(peak, 0.1 * top).and_then(|a| (a..=peak).find(|i| away[*i] >= 0.9 * top).map(|b| times[b] - times[a]));
    let start = (peak..away.len()).find(|i| away[*i] <= 0.9 * top);
    let fall = start.and_then(|a| (a..away.len()).find(|i| away[*i] <= 0.1 * top).map(|b| times[b] - times[a]));
    (rise, fall)
}

/// Samples → analysis. `fz` is taken as the NORMAL axis (the usual force / torque sensor convention) and the notes say so. Peaks are largest magnitudes; impulse is the
/// trapezoidal integral over time.
fn force_torque_analysis(samples: Vec<(f64, [f32; 3], Option<[f32; 3]>)>, profiles: bool) -> HapticAnalysisResult {
    let norm = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let has_torque = samples.iter().all(|s| s.2.is_some());
    let ft_sequence: Vec<FTSample> = samples.iter().enumerate().map(|(i, (t, f, tq))| {
        let q = tq.unwrap_or([0.0; 3]);
        FTSample { sample_id: i as u64 + 1, timestamp_sec: *t, force_x_n: f[0], force_y_n: f[1], force_z_n: f[2], torque_x_nm: q[0], torque_y_nm: q[1], torque_z_nm: q[2], total_force_n: norm(*f), total_torque_nm: norm(q), ..Default::default() }
    }).collect();
    let times: Vec<f32> = samples.iter().map(|s| s.0 as f32).collect();
    let profile = |id: u64, axis: ForceAxis, k: usize| {
        let values: Vec<f32> = samples.iter().map(|s| s.1[k]).collect();
        let n = values.len() as f32;
        ForceProfile {
            profile_id: id, axis, timestamps_sec: times.clone(), peak_n: values.iter().fold(0.0f32, |a, v| a.max(v.abs())), mean_n: values.iter().sum::<f32>() / n,
            rms_n: (values.iter().map(|v| v * v).sum::<f32>() / n).sqrt(), impulse_ns: (1..values.len()).map(|i| 0.5 * (values[i] + values[i - 1]) * (times[i] - times[i - 1])).sum(),
            rise_time_sec: rise_fall(&times, &values).0, fall_time_sec: rise_fall(&times, &values).1, values_n: values, profile_type: ForceProfileType::Generic,
        }
    };
    let n = ft_sequence.len().max(1) as f32;
    let mut processing_notes = vec![format!("{} samples read; fz taken as the NORMAL axis (usual sensor convention), fx / fy as shear", ft_sequence.len())];
    if !has_torque { processing_notes.push("no torque columns: torque values and the torque peak are 0 because nothing was measured".to_string()); }
    HapticAnalysisResult {
        peak_force_n: ft_sequence.iter().fold(0.0f32, |a, s| a.max(s.total_force_n)),
        peak_torque_nm: ft_sequence.iter().fold(0.0f32, |a, s| a.max(s.total_torque_nm)),
        mean_normal_force_n: ft_sequence.iter().map(|s| s.force_z_n).sum::<f32>() / n,
        mean_total_force_n: ft_sequence.iter().map(|s| s.total_force_n).sum::<f32>() / n,
        force_profiles: if profiles { vec![profile(1, ForceAxis::Normal, 2), profile(2, ForceAxis::ShearX, 0), profile(3, ForceAxis::ShearY, 1)] } else { Vec::new() },
        ft_sequence, processing_notes, ..Default::default()
    }
}

#[cfg(test)]
mod force_torque_tests {
    #[test]
    fn headerless_spaced_and_ragged_files() {
        let got = super::force_torque_csv("1 2 2 0 0 1\n4 0 3 0 0 0\n", 10.0).unwrap();
        assert_eq!((got.len(), got[1].0, got[0].1), (2, 0.1, [1.0, 2.0, 2.0]));
        assert!(super::force_torque_csv("1,2,3\n", 10.0).is_err());
        assert!(super::force_torque_csv("fx,fy,fz\n1,2,3,4\n", 10.0).is_err());
    }
    use super::*;
    #[test]
    fn header_named_columns_give_samples_profiles_and_peaks() {
        let rows = force_torque_csv("time,Fx,Fy,Fz\n0.0,0,0,1\n0.5,0,0,3\n1.0,3,4,0\n", 0.0).unwrap();
        let a = force_torque_analysis(rows, true);
        assert_eq!((a.ft_sequence.len(), a.peak_force_n, a.peak_torque_nm), (3, 5.0, 0.0));
        assert_eq!(a.force_profiles[0].values_n, vec![1.0, 3.0, 0.0]);
        assert_eq!((a.force_profiles[0].peak_n, a.force_profiles[0].impulse_ns), (3.0, 1.75));
        assert!(force_torque_csv("a,b\n1,2\n", 10.0).is_err());
        assert!(force_torque_csv("fx,fy,fz\n1,2,3\n", 0.0).is_err(), "no time column and no rate");
        assert_eq!(force_torque_csv("fx;fy;fz\n1;2;3\n1;2;3\n", 4.0).unwrap()[1].0, 0.25);
    }
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: HapticAnalysisResult, project_id: u64, run_judge: bool) -> HapticModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("haptic", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<HapticModalityOutput, String> {
    let pending = graph_enrich::read_pending("haptic", graph_id)?;
    if !judge {
        return Ok(HapticModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let HapticModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<HapticModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a HapticModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("haptic", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: HapticAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> HapticModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    // 2026-12-19: the vibrations whose trigger the source does not state, as the analysis arrives (before any judged fill). A trigger the judged pass picks turns the rule
    // CAUSES VIBRATION (below) on for them, so the edge it writes must say the trigger was judged, never stated.
    let trigger_unstated: std::collections::HashSet<u64> = analysis.vibration_events.iter().filter(|v| matches!(v.trigger, VibrationTrigger::Unknown)).map(|v| v.event_id).collect();
    if run_judge {
        if let Some(r) = analysis.texture_classification.as_mut() { let _ = judge::fill_unknown_field("haptic:roughness_class_fill", std::slice::from_mut(r), "roughness_class", &["VerySmooth", "Smooth", "MediumSmooth", "Medium", "MediumRough", "Rough", "VeryRough", "Sandpaper"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await; }
        if let Some(r) = analysis.grip_analysis.as_mut() { let _ = judge::fill_unknown_field("haptic:grasp_type_fill", std::slice::from_mut(r), "grasp_type", &["Pinch", "Power", "Tripod", "Palmar", "Lateral", "Tip", "Hook", "Spherical", "Cylindrical", "Enveloping", "Bimanual"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await; }
        let _ = judge::fill_unknown_field("haptic:contact_type_fill", &mut analysis.contact_events, "contact_type", &["InitialContact", "SlidingContact", "RollingContact", "GraspContact", "TappingImpact", "GlidingStroke", "PunchingIndentation", "VibrotactileStimulation", "Palpation"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("haptic:slip_type_fill", &mut analysis.slip_events, "slip_type", &["TranslationalSlip", "RotationalSlip", "IncipientSlip"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("haptic:trigger_fill", &mut analysis.vibration_events, "trigger", &["SurfaceTexture", "SlipOnset", "Impact", "ExternalActuator", "MachineVibration", "ToolContact", "FluidFlow"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("haptic:category_fill", &mut analysis.material_identification, "category", &["Metal", "Plastic", "Rubber", "Foam", "Fabric", "Wood", "Glass", "Ceramic", "SoftTissue", "Food", "Paper", "Composite"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    // 2026-12-16: each torque profile (a torque-vs-time curve of one axis, carried whole) is a TorqueProfileNode, not an untyped record
    supplied_records::typed(&[("sensor_geometry", "SensorGeometryNode"), ("torque_profiles", "TorqueProfileNode")]);
    let mut supplied = supplied_records::records(&analysis, &["measured", "max_contact_area_mm2", "peak_torque_nm", "mean_normal_force_n", "slip_ratio", "material_stiffness_n_per_mm", "processing_notes", "compliance_model", "contact_events", "contact_geometry", "contact_points", "contact_sequence", "deformation_maps", "deformations", "force_profiles", "grip_analysis", "material_identification", "object_pose_estimate", "pressure_maps", "shear_force_vectors", "slides", "slip_events", "texture_descriptors", "torque_profiles", "mean_contact_pressure_pa", "pressure_distribution", "mean_total_force_n", "sample_rate_hz"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    if !matches!(analysis.sensor_model, TactileSensorModel::Unknown) { if let Ok(v) = serde_json::to_value(&analysis.sensor_model) { supplied.push(("sensor_geometry".to_string(), serde_json::json!({ "sensor_model": v }))); } }
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<HapticGraphNode> = Vec::new();
    let mut edges: Vec<HapticGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(HapticGraphNode {
        node_id: root_id, node_type: HapticNodeType::HapticScene,
        content: format!("Haptic scene [{}]: contacts={} pressure_maps={} slip={} vib={} materials={}", not_stated::shown(&analysis.sensor_model), analysis.contact_events.len(), analysis.pressure_maps.len(), analysis.slip_events.len(), analysis.vibration_events.len(), analysis.material_identification.len()),
        force_n: Some(analysis.peak_force_n),
        pressure_pa: Some(analysis.peak_pressure_pa),
        materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut __kw: Vec<String> = vec!["haptic".into(), "contact".into()]; if not_stated::is_stated(&analysis.sensor_model) { __kw.push(format!("{:?}",analysis.sensor_model).to_lowercase()); } __kw },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── CONTACT EVENTS ──
    let contact_node_ids: Vec<(u64, u64)> = analysis.contact_events.iter().map(|ev| {
        let cid = node_id;
        nodes.push(HapticGraphNode {
            node_id: cid, node_type: HapticNodeType::ContactEventNode,
            content: format!("Contact [{}]: dur={:.3}s force={:.2}N area={:.1}mm²", shown_type(&ev.contact_type, run_judge), ev.duration_sec, ev.peak_force_n, ev.contact_area_mm2),
            force_n: Some(ev.peak_force_n), contact_area_mm2: Some(ev.contact_area_mm2),
            timestamp_sec: Some(ev.start_time_sec), duration_sec: Some(ev.duration_sec),
            location_world: ev.contact_location_world,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Contact/{}", project_id, graph_id, ev.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["contact".into()]; if not_stated::is_stated(&ev.contact_type) { __kw.push(format!("{:?}",ev.contact_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Cross-modal: contact location → 3D surface
        if ev.contact_location_world.is_some() {
            edges.push(HapticGraphEdge { edge_id, from_node: cid, to_node: cid, edge_type: HapticEdgeType::CorrelatesWithSurface3D, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p }, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
        (ev.event_id, cid)
    }).collect();

    // CONTACT TYPES the model proposes (2026-12-16), each already confirmed by a strength-N yes/no inside `classify_contact_events_llm`. Gated on the judge flag (no model call otherwise).
    // The node keeps what the source stated; the judged type is added beside it, and where the two differ the content says so. An event with no node, or a type equal to the stated one, adds nothing.
    if run_judge && !analysis.contact_events.is_empty() {
        for (event_id, judged) in executor.classify_contact_events_llm(&analysis.contact_events).await {
            let (Some(&(_, nid)), Some(ev)) = (contact_node_ids.iter().find(|x| x.0 == event_id), analysis.contact_events.iter().find(|e| e.event_id == event_id)) else { continue };
            let (stated, judged_name) = (format!("{:?}", ev.contact_type), format!("{:?}", judged));
            if stated == judged_name || matches!(judged, ContactType::Unknown) { continue; }
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == nid) {
                if matches!(ev.contact_type, ContactType::Unknown) { n.content.push_str(&format!(" | judged contact type: {judged_name} (model-proposed, voted)")); }
                else { n.content.push_str(&format!(" | judged contact type: {judged_name} (model-proposed, voted; the source states {stated})")); }
                let kw = judged_name.to_lowercase();
                if !n.keywords.contains(&kw) { n.keywords.push(kw); }
            }
        }
    }

    // ── CONTACT PHASES ──
    let mut prev_phase_nid: Option<u64> = None;
    for phase in &analysis.contact_sequence {
        let pid = node_id;
        nodes.push(HapticGraphNode {
            node_id: pid, node_type: HapticNodeType::ContactPhaseNode,
            content: format!("Phase [{:?}]: {:.3}–{:.3}s force={:.2}N {}",
                phase.phase_type, phase.start_time_sec, phase.end_time_sec, phase.mean_force_n, &phase.description),
            force_n: Some(phase.mean_force_n), timestamp_sec: Some(phase.start_time_sec),
            duration_sec: Some((phase.end_time_sec - phase.start_time_sec) as f32),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Phase/{}", project_id, graph_id, phase.phase_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["phase".into(), format!("{:?}", phase.phase_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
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
                        "modality": "haptic",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "ContactPhaseNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        if let Some(prev) = prev_phase_nid {
            edges.push(HapticGraphEdge { edge_id, from_node: prev, to_node: pid, edge_type: HapticEdgeType::PhaseFollows, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        prev_phase_nid = Some(pid);
        node_id += 1;
    }

    // ── PRESSURE MAPS (2026-11-26: EVERY map — the "first 20 only" sampling cap is removed) ──
    let pressure_node_ids: Vec<(u64, u64)> = analysis.pressure_maps.iter().enumerate().map(|(i, pm)| {
        let pmid = node_id;
        nodes.push(HapticGraphNode {
            node_id: pmid, node_type: HapticNodeType::PressureMapNode,
            content: format!("PressureMap {}: peak={:.0}Pa mean={:.0}Pa area={:.1}mm² force={:.2}N",
                i, pm.max_pressure, pm.mean_pressure, pm.contact_area_mm2, pm.total_force_n),
            pressure_pa: Some(pm.max_pressure), force_n: Some(pm.total_force_n),
            contact_area_mm2: Some(pm.contact_area_mm2), timestamp_sec: Some(pm.timestamp_sec),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/PMap/{}", project_id, graph_id, pm.map_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["pressure-map".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: pmid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (pm.map_id, pmid)
    }).collect();

    // ── FORCE PROFILES ──
    for fp in &analysis.force_profiles {
        let fpid = node_id;
        nodes.push(HapticGraphNode {
            node_id: fpid, node_type: HapticNodeType::ForceProfileNode,
            content: format!("ForceProfile [{:?}:{:?}]: peak={:.2}N mean={:.2}N rms={:.2}N",
                fp.axis, fp.profile_type, fp.peak_n, fp.mean_n, fp.rms_n),
            force_n: Some(fp.peak_n), duration_sec: Some(fp.timestamps_sec.last().copied().unwrap_or(0.0) - fp.timestamps_sec.first().copied().unwrap_or(0.0)),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/FP/{}", project_id, graph_id, fp.profile_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["force-profile".into(), format!("{:?}", fp.axis).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: fpid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // FP → control system cross-modal
        edges.push(HapticGraphEdge { edge_id, from_node: fpid, to_node: fpid, edge_type: HapticEdgeType::FeedsControlSystem, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("control_systems")); p }, ..Default::default() });
        edge_id += 1;
        node_id += 1;
    }

    // ── FORCE / TORQUE SAMPLES (2026-12-15; they were loose records): every reading is a node, in time order joined by Precedes ──
    {
        let mut previous: Option<u64> = None;
        for smp in &analysis.ft_sequence {
            let sid = node_id;
            nodes.push(HapticGraphNode {
                node_id: sid, node_type: HapticNodeType::ForceTorqueSample,
                content: format!("FT sample {} t={:.4}s F=({:.3},{:.3},{:.3})N |F|={:.3}N T=({:.4},{:.4},{:.4})Nm", smp.sample_id, smp.timestamp_sec, smp.force_x_n, smp.force_y_n, smp.force_z_n, smp.total_force_n, smp.torque_x_nm, smp.torque_y_nm, smp.torque_z_nm),
                force_n: Some(smp.total_force_n),
                materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/FT/{}", project_id, graph_id, smp.sample_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["force-torque".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            if let Some(p) = previous { edges.push(HapticGraphEdge { edge_id, from_node: p, to_node: sid, edge_type: HapticEdgeType::Precedes, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            previous = Some(sid);
            node_id += 1;
        }
    }

    // ── SHEAR VECTORS ──
    for sv in analysis.shear_force_vectors.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let svid = node_id;
        nodes.push(HapticGraphNode {
            node_id: svid, node_type: HapticNodeType::ShearVectorNode,
            content: format!("Shear: x={:.3}N y={:.3}N mag={:.3}N util={:.2} dir={:.0}°",
                sv.shear_x_n, sv.shear_y_n, sv.shear_magnitude_n, sv.friction_utilization, sv.direction_deg),
            force_n: Some(sv.shear_magnitude_n), timestamp_sec: Some(sv.timestamp_sec),
            // 2026-12-16: `friction_coefficient` held the friction UTILISATION (shear / (mu x normal), 1 = about to slip), a different quantity: it is a property of its own name now
            properties: { let mut p: HashMap<String, serde_json::Value> = HashMap::new();
                if sv.friction_utilization.is_finite() { p.insert("friction_utilization".into(), serde_json::json!(sv.friction_utilization)); }
                for (k, v) in [("shear_x_n", sv.shear_x_n), ("shear_y_n", sv.shear_y_n), ("direction_deg", sv.direction_deg)] { if v.is_finite() { p.insert(k.into(), serde_json::json!(v)); } }
                p },
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/SV/{}", project_id, graph_id, sv.vector_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["shear".into(), "friction".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: svid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SLIP EVENTS ──
    let slip_node_ids: Vec<(u64, u64)> = analysis.slip_events.iter().map(|sl| {
        let slid = node_id;
        nodes.push(HapticGraphNode {
            node_id: slid, node_type: HapticNodeType::SlipEventNode,
            content: format!("Slip [{}]: dur={:.3}s fn={:.2}N fs={:.2}N vel={:?}mm/s", shown_type(&sl.slip_type, run_judge), sl.duration_sec, sl.normal_force_at_slip_n, sl.shear_force_at_slip_n, sl.slip_velocity_mm_per_sec),
            force_n: Some(sl.shear_force_at_slip_n), timestamp_sec: Some(sl.start_time_sec),
            duration_sec: Some(sl.duration_sec), friction_coefficient: sl.pre_slip_friction_coeff,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Slip/{}", project_id, graph_id, sl.slip_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["slip".into()]; if not_stated::is_stated(&sl.slip_type) { __kw.push(format!("{:?}",sl.slip_type).to_lowercase()); } __kw }, hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: slid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (sl.slip_id, slid)
    }).collect();

    // ── VIBRATION EVENTS ──
    let vib_node_ids: Vec<(u64, u64)> = analysis.vibration_events.iter().map(|ve| {
        let vid = node_id;
        nodes.push(HapticGraphNode {
            node_id: vid, node_type: HapticNodeType::VibrationEventNode,
            content: format!("Vibration [{}]: peak={:.3} rms={:.3} dom_freq={:.1}Hz", shown_type(&ve.trigger, run_judge), ve.peak_amplitude, ve.rms_amplitude, ve.dominant_freq_hz),
            dominant_freq_hz: Some(ve.dominant_freq_hz), timestamp_sec: Some(ve.start_time_sec),
            duration_sec: Some(ve.duration_sec), force_n: ve.contact_force_n,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/VibEvent/{}", project_id, graph_id, ve.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["vibration".into()]; if not_stated::is_stated(&ve.trigger) { __kw.push(format!("{:?}",ve.trigger).to_lowercase()); } __kw }, hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: vid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Vibration cross-modal: correlates with sound (103/110)
        if matches!(ve.trigger, VibrationTrigger::SurfaceTexture | VibrationTrigger::SlipOnset) {
            edges.push(HapticGraphEdge { edge_id, from_node: vid, to_node: vid, edge_type: HapticEdgeType::CorrelatesSoundEvent, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("audio")); p }, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
        (ve.event_id, vid)
    }).collect();

    // ── VIBRATION SPECTRA ──
    for vs in &analysis.vibration_spectra {
        let vsid = node_id;
        nodes.push(HapticGraphNode {
            node_id: vsid, node_type: HapticNodeType::VibrationSpectrumNode,
            content: format!("VibSpectrum [{:?}]: peak={:.1}Hz power={:.1}dB bw={:.1}Hz texture={}",
                vs.method, vs.peak_freq_hz, vs.peak_power_db, vs.bandwidth_hz, vs.surface_texture_signature),
            dominant_freq_hz: Some(vs.peak_freq_hz), force_n: vs.contact_force_n,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/VibSpectrum/{}", project_id, graph_id, vs.spectrum_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["vibration-spectrum".into(), if vs.surface_texture_signature { "texture-signature".into() } else { "".into() }],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: vsid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── TEXTURE DESCRIPTORS ──
    let texture_node_ids: Vec<(u64, u64)> = analysis.texture_descriptors.iter().map(|td| {
        let tdid = node_id;
        nodes.push(HapticGraphNode {
            node_id: tdid, node_type: HapticNodeType::TextureDescriptorNode,
            content: format!("Texture: ra={:.2}μm rz={:.2}μm period={:?}mm anisotropy={:?}",
                td.roughness_ra_um, td.roughness_rz_um, td.spatial_period_mm, td.anisotropy_ratio),
            roughness_ra_um: Some(td.roughness_ra_um),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Texture/{}", project_id, graph_id, td.descriptor_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["texture".into(), "roughness".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: tdid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (td.descriptor_id, tdid)
    }).collect();

    // ── TEXTURE CLASSIFICATION ──
    if let Some(ref tc) = analysis.texture_classification {
        let tcid = node_id;
        nodes.push(HapticGraphNode {
            node_id: tcid, node_type: HapticNodeType::TextureClassificationNode,
            content: format!("TextureClass: {} [{}] {} score={:.2}", tc.material_name, tc.surface_finish, shown_type(&tc.roughness_class, run_judge), tc.match_score),
            material_name: Some(tc.material_name.clone()), roughness_ra_um: None,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/TextureClass", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["texture-classification".into(), tc.material_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: tcid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // TextureClass → texture descriptors
        for &(_, td_nid) in &texture_node_ids {
            edges.push(HapticGraphEdge { edge_id, from_node: td_nid, to_node: tcid, edge_type: HapticEdgeType::EmitsTexture, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── MATERIAL CANDIDATES ──
    let mat_node_ids: Vec<(u64, u64)> = analysis.material_identification.iter().map(|mc| {
        let mcid = node_id;
        nodes.push(HapticGraphNode {
            node_id: mcid, node_type: HapticNodeType::MaterialCandidateNode,
            content: format!("Material [{}]: {} score={:.2} E={:?}Pa", shown_type(&mc.category, run_judge), mc.material_name, mc.match_score, mc.youngs_modulus_estimate_pa),
            material_name: Some(mc.material_name.clone()),
            stiffness_n_per_mm: mc.youngs_modulus_estimate_pa.map(|e| (e / 1e6) as f32),
            roughness_ra_um: mc.roughness_estimate_ra_um,
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Material/{}", project_id, graph_id, mc.candidate_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["material".into(), mc.material_name.to_lowercase()]; if not_stated::is_stated(&mc.category) { __kw.push(format!("{:?}",mc.category).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: mcid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Material cross-modal: spectral validation (126)
        edges.push(HapticGraphEdge { edge_id, from_node: mcid, to_node: mcid, edge_type: HapticEdgeType::MaterialCrossValidatedWithSpectral, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("hyperspectral")); p.insert("material_name".into(), serde_json::json!(&mc.material_name)); p }, ..Default::default() });
        edge_id += 1;
        node_id += 1;
        (mc.candidate_id, mcid)
    }).collect();

    // MATERIAL CANDIDATES the model proposes (2026-12-16): each already confirmed by a strength-N yes/no inside `identify_material_llm`; a candidate named like a stated one is not made twice.
    // Gated on the judge flag. They are MaterialCandidateNodes whose content says they are model-proposed and voted; the stated list above is untouched.
    // 2026-12-19 (master prompt 0.13 B): the nodes are made in this block, as before (HOOK 2 below is shown them), but under shadow ids (`graph_enrich::SHADOW_BASE`).
    // Numbered inside the build they would shift the ids of the compliance, geometry, grip and force-profile nodes and of the supplied records in the judged build — the
    // judged pass could then not line its nodes up with the stored graph. At the end of the build they are numbered after every structural node, and every edge that
    // names one follows.
    let mut judged_materials: Vec<HapticGraphNode> = Vec::new();
    if run_judge {
        let stated_names: std::collections::HashSet<String> = analysis.material_identification.iter().map(|m| m.material_name.to_lowercase()).collect();
        for (k, mc) in executor.identify_material_llm(&analysis).await.into_iter().enumerate() {
            if mc.material_name.trim().is_empty() || stated_names.contains(&mc.material_name.to_lowercase()) { continue; }
            let mcid = graph_enrich::SHADOW_BASE + judged_materials.len() as u64;
            judged_materials.push(HapticGraphNode {
                node_id: mcid, node_type: HapticNodeType::MaterialCandidateNode,
                content: format!("Material [{}]: {} (model-proposed, voted) E={:?}Pa", not_stated::shown(&mc.category), mc.material_name, mc.youngs_modulus_estimate_pa),
                material_name: Some(mc.material_name.clone()),
                stiffness_n_per_mm: mc.youngs_modulus_estimate_pa.map(|e| (e / 1e6) as f32),
                roughness_ra_um: mc.roughness_estimate_ra_um,
                materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Material/proposed-{}", project_id, graph_id, k)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: { let mut __kw: Vec<String> = vec!["material".into(), "model-proposed".into(), mc.material_name.to_lowercase()]; if not_stated::is_stated(&mc.category) { __kw.push(format!("{:?}",mc.category).to_lowercase()); } __kw },
                hotness_score: 0.0, ..Default::default()
            });
            edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: mcid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
            edge_id += 1;
        }
    }

    // IdentifiesMaterial / CharacterizesMaterial (2026-12-02): only when the reference-material judgement said YES
    if let Some(ref tc) = analysis.texture_classification {
        let judged_yes = tc.judgements.iter().any(|j| j.get("verdict").and_then(|v| v.as_str()) == Some("yes"));
        let class_nid = nodes.iter().find(|n| matches!(n.node_type, HapticNodeType::TextureClassificationNode)).map(|n| n.node_id);
        if let (true, Some(class_nid)) = (judged_yes, class_nid) {
            let material = match analysis.material_identification.iter().find(|m| m.material_name == tc.material_name).and_then(|m| mat_node_ids.iter().find(|x| x.0 == m.candidate_id)) {
                Some(&(_, n)) => n,
                None => {
                    let n = node_id;
                    node_id += 1;
                    nodes.push(HapticGraphNode { node_id: n, node_type: HapticNodeType::MaterialCandidateNode, content: format!("Material {} (reference matched, judged)", tc.material_name), material_name: Some(tc.material_name.clone()), materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Material/judged", project_id, graph_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["material".into(), tc.material_name.to_lowercase()], hotness_score: 0.0, ..Default::default() });
                    edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: n, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                    n
                }
            };
            edges.push(HapticGraphEdge { edge_id, from_node: class_nid, to_node: material, edge_type: HapticEdgeType::IdentifiesMaterial, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            // which descriptor was judged is only unambiguous when there is exactly one
            if let [(_, descriptor)] = texture_node_ids[..] {
                edges.push(HapticGraphEdge { edge_id, from_node: descriptor, to_node: material, edge_type: HapticEdgeType::CharacterizesMaterial, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // ── COMPLIANCE MODEL ──
    if let Some(ref cm) = analysis.compliance_model {
        let cmid = node_id;
        nodes.push(HapticGraphNode {
            node_id: cmid, node_type: HapticNodeType::ComplianceModelNode,
            content: format!("Compliance [{:?}]: E={:?}Pa k={:?}N/m r2={:?}",
                cm.contact_model, cm.youngs_modulus_pa, cm.stiffness_n_per_m, cm.goodness_of_fit_r2),
            stiffness_n_per_mm: cm.stiffness_n_per_m.map(|k| k / 1000.0),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Compliance", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["compliance".into(), "stiffness".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: cmid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Compliance → material candidates (IndicatesCompliance)
        for &(_, mat_nid) in &mat_node_ids {
            edges.push(HapticGraphEdge { edge_id, from_node: cmid, to_node: mat_nid, edge_type: HapticEdgeType::IndicatesCompliance, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── DEFORMATION MAPS ──
    for dm in analysis.deformation_maps.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let dmid = node_id;
        nodes.push(HapticGraphNode {
            node_id: dmid, node_type: HapticNodeType::DeformationMapNode,
            content: format!("Deformation: max={:.3}mm mean={:.3}mm force={:.2}N",
                dm.max_deformation_mm, dm.mean_deformation_mm, dm.contact_force_n),
            force_n: Some(dm.contact_force_n), timestamp_sec: Some(dm.timestamp_sec),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Deform/{}", project_id, graph_id, dm.map_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["deformation".into(), "compliance".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: dmid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Deformation → depth cross-modal
        edges.push(HapticGraphEdge { edge_id, from_node: dmid, to_node: dmid, edge_type: HapticEdgeType::DeformationFusedWithDepth, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("depth")); p }, ..Default::default() });
        edge_id += 1;
        node_id += 1;
    }

    // ── CONTACT GEOMETRY ──
    if let Some(ref cg) = analysis.contact_geometry {
        let cgid = node_id;
        nodes.push(HapticGraphNode {
            node_id: cgid, node_type: HapticNodeType::ContactGeometryNode,
            content: format!("ContactGeometry [{}]: area={:.1}mm² ellipse={}×{}mm",
                not_stated::shown(&cg.contact_type), cg.contact_area_mm2, cg.contact_ellipse_major_mm, cg.contact_ellipse_minor_mm),
            contact_area_mm2: Some(cg.contact_area_mm2), location_world: Some(cg.center_of_pressure),
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/ContactGeometry", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["contact-geometry".into()]; if not_stated::is_stated(&cg.contact_type) { __kw.push(format!("{:?}", cg.contact_type).to_lowercase()); } __kw }, hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: cgid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        edges.push(HapticGraphEdge { edge_id, from_node: cgid, to_node: cgid, edge_type: HapticEdgeType::CorrelatesWithSurface3D, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p }, ..Default::default() });
        edge_id += 1;
        node_id += 1;
    }

    // ── GRIP ANALYSIS ──
    if let Some(ref ga) = analysis.grip_analysis {
        let gaid = node_id;
        nodes.push(HapticGraphNode {
            node_id: gaid, node_type: HapticNodeType::GripAnalysisNode,
            content: format!("Grip [{}]: contacts={} force={:.2}N stability={:.2} closure={}", shown_type(&ga.grasp_type, run_judge), ga.num_contact_points, ga.grip_force_n, ga.grip_stability, ga.force_closure),
            // 2026-12-16: `friction_coefficient` held the SLIP MARGIN (a different quantity under another name); it is now a property of its own name, with the rest of the grip values
            force_n: Some(ga.grip_force_n),
            properties: { let mut p: HashMap<String, serde_json::Value> = HashMap::new();
                p.insert("num_contact_points".into(), serde_json::json!(ga.num_contact_points)); p.insert("force_closure".into(), serde_json::json!(ga.force_closure));
                if ga.grip_stability.is_finite() { p.insert("grip_stability".into(), serde_json::json!(ga.grip_stability)); }
                if ga.grasp_quality_metric.is_finite() { p.insert("grasp_quality_metric".into(), serde_json::json!(ga.grasp_quality_metric)); }
                if ga.slip_margin.is_finite() { p.insert("slip_margin".into(), serde_json::json!(ga.slip_margin)); }
                if let Some(o) = &ga.object_pose_estimate { p.insert("object_pose_estimate".into(), serde_json::json!({ "position": o.position, "orientation_quat": o.orientation_quat, "position_uncertainty_mm": o.position_uncertainty_mm, "orientation_uncertainty_deg": o.orientation_uncertainty_deg })); }
                p },
            materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Grip", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["grip".into()]; if not_stated::is_stated(&ga.grasp_type) { __kw.push(format!("{:?}",ga.grasp_type).to_lowercase()); } __kw }, hotness_score: 0.0, ..Default::default()
        });
        edges.push(HapticGraphEdge { edge_id, from_node: root_id, to_node: gaid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Grip → kinematics cross-modal
        edges.push(HapticGraphEdge { edge_id, from_node: gaid, to_node: gaid, edge_type: HapticEdgeType::LinksToKinematicChain, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("kinematics")); p }, ..Default::default() });
        edge_id += 1;

        // Contact points
        for cp in &ga.contact_points {
            let cpid = node_id;
            nodes.push(HapticGraphNode {
                node_id: cpid, node_type: HapticNodeType::ContactPointNode,
                content: format!("ContactPoint finger={:?}: fn={:.2}N fs={:.2}N area={:.1}mm² slip={}",
                    cp.finger_id, cp.normal_force_n, cp.shear_force_n, cp.contact_area_mm2, cp.is_slipping),
                force_n: Some(cp.normal_force_n), contact_area_mm2: Some(cp.contact_area_mm2),
                friction_coefficient: cp.friction_coefficient, location_world: Some(cp.location_world),
                properties: { let mut p: HashMap<String, serde_json::Value> = HashMap::new();
                    if let Some(f) = cp.finger_id { p.insert("finger_id".into(), serde_json::json!(f)); }
                    p.insert("is_slipping".into(), serde_json::json!(cp.is_slipping));
                    if cp.shear_force_n.is_finite() { p.insert("shear_force_n".into(), serde_json::json!(cp.shear_force_n)); }
                    if let Some(tp) = &cp.tactile_pattern { p.insert("tactile_pattern".into(), serde_json::json!(tp)); }
                    p },
                materialized_path: Some(format!("/Modalities/Haptic/Project_{}/Graph_{}/Grip/CP/{}", project_id, graph_id, cp.point_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["contact-point".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(HapticGraphEdge { edge_id, from_node: gaid, to_node: cpid, edge_type: HapticEdgeType::GripContains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }
        node_id += 1;
    }

    // ── CONTACT LOCATED AT (2026-12-16; ledger: UNBUILT) ── a contact EVENT is located at a contact POINT when both state the SAME world coordinates (exact equality of the stated values: no tolerance is invented). Different or unstated coordinates: no edge.
    {
        let events: Vec<(u64, [f32; 3])> = nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::ContactEventNode)).filter_map(|n| n.location_world.map(|l| (n.node_id, l))).collect();
        let points: Vec<(u64, [f32; 3])> = nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::ContactPointNode)).filter_map(|n| n.location_world.map(|l| (n.node_id, l))).collect();
        for (eid, el) in &events { for (pid, pl) in &points { if el == pl {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!("the contact event and the contact point state identical world coordinates"));
            edges.push(HapticGraphEdge { edge_id, from_node: *eid, to_node: *pid, edge_type: HapticEdgeType::ContactLocatedAt, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        } } }
    }

    // ── SLIP→FORCE-PROFILE edges (2026-12-17) ── this used to link EVERY force profile to EVERY slip, unjudged. A force profile is now NOMINATED as a slip's cause only when its stated samples overlap the slip's span in time
    // (`slip_cause_candidates`), and the edge is written only after the strength-N yes/no (site haptic:causes_slip; the measured overlap and forces are in the question). Without judging no causal edge is written.
    if run_judge {
        let mut proposals: Vec<(u64, u64, HapticEdgeType, String)> = Vec::new();
        for (profile_id, slip_id, reason) in slip_cause_candidates(&analysis.force_profiles, &analysis.slip_events) {
            let suffix = format!("/FP/{}", profile_id);
            let Some(fp_nid) = nodes.iter().find(|n| matches!(n.node_type, HapticNodeType::ForceProfileNode) && n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) else { continue };
            let Some(&(_, slip_nid)) = slip_node_ids.iter().find(|(id, _)| *id == slip_id) else { continue };
            proposals.push((fp_nid, slip_nid, HapticEdgeType::CausesSlip, reason));
        }
        let ex = executor;
        let (kept, _refused) = {
            let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| n.content.clone());
            judge::vote_relations("haptic:causes_slip", proposals, describe, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await
        };
        for (f, tn, k, reason) in kept {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(reason)); properties.insert("judged".to_string(), serde_json::json!(true));
            edges.push(HapticGraphEdge { edge_id, from_node: f, to_node: tn, edge_type: k, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── CAUSES VIBRATION (2026-12-16; docs/FUNDAMENTALS_LEDGER_2026-12-15.md: "ExperiencesForce, CausesVibration, ContactLocatedAt are UNBUILT") ──
    // A vibration event that STATES its trigger as slip onset (`VibrationTrigger::SlipOnset`) and whose start falls inside the span of exactly ONE slip event is that slip's vibration: the trigger is stated, the time containment is
    // measured, so the edge is written without a judge (`judged: false`, the basis on the edge). When several slips cover the start, which of them caused it is a judgement (site haptic:causes_vibration), asked only when judging is
    // on; with no judging an ambiguous vibration gets no edge. A vibration that does not state a slip trigger is never linked here.
    // 2026-12-19 (master prompt 0.13 B): a trigger the SOURCE does not state can be picked as slip onset by the judged pass (site haptic:trigger_fill). Such a vibration
    // enters this rule in the judged pass only; its edge is a judged one (`judged: true`, the basis on the edge says the trigger was picked, the containment measured).
    {
        let mut ambiguous: Vec<(u64, u64, HapticEdgeType, String)> = Vec::new();
        for ve in analysis.vibration_events.iter().filter(|v| matches!(v.trigger, VibrationTrigger::SlipOnset)) {
            let Some(&(_, vid)) = vib_node_ids.iter().find(|(id, _)| *id == ve.event_id) else { continue };
            let cands: Vec<&(u64, u64)> = analysis.slip_events.iter().filter(|s| ve.start_time_sec >= s.start_time_sec && ve.start_time_sec <= s.start_time_sec + s.duration_sec as f64)
                .filter_map(|s| slip_node_ids.iter().find(|(id, _)| *id == s.slip_id)).collect();
            let trigger_judged = trigger_unstated.contains(&ve.event_id);
            let stated = if trigger_judged { "the source states no trigger for the vibration; slip onset was picked and voted by the model (site haptic:trigger_fill)" } else { "the vibration states a slip-onset trigger" };
            if cands.len() == 1 {
                let mut properties = HashMap::new();
                properties.insert("basis".to_string(), serde_json::json!(if trigger_judged {
                    format!("{stated}, and the vibration starts inside this slip's span (the only slip that covers its start)")
                } else {
                    "the vibration states a slip-onset trigger and starts inside this slip's span (the only slip that covers its start)".to_string()
                }));
                properties.insert("judged".to_string(), serde_json::json!(trigger_judged));
                edges.push(HapticGraphEdge { edge_id, from_node: cands[0].1, to_node: vid, edge_type: HapticEdgeType::CausesVibration, weight: 1.0, provenance: if trigger_judged { EdgeProvenance::DerivedFromHook } else { EdgeProvenance::DerivedFromPrompt }, version: 1, properties, ..Default::default() });
                edge_id += 1;
            } else if cands.len() > 1 && run_judge {
                let covering = analysis.slip_events.iter().filter(|s| ve.start_time_sec >= s.start_time_sec && ve.start_time_sec <= s.start_time_sec + s.duration_sec as f64).count();
                let question = if trigger_judged {
                    format!("{stated}; the vibration starts at {:.4} s; {covering} slips cover that instant", ve.start_time_sec)
                } else {
                    format!("the vibration states a slip-onset trigger and starts at {:.4} s; {covering} slips cover that instant", ve.start_time_sec)
                };
                for c in cands { ambiguous.push((c.1, vid, HapticEdgeType::CausesVibration, question.clone())); }
            }
        }
        if !ambiguous.is_empty() {
            let ex = executor;
            let (kept, _refused) = {
                let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| n.content.clone());
                judge::vote_relations("haptic:causes_vibration", ambiguous, describe, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await
            };
            for (f, tn, k, reason) in kept {
                let mut properties = HashMap::new();
                properties.insert("basis".to_string(), serde_json::json!(reason)); properties.insert("judged".to_string(), serde_json::json!(true));
                edges.push(HapticGraphEdge { edge_id, from_node: f, to_node: tn, edge_type: k, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `FeelsForce` contact phase → force profile whose measured time span OVERLAPS the phase's [start, end]; the overlap length (s) rides on the edge. Times come from `ContactPhase.start/end_time_sec` and `ForceProfile.timestamps_sec` (first..last); a profile with no timestamps gets no relation. Other haptic relations (CausesVibration, material identification, contact location, slip) need products the analysis does not tie to a phase by id — triage.
    {
        let by_path = |suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        for fp in &analysis.force_profiles {
            let (Some(t0), Some(t1)) = (fp.timestamps_sec.first(), fp.timestamps_sec.last()) else { continue };
            let Some(fpn) = by_path(format!("/FP/{}", fp.profile_id)) else { continue };
            for ph in &analysis.contact_sequence {
                let ov = (ph.end_time_sec.min(*t1 as f64) - ph.start_time_sec.max(*t0 as f64)).max(0.0);
                if ov > 0.0 { if let Some(pn) = by_path(format!("/Phase/{}", ph.phase_id)) {
                    edges.push(HapticGraphEdge { edge_id, from_node: pn, to_node: fpn, edge_type: HapticEdgeType::FeelsForce, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("overlap_s".into(), serde_json::json!(ov)); p }, ..Default::default() }); edge_id += 1;
                } }
            }
        }
    }

    // STATED LINKS (2026-12-03). CorrelatesWithNormal needs no stated field: two force profiles on the SAME timestamps, one the normal axis — the correlation NOMINATES, a yes/no decides
    {
        let by = |nodes: &Vec<HapticGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        let link = |edges: &mut Vec<HapticGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: HapticEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(HapticGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for sl in &analysis.stated_links.slides {
            let (Some(s), Some(c)) = (by(&nodes, format!("/Slip/{}", sl.slip_id)), by(&nodes, format!("/Contact/{}", sl.contact_event_id))) else { continue };
            link(&mut edges, &mut edge_id, s, c, HapticEdgeType::SlidesOn, HashMap::new());
        }
        for d in &analysis.stated_links.deformations {
            let (Some(m), Some(c)) = (by(&nodes, format!("/Deform/{}", d.map_id)), by(&nodes, format!("/Contact/{}", d.contact_event_id))) else { continue };
            link(&mut edges, &mut edge_id, m, c, HapticEdgeType::DeformsUnder, HashMap::new());
        }
        if run_judge {
            for normal in analysis.force_profiles.iter().filter(|p| matches!(p.axis, ForceAxis::Normal)) {
                for other in analysis.force_profiles.iter().filter(|p| !matches!(p.axis, ForceAxis::Normal) && p.timestamps_sec == normal.timestamps_sec) {
                    let n = other.values_n.len();
                    if n < 3 || normal.values_n.len() != n { continue; }
                    let (ma, mb) = (other.values_n.iter().map(|x| *x as f64).sum::<f64>() / n as f64, normal.values_n.iter().map(|x| *x as f64).sum::<f64>() / n as f64);
                    let (sxy, sxx, syy) = other.values_n.iter().zip(&normal.values_n).fold((0.0f64, 0.0f64, 0.0f64), |acc, (x, y)| { let (dx, dy) = (*x as f64 - ma, *y as f64 - mb); (acc.0 + dx * dy, acc.1 + dx * dx, acc.2 + dy * dy) });
                    if !(sxx > 0.0 && syy > 0.0) { continue; }
                    let r = sxy / (sxx * syy).sqrt();
                    let (Some(a), Some(b)) = (by(&nodes, format!("/FP/{}", other.profile_id)), by(&nodes, format!("/FP/{}", normal.profile_id))) else { continue };
                    let q = format!("A {:?} force profile (peak {:.3} N, mean {:.3} N) and the normal force profile (peak {:.3} N, mean {:.3} N) share {} timestamps; Pearson correlation r = {:.4}. Does the first force vary with the normal force?", other.axis, other.peak_n, other.mean_n, normal.peak_n, normal.mean_n, n, r);
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("haptic:correlates_with_normal", "same timestamps as the normal profile", &q, yes);
                    if yes {
                        let mut properties = HashMap::new();
                        properties.insert("pearson_r".to_string(), serde_json::json!(r));
                        properties.insert("judgement".to_string(), record);
                        link(&mut edges, &mut edge_id, a, b, HapticEdgeType::CorrelatesWithNormal, properties);
                    }
                }
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&HapticGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("haptic save_graph failed: file=assets/pipelines/modalities/haptic/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    // 2026-12-19 (master prompt 0.13 B): the material nodes made under shadow ids are part of what HOOK 2 is shown, as they were when they were numbered inside the build
    let mut hook_nodes = nodes.clone();
    hook_nodes.extend(judged_materials.iter().cloned());
    let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&hook_nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = hook_nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(HapticGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }
    // Remove self-loop cross-modal placeholders from edges to keep graph clean
    edges.retain(|e| e.from_node != e.to_node || matches!(e.edge_type, HapticEdgeType::CorrelatesWithSurface3D | HapticEdgeType::CorrelatesSoundEvent | HapticEdgeType::CorrelatesWithThermal | HapticEdgeType::FeedsControlSystem | HapticEdgeType::LinksToKinematicChain | HapticEdgeType::MaterialCrossValidatedWithSpectral | HapticEdgeType::DeformationFusedWithDepth));

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = HapticGraph { graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-19 (master prompt 0.13 B): the material nodes are numbered HERE, after every structural node (also the supplied records just drawn, which number theirs after
    // the greatest id), so they never shift the id of a node the structural build makes and the judged pass lines its nodes up with the stored graph. Every edge end that
    // named a shadow id follows its node.
    if !judged_materials.is_empty() {
        let mut next_node = final_graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
        let mut follows: HashMap<u64, u64> = HashMap::new();
        for n in &mut judged_materials {
            follows.insert(n.node_id, next_node);
            n.node_id = next_node;
            next_node += 1;
        }
        for e in &mut final_graph.edges {
            if let Some(&id) = follows.get(&e.from_node) { e.from_node = id; }
            if let Some(&id) = follows.get(&e.to_node) { e.to_node = id; }
        }
        final_graph.nodes.append(&mut judged_materials);
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("haptic save_graph failed: file=assets/pipelines/modalities/haptic/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("haptic", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => HapticModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => HapticModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_haptic_graph(&mut final_graph).await {
        eprintln!("haptic persist: graph built but ZSEI persistence failed: {e}");
    }
    HapticModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: HapticModalityAction) -> Result<HapticModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: HapticModalityOutput) -> HapticModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = HapticAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.texture_classification { a.texture_classification = Some(v.clone()); any = true; }
    if let Some(v) = &out.contact_geometry { a.contact_geometry = Some(v.clone()); any = true; }
    if let Some(v) = &out.vibration_spectrum { a.vibration_spectra.push(v.clone()); any = true; }
    if let Some(v) = out.slip_events.as_ref().filter(|v| !v.is_empty()) { a.slip_events.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.compliance_model { a.compliance_model = Some(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

/// The sources that state their own layout: tactile array, force-sensing resistor, piezo signal, inline data. `None` = another kind.
fn measure_source(executor: &PipelineExecutor, data: &HapticDataSource) -> Option<Result<HapticAnalysisResult, String>> {
    let result = |label: String, measured: serde_json::Value| HapticAnalysisResult { analysis_id: executor.generate_id(), source_description: label, measured: Some(measured), ..Default::default() };
    match data {
        HapticDataSource::TactileArrayFile { file_path, format, array_rows, array_cols, sample_rate_hz, .. } => Some((|| {
            let cells = *array_rows as usize * *array_cols as usize;
            if cells == 0 { return Err("a tactile array needs its rows and columns".to_string()); }
            let values: Vec<f64> = match format {
                TactileFileFormat::CSV => number_rows(file_path, cells)?.into_iter().flatten().collect(),
                TactileFileFormat::Binary_F32 => f32_file(file_path)?,
                other => return Err(format!("tactile format {other:?} is not read; nothing was analysed")),
            };
            if values.is_empty() || values.len() % cells != 0 { return Err(format!("{file_path}: {} values do not make whole {array_rows}×{array_cols} frames", values.len())); }
            let frames: Vec<serde_json::Value> = values.chunks(cells).enumerate().map(|(k, f)| {
                let total: f64 = f.iter().sum();
                let (mut r, mut c) = (0.0, 0.0);
                for (i, v) in f.iter().enumerate() { r += (i / *array_cols as usize) as f64 * v; c += (i % *array_cols as usize) as f64 * v; }
                serde_json::json!({ "time_s": (*sample_rate_hz > 0.0).then(|| k as f64 / *sample_rate_hz as f64), "max": f.iter().cloned().fold(f64::NEG_INFINITY, f64::max), "mean": total / cells as f64,
                    "active_taxels": f.iter().filter(|v| **v > 0.0).count(), "center_of_pressure_row_col": (total > 0.0).then(|| [r / total, c / total]), "values": f })
            }).collect();
            Ok(result(format!("tactile array {file_path}: {} frames of {array_rows}×{array_cols}", frames.len()), serde_json::json!({ "frames": frames, "unit": "as written (no taxel pitch or pressure unit is stated, so no force or area)" })))
        })()),
        HapticDataSource::FSRFile { file_path, sample_rate_hz, max_force_n, calibration_polynomial } => Some((|| {
            if calibration_polynomial.is_empty() { return Err("a force-sensing resistor needs its calibration polynomial (c0, c1, …): no force is assumed".to_string()); }
            let rows = number_rows(file_path, 0)?;
            let force: Vec<Vec<f64>> = rows.iter().map(|r| r.iter().map(|&v| calibration_polynomial.iter().rev().fold(0.0, |acc, &c| acc * v + c as f64)).collect()).collect();
            let all: Vec<f64> = force.iter().flatten().copied().collect();
            let above = all.iter().filter(|f| *max_force_n > 0.0 && **f > *max_force_n as f64).count();
            Ok(result(format!("force-sensing resistor {file_path}: {} rows", rows.len()), serde_json::json!({ "raw": rows, "force_n": force, "sample_rate_hz": sample_rate_hz,
                "peak_force_n": all.iter().cloned().fold(f64::NEG_INFINITY, f64::max), "mean_force_n": all.iter().sum::<f64>() / all.len() as f64,
                "above_rated_force": above, "polynomial": "force = c0 + c1·v + c2·v² …" })))
        })()),
        HapticDataSource::PiezoFile { file_path, format, sample_rate_hz, sensitivity_mv_per_ms2 } => Some((|| {
            if !(*sensitivity_mv_per_ms2 > 0.0 && *sample_rate_hz > 0.0) { return Err("a piezo signal needs a positive sensitivity (mV per m/s²) and sample rate".to_string()); }
            let volts: Vec<f64> = match format {
                PiezoFileFormat::CSV => number_rows(file_path, 1)?.into_iter().flatten().collect(),
                PiezoFileFormat::Binary_F32 => f32_file(file_path)?,
                other => return Err(format!("piezo format {other:?} is not read (a WAV file states no volts per sample); nothing was analysed")),
            };
            if volts.is_empty() { return Err(format!("{file_path}: no sample")); }
            let accel: Vec<f32> = volts.iter().map(|v| (v * 1000.0 / *sensitivity_mv_per_ms2 as f64) as f32).collect();
            let n = accel.len() as f32;
            let mean = accel.iter().sum::<f32>() / n;
            let ac: Vec<f32> = accel.iter().map(|a| a - mean).collect();
            let spectrum = executor.compute_fft_spectrum(&ac, *sample_rate_hz);
            Ok(result(format!("piezo {file_path}: {} samples", accel.len()), serde_json::json!({ "acceleration_m_s2": accel, "mean_m_s2": mean,
                "rms_ac_m_s2": (ac.iter().map(|a| a * a).sum::<f32>() / n).sqrt(), "peak_m_s2": accel.iter().fold(0.0f32, |m, a| m.max(a.abs())), "spectrum": spectrum,
                "note": "samples taken as volts" })))
        })()),
        HapticDataSource::RawData { pressure_maps, force_torque, vibration, sample_rate_hz } => Some((|| {
            if pressure_maps.is_empty() && force_torque.is_empty() && vibration.is_empty() { return Err("the inline data is empty".to_string()); }
            let mut a = if force_torque.is_empty() { HapticAnalysisResult { analysis_id: executor.generate_id(), source_description: "inline haptic data".to_string(), ..Default::default() } } else { analyze_ft(executor, force_torque.clone(), "inline haptic data") };
            a.pressure_maps = pressure_maps.clone();
            a.peak_pressure_pa = pressure_maps.iter().map(|m| m.max_pressure).fold(0.0, f32::max);
            if !vibration.is_empty() {
                let spectrum = (*sample_rate_hz > 0.0).then(|| executor.compute_fft_spectrum(vibration, *sample_rate_hz));
                a.measured = Some(serde_json::json!({ "vibration": { "samples": vibration, "rms": (vibration.iter().map(|v| v * v).sum::<f32>() / vibration.len() as f32).sqrt(), "spectrum": spectrum } }));
            }
            Ok(a)
        })()),
        _ => None,
    }
}

/// Numeric rows of a delimited file (`width` = 0: any, but the same for every row). A first row of names is the header; a bad cell is an error.
fn number_rows(path: &str, width: usize) -> Result<Vec<Vec<f64>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') { continue; }
        let cells: Vec<&str> = line.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|c| !c.is_empty()).collect();
        let row: Result<Vec<f64>, _> = cells.iter().map(|c| c.parse::<f64>()).collect();
        match row {
            Ok(r) if (width == 0 && rows.first().is_none_or(|f| f.len() == r.len())) || r.len() == width => rows.push(r),
            Err(_) if rows.is_empty() && n == 0 => {}
            _ => return Err(format!("{path}: line {} is not {} numbers", n + 1, if width == 0 { "a row of equally many".to_string() } else { width.to_string() })),
        }
    }
    if rows.is_empty() { return Err(format!("{path}: no numeric row")); }
    Ok(rows)
}

fn f32_file(path: &str) -> Result<Vec<f64>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() % 4 != 0 { return Err(format!("{path}: {} bytes is not a whole number of 32-bit floats", b.len())); }
    Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect())
}

fn analyze_ft(executor: &PipelineExecutor, ft_sequence: Vec<FTSample>, label: &str) -> HapticAnalysisResult {
    let n = ft_sequence.len().max(1) as f64;
    let first = ft_sequence.iter().map(|s| s.timestamp_sec).fold(f64::INFINITY, f64::min);
    let last = ft_sequence.iter().map(|s| s.timestamp_sec).fold(f64::NEG_INFINITY, f64::max);
    let duration_sec = (last - first).max(0.0) as f32;
    HapticAnalysisResult {
        analysis_id: executor.generate_id(),
        source_description: format!("{label}: {} samples", ft_sequence.len()),
        peak_force_n: ft_sequence.iter().map(|s| s.total_force_n).fold(f32::NEG_INFINITY, f32::max),
        peak_torque_nm: ft_sequence.iter().map(|s| s.total_torque_nm).fold(f32::NEG_INFINITY, f32::max),
        mean_normal_force_n: (ft_sequence.iter().map(|s| s.force_z_n as f64).sum::<f64>() / n) as f32,
        mean_total_force_n: (ft_sequence.iter().map(|s| s.total_force_n as f64).sum::<f64>() / n) as f32,
        duration_sec,
        sample_rate_hz: if duration_sec > 0.0 { (ft_sequence.len() - 1) as f32 / duration_sec } else { 0.0 }, // from the timestamps; 0 = fewer than two distinct times
        ft_sequence,
        ..Default::default()
    }
}

async fn execute_action(input: HapticModalityAction) -> Result<HapticModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        HapticModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(HapticModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(HapticModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        HapticModalityAction::Analyze { data, extract_contact_events, extract_texture, extract_force_profiles, extract_vibration, classify_material } => {
            // 2026-12-03: a CSV force / torque log with a header naming its columns IS analysed (samples, peaks, per-axis force profiles). Every other source still fails below.
            if let Some(result) = measure_source(&executor, &data) {
                return Ok(match result {
                    Ok(analysis) => HapticModalityOutput { success: true, analysis: Some(analysis), ..Default::default() },
                    Err(e) => HapticModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            if let HapticDataSource::ForceTorqueFile { file_path, format: FTFileFormat::CSV, sample_rate_hz, gravity_compensation, .. } = &data {
                let read = std::fs::read_to_string(file_path).map_err(|e| format!("{file_path}: {e}")).and_then(|text| force_torque_csv(&text, *sample_rate_hz).map_err(|e| format!("{file_path}: {e}")));
                return Ok(match read {
                    Ok(samples) => {
                        let not_done: Vec<&str> = [(extract_contact_events, "contact events"), (extract_texture, "texture"), (extract_vibration, "vibration"), (classify_material, "material classification"), (*gravity_compensation, "gravity compensation")].iter().filter(|x| x.0).map(|x| x.1).collect();
                        let mut analysis = force_torque_analysis(samples, extract_force_profiles);
                        analysis.analysis_id = executor.generate_id();
                        analysis.source_description = format!("force / torque CSV {file_path}");
                        if !not_done.is_empty() { analysis.processing_notes.push(format!("requested and NOT performed by this action: {}", not_done.join(", "))); }
                        HapticModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
                    }
                    Err(e) => HapticModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let (source_description, ..) = match &data {
                HapticDataSource::TactileArrayFile { file_path, sensor_model, array_rows, array_cols, sample_rate_hz, .. } =>
                    (format!("TactileArray: {} {:?} {}×{} @{:.0}Hz", file_path, sensor_model, array_rows, array_cols, sample_rate_hz), sensor_model.clone()),
                HapticDataSource::ForceTorqueFile { file_path, sensor_model, sample_rate_hz, .. } =>
                    (format!("ForceTorque: {} {} @{:.0}Hz", file_path, sensor_model, sample_rate_hz), TactileSensorModel::Unknown),
                HapticDataSource::FSRFile { file_path, sample_rate_hz, max_force_n, .. } =>
                    (format!("FSR: {} @{:.0}Hz max={:.0}N", file_path, sample_rate_hz, max_force_n), TactileSensorModel::Unknown),
                HapticDataSource::PiezoFile { file_path, sample_rate_hz, .. } =>
                    (format!("Piezo: {} @{:.0}Hz", file_path, sample_rate_hz), TactileSensorModel::Unknown),
                HapticDataSource::OpticalTactileFile { file_path, frame_rate_hz, .. } =>
                    (format!("OpticalTactile: {} @{:.0}fps", file_path, frame_rate_hz), TactileSensorModel::GelSight_Mini),
                HapticDataSource::GloveFile { file_path, sensor_count, .. } =>
                    (format!("Glove: {} {} sensors", file_path, sensor_count), TactileSensorModel::Unknown),
                HapticDataSource::MultiModalFile { file_path, channels, .. } =>
                    (format!("MultiModal: {} {} channels", file_path, channels.len()), TactileSensorModel::Unknown),
                HapticDataSource::LiveStream { endpoint, sensor_type, sample_rate_hz } =>
                    (format!("Live {:?}: {} @{:.0}Hz", sensor_type, endpoint, sample_rate_hz), sensor_type.clone()),
                HapticDataSource::RawData { pressure_maps, force_torque, .. } =>
                    (format!("RawData: {} pmaps {} ft samples", pressure_maps.len(), force_torque.len()), TactileSensorModel::Unknown),
            };
            return Ok(HapticModalityOutput { success: false, error: Some(format!("{} — received: {}", "haptic analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a haptic analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        HapticModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        HapticModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        HapticModalityAction::UpdateGraph { graph_id, new_contacts, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();
            for ev in &new_contacts {
                graph.nodes.push(HapticGraphNode {
                    node_id: next_nid, node_type: HapticNodeType::ContactEventNode,
                    content: format!("Updated contact [{}]: force={:.2}N area={:.1}mm²", not_stated::shown(&ev.contact_type), ev.peak_force_n, ev.contact_area_mm2),
                    force_n: Some(ev.peak_force_n), contact_area_mm2: Some(ev.contact_area_mm2),
                    timestamp_sec: Some(ev.start_time_sec), duration_sec: Some(ev.duration_sec),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["contact".into(), "updated".into()], hotness_score: 0.0, ..Default::default()
                });
                graph.edges.push(HapticGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: HapticEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                next_eid += 1; next_nid += 1;
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} new contacts", new_contacts.len()), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(HapticModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        HapticModalityAction::ClassifyTexture { tactile_scan, method, reference_library, judge: run_judge } => {
            // Compute vibration spectrum from last frame's row-mean profile
            let profile: Vec<f32> = if let Some(frame) = tactile_scan.frames.last() {
                (0..frame.rows as usize).map(|r| {
                    (0..frame.cols as usize).map(|c| frame.get(r, c)).sum::<f32>() / frame.cols as f32
                }).collect()
            } else { vec![0.0] };

            let spectrum = executor.compute_fft_spectrum(&profile, tactile_scan.sample_rate_hz);
            let (ra, rz) = executor.compute_roughness_ra(&profile);

            let descriptor = TextureDescriptor {
                descriptor_id: executor.generate_id(),
                method: method.clone(),
                roughness_ra_um: ra, roughness_rz_um: rz,
                // period = scan speed / frequency; absent without a stated speed (was 10 mm/s assumed, and the formula was inverted)
                spatial_period_mm: tactile_scan.scan_velocity_mm_per_sec.filter(|_| spectrum.peak_freq_hz > 0.0).map(|v| v / spectrum.peak_freq_hz),
                dominant_direction_deg: None, anisotropy_ratio: None,
                feature_vector: spectrum.power_db.iter().step_by(4).cloned().collect(),
                spectral_centroid_hz: Some(spectrum.peak_freq_hz),
                spectral_bandwidth_hz: Some(spectrum.bandwidth_hz),
            };

            // If reference library provided: KNN matching
            let classification = if let Some(ref lib) = reference_library {
                let best = lib.iter().max_by(|a, b| {
                    let da = (a.roughness_ra_um - ra).abs();
                    let db = (b.roughness_ra_um - ra).abs();
                    db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
                });
                best.map(|b| TextureClassification {
                    judgements: Vec::new(),
                    classification_id: executor.generate_id(),
                    material_name: b.material_name.clone(),
                    surface_finish: b.surface_finish.clone(),
                    roughness_class: match ra {
                        r if r < 0.1  => RoughnessClass::VerySmooth,
                        r if r < 0.4  => RoughnessClass::Smooth,
                        r if r < 1.6  => RoughnessClass::MediumSmooth,
                        r if r < 6.3  => RoughnessClass::Medium,
                        r if r < 25.0 => RoughnessClass::Rough,
                        _             => RoughnessClass::VeryRough,
                    },
                    method: TextureClassificationMethod::KNN_Reference,
                    // 2026-11-26 (EDITED; compiles 2026-12-14): no invented scores — the previous match_score 0.8 and a flat 0.7 for every candidate were constants. The nearest-Ra
                    // match has no score (NaN → null); EVERY reference is listed with its MEASURED |ΔRa| in µm, nearest first.
                    match_score: f32::NAN,
                    top_candidates: { let mut c: Vec<(String, f32)> = lib.iter().map(|t| (t.material_name.clone(), (t.roughness_ra_um - ra).abs())).collect(); c.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)); c },
                })
            } else {
                executor.classify_texture_llm(&[descriptor.clone()]).await
            };
            // E10 §A 47 (2026-12-01): nearest-by-Ra is ONE measure and only NOMINATES the material. With `judge`, the references are judged in
            // |ΔRa| order — "is this surface the reference material X?" with both Ra values and the measured spectral evidence — until one is
            // judged YES; that one is the material. None judged YES → "no reference matched (judged)". Every verdict is kept.
            let classification = match (classification, &reference_library, run_judge) {
                (Some(mut c), Some(lib), true) => {
                    let mut order: Vec<&TextureReference> = lib.iter().collect();
                    order.sort_by(|a, b| (a.roughness_ra_um - ra).abs().partial_cmp(&(b.roughness_ra_um - ra).abs()).unwrap_or(std::cmp::Ordering::Equal));
                    let ex = &executor;
                    let mut matched: Option<&TextureReference> = None;
                    for r in order {
                        let q = format!(
                            "Tactile surface scan: measured roughness Ra {:.3} µm, Rz {:.3} µm, spectral centroid {} Hz, bandwidth {} Hz. Reference \
                             material \"{}\" ({}) has Ra {:.3} µm (|ΔRa| = {:.3} µm); its feature vector has {} values. Is this scanned surface the \
                             reference material \"{}\"?",
                            ra, rz, descriptor.spectral_centroid_hz.map(|v| format!("{v:.1}")).unwrap_or_else(|| "not measured".into()),
                            descriptor.spectral_bandwidth_hz.map(|v| format!("{v:.1}")).unwrap_or_else(|| "not measured".into()),
                            r.material_name, r.surface_finish, r.roughness_ra_um, (r.roughness_ra_um - ra).abs(), r.feature_vector.len(), r.material_name);
                        let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                        c.judgements.push(judge::verdict_record("haptic:reference_material", "nearest reference by |ΔRa| (one measure)", &q, yes));
                        if yes { matched = Some(r); break; }
                    }
                    match matched {
                        Some(r) => { c.material_name = r.material_name.clone(); c.surface_finish = r.surface_finish.clone(); }
                        None => { c.material_name = "no reference matched (judged)".to_string(); c.surface_finish = String::new(); }
                    }
                    Some(c)
                }
                (c, _, _) => c,
            };

            Ok(HapticModalityOutput { success: true, texture_classification: classification, ..Default::default() })
        }

        HapticModalityAction::ComputeContactGeometry { pressure_map, sensor_geometry, object_compliance } => {
            // 2026-12-06 (register: a dropped input and invented values). `object_compliance` was never read; with no contact the arm
            // answered with the map's centre as the pressure centre and an ellipse floored at 0.01 mm; the "curvature estimate" was the
            // sensor's own radius; the contact polygon and the edge contacts were always empty. Now a taxel is in contact above 1 % of the
            // map's own peak (stated); no contact is an error, not a geometry; the ellipse comes from the pressure-weighted second moments;
            // the polygon is the convex hull of the contact taxels; the edge contacts are the contact taxels on the array's border; and with
            // a pressure in Pa and the stated compliance, the indentation is the mean contact pressure × compliance (read as length per
            // Pa — the action declares it Pa⁻¹) and the object's contact radius a² / (2 × indentation) — each with its basis.
            let pitch = sensor_geometry.pitch_mm;
            let noise_floor = pressure_map.max_pressure * 0.01;
            let (rows, cols) = (pressure_map.rows as usize, pressure_map.cols as usize);
            let taxels: Vec<(usize, usize)> = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).filter(|&(r, c)| pressure_map.get(r, c) > noise_floor).collect();
            if taxels.is_empty() {
                return Ok(HapticModalityOutput {
                    success: false,
                    error: Some(format!("ComputeContactGeometry (map {}): no taxel is above 1 % of the map's peak ({noise_floor}); there is no contact to measure", pressure_map.map_id)),
                    ..Default::default()
                });
            }
            let Some(cop) = pressure_map.compute_center_of_pressure() else {
                return Ok(HapticModalityOutput {
                    success: false,
                    error: Some(format!("ComputeContactGeometry (map {}): the contact taxels carry no pressure to weigh a centre from", pressure_map.map_id)),
                    ..Default::default()
                });
            };
            let (cop_r, cop_c) = (cop[0], cop[1]);
            let contact_area = taxels.len() as f32 * pitch.powi(2);
            let total: f32 = pressure_map.pressure_values.iter().sum();
            // the contact ellipse from the pressure-weighted second moments about the pressure centre
            let (m20, m02, m11) = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).fold((0.0f32, 0.0f32, 0.0f32), |(a, b, c), (r, ci)| {
                let (p, dr, dc) = (pressure_map.get(r, ci), r as f32 - cop_r, ci as f32 - cop_c);
                (a + p * dr * dr, b + p * dc * dc, c + p * dr * dc)
            });
            let (m20, m02, m11) = if total.abs() > 1e-12 { (m20 / total, m02 / total, m11 / total) } else { (0.0, 0.0, 0.0) };
            let discriminant = ((m20 - m02).powi(2) + 4.0 * m11.powi(2)).sqrt();
            let major = 2.0 * (((m20 + m02) + discriminant) / 2.0).max(0.0).sqrt() * pitch;
            let minor = 2.0 * (((m20 + m02) - discriminant) / 2.0).max(0.0).sqrt() * pitch;
            let angle_deg = 0.5 * m11.atan2(m20 - m02).to_degrees();

            // the convex hull (Andrew's monotone chain) of the contact taxels' centres, in mm
            let mut pts: Vec<[f32; 2]> = taxels.iter().map(|&(r, c)| [r as f32 * pitch, c as f32 * pitch]).collect();
            pts.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal).then(a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal)));
            pts.dedup();
            let turn = |o: &[f32; 2], a: &[f32; 2], b: &[f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
            let (mut lower, mut upper): (Vec<[f32; 2]>, Vec<[f32; 2]>) = (Vec::new(), Vec::new());
            for &p in &pts {
                while lower.len() >= 2 && turn(&lower[lower.len() - 2], &lower[lower.len() - 1], &p) <= 0.0 { lower.pop(); }
                lower.push(p);
            }
            for &p in pts.iter().rev() {
                while upper.len() >= 2 && turn(&upper[upper.len() - 2], &upper[upper.len() - 1], &p) <= 0.0 { upper.pop(); }
                upper.push(p);
            }
            let contact_polygon_mm: Vec<[f32; 2]> = lower[..lower.len().saturating_sub(1)].iter().chain(upper[..upper.len().saturating_sub(1)].iter()).copied().collect();

            // the contact taxels on the array's border: one edge contact per side that has any
            let (last_r, last_c) = (rows - 1, cols - 1);
            let sides: [(f32, Vec<(usize, usize)>); 4] = [
                (0.0, taxels.iter().copied().filter(|&(r, _)| r == 0).collect()),
                (180.0, taxels.iter().copied().filter(|&(r, _)| r == last_r).collect()),
                (270.0, taxels.iter().copied().filter(|&(_, c)| c == 0).collect()),
                (90.0, taxels.iter().copied().filter(|&(_, c)| c == last_c).collect()),
            ];
            let mut edge_contacts: Vec<EdgeContact> = Vec::new();
            for (orientation_deg, on_side) in sides {
                if on_side.is_empty() { continue; }
                let force: f32 = on_side.iter().map(|&(r, c)| pressure_map.get(r, c)).sum();
                let n = on_side.len() as f32;
                edge_contacts.push(EdgeContact {
                    edge_id: executor.generate_id(),
                    location: [on_side.iter().map(|&(r, _)| r as f32).sum::<f32>() / n * pitch, on_side.iter().map(|&(_, c)| c as f32).sum::<f32>() / n * pitch],
                    orientation_deg,
                    force_concentration: force / total.abs().max(1e-12),
                });
            }

            // the force: the map's own when it states one; else, for a map in Pa, the pressures over the taxel area; a normalized map states none
            let taxel_area_m2 = (pitch as f64) * (pitch as f64) * 1e-6;
            let force_n: Option<f64> = if pressure_map.total_force_n > 0.0 {
                Some(pressure_map.total_force_n as f64)
            } else if !pressure_map.is_normalized {
                Some(pressure_map.pressure_values.iter().map(|&p| p as f64).sum::<f64>() * taxel_area_m2)
            } else {
                None
            };
            let contact_pressure_pa: Option<f64> = if pressure_map.is_normalized {
                None
            } else {
                Some(taxels.iter().map(|&(r, c)| pressure_map.get(r, c) as f64).sum::<f64>() / taxels.len() as f64)
            };
            let (indentation_m, object_radius_mm, derivation) = match (contact_pressure_pa, object_compliance) {
                (Some(p), Some(c)) => {
                    let d = p * c as f64;
                    let a_m = ((major * minor) as f64 / 4.0).sqrt() / 1000.0;
                    (Some(d), if d > 0.0 { Some(a_m * a_m / (2.0 * d) * 1000.0) } else { None },
                        "indentation = the mean pressure over the contact taxels × compliance (read as length per Pa; the action declares it Pa⁻¹); object contact radius = a² / (2 × indentation) with a = √(major × minor) / 2 — a sphere against a plane")
                }
                (None, Some(_)) => (None, None, "the pressure map is normalized (no pressure in Pa): no indentation is derived from the stated compliance"),
                (Some(_), None) => (None, None, "no compliance was stated for the object: no indentation is derived"),
                (None, None) => (None, None, "the map is normalized and no compliance was stated: no indentation is derived"),
            };

            Ok(HapticModalityOutput {
                success: true,
                contact_geometry: Some(ContactGeometry {
                    geometry_id: executor.generate_id(),
                    contact_area_mm2: contact_area,
                    contact_ellipse_major_mm: major,
                    contact_ellipse_minor_mm: minor,
                    contact_ellipse_angle_deg: angle_deg,
                    center_of_pressure: [cop_r * pitch, cop_c * pitch, 0.0],
                    // the array's own normal: every coordinate here is in the sensor frame
                    normal_direction: [0.0, 0.0, 1.0],
                    contact_polygon_mm,
                    edge_contacts,
                    curvature_estimate_mm: object_radius_mm.map(|v| v as f32),
                    contact_type: if taxels.len() == 1 { ContactGeometryType::Corner } else if minor > 0.0 && major / minor > 3.0 { ContactGeometryType::Edge } else { ContactGeometryType::FullFace },
                }),
                query_result: Some(serde_json::json!({
                    "contact_taxels": taxels.len(),
                    "noise_floor": noise_floor,
                    "noise_floor_basis": "1 % of the map's peak pressure",
                    "force_n": force_n,
                    "force_basis": if pressure_map.total_force_n > 0.0 { "the map's own total_force_n" } else if !pressure_map.is_normalized { "the pressures (Pa) over the contact taxels' area" } else { "absent: a normalized map states no force" },
                    "indentation_m": indentation_m,
                    "object_compliance": object_compliance,
                    "derivation": derivation,
                    "sensor_curvature_radius_mm": sensor_geometry.curvature_radius_mm,
                    "contact_type_rule": "one taxel in contact = Corner; the ellipse's major / minor above 3 = Edge; otherwise FullFace",
                })),
                ..Default::default()
            })
        }

        HapticModalityAction::AnalyzeVibration { time_series, sample_rate_hz, sensor_type, contact_force_n } => {
            if time_series.is_empty() { return Ok(HapticModalityOutput { success: false, error: Some("AnalyzeVibration needs a time series (none given)".into()), ..Default::default() }); }
            let spectrum = executor.compute_fft_spectrum(&time_series, sample_rate_hz);
            // 2026-12-05: the amplitude statistics were computed here and never returned (rms and peak dropped; the roughness Ra / Rz line measured a
            // surface-texture quantity on a vibration series and is not reported). Every value the arm measures is now in the output.
            let rms = (time_series.iter().map(|v| v * v).sum::<f32>() / time_series.len() as f32).sqrt();
            let peak = time_series.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            Ok(HapticModalityOutput {
                success: true,
                vibration_spectrum: Some(VibrationSpectrum {
                    contact_force_n, scan_velocity_mm_per_sec: None, ..spectrum
                }),
                query_result: Some(serde_json::json!({ "vibration_amplitude": {
                    "rms": rms, "peak": peak, "samples": time_series.len(), "sample_rate_hz": sample_rate_hz,
                    "sensor_type": format!("{:?}", sensor_type), "unit": "the series' own units (the caller states none)"
                } })),
                ..Default::default()
            })
        }

        HapticModalityAction::AnalyzeForceTorque { ft_sequence, task_context } => {
            if ft_sequence.is_empty() {
                return Ok(HapticModalityOutput { success: false, error: Some("Empty FT sequence".into()), ..Default::default() });
            }
            let analysis = analyze_ft(&executor, ft_sequence, &format!("FT analysis [{:?}]", task_context));
            Ok(HapticModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        HapticModalityAction::DetectSlip { shear_force_n, normal_force_n, sample_rate_hz, friction_model } => {
            if !shear_force_n.iter().zip(normal_force_n.iter()).take(shear_force_n.len().min(normal_force_n.len()) / 4).any(|(_, &f)| f > 0.1) {
                return Ok(HapticModalityOutput { success: false, error: Some("slip not assessed: the first quarter of the recording has no normal force above 0.1 N, so no friction coefficient can be read from it".into()), ..Default::default() });
            }
            let slip_events = executor.detect_slip_events(&shear_force_n, &normal_force_n, sample_rate_hz, &friction_model);
            Ok(HapticModalityOutput { success: true, slip_events: Some(slip_events), ..Default::default() })
        }

        HapticModalityAction::ModelCompliance { force_n, displacement_mm, indenter_radius_mm, contact_model } => {
            let result = match contact_model {
                ContactModel::Hertz => executor.fit_hertz_compliance(&force_n, &displacement_mm, indenter_radius_mm),
                _ => {
                    // Linear model: an ordinary least-squares line F = k·d + c over ALL the pairs; k and R² are what that fit gives. Fewer than two distinct displacements
                    // = no fit: both absent (was: the end points only, 1000 when flat, with a literal R² 0.9 and damping 0.05).
                    let n = force_n.len().min(displacement_mm.len());
                    let (mut stiffness, mut r2): (Option<f32>, Option<f32>) = (None, None);
                    if n >= 2 {
                        let md = displacement_mm[..n].iter().sum::<f32>() / n as f32;
                        let mf = force_n[..n].iter().sum::<f32>() / n as f32;
                        let sdd: f32 = displacement_mm[..n].iter().map(|d| (d - md) * (d - md)).sum();
                        if sdd > 0.0 {
                            let k = displacement_mm[..n].iter().zip(&force_n[..n]).map(|(d, f)| (d - md) * (f - mf)).sum::<f32>() / sdd;
                            let ss_tot: f32 = force_n[..n].iter().map(|f| (f - mf) * (f - mf)).sum();
                            let ss_res: f32 = displacement_mm[..n].iter().zip(&force_n[..n]).map(|(d, f)| { let e = f - (mf + k * (d - md)); e * e }).sum();
                            stiffness = Some(k * 1000.0);
                            r2 = (ss_tot > 0.0).then(|| 1.0 - ss_res / ss_tot);
                        }
                    }
                    ComplianceModelResult {
                        model_id: executor.generate_id(), contact_model,
                        stiffness_n_per_m: stiffness, goodness_of_fit_r2: r2, ..Default::default()
                    }
                }
            };
            Ok(HapticModalityOutput { success: true, compliance_model: Some(result), ..Default::default() })
        }

        HapticModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                HapticGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let inc: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let out: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": inc, "outgoing": out })
                }
                HapticGraphQuery::ContactEvents => {
                    let evs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::ContactEventNode)).collect();
                    serde_json::json!({ "contact_events": evs })
                }
                HapticGraphQuery::SlipEvents => {
                    let slips: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::SlipEventNode)).collect();
                    serde_json::json!({ "slip_events": slips })
                }
                HapticGraphQuery::MaterialCandidates => {
                    let mats: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::MaterialCandidateNode)).collect();
                    serde_json::json!({ "materials": mats })
                }
                HapticGraphQuery::VibrationSpectra => {
                    let specs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::VibrationSpectrumNode)).collect();
                    serde_json::json!({ "spectra": specs })
                }
                HapticGraphQuery::TextureClassifications => {
                    let texs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::TextureClassificationNode | HapticNodeType::TextureDescriptorNode)).collect();
                    serde_json::json!({ "textures": texs })
                }
                HapticGraphQuery::ForceProfiles => {
                    let fps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::ForceProfileNode | HapticNodeType::TorqueProfileNode)).collect();
                    serde_json::json!({ "force_profiles": fps })
                }
                HapticGraphQuery::GripAnalysis => {
                    let grips: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, HapticNodeType::GripAnalysisNode | HapticNodeType::ContactPointNode)).collect();
                    serde_json::json!({ "grip_nodes": grips })
                }
                HapticGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, HapticEdgeType::CorrelatesWithSurface3D | HapticEdgeType::CorrelatesSoundEvent | HapticEdgeType::CorrelatesWithThermal | HapticEdgeType::FeedsControlSystem | HapticEdgeType::LinksToKinematicChain | HapticEdgeType::MaterialCrossValidatedWithSpectral | HapticEdgeType::DeformationFusedWithDepth)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                HapticGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                HapticGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                HapticGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(HapticModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        HapticModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(HapticModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        HapticModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                HapticSemanticHook::OnGraphCreated | HapticSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(HapticGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                HapticSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                HapticSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(HapticModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(HapticModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        HapticModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: `JSON` = the STORED graph written out whole (as the IMU pipeline does), under `<data>/exports/`; a write that fails is an error.
            if matches!(format, HapticExportFormat::JSON) {
                let graph = executor.load_graph(graph_id)?;
                let dir = graph_export::exports_dir();
                let path = dir.join(format!("haptic_{}_{}.json", graph_id, executor.generate_id()));
                let written = serde_json::to_string_pretty(&graph)
                    .map_err(|e| e.to_string())
                    .and_then(|text| std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)).map_err(|e| e.to_string()));
                return Ok(match written {
                    Ok(()) => HapticModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path.to_string_lossy().to_string()), ..Default::default() },
                    Err(e) => HapticModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`. The sample formats (CSV tables, HDF5, ROS bag, NPZ) need samples the stored graph does not hold: they still fail below, by name.
            if matches!(format, HapticExportFormat::GraphML | HapticExportFormat::Cytoscape_JSON | HapticExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { HapticExportFormat::GraphML => graph_export::View::GraphML, HapticExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("haptic", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => HapticModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => HapticModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(HapticModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no samples for that format — nothing was written (JSON, GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let export_path = format!("/tmp/haptic_export_{}_{:?}.dat", graph_id, format);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(HapticModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        HapticModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("haptic", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(HapticModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(HapticModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        HapticModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    HapticOperation::ReClassifyTexture => { not_done.push("ReClassifyTexture: not implemented (its body was empty; it used to count as success)".to_string()); }
                    HapticOperation::ReComputeCompliance => { not_done.push("ReComputeCompliance: not implemented (its body was empty; it used to count as success)".to_string()); }
                    HapticOperation::CrossLinkTo3D { graph_id_3d } => { let _ = (&graph_id_3d,); not_done.push("CrossLinkTo3D: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    HapticOperation::CrossLinkToControl { control_graph_id } => { let _ = (&control_graph_id,); not_done.push("CrossLinkToControl: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    HapticOperation::DetectAllSlipEvents => { not_done.push("DetectAllSlipEvents: not implemented (its body was empty; it used to count as success)".to_string()); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(HapticModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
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
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; } else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() { eprintln!("Usage: haptic_sensing --input '<json>'"); std::process::exit(1); }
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
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): real.rs WIRED — its native handler (ComputeContactFrame) was written (c5af961) but the module was never declared, so the
    // action this crate's own messages point to could not run. It answers only its own action types; everything else falls through to the typed dispatch.
    if let Some(out) = real::try_handle(&input_json) { println!("{}", out); return; }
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
            println!("{}", serde_json::json!({"success":false,"error":"No raw haptic data provided — this call appears to be a text-only mention with no attached data file; real haptic analysis requires an actual data file"}));
            std::process::exit(1);
        }
    }
    let input: HapticModalityAction = match serde_json::from_str(&input_json) {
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
        let a = results_as_analysis(HapticModalityOutput { success: true, texture_classification: Some(TextureClassification::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.texture_classification.is_some(), true);
        assert!(results_as_analysis(HapticModalityOutput { success: false, texture_classification: Some(TextureClassification::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(HapticModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

/// SUPERSEDED 2026-12-13, kept and uncalled: the shear-change proxy that was reported as a slip velocity and the shear/normal angle
/// reported as a slip direction. Neither is that quantity.
#[allow(dead_code)]
fn slip_proxies_superseded(shear_start_n: f32, shear_end_n: f32, normal_end_n: f32) -> (f32, f32) {
    ((shear_end_n - shear_start_n).abs() * 50.0, shear_end_n.atan2(normal_end_n).to_degrees())
}

/// 2026-12-17: a value given inline, or as the path of a JSON file that holds it (the source that states it is often a file of its own).
fn inline_or_file<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    use serde::de::Error;
    let given = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    let value = match &given {
        serde_json::Value::String(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| D::Error::custom(format!("{path}: {e}")))?;
            serde_json::from_str::<serde_json::Value>(&text).map_err(|e| D::Error::custom(format!("{path}: {e}")))?
        }
        _ => given,
    };
    serde_json::from_value(value).map_err(D::Error::custom)
}

/// (profile id, slip id, the measured facts) for every force profile whose stated sample times overlap a slip's [start, start + duration]. A profile with no timestamps, or with no overlap, nominates nothing.
fn slip_cause_candidates(profiles: &[ForceProfile], slips: &[SlipEvent]) -> Vec<(u64, u64, String)> {
    let mut out = Vec::new();
    for fp in profiles {
        let times: Vec<f64> = fp.timestamps_sec.iter().filter(|t| t.is_finite()).map(|t| *t as f64).collect();
        if times.is_empty() { continue; }
        let (p0, p1) = (times.iter().cloned().fold(f64::INFINITY, f64::min), times.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        for s in slips {
            let (s0, s1) = (s.start_time_sec, s.start_time_sec + s.duration_sec as f64);
            if !(s0.is_finite() && s1.is_finite()) || p1 < s0 || p0 > s1 { continue; }
            out.push((fp.profile_id, s.slip_id, format!("measured: the force profile ({:?} axis, peak {:.3} N, mean {:.3} N) is sampled from {p0:.4} s to {p1:.4} s; the slip runs from {s0:.4} s to {s1:.4} s with normal force {:.3} N at slip and stated friction coefficient {}", fp.axis, fp.peak_n, fp.mean_n, s.normal_force_at_slip_n, s.pre_slip_friction_coeff.map(|m| format!("{m:.3}")).unwrap_or_else(|| "not stated".to_string()))));
        }
    }
    out
}

#[cfg(test)]
mod slip_cause_tests {
    use super::*;
    #[test] fn only_a_profile_sampled_during_the_slip_is_nominated() {
        let fp = |id: u64, t: &[f32]| ForceProfile { profile_id: id, timestamps_sec: t.to_vec(), ..Default::default() };
        let slip = SlipEvent { slip_id: 9, start_time_sec: 2.0, duration_sec: 0.5, ..Default::default() };
        let c = slip_cause_candidates(&[fp(1, &[1.9, 2.2]), fp(2, &[5.0, 6.0]), fp(3, &[])], &[slip]);
        assert_eq!(c.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(1, 9)]);
    }
}
