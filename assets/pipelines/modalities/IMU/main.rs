//! IMUSensing — Pipeline #116
//!
//! Inertial Measurement Unit: accelerometer, gyroscope, magnetometer processing,
//! sensor fusion (AHRS / VIO), dead reckoning, motion classification, vibration
//! analysis, and platform state estimation.
//!
//! DISTINCT FROM:
//!   - Haptic (113): measures contact forces at a surface from physical touch.
//!     IMU measures INERTIAL forces — acceleration of a moving platform and
//!     angular rates of rotation. Different physics, different sensors, different
//!     inference tasks.
//!   - Kinematics (121): describes joint-space geometry and motion of kinematic
//!     chains. IMU provides the raw sensor data that feeds kinematic estimation;
//!     kinematics computes the model, IMU provides the measurements.
//!   - Geospatial (117): macro-level position on a map. IMU provides micro-level
//!     dead-reckoning increments between GPS fixes.
//!
//! CROSS-LINKS:
//!   109 (3D)      → IMU trajectory placed in 3D scene
//!   116 itself    → multi-IMU fusion (articulated body)
//!   117 (Geo)     → dead-reckoning trajectory on geo map
//!   121 (Kine)    → joint angle estimation from IMU arrays
//!   122 (Control) → state feedback to control system
//!   124 (Radar)   → radar-IMU fusion for moving platform
//!   125 (Sonar)   → AUV navigation using sonar + IMU
//!
//! STORAGE: ZSEI containers under /Modalities/IMU/

#[path = "../../shared/nan_null.rs"]
mod nan_null;
#[path = "../../shared/supplied_records.rs"]
mod supplied_records;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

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
pub enum IMUModalityAction {
    /// K14: native per-span measurement (see the K14 block at the end of this file).
    Measure { samples: Vec<IMUSample>, items: Vec<MeasureSpan> },
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze raw IMU data — produces IMUAnalysisResult
    Analyze {
        data: IMUDataSource,
        run_fusion: bool,
        classify_motion: bool,
        detect_events: bool,
        estimate_trajectory: bool,
        compute_vibration: bool,
    },
    /// Create a graph from analysis result
    CreateGraph {
        analysis: IMUAnalysisResult,
        project_id: u64,
        /// E10 §A 39 (2026-12-01): judge near-tie dominant axes (second/largest std ratio >= 0.9 nominates); default false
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
    /// Update graph with new IMU samples
    UpdateGraph {
        graph_id: u64,
        new_samples: Vec<IMUSample>,
        project_id: u64,
    },
    /// Run AHRS sensor fusion (Madgwick / Mahony / EKF)
    RunAHRS {
        samples: Vec<IMUSample>,
        sample_rate_hz: f32,
        algorithm: AHRSAlgorithm,
        initial_orientation: Option<Quaternion>,
        magnetic_declination_deg: Option<f32>,
    },
    /// Estimate 6-DOF trajectory via dead reckoning
    EstimateTrajectory {
        samples: Vec<IMUSample>,
        sample_rate_hz: f32,
        initial_state: PlatformState,
        integration_method: IntegrationMethod,
        use_zupt: bool,
    },
    /// Classify motion patterns (walking, running, stationary, vehicle, etc.)
    ClassifyMotion {
        samples: Vec<IMUSample>,
        sample_rate_hz: f32,
        window_sec: f32,
        classifier: MotionClassifier,
    },
    /// Detect discrete motion events (steps, impacts, falls, jumps)
    DetectEvents {
        samples: Vec<IMUSample>,
        sample_rate_hz: f32,
        event_types: Vec<EventType>,
        /// 2026-12-02: the moving mass, when the caller knows it. Impact force is reported only with it (it was computed with an assumed 70 kg).
        #[serde(default)]
        body_mass_kg: Option<f32>,
    },
    /// Compute vibration spectrum from accelerometer
    ComputeVibration {
        accel_samples: Vec<[f32; 3]>,
        sample_rate_hz: f32,
        axis: VibrationAxis,
        method: SpectrumMethod,
    },
    /// Calibrate IMU (bias, scale factor, misalignment)
    Calibrate {
        static_samples: Vec<IMUSample>,
        rotation_sequences: Vec<RotationSequence>,
        gravity_magnitude: f32,
    },
    /// Fuse multiple IMUs on an articulated body
    FuseMultiIMU {
        imu_streams: Vec<IMUStream>,
        /// inline, or the path of a JSON file that holds it
        #[serde(deserialize_with = "crate::inline_or_file")]
        body_model: ArticulatedBodyModel,
        fusion_method: MultiIMUFusion,
    },
    /// Estimate joint angles from dual-IMU pair
    EstimateJointAngle {
        proximal_samples: Vec<IMUSample>,
        distal_samples: Vec<IMUSample>,
        sample_rate_hz: f32,
        joint_type: JointType,
        /// 2026-12-11 (register row): the joint and its two segments, as the input names them.
        /// Absent = the caller named none of them; the output says so instead of inventing "joint_0".
        #[serde(default)]
        joint_id: Option<String>,
        #[serde(default)]
        proximal_segment: Option<String>,
        #[serde(default)]
        distal_segment: Option<String>,
        /// Sensor-to-segment assignment: each segment's longitudinal axis in its OWN sensor frame
        /// (unit; default [1,0,0] — the stated mounting convention: +Y anterior, +Z mediolateral).
        #[serde(default)]
        proximal_longitudinal_axis: Option<[f32; 3]>,
        #[serde(default)]
        distal_longitudinal_axis: Option<[f32; 3]>,
        /// The flexion–extension axis: one unit vector valid in BOTH sensor frames (a hinge's axis
        /// is the same physical axis in both). Absent = the sagittal default ℓ×+Y per sensor.
        #[serde(default)]
        flexion_axis: Option<[f32; 3]>,
        /// Sign convention: +1 or −1, multiplying (distal tilt − proximal tilt) so FLEXION is positive.
        /// Absent = the series is unsigned.
        #[serde(default)]
        flexion_sign: Option<f32>,
        /// The complementary filter's cut-off the input states (Hz); τ = 1/(2πf). Absent = the
        /// filter's own default time constant (0.5 s), reported as a chosen parameter, not a measurement.
        #[serde(default)]
        filter_cutoff_hz: Option<f32>,
        initial_angle_deg: Option<f32>,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: IMUGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: IMUSemanticHook,
    },
    /// Export IMU products
    ExportProduct {
        graph_id: u64,
        format: IMUExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: IMUDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<IMUOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IMUDataSource {
    /// CSV file (timestamp, ax, ay, az, gx, gy, gz [, mx, my, mz])
    CSVFile {
        file_path: String,
        has_magnetometer: bool,
        has_barometer: bool,
        timestamp_col: usize,
        accel_cols: [usize; 3],
        gyro_cols: [usize; 3],
        mag_cols: Option<[usize; 3]>,
        accel_unit: AccelUnit,
        gyro_unit: GyroUnit,
    },
    /// HDF5 file (ROS2 / Isaac Sim / general scientific)
    HDF5File {
        file_path: String,
        imu_dataset_path: String,
        sample_rate_hz: f32,
    },
    /// ROS bag file (sensor_msgs/Imu)
    ROSBag {
        file_path: String,
        topic: String,
        version: ROSVersion,
    },
    /// Binary protocol (MPU-6050, ICM-42688, BMI088, ADIS, etc.)
    BinaryProtocol {
        file_path: String,
        format: IMUBinaryFormat,
        sample_rate_hz: f32,
        accel_sensitivity_g: f32,
        gyro_sensitivity_dps: f32,
    },
    /// EuRoC / TUM-VI / KITTI benchmark format
    BenchmarkDataset {
        root_path: String,
        dataset_format: BenchmarkFormat,
        sequence_name: String,
    },
    /// Phone sensor log (Android SensorEvent / iOS CoreMotion)
    PhoneSensorLog {
        file_path: String,
        platform: PhonePlatform,
        sample_rate_hz: f32,
    },
    /// Multiple IMUs on one body
    MultiIMUFiles {
        streams: Vec<IMUStream>,
    },
    /// Live stream (serial port / UDP / ZMQ)
    LiveStream {
        endpoint: String,
        protocol: StreamProtocol,
        sample_rate_hz: f32,
        sensor_model: IMUSensorModel,
    },
    /// Raw in-memory samples
    RawSamples {
        samples: Vec<IMUSample>,
        sample_rate_hz: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AccelUnit { #[default] MetersPerSecondSquared, G_Force, MG }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GyroUnit { #[default] RadiansPerSecond, DegreesPerSecond }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ROSVersion { #[default] ROS1, ROS2 }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BenchmarkFormat { #[default] EuRoC, TUM_VI, KITTI, ETH3D, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhonePlatform { #[default] Android, iOS, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StreamProtocol { #[default] Serial_USB, UDP, ZMQ, ROS2_DDS, MQTT }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IMUBinaryFormat {
    #[default] MPU6050, ICM42688, BMI088, BMI160, LSM6DS, ADIS16445, VN100, XSens, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IMUSensorModel {
    #[default] Unknown,
    MPU6050, MPU9250, ICM42688, ICM20948,
    BMI088, BMI160, LSM6DSL, LSM9DS1,
    ADIS16445, ADIS16470,
    VN100, VN200, VN300,
    XSens_MTi_G,
    InvenSense_IDK,
    PhoneIMU_Generic,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUStream {
    pub stream_id: String,
    pub body_segment: String,          // "torso", "left_thigh", "right_shank", "head", etc.
    pub mounting_frame: Option<[[f32; 3]; 3]>,  // rotation matrix: sensor → body segment frame
    pub file_path: Option<String>,
    pub samples: Option<Vec<IMUSample>>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sample_rate_hz: f32,
    pub sensor_model: IMUSensorModel,
}

// ─────────────────────────────────────────────────────────────────────────────
// CORE IMU SAMPLE & CALIBRATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUSample {
    pub sample_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    /// Linear acceleration in m/s² (sensor frame, includes gravity unless removed)
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub accel: [f32; 3],
    /// Angular rate in rad/s (sensor frame)
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub gyro: [f32; 3],
    /// Magnetic field in µT (optional)
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub mag: Option<[f32; 3]>,
    /// Barometric pressure in Pa (optional)
    pub pressure_pa: Option<f32>,
    /// Temperature in °C (optional)
    pub temperature_c: Option<f32>,
    /// If fused attitude is already available from hardware
    pub fused_quaternion: Option<Quaternion>,
    /// Raw integer counts (before scaling) — for full calibration pipelines
    pub raw_accel_counts: Option<[i32; 3]>,
    pub raw_gyro_counts: Option<[i32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, Copy)]
pub struct Quaternion {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub w: f32, pub x: f32, pub y: f32, pub z: f32,
}

impl Quaternion {
    pub fn identity() -> Self { Self { w: 1.0, x: 0.0, y: 0.0, z: 0.0 } }

    pub fn normalize(&self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if n < 1e-8 { return Self::identity(); }
        Self { w: self.w / n, x: self.x / n, y: self.y / n, z: self.z / n }
    }

    pub fn multiply(&self, other: &Self) -> Self {
        Self {
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
        }
    }

    pub fn to_euler_deg(&self) -> [f32; 3] {
        let q = self.normalize();
        let roll = (2.0 * (q.w * q.x + q.y * q.z)).atan2(1.0 - 2.0 * (q.x * q.x + q.y * q.y)).to_degrees();
        let sin_pitch = 2.0 * (q.w * q.y - q.z * q.x);
        let pitch = if sin_pitch.abs() >= 1.0 { sin_pitch.signum() * 90.0 } else { sin_pitch.asin().to_degrees() };
        let yaw = (2.0 * (q.w * q.z + q.x * q.y)).atan2(1.0 - 2.0 * (q.y * q.y + q.z * q.z)).to_degrees();
        [roll, pitch, yaw]
    }

    pub fn rotate_vector(&self, v: &[f32; 3]) -> [f32; 3] {
        // q * v * q_conjugate
        let qv = Self { w: 0.0, x: v[0], y: v[1], z: v[2] };
        let q_conj = Self { w: self.w, x: -self.x, y: -self.y, z: -self.z };
        let result = self.multiply(&qv).multiply(&q_conj);
        [result.x, result.y, result.z]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IMUCalibration {
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub accel_bias: [f32; 3],           // m/s²
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub gyro_bias: [f32; 3],            // rad/s
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub accel_scale: Option<[f32; 3]>,  // needs several poses; absent otherwise
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub gyro_scale: Option<[f32; 3]>,
    pub accel_misalignment: [[f32; 3]; 3],   // 3×3 misalignment matrix
    pub gyro_misalignment: [[f32; 3]; 3],
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub mag_hard_iron: Option<[f32; 3]>,
    pub mag_soft_iron: Option<[[f32; 3]; 3]>,
    pub calibration_temperature_c: Option<f32>,
    pub calibration_timestamp: String,
}

impl Default for IMUCalibration {
    fn default() -> Self {
        Self {
            accel_bias: [0.0; 3], gyro_bias: [0.0; 3],
            accel_scale: None, gyro_scale: None,
            accel_misalignment: [[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],
            gyro_misalignment: [[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],
            mag_hard_iron: None, mag_soft_iron: None,
            calibration_temperature_c: None, calibration_timestamp: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RotationSequence {
    pub axis: char,                    // 'x', 'y', or 'z'
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub end_time_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub expected_angle_deg: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// AHRS & TRAJECTORY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AHRSAlgorithm {
    #[default] Madgwick, Mahony, EKF, UKF, ComplementaryFilter, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IntegrationMethod { #[default] Trapezoidal, RK4, Verlet }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlatformState {
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub position: [f64; 3],            // m (ENU or NED frame)
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub velocity: [f32; 3],            // m/s
    pub orientation: Quaternion,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    pub frame: CoordinateFrame,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CoordinateFrame { #[default] ENU, NED, ECEF, BodyFixed }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AHRSOutput {
    pub output_id: u64,
    pub algorithm: AHRSAlgorithm,
    pub sample_count: u32,
    pub attitudes: Vec<AttitudeEstimate>,
    pub final_attitude: Quaternion,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub rms_gyro_bias: Option<[f32; 3]>,
    pub converged: Option<bool>,
    pub convergence_time_sec: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AttitudeEstimate {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    pub quaternion: Quaternion,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub euler_deg: [f32; 3],           // [roll, pitch, yaw]
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub uncertainty_deg: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrajectoryEstimate {
    pub trajectory_id: u64,
    pub method: IntegrationMethod,
    pub waypoints: Vec<TrajectoryWaypoint>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_distance_m: f32,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub final_position: [f64; 3],
    pub position_drift_m: Option<f32>,      // if ground truth known
    pub used_zupt: bool,
    pub zupt_events: Vec<ZuptEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrajectoryWaypoint {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub position: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub velocity: [f32; 3],
    pub orientation: Quaternion,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub accel_body: [f32; 3],
    pub is_stationary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ZuptEvent {
    pub event_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_sec: f64, pub end_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub velocity_correction: [f32; 3],
}

// ─────────────────────────────────────────────────────────────────────────────
// MOTION CLASSIFICATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MotionClassifier { #[default] ThresholdBased, SVM, RandomForest, CNN_1D, LSTM, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotionClassificationResult {
    pub result_id: u64,
    pub classifier: MotionClassifier,
    pub windows: Vec<MotionWindow>,
    pub dominant_motion: MotionClass,
    pub activity_summary: HashMap<String, f32>,   // activity → fraction of time
    pub cadence_hz: Option<f32>,
    pub step_count: Option<u32>,
    pub stride_length_m: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotionWindow {
    pub window_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub start_sec: f64, pub end_sec: f64,
    pub motion_class: MotionClass,
    pub features: MotionFeatures,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MotionClass {
    #[default] Unknown, Stationary, Standing, Walking, Running, Jogging,
    Cycling, Driving, Elevator, Stairs_Up, Stairs_Down, Jumping, Falling,
    Swimming, Manipulating, Vibrating, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotionFeatures {
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub accel_mean: [f32; 3], pub accel_std: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub gyro_mean: [f32; 3], pub gyro_std: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub accel_magnitude_mean: f32, pub accel_magnitude_std: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub jerk_magnitude_mean: f32,
    pub dominant_freq_hz: Option<f32>,
    pub spectral_entropy: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub zero_crossing_rate: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub signal_magnitude_area: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// EVENT DETECTION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EventType {
    #[default] Step, Jump, Fall, Impact, ShockEvent, Rotation90, Rotation180,
    SlippageStart, SlippageEnd, MotionStart, MotionStop, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUEvent {
    pub event_id: u64,
    pub event_type: EventType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    pub duration_sec: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub magnitude: f32,                // peak acceleration or rotation magnitude
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub axis: Option<[f32; 3]>,        // principal axis of event
    pub impact_force_estimate_n: Option<f32>,
    pub height_estimate_m: Option<f32>,  // for jumps/falls
    /// 2026-12-02: the rule and cut-offs that detected this event
    #[serde(default)]
    pub detection_basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShockEvent {
    pub shock_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_g: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_ms: f32,
    pub srs_g: Vec<(f32, f32)>,        // shock response spectrum: (freq_hz, g)
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub axis: [f32; 3],
    pub half_sine_equivalent_ms: Option<f32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// VIBRATION (from accelerometer, not haptic piezo)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VibrationAxis { #[default] X, Y, Z, Total, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SpectrumMethod { #[default] FFT, Welch, STFT, PSD_Welch }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUVibrationSpectrum {
    pub spectrum_id: u64,
    pub axis: VibrationAxis,
    pub method: SpectrumMethod,
    pub freq_bins_hz: Vec<f32>,
    pub psd_g2_per_hz: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_freq_hz: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_psd_g2_per_hz: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub rms_g: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub grms: f32,                     // overall G RMS
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub bandwidth_hz: f32,
    pub dominant_harmonics: Vec<f32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// MULTI-IMU & JOINT ANGLES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MultiIMUFusion { #[default] Relative_AHRS, Pose_Graph, Rigid_Body_EKF, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArticulatedBodyModel {
    pub segments: Vec<BodySegment>,
    pub joints: Vec<BodyJoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BodySegment {
    pub segment_id: String,
    pub name: String,
    pub imu_stream_id: Option<String>,
    pub length_m: Option<f32>,
    pub mass_kg: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BodyJoint {
    pub joint_id: String,
    pub name: String,
    pub proximal_segment: String,
    pub distal_segment: String,
    pub joint_type: JointType,
    pub dof: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum JointType { #[default] Hinge, Ball_Socket, Saddle, Pivot, Fixed, Prismatic, Condyloid }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JointAngleEstimate {
    pub estimate_id: u64,
    pub joint_id: String,
    pub joint_type: JointType,
    pub angles_deg: Vec<JointAngleSample>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_angle_deg: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub range_of_motion_deg: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_angular_velocity_deg_per_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JointAngleSample {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub timestamp_sec: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub angle_deg: f32,                // for hinge joints
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub angles_3d_deg: Option<[f32; 3]>, // for ball-socket
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub angular_velocity_deg_per_sec: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUAnalysisResult {
    /// several sensors: one analysis per stream (the fields of this result then describe none of them alone)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stream_analyses: Vec<IMUAnalysisResult>,
    /// 2026-12-16: the body segments the sensors are worn on, where a body model was stated
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub body_segments: Vec<BodySegment>,
    pub analysis_id: u64,
    pub source_description: String,
    pub sensor_model: IMUSensorModel,

    // RAW / CALIBRATED
    pub sample_count: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sample_rate_hz: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub duration_sec: f32,
    pub calibration: Option<IMUCalibration>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub accel_range_g: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub gyro_range_dps: f32,

    // STATISTICS
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub accel_mean: [f32; 3], pub accel_std: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub gyro_mean: [f32; 3], pub gyro_std: [f32; 3],
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub mag_mean: Option<[f32; 3]>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_accel_g: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub peak_gyro_dps: f32,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub estimated_gravity: [f32; 3],

    // AHRS
    pub ahrs_output: Option<AHRSOutput>,

    // TRAJECTORY
    pub trajectory: Option<TrajectoryEstimate>,
    pub dead_reckoning_error_m: Option<f32>,

    // MOTION CLASSIFICATION
    pub motion_classification: Option<MotionClassificationResult>,

    // EVENTS
    pub imu_events: Vec<IMUEvent>,
    pub shock_events: Vec<ShockEvent>,
    pub step_count: Option<u32>,
    pub stride_length_m: Option<f32>,

    // VIBRATION
    pub vibration_spectra: Vec<IMUVibrationSpectrum>,
    pub dominant_vibration_freq_hz: Option<f32>,
    pub overall_grms: Option<f32>,

    // MULTI-IMU
    pub joint_angle_estimates: Vec<JointAngleEstimate>,

    // METADATA
    pub processing_notes: Vec<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IMUNodeType {
    /// One supplied analysis item with no typed node of its own (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] IMUScene,                // root
    RawSampleWindow,                    // time window of raw IMU samples
    AttitudeEstimateNode,               // AHRS attitude at a time
    TrajectorySegmentNode,              // segment of dead-reckoned path
    TrajectoryWaypointNode,             // single waypoint in trajectory
    MotionWindowNode,                   // classified motion window
    IMUEventNode,                       // detected event (step, fall, etc.)
    ShockEventNode,                     // shock / impact event
    VibrationSpectrumNode,              // FFT spectrum from accelerometer
    ZuptEventNode,                      // zero-velocity update
    JointAngleNode,                     // estimated joint angle over time
    CalibrationNode,                    // IMU calibration result
    SensorNode,                         // physical IMU sensor description
    BodySegmentNode,                    // body segment in multi-IMU setup
    PlatformStateNode,                  // 6-DOF platform state
    AccelerationEventNode,              // significant acceleration event
    RotationEventNode,                  // significant rotation event
    MagneticFieldNode,                  // magnetometer observation
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUGraphNode {
    pub node_id: u64,
    pub node_type: IMUNodeType,
    pub content: String,

    // IMU-SPECIFIC
    pub timestamp_sec: Option<f64>,
    pub duration_sec: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub accel: Option<[f32; 3]>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub gyro: Option<[f32; 3]>,
    pub quaternion: Option<Quaternion>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub euler_deg: Option<[f32; 3]>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub position: Option<[f64; 3]>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub velocity: Option<[f32; 3]>,
    pub magnitude: Option<f32>,
    pub dominant_freq_hz: Option<f32>,
    pub motion_class: Option<String>,
    pub event_type: Option<String>,
    pub peak_g: Option<f32>,
    pub angle_deg: Option<f32>,
    pub body_segment: Option<String>,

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
pub enum IMUEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── IMU-SPECIFIC ──
    AcceleratesAlong,               // platform accelerates along this vector
    RotatesAbout,                   // platform rotates about this axis
    ExperiencesForce,               // segment experiences inertial force
    EstimatesAttitude,              // AHRS output provides attitude estimate
    DeadReckoningFrom,              // trajectory segment continues from waypoint
    ZUPTCorrectedBy,                // trajectory corrected by ZUPT event
    ClassifiedAsMotion,             // window classified as motion type
    TriggersByImpact,               // shock event triggers consequence
    JointLinksSegments,             // joint angle links two body segments
    SensorMeasures,                 // sensor measures this platform quantity
    CalibrationAppliedTo,           // calibration applied to sensor output
    CorrelatesWithStep,             // vibration correlates with step event
    FollowsTrajectory,              // platform follows trajectory

    // ── CROSS-MODAL ──
    /// Trajectory placed in 3D scene (109)
    TrajectoryIn3DScene,
    /// Dead reckoning on geo map (117)
    PlottedOnGeoMap,
    /// Joint angle feeds kinematic model (121)
    FeedsKinematicModel,
    /// State feedback to control system (122)
    FeedsControlSystem,
    /// IMU fused with radar for platform tracking (124)
    FusedWithRadar,
    /// IMU fused with sonar for AUV navigation (125)
    FusedWithSonar,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: IMUEdgeType,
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
pub struct IMUGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<IMUGraphNode>,
    pub edges: Vec<IMUGraphEdge>,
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
pub enum IMUGraphQuery {
    NodeDetail { node_id: u64 },
    AttitudeHistory,
    TrajectoryWaypoints,
    MotionWindows { motion_class: Option<String> },
    IMUEvents { event_type: Option<String> },
    ShockEvents,
    VibrationSpectra,
    JointAngles,
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IMUSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IMUExportFormat {
    CSV, HDF5, JSON, ROS_Bag, NPZ, TUM_TXT, EuRoC_CSV, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IMUDisplayMode {
    RawTimeSeries, AttitudePlot, TrajectoryMap, MotionActivity,
    EventTimeline, VibrationWaterfall, JointAnglePlot, ShockSpectrum,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IMUOperation {
    RerunAHRS { algorithm: AHRSAlgorithm },
    RecomputeTrajectory,
    ReclassifyMotion,
    CrossLinkToGeo { geo_graph_id: u64 },
    CrossLinkToKinematics { kine_graph_id: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IMUModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<serde_json::Value>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<IMUGraph>,
    pub analysis: Option<IMUAnalysisResult>,
    pub ahrs_output: Option<AHRSOutput>,
    pub trajectory: Option<TrajectoryEstimate>,
    pub motion_classification: Option<MotionClassificationResult>,
    pub imu_events: Option<Vec<IMUEvent>>,
    pub vibration_spectrum: Option<IMUVibrationSpectrum>,
    pub joint_angle_estimate: Option<JointAngleEstimate>,
    pub calibration: Option<IMUCalibration>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"imu:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"IMU sensor analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output().map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("imu", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/imu_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &IMUGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/imu_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/imu_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/imu_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<IMUGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/imu_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/imu_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    /// Madgwick AHRS filter — quaternion gradient descent update
    fn madgwick_ahrs(
        &self,
        samples: &[IMUSample],
        sample_rate_hz: f32,
        beta: f32,
        initial_q: Quaternion,
    ) -> AHRSOutput {
        let dt = 1.0 / sample_rate_hz;
        let mut q = initial_q.normalize();
        let mut attitudes = Vec::with_capacity(samples.len());
        let mut gyro_bias_sum = [0.0f32; 3];
        let mut converged = false;
        let mut convergence_time = None;
        let mut prev_euler = q.to_euler_deg();
        let mut stable_count = 0u32;

        for (i, sample) in samples.iter().enumerate() {
            let [ax, ay, az] = sample.accel;
            let [gx, gy, gz] = sample.gyro;

            // Normalize accelerometer
            let a_norm = (ax*ax + ay*ay + az*az).sqrt();
            if a_norm < 1e-6 { continue; }
            let (ax, ay, az) = (ax/a_norm, ay/a_norm, az/a_norm);

            // Gradient descent correction (accelerometer)
            let f1 = 2.0 * (q.x * q.z - q.w * q.y) - ax;
            let f2 = 2.0 * (q.w * q.x + q.y * q.z) - ay;
            let f3 = 2.0 * (0.5 - q.x*q.x - q.y*q.y) - az;

            let grad_w = 2.0 * (-q.y * f1 + q.x * f2);
            let grad_x = 2.0 * (q.z * f1 + q.w * f2 - 2.0*q.x * f3);
            let grad_y = 2.0 * (-q.w * f1 + q.z * f2 - 2.0*q.y * f3);
            let grad_z = 2.0 * (q.x * f1 + q.y * f2);

            let grad_norm = (grad_w*grad_w + grad_x*grad_x + grad_y*grad_y + grad_z*grad_z).sqrt().max(1e-8);

            // Integrate gyro
            let qd_w = 0.5 * (-q.x*gx - q.y*gy - q.z*gz);
            let qd_x = 0.5 * (q.w*gx + q.y*gz - q.z*gy);
            let qd_y = 0.5 * (q.w*gy - q.x*gz + q.z*gx);
            let qd_z = 0.5 * (q.w*gz + q.x*gy - q.y*gx);

            q.w += (qd_w - beta * grad_w / grad_norm) * dt;
            q.x += (qd_x - beta * grad_x / grad_norm) * dt;
            q.y += (qd_y - beta * grad_y / grad_norm) * dt;
            q.z += (qd_z - beta * grad_z / grad_norm) * dt;
            q = q.normalize();

            gyro_bias_sum[0] += gx;
            gyro_bias_sum[1] += gy;
            gyro_bias_sum[2] += gz;

            let euler = q.to_euler_deg();

            // Check convergence: attitude stable for 0.5s
            if !converged {
                let drift = (euler[0]-prev_euler[0]).abs() + (euler[1]-prev_euler[1]).abs() + (euler[2]-prev_euler[2]).abs();
                if drift < 0.1 { stable_count += 1; } else { stable_count = 0; }
                if stable_count > (0.5 * sample_rate_hz) as u32 {
                    converged = true;
                    convergence_time = Some(i as f32 / sample_rate_hz);
                }
            }
            prev_euler = euler;

            attitudes.push(AttitudeEstimate {
                timestamp_sec: sample.timestamp_sec,
                quaternion: q,
                euler_deg: euler,
                uncertainty_deg: None,
            });
        }

        let n = samples.len().max(1) as f32;
        let rms_bias = [gyro_bias_sum[0]/n, gyro_bias_sum[1]/n, gyro_bias_sum[2]/n];
        let final_attitude = attitudes.last().map(|a| a.quaternion).unwrap_or(initial_q);

        AHRSOutput {
            output_id: self.generate_id(),
            algorithm: AHRSAlgorithm::Madgwick,
            sample_count: samples.len() as u32,
            attitudes,
            final_attitude,
            rms_gyro_bias: Some(rms_bias),
            converged: Some(converged),
            convergence_time_sec: convergence_time,
        }
    }

    /// Dead reckoning trajectory integration
    fn integrate_trajectory(
        &self,
        samples: &[IMUSample],
        sample_rate_hz: f32,
        initial: &PlatformState,
        ahrs: Option<&AHRSOutput>,
        use_zupt: bool,
    ) -> TrajectoryEstimate {
        let dt = 1.0 / sample_rate_hz as f64;
        let mut pos = initial.position;
        let mut vel = initial.velocity;
        let mut q = initial.orientation;
        let mut total_dist = 0.0f32;
        let mut waypoints = Vec::with_capacity(samples.len().min(5000));
        let mut zupt_events = Vec::new();
        let mut prev_pos = pos;

        for (i, sample) in samples.iter().enumerate() {
            // Use AHRS attitude if available, else integrate gyro
            if let Some(ahrs_out) = ahrs {
                if let Some(att) = ahrs_out.attitudes.get(i) {
                    q = att.quaternion;
                }
            } else {
                let gx = sample.gyro[0];
                let gy = sample.gyro[1];
                let gz = sample.gyro[2];
                let dq = Quaternion {
                    w: 1.0, x: 0.5 * gx * dt as f32, y: 0.5 * gy * dt as f32, z: 0.5 * gz * dt as f32,
                };
                q = q.multiply(&dq).normalize();
            }

            // Rotate accel to world frame and remove gravity
            let a_world = q.rotate_vector(&sample.accel);
            let gravity = 9.81f32;
            let a_linear = [a_world[0], a_world[1], a_world[2] - gravity];

            // ZUPT: if acceleration magnitude ≈ gravity and angular rate ≈ 0
            let accel_mag = (sample.accel[0].powi(2) + sample.accel[1].powi(2) + sample.accel[2].powi(2)).sqrt();
            let gyro_mag = (sample.gyro[0].powi(2) + sample.gyro[1].powi(2) + sample.gyro[2].powi(2)).sqrt();
            let is_stationary = use_zupt && (accel_mag - gravity).abs() < 0.3 && gyro_mag < 0.05;

            if is_stationary {
                let correction = vel.map(|v| -v * 0.8); // partial velocity correction
                if correction.iter().any(|&c| c.abs() > 0.01) {
                    zupt_events.push(ZuptEvent {
                        event_id: self.generate_id(),
                        start_sec: sample.timestamp_sec,
                        end_sec: sample.timestamp_sec + dt,
                        velocity_correction: correction,
                    });
                    vel = [0.0; 3];
                }
            } else {
                // Trapezoidal integration
                vel[0] += a_linear[0] * dt as f32;
                vel[1] += a_linear[1] * dt as f32;
                vel[2] += a_linear[2] * dt as f32;
            }

            pos[0] += vel[0] as f64 * dt;
            pos[1] += vel[1] as f64 * dt;
            pos[2] += vel[2] as f64 * dt;

            let step = ((pos[0]-prev_pos[0]).powi(2) + (pos[1]-prev_pos[1]).powi(2) + (pos[2]-prev_pos[2]).powi(2)).sqrt() as f32;
            total_dist += step;
            prev_pos = pos;

            // Store every 10th waypoint to keep size manageable
            if i % 10 == 0 {
                waypoints.push(TrajectoryWaypoint {
                    timestamp_sec: sample.timestamp_sec,
                    position: pos, velocity: vel, orientation: q,
                    accel_body: sample.accel, is_stationary,
                });
            }
        }

        TrajectoryEstimate {
            trajectory_id: self.generate_id(),
            method: IntegrationMethod::Trapezoidal,
            waypoints, total_distance_m: total_dist,
            final_position: pos, position_drift_m: None,
            used_zupt: use_zupt, zupt_events,
        }
    }

    /// Steps from the accelerometer magnitude, calibrated on the recording itself (`step_peaks`). Count is None when the recording is too short or has no rate to measure with; Some(0) when it shows no periodic motion.
    fn count_steps(&self, samples: &[IMUSample], sample_rate_hz: f32) -> (Option<u32>, Option<f32>) {
        let mag: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2) + s.accel[1].powi(2) + s.accel[2].powi(2)).sqrt()).collect();
        let stride_length: Option<f32> = None; // not measurable from one IMU without a stated calibration
        (step_peaks(&mag, sample_rate_hz).map(|p| p.len() as u32), stride_length)
    }

    /// Detect shock events (SRS computation — simplified)
    fn detect_shock_events(&self, samples: &[IMUSample], sample_rate_hz: f32, threshold_g: f32) -> Vec<ShockEvent> {
        let gravity = 9.81f32;
        let mut shocks = Vec::new();
        let mut in_shock = false;
        let mut shock_start = 0usize;
        let mut shock_peak = 0.0f32;
        let mut shock_axis = [0.0f32; 3];

        for (i, s) in samples.iter().enumerate() {
            let mag = (s.accel[0].powi(2) + s.accel[1].powi(2) + s.accel[2].powi(2)).sqrt() / gravity;
            if mag > threshold_g && !in_shock {
                in_shock = true; shock_start = i; shock_peak = mag;
                shock_axis = [s.accel[0], s.accel[1], s.accel[2]];
            } else if in_shock {
                if mag > shock_peak {
                    shock_peak = mag;
                    shock_axis = [s.accel[0], s.accel[1], s.accel[2]];
                }
                if mag < threshold_g * 0.5 {
                    in_shock = false;
                    let duration_ms = (i - shock_start) as f32 / sample_rate_hz * 1000.0;
                    if shock_peak > threshold_g {
                        // Simplified SRS at octave frequencies
                        let srs: Vec<(f32, f32)> = [1.0, 2.0, 4.0, 8.0, 16.0, 31.5, 63.0, 125.0, 250.0]
                            .iter().map(|&f| {
                                let q = 10.0f32;
                                let fn_ = f;
                                let amplification = q * shock_peak * (1.0 - (-std::f32::consts::PI * fn_ * duration_ms / (1000.0 * q)).exp());
                                (f, amplification.min(shock_peak * q))
                            }).collect();
                        let norm = (shock_axis[0].powi(2) + shock_axis[1].powi(2) + shock_axis[2].powi(2)).sqrt().max(1e-6);
                        shocks.push(ShockEvent {
                            shock_id: self.generate_id(),
                            timestamp_sec: samples[shock_start].timestamp_sec,
                            peak_g: shock_peak,
                            duration_ms,
                            srs_g: srs,
                            axis: [shock_axis[0]/norm, shock_axis[1]/norm, shock_axis[2]/norm],
                            half_sine_equivalent_ms: Some(duration_ms),
                        });
                    }
                }
            }
        }
        shocks
    }

    /// Compute PSD from accelerometer using Welch's method
    fn compute_vibration_psd(&self, accel: &[[f32; 3]], sample_rate_hz: f32, axis: &VibrationAxis) -> IMUVibrationSpectrum {
        let signal: Vec<f32> = accel.iter().map(|a| match axis {
            VibrationAxis::X => a[0], VibrationAxis::Y => a[1], VibrationAxis::Z => a[2],
            _ => (a[0].powi(2) + a[1].powi(2) + a[2].powi(2)).sqrt(),
        }).collect();

        // Welch: divide into 50%-overlapping segments, FFT each, average
        let segment_len = (sample_rate_hz as usize).min(signal.len()); // 1-second segments
        let n_segs = if signal.len() >= segment_len { (2 * signal.len() / segment_len) - 1 } else { 1 };
        let half = segment_len / 2;
        let freq_resolution = sample_rate_hz / segment_len as f32;
        let mut psd_sum = vec![0.0f32; half];

        for seg_idx in 0..n_segs {
            let start = seg_idx * (segment_len / 2);
            if start + segment_len > signal.len() { break; }
            let seg = &signal[start..start + segment_len];
            // Welch's method: each segment's mean is removed (gravity is not vibration), then a periodic Hann window
            let mean = seg.iter().sum::<f32>() / segment_len as f32;
            let hann: Vec<f32> = (0..segment_len).map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / segment_len as f32).cos())).collect();
            let power: f32 = hann.iter().map(|w| w * w).sum();
            let windowed: Vec<f32> = seg.iter().zip(&hann).map(|(&v, &w)| (v - mean) * w).collect();
            // DFT
            for k in 0..half {
                let mut re = 0.0f32; let mut im = 0.0f32;
                for (n, &x) in windowed.iter().enumerate() {
                    let angle = 2.0 * std::f32::consts::PI * k as f32 * n as f32 / segment_len as f32;
                    re += x * angle.cos(); im -= x * angle.sin();
                }
                // one-sided density: every bin but 0 Hz carries the negative frequency too
                psd_sum[k] += (if k == 0 { 1.0 } else { 2.0 }) * (re * re + im * im) / (sample_rate_hz * power);
            }
        }

        let n_segs_f = n_segs.max(1) as f32;
        let psd: Vec<f32> = psd_sum.iter().map(|&v| v / n_segs_f).collect();
        let freq_bins: Vec<f32> = (0..half).map(|k| k as f32 * freq_resolution).collect();

        let (peak_idx, &peak_psd) = psd.iter().enumerate().max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or((0, &0.0));
        let peak_freq = freq_bins.get(peak_idx).copied().unwrap_or(0.0);
        let grms = psd.iter().sum::<f32>().sqrt() * freq_resolution.sqrt();
        let psd_g2_per_hz: Vec<f32> = psd.iter().map(|&p| p / 9.81f32.powi(2)).collect();
        let peak_psd_g2 = peak_psd / 9.81f32.powi(2);

        // Harmonics: local maxima significantly above neighbors
        let mut harmonics = Vec::new();
        for i in 1..(psd_g2_per_hz.len() - 1) {
            if psd_g2_per_hz[i] > psd_g2_per_hz[i-1] && psd_g2_per_hz[i] > psd_g2_per_hz[i+1] && psd_g2_per_hz[i] > peak_psd_g2 * 0.1 {
                harmonics.push(freq_bins[i]);
            }
        }
        harmonics.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        // 2026-12-01 (no caps): was `harmonics.truncate(5)` — every spectral peak above 10 % of the dominant is kept

        // -3dB bandwidth
        let threshold = peak_psd_g2 * 0.5;
        let low = psd_g2_per_hz.iter().position(|&p| p >= threshold).unwrap_or(0);
        let high = psd_g2_per_hz.iter().rposition(|&p| p >= threshold).unwrap_or(half - 1);
        let bandwidth = freq_bins.get(high).copied().unwrap_or(0.0) - freq_bins.get(low).copied().unwrap_or(0.0);

        IMUVibrationSpectrum {
            spectrum_id: self.generate_id(), axis: axis.clone(), method: SpectrumMethod::PSD_Welch,
            freq_bins_hz: freq_bins, psd_g2_per_hz,
            peak_freq_hz: peak_freq, peak_psd_g2_per_hz: peak_psd_g2,
            rms_g: grms / 9.81, grms: grms / 9.81, bandwidth_hz: bandwidth,
            dominant_harmonics: harmonics,
        }
    }

    /// Classify motion windows with LLM zero-shot
    /// E9 (2026-12-01): every window is classified (was the first 20). Batches are sized to the READING window (shared/window_batch.rs) and
    /// run in order, NON-recursively. Time-series shape: each batch after the first carries the PRECEDING window's features as read-only
    /// context (not classified), so a boundary does not lose its neighbour. Answers are KEYED by window index (was positional: a short reply
    /// shifted every later class onto the wrong window); a window the model did not answer stays `Unknown` (the enum's own not-classified
    /// value, as on a failed call), aligned to its own position.
    async fn classify_motion_llm(&self, features: &[MotionFeatures], window_duration_sec: f32) -> Vec<MotionClass> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let mut classes = self.classify_motion_llm_proposed(features, window_duration_sec).await;
        let mut start = 0usize;
        while start < classes.len() {
            let label = format!("{:?}", classes[start]);
            let mut end = start + 1;
            while end < classes.len() && format!("{:?}", classes[end]) == label { end += 1; }
            if !matches!(classes[start], MotionClass::Unknown) {
                let run = features.get(start..end.min(features.len())).unwrap_or(&[]);
                let evidence = serde_json::json!({ "consecutive_windows": end - start, "window_seconds": window_duration_sec, "first_window": run.first(), "last_window": run.last() }).to_string();
                let kept = crate::judge::vote_labels("imu:motion_class", vec![()], |_| Some((evidence.clone(), label.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
                if kept.is_empty() { for c in &mut classes[start..end] { *c = MotionClass::Unknown; } }
            }
            start = end;
        }
        classes
    }

    async fn classify_motion_llm_proposed(&self, features: &[MotionFeatures], window_duration_sec: f32) -> Vec<MotionClass> {
        if features.is_empty() { return vec![]; }
        let item = |f: &MotionFeatures| serde_json::json!({
            "accel_mag_mean": f.accel_magnitude_mean,
            "accel_mag_std": f.accel_magnitude_std,
            "gyro_mean_z": f.gyro_mean[2],
            "dominant_freq_hz": f.dominant_freq_hz,
            "jerk_mean": f.jerk_magnitude_mean,
            "zero_crossing_rate": f.zero_crossing_rate,
            "signal_magnitude_area": f.signal_magnitude_area,
        });
        let sized: Vec<serde_json::Value> = features.iter().map(|f| item(f)).collect();
        let mut out: Vec<MotionClass> = Vec::with_capacity(features.len());
        // 2026-12-05 (register step 0): the batch fits the READING window INCLUDING its answers (shared/window_batch.rs) — one answer per
        // window at MOTION_REPLY_ITEM_TOKENS — and the scaffold charged to it is the real prompt with one context window (it was a fixed
        // 400 + 1024 before, whatever the model's window)
        let scaffold = Self::motion_classification_prompt(window_duration_sec, sized.first().map(|v| Self::motion_context(v)).as_deref().unwrap_or(""), "");
        for r in window_batch::batches_with_reply(&sized, &scaffold, Self::MOTION_REPLY_ITEM_TOKENS, |v| v.to_string()) {
            let prev = if r.start > 0 { Some(item(&features[r.start - 1])) } else { None };
            out.extend(self.classify_motion_batch(&sized[r.clone()], prev, window_duration_sec).await);
        }
        out
    }

    /// One answer of the shape the motion prompt requests (`{"window": 0, "class": "Walking"}` — 10 tokens by the shared estimator), plus
    /// half as much again.
    const MOTION_REPLY_ITEM_TOKENS: usize = 16;

    /// The read-only context line a batch carries for its first window.
    fn motion_context(prev: &serde_json::Value) -> String {
        format!("\nPreceding window (context only — do NOT classify it): {prev}\n")
    }

    /// The classification prompt over a list of windows. `""` for the list gives the prompt with no windows — its scaffold.
    fn motion_classification_prompt(window_duration_sec: f32, context: &str, list_json: &str) -> String {
        format!(r#"
Classify each motion window from these IMU features:
accel_mag in m/s², gyro in rad/s, window duration {:.1}s.

Stationary: ~9.81 m/s² flat, low variance
Walking: periodic 10-12 m/s² 1-2Hz, step pattern
Running: higher magnitude >12 m/s², faster cadence >2Hz
Driving: low vibration 9.81+noise, smooth
Elevator: vertical acceleration only

{context}Windows: {list_json}

Return ONLY valid JSON array, one object per window, keyed by its "window" number:
[{{"window": 0, "class": "Walking"}}, ...]

Valid classes: Stationary, Standing, Walking, Running, Jogging, Cycling, Driving, Elevator, Stairs_Up, Stairs_Down, Jumping, Falling, Swimming, Manipulating, Vibrating, Unknown"#,
            window_duration_sec)
    }

    async fn classify_motion_batch(&self, items: &[serde_json::Value], prev: Option<serde_json::Value>, window_duration_sec: f32) -> Vec<MotionClass> {
        let list: Vec<serde_json::Value> = items.iter().enumerate().map(|(i, v)| {
            let mut v = v.clone();
            v["window"] = serde_json::json!(i);
            v
        }).collect();
        let context = match &prev {
            Some(p) => Self::motion_context(p),
            None => String::new(),
        };

        let prompt = Self::motion_classification_prompt(window_duration_sec, &context, &serde_json::to_string_pretty(&list).unwrap_or_default());

        // the reply budget is the batch's own (shared/window_batch.rs): one answer per window, plus the array
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(items.len(), Self::MOTION_REPLY_ITEM_TOKENS)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    // an answer for this batch: it parses and names something
                    Ok(rows) if !rows.is_empty() || items.len() == 1 => {
                        let mut aligned: Vec<MotionClass> = items.iter().map(|_| MotionClass::Unknown).collect();
                        for v in rows {
                            let (Some(w), Some(c)) = (v["window"].as_u64().map(|x| x as usize), v["class"].as_str()) else { continue };
                            if w >= aligned.len() { continue }
                            aligned[w] = match c {
                                "Stationary"   => MotionClass::Stationary,
                                "Standing"     => MotionClass::Standing,
                                "Walking"      => MotionClass::Walking,
                                "Running"      => MotionClass::Running,
                                "Jogging"      => MotionClass::Jogging,
                                "Cycling"      => MotionClass::Cycling,
                                "Driving"      => MotionClass::Driving,
                                "Elevator"     => MotionClass::Elevator,
                                "Stairs_Up"    => MotionClass::Stairs_Up,
                                "Stairs_Down"  => MotionClass::Stairs_Down,
                                "Jumping"      => MotionClass::Jumping,
                                "Falling"      => MotionClass::Falling,
                                "Manipulating" => MotionClass::Manipulating,
                                "Vibrating"    => MotionClass::Vibrating,
                                _              => MotionClass::Unknown,
                            };
                        }
                        aligned
                    }
                    // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                    // split and asked again, down to one window — never an empty answer for many windows. The second half keeps the first
                    // half's last window as its context, as every batch keeps the preceding one.
                    _ if items.len() > 1 => {
                        let mid = items.len() / 2;
                        let mut both = Box::pin(self.classify_motion_batch(&items[..mid], prev, window_duration_sec)).await;
                        both.extend(Box::pin(self.classify_motion_batch(&items[mid..], Some(items[mid - 1].clone()), window_duration_sec)).await);
                        both
                    }
                    _ => items.iter().map(|_| MotionClass::Unknown).collect(),
                }
            }
            Err(_) => items.iter().map(|_| MotionClass::Unknown).collect(),
        }
    }

    /// LLM zero-shot: infer semantic relationships between IMU graph nodes
    async fn infer_semantic_relationships(&self, nodes: &[IMUGraphNode]) -> Vec<(u64, u64, IMUEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[IMUGraphNode]) -> (Vec<(u64, u64, IMUEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("imu:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[IMUGraphNode]) -> (Vec<(u64, u64, IMUEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "motion_class": n.motion_class, "magnitude": n.magnitude,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these IMU graph nodes.

Nodes: {}

Available types: AcceleratesAlong, RotatesAbout, ExperiencesForce, EstimatesAttitude,
DeadReckoningFrom, ZUPTCorrectedBy, ClassifiedAsMotion, TriggersByImpact, JointLinksSegments,
FollowsTrajectory, Affects, CausedBy, Enables, TemporalPrecedes, DerivedFrom, PartOf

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
                let legacy: Vec<(u64, u64, IMUEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_imu_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }
}

fn map_imu_edge_str(s: &str) -> IMUEdgeType {
    match s {
        "AcceleratesAlong"      => IMUEdgeType::AcceleratesAlong,
        "RotatesAbout"          => IMUEdgeType::RotatesAbout,
        "ExperiencesForce"      => IMUEdgeType::ExperiencesForce,
        "EstimatesAttitude"     => IMUEdgeType::EstimatesAttitude,
        "DeadReckoningFrom"     => IMUEdgeType::DeadReckoningFrom,
        "ZUPTCorrectedBy"       => IMUEdgeType::ZUPTCorrectedBy,
        "ClassifiedAsMotion"    => IMUEdgeType::ClassifiedAsMotion,
        "TriggersByImpact"      => IMUEdgeType::TriggersByImpact,
        "JointLinksSegments"    => IMUEdgeType::JointLinksSegments,
        "FollowsTrajectory"     => IMUEdgeType::FollowsTrajectory,
        "SensorMeasures"        => IMUEdgeType::SensorMeasures,
        "CorrelatesWithStep"    => IMUEdgeType::CorrelatesWithStep,
        "TrajectoryIn3DScene"   => IMUEdgeType::TrajectoryIn3DScene,
        "PlottedOnGeoMap"       => IMUEdgeType::PlottedOnGeoMap,
        "FeedsKinematicModel"   => IMUEdgeType::FeedsKinematicModel,
        "FeedsControlSystem"    => IMUEdgeType::FeedsControlSystem,
        "FusedWithRadar"        => IMUEdgeType::FusedWithRadar,
        "FusedWithSonar"        => IMUEdgeType::FusedWithSonar,
        "Affects"               => IMUEdgeType::Affects,
        "CausedBy"              => IMUEdgeType::CausedBy,
        "Enables"               => IMUEdgeType::Enables,
        "TemporalPrecedes"      => IMUEdgeType::TemporalPrecedes,
        "TemporalFollows"       => IMUEdgeType::TemporalFollows,
        "DerivedFrom"           => IMUEdgeType::DerivedFrom,
        "PartOf"                => IMUEdgeType::PartOf,
        "SimilarTo"             => IMUEdgeType::SimilarTo,
        _                       => IMUEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-16: the text of a value, or None when it is the `Unknown` variant (not stated). An Unknown is never written into a node as if it were a value; the gap goes to the notes.
fn debug_unless_unknown<T: std::fmt::Debug>(v: &T) -> Option<String> { let s = format!("{:?}", v); if s == "Unknown" { None } else { Some(s) } }

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: IMUAnalysisResult, project_id: u64, judge_near_ties: bool) -> IMUModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, judge_near_ties, None).await;
    if let Some(e) = graph_enrich::after_creation("imu", out.success, out.graph_id, judge_near_ties) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<IMUModalityOutput, String> {
    let pending = graph_enrich::read_pending("imu", graph_id)?;
    if !judge {
        return Ok(IMUModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let IMUModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<IMUModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as an IMUModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("imu", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: IMUAnalysisResult, project_id: u64, judge_near_ties: bool, into_graph_id: Option<u64>) -> IMUModalityOutput {

    // every supplied item with no typed node is kept in the graph (2026-12-14: these stayed only in the analysis)
    // 2026-12-15: the mean magnetic field vector (the magnetometer observation) is a MagneticFieldNode, not a generic record
    supplied_records::typed(&[("body_segment", "BodySegmentNode"), ("mag_mean", "MagneticFieldNode")]);
    let mut supplied = supplied_records::records(&analysis, &["stride_length_m", "overall_grms", "ahrs_output", "stream_analyses", "accel_mean", "mag_mean", "peak_gyro_dps", "estimated_gravity", "dead_reckoning_error_m", "processing_notes"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    for seg in &analysis.body_segments { if let Ok(v) = serde_json::to_value(seg) { supplied.push(("body_segment".to_string(), v)); } }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<IMUGraphNode> = Vec::new();
    let mut edges: Vec<IMUGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(IMUGraphNode {
        node_id: root_id, node_type: IMUNodeType::IMUScene,
        content: format!("IMU{}: {}samples @{:.0}Hz {:.1}s peak={:.1}g steps={:?} dom_vib={:?}Hz",
            debug_unless_unknown(&analysis.sensor_model).map(|s| format!(" [{s}]")).unwrap_or_default(), analysis.sample_count, analysis.sample_rate_hz, analysis.duration_sec,
            analysis.peak_accel_g, analysis.step_count, analysis.dominant_vibration_freq_hz),
        magnitude: Some(analysis.peak_accel_g),
        materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut k = vec!["imu".to_string()]; if let Some(s) = debug_unless_unknown(&analysis.sensor_model) { k.push(s.to_lowercase()); } k },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;
    // the sensor model is a source statement; where the source states none the gap is recorded, nothing is written as a model
    if debug_unless_unknown(&analysis.sensor_model).is_none() { supplied.push(("processing_notes".to_string(), serde_json::json!("sensor model not stated by the source; no sensor model is written into the graph"))); }

    // ── SENSOR NODE ──
    let sensor_nid = node_id;
    nodes.push(IMUGraphNode {
        node_id: sensor_nid, node_type: IMUNodeType::SensorNode,
        content: format!("Sensor{}: accel±{:.0}g gyro±{:.0}dps @{:.0}Hz",
            debug_unless_unknown(&analysis.sensor_model).map(|s| format!(" {s}")).unwrap_or_default(), analysis.accel_range_g, analysis.gyro_range_dps, analysis.sample_rate_hz),
        materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Sensor", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        keywords: { let mut k = vec!["sensor".to_string()]; if let Some(s) = debug_unless_unknown(&analysis.sensor_model) { k.push(s.to_lowercase()); } k }, hotness_score: 0.0, ..Default::default()
    });
    edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: sensor_nid, edge_type: IMUEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
    edge_id += 1; node_id += 1;

    // ── CALIBRATION NODE ──
    if let Some(ref cal) = analysis.calibration {
        let cal_nid = node_id;
        nodes.push(IMUGraphNode {
            node_id: cal_nid, node_type: IMUNodeType::CalibrationNode,
            content: format!("Calibration: accel_bias=[{:.4},{:.4},{:.4}] gyro_bias=[{:.4},{:.4},{:.4}] T={:.1}°C",
                cal.accel_bias[0], cal.accel_bias[1], cal.accel_bias[2],
                cal.gyro_bias[0], cal.gyro_bias[1], cal.gyro_bias[2],
                cal.calibration_temperature_c.map_or("not stated".to_string(), |t| t.to_string())),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Calibration", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["calibration".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: sensor_nid, to_node: cal_nid, edge_type: IMUEdgeType::CalibrationAppliedTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── AHRS OUTPUT ──
    let mut ahrs_nid: Option<u64> = None;
    if let Some(ref ahrs) = analysis.ahrs_output {
        let anid = node_id;
        let final_euler = ahrs.final_attitude.to_euler_deg();
        nodes.push(IMUGraphNode {
            node_id: anid, node_type: IMUNodeType::AttitudeEstimateNode,
            content: format!("AHRS [{:?}]: {} attitudes roll={:.1}° pitch={:.1}° yaw={:.1}° converged={:?}",
                ahrs.algorithm, ahrs.attitudes.len(), final_euler[0], final_euler[1], final_euler[2], ahrs.converged),
            quaternion: Some(ahrs.final_attitude), euler_deg: Some(final_euler),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/AHRS", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["ahrs".into(), "attitude".into(), format!("{:?}", ahrs.algorithm).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: anid, edge_type: IMUEdgeType::EstimatesAttitude, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // AHRS → kinematics cross-modal
        edges.push(IMUGraphEdge { edge_id, from_node: anid, to_node: anid, edge_type: IMUEdgeType::FeedsKinematicModel, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("kinematics")); p }, ..Default::default() });
        edge_id += 1;

        // AHRS → control system cross-modal
        edges.push(IMUGraphEdge { edge_id, from_node: anid, to_node: anid, edge_type: IMUEdgeType::FeedsControlSystem, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("control_systems")); p }, ..Default::default() });
        edge_id += 1;

        ahrs_nid = Some(anid);
        node_id += 1;
    }

    // ── TRAJECTORY ──
    let mut traj_nid: Option<u64> = None;
    if let Some(ref traj) = analysis.trajectory {
        let tnid = node_id;
        nodes.push(IMUGraphNode {
            node_id: tnid, node_type: IMUNodeType::TrajectorySegmentNode,
            content: format!("Trajectory: {}wp dist={:.2}m drift={:?}m zupts={} zupt_used={}",
                traj.waypoints.len(), traj.total_distance_m, traj.position_drift_m, traj.zupt_events.len(), traj.used_zupt),
            position: Some(traj.final_position),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Trajectory", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["trajectory".into(), "dead-reckoning".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: tnid, edge_type: IMUEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Trajectory → geo map cross-modal
        edges.push(IMUGraphEdge { edge_id, from_node: tnid, to_node: tnid, edge_type: IMUEdgeType::PlottedOnGeoMap, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
        edge_id += 1;

        // Trajectory → 3D scene cross-modal
        edges.push(IMUGraphEdge { edge_id, from_node: tnid, to_node: tnid, edge_type: IMUEdgeType::TrajectoryIn3DScene, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p }, ..Default::default() });
        edge_id += 1;

        // Trajectory waypoints (sampled — first/last/middle 10)
        let wp_indices: Vec<usize> = if traj.waypoints.len() <= 10 {
            (0..traj.waypoints.len()).collect()
        } else {
            let step = traj.waypoints.len() / 9;
            (0..10).map(|i| (i * step).min(traj.waypoints.len() - 1)).collect()
        };

        let mut prev_wp_nid = tnid;
        for &wi in &wp_indices {
            let wp = &traj.waypoints[wi];
            let wp_nid = node_id;
            nodes.push(IMUGraphNode {
                node_id: wp_nid, node_type: IMUNodeType::TrajectoryWaypointNode,
                content: format!("WP@{:.1}s pos=[{:.2},{:.2},{:.2}]m vel={:.2}m/s stationary={}",
                    wp.timestamp_sec, wp.position[0], wp.position[1], wp.position[2],
                    (wp.velocity[0].powi(2)+wp.velocity[1].powi(2)+wp.velocity[2].powi(2)).sqrt(),
                    wp.is_stationary),
                timestamp_sec: Some(wp.timestamp_sec), position: Some(wp.position),
                velocity: Some(wp.velocity), quaternion: Some(wp.orientation),
                materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Trajectory/WP/{}", project_id, graph_id, wi)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: if wp.is_stationary { vec!["waypoint".into(), "zupt".into()] } else { vec!["waypoint".into()] },
                hotness_score: 0.0, ..Default::default()
            });
            edges.push(IMUGraphEdge { edge_id, from_node: prev_wp_nid, to_node: wp_nid, edge_type: IMUEdgeType::DeadReckoningFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; prev_wp_nid = wp_nid; node_id += 1;
        }

        // ZUPT events
        for zupt in &traj.zupt_events {
            let znid = node_id;
            nodes.push(IMUGraphNode {
                node_id: znid, node_type: IMUNodeType::ZuptEventNode,
                content: format!("ZUPT@{:.2}s vel_correction=[{:.3},{:.3},{:.3}]m/s",
                    zupt.start_sec, zupt.velocity_correction[0], zupt.velocity_correction[1], zupt.velocity_correction[2]),
                timestamp_sec: Some(zupt.start_sec),
                materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/ZUPT/{}", project_id, graph_id, zupt.event_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["zupt".into(), "stationary".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(IMUGraphEdge { edge_id, from_node: tnid, to_node: znid, edge_type: IMUEdgeType::ZUPTCorrectedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }

        traj_nid = Some(tnid);
        node_id += 1;
    }

    // ── MOTION CLASSIFICATION ──
    let mut motion_nid: Option<u64> = None;
    if let Some(ref mc) = analysis.motion_classification {
        let mnid = node_id;
        nodes.push(IMUGraphNode {
            node_id: mnid, node_type: IMUNodeType::MotionWindowNode,
            content: format!("MotionClass{}: {} windows cadence={:?}Hz steps={:?}",
                debug_unless_unknown(&mc.dominant_motion).map(|s| format!(" [{s}]")).unwrap_or_else(|| " (no window has a judged class)".to_string()), mc.windows.len(), mc.cadence_hz, mc.step_count),
            motion_class: debug_unless_unknown(&mc.dominant_motion),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Motion", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["motion".to_string()]; if let Some(s) = debug_unless_unknown(&mc.dominant_motion) { k.push(s.to_lowercase()); } k }, hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: mnid, edge_type: IMUEdgeType::ClassifiedAsMotion, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; motion_nid = Some(mnid); node_id += 1;
        // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): per classified WINDOW, MEASURED motion axes (sensor frame) — no thresholds, no judgement:
        //  RotatesAbout → a RotationEventNode carrying the window's MEAN angular-velocity vector (axis = its unit vector, rate = its norm); absent when the mean is exactly zero;
        //  AcceleratesAlong → an AccelerationEventNode for the axis of LARGEST accelerometer standard deviation (the dynamic axis; the mean is not used because it carries gravity);
        //  SensorMeasures sensor → the motion node (the sensor's samples are what was classified).
        edges.push(IMUGraphEdge { edge_id, from_node: sensor_nid, to_node: mnid, edge_type: IMUEdgeType::SensorMeasures, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        for w in &mc.windows {
            let g = w.features.gyro_mean; let rate = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
            if rate > 0.0 {
                let rid = node_id; node_id += 1;
                nodes.push(IMUGraphNode { node_id: rid, node_type: IMUNodeType::RotationEventNode, content: format!("window {} rotation axis [{:.3}, {:.3}, {:.3}] at {:.4} (gyro units)", w.window_id, g[0] / rate, g[1] / rate, g[2] / rate, rate),
                    timestamp_sec: Some(w.start_sec), duration_sec: Some((w.end_sec - w.start_sec) as f32), gyro: Some(g), magnitude: Some(rate), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, ..Default::default() });
                edges.push(IMUGraphEdge { edge_id, from_node: mnid, to_node: rid, edge_type: IMUEdgeType::RotatesAbout, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            }
            // H-imu (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): no hidden tie-break — EVERY axis whose std equals the largest gets its own node (an exact tie is two measured facts, not
            // one picked), and each node states the ratio second-largest / largest std so a near-tie is visible to review instead of being resolved by an index order.
            let sd = w.features.accel_std; let top = sd.iter().cloned().fold(f32::MIN, f32::max);
            let mut sorted = sd; sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal)); let ratio = if sorted[0] > 0.0 { sorted[1] / sorted[0] } else { 0.0 };
            // E10 §A 39 (2026-12-01): a NEAR-tie (second/largest std ratio >= 0.9 — the nomination) is judged "is this window's dominant
            // axis meaningful?" with the stds and the ratio; a NO keeps the axis node(s) but marks them provisional (Generated, not
            // Validated) with the verdict in the content — measured facts stay, the claim of a dominant axis is not made.
            let near_tie_verdict: Option<(bool, String)> = if judge_near_ties && top > 0.0 && ratio >= 0.9 {
                let q = format!(
                    "IMU window {}: accelerometer standard deviation per axis (x, y, z) = [{:.4}, {:.4}, {:.4}]; the second-largest / largest ratio is \
                     {:.4}. Is there a MEANINGFUL dominant axis of dynamic acceleration in this window (rather than motion spread across axes)?",
                    w.window_id, sd[0], sd[1], sd[2], ratio);
                let yes = judge::confirm(move |p: String| async move { executor.llm_zero_shot(&p, 20).await }, &q, true).await;
                let _ = judge::verdict_record("imu:dominant_axis", "second-largest / largest accelerometer standard deviation >= 0.9 (near tie)", &q, yes);   // 2026-12-16: the verdict was never recorded
                Some((yes, format!("near-tie judged: {} (strength {})", if yes { "a meaningful dominant axis" } else { "NO meaningful dominant axis" }, k_validation::configured_strength())))
            } else { None };
            // 2026-12-19 (master prompt 0.13 B): in the structural pass a near tie is not judged yet — its axis nodes say so and are provisional (Generated), never Validated; the
            // judged pass writes the verdict over them
            let near_tie_pending = !judge_near_ties && top > 0.0 && ratio >= 0.9;
            for ax in (0..3).filter(|&i| sd[i] == top && top > 0.0) {
                let aid = node_id; node_id += 1; let mut v = [0f32; 3]; v[ax] = 1.0;
                nodes.push(IMUGraphNode { node_id: aid, node_type: IMUNodeType::AccelerationEventNode, content: format!("window {} dynamic acceleration axis {} (std {:.4}; stds {:?}; second/largest std ratio {:.4}){}", w.window_id, ["x", "y", "z"][ax], sd[ax], sd, ratio,
                        near_tie_verdict.as_ref().map(|(_, t)| format!("; {t}")).unwrap_or_else(|| if near_tie_pending { format!("; {}", graph_enrich::PENDING_LABEL) } else { String::new() })),
                    timestamp_sec: Some(w.start_sec), duration_sec: Some((w.end_sec - w.start_sec) as f32), accel: Some(v), magnitude: Some(sd[ax]),
                    provisional: matches!(near_tie_verdict, Some((false, _))) || near_tie_pending,
                    provisional_status: if matches!(near_tie_verdict, Some((false, _))) || near_tie_pending { ProvisionalStatus::Generated } else { ProvisionalStatus::Validated },
                    version: 1, ..Default::default() });
                edges.push(IMUGraphEdge { edge_id, from_node: mnid, to_node: aid, edge_type: IMUEdgeType::AcceleratesAlong, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            }
        }
    }

    // ── IMU EVENTS ──
    let event_node_ids: Vec<(u64, u64)> = analysis.imu_events.iter().map(|ev| {
        let enid = node_id;
        nodes.push(IMUGraphNode {
            node_id: enid, node_type: IMUNodeType::IMUEventNode,
            content: format!("Event [{:?}]@{:.2}s mag={:.2}g dur={:?}s",
                ev.event_type, ev.timestamp_sec, ev.magnitude, ev.duration_sec),
            timestamp_sec: Some(ev.timestamp_sec), magnitude: Some(ev.magnitude),
            duration_sec: ev.duration_sec, event_type: Some(format!("{:?}", ev.event_type)),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Event/{}", project_id, graph_id, ev.event_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["event".into(), format!("{:?}", ev.event_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: enid, edge_type: IMUEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (ev.event_id, enid)
    }).collect();

    // ── EXPERIENCES FORCE (2026-12-17) ── F = m a. An event carries `impact_force_estimate_n` only when the caller STATED a body mass (DetectEvents `body_mass_kg`); the body of this graph (root) then experiences that force at that event.
    // No stated mass = no force = no edge: a mass is never assumed.
    for ev in &analysis.imu_events {
        let Some(force_n) = ev.impact_force_estimate_n.filter(|f| f.is_finite()) else { continue };
        let Some(&(_, enid)) = event_node_ids.iter().find(|(id, _)| *id == ev.event_id) else { continue };
        let mut properties = HashMap::new();
        properties.insert("force_n".to_string(), serde_json::json!(force_n));
        properties.insert("basis".to_string(), serde_json::json!("measured acceleration magnitude times the body mass the caller stated (F = m a)"));
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: enid, edge_type: IMUEdgeType::ExperiencesForce, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
        edge_id += 1;
    }

    // ── SHOCK EVENTS ──
    for shock in &analysis.shock_events {
        let snid = node_id;
        nodes.push(IMUGraphNode {
            node_id: snid, node_type: IMUNodeType::ShockEventNode,
            content: format!("Shock@{:.2}s: peak={:.1}g dur={:.1}ms axis=[{:.2},{:.2},{:.2}]",
                shock.timestamp_sec, shock.peak_g, shock.duration_ms, shock.axis[0], shock.axis[1], shock.axis[2]),
            timestamp_sec: Some(shock.timestamp_sec), magnitude: Some(shock.peak_g),
            peak_g: Some(shock.peak_g), duration_sec: Some(shock.duration_ms / 1000.0),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Shock/{}", project_id, graph_id, shock.shock_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["shock".into(), "impact".into()],
            hotness_score: 0.0, ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, detached, never slows
        // real graph construction.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let ev_project_id = project_id;
            let ev_graph_id = graph_id;
            let ev_node_id = snid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "imu",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "ShockEventNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: snid, edge_type: IMUEdgeType::TriggersByImpact, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── VIBRATION SPECTRA ──
    let vib_node_ids: Vec<(u64, u64)> = analysis.vibration_spectra.iter().map(|vs| {
        let vnid = node_id;
        nodes.push(IMUGraphNode {
            node_id: vnid, node_type: IMUNodeType::VibrationSpectrumNode,
            content: format!("Vibration [{:?}]: peak={:.1}Hz GRMS={:.3}g bw={:.1}Hz harmonics={}",
                vs.axis, vs.peak_freq_hz, vs.grms, vs.bandwidth_hz, vs.dominant_harmonics.len()),
            dominant_freq_hz: Some(vs.peak_freq_hz),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Vib/{}", project_id, graph_id, vs.spectrum_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["vibration".into(), format!("{:?}", vs.axis).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: vnid, edge_type: IMUEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Correlate vibration with step events
        for &(_, ev_nid) in event_node_ids.iter().filter(|(eid, _)| analysis.imu_events.iter().any(|e| e.event_id == *eid && matches!(e.event_type, EventType::Step))) {
            edges.push(IMUGraphEdge { edge_id, from_node: vnid, to_node: ev_nid, edge_type: IMUEdgeType::CorrelatesWithStep, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
        (vs.spectrum_id, vnid)
    }).collect();

    // ── JOINT ANGLE ESTIMATES ──
    for ja in &analysis.joint_angle_estimates {
        let janid = node_id;
        nodes.push(IMUGraphNode {
            node_id: janid, node_type: IMUNodeType::JointAngleNode,
            content: format!("JointAngle [{}|{:?}]: mean={:.1}° ROM={:.1}° peak_vel={:.1}°/s",
                ja.joint_id, ja.joint_type, ja.mean_angle_deg, ja.range_of_motion_deg, ja.peak_angular_velocity_deg_per_sec),
            angle_deg: Some(ja.mean_angle_deg),
            body_segment: Some(ja.joint_id.clone()),
            materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/Joint/{}", project_id, graph_id, ja.estimate_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["joint-angle".into(), ja.joint_id.to_lowercase(), format!("{:?}", ja.joint_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: janid, edge_type: IMUEdgeType::JointLinksSegments, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Joint angle → kinematics cross-modal
        edges.push(IMUGraphEdge {
            edge_id, from_node: janid, to_node: janid,
            edge_type: IMUEdgeType::FeedsKinematicModel, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("kinematics")); p.insert("joint_id".into(), serde_json::json!(&ja.joint_id)); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
    }

    // ── PLATFORM STATE NODE (final state summary) ──
    let ps_nid = node_id;
    let final_euler = analysis.ahrs_output.as_ref()
        .map(|a| a.final_attitude.to_euler_deg())
        .unwrap_or([0.0; 3]);
    let final_pos = analysis.trajectory.as_ref()
        .map(|t| t.final_position)
        .unwrap_or([0.0; 3]);
    nodes.push(IMUGraphNode {
        node_id: ps_nid, node_type: IMUNodeType::PlatformStateNode,
        content: format!("PlatformState: pos=[{:.2},{:.2},{:.2}]m roll={:.1}° pitch={:.1}° yaw={:.1}°",
            final_pos[0], final_pos[1], final_pos[2], final_euler[0], final_euler[1], final_euler[2]),
        position: Some(final_pos), euler_deg: Some(final_euler),
        quaternion: analysis.ahrs_output.as_ref().map(|a| a.final_attitude),
        materialized_path: Some(format!("/Modalities/IMU/Project_{}/Graph_{}/PlatformState", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
        keywords: vec!["platform-state".into(), "pose".into()], hotness_score: 0.0, ..Default::default()
    });
    edges.push(IMUGraphEdge { edge_id, from_node: root_id, to_node: ps_nid, edge_type: IMUEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
    edge_id += 1;
    if let Some(anid) = ahrs_nid {
        edges.push(IMUGraphEdge { edge_id, from_node: anid, to_node: ps_nid, edge_type: IMUEdgeType::EstimatesAttitude, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
    }
    if let Some(tnid) = traj_nid {
        edges.push(IMUGraphEdge { edge_id, from_node: tnid, to_node: ps_nid, edge_type: IMUEdgeType::FollowsTrajectory, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
    }
    // Platform state → control system cross-modal
    edges.push(IMUGraphEdge {
        edge_id, from_node: ps_nid, to_node: ps_nid,
        edge_type: IMUEdgeType::FeedsControlSystem, weight: 1.0,
        provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
        properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("control_systems")); p },
        ..Default::default()
    });
    edge_id += 1; node_id += 1;

    // ── HOOK 1: OnGraphCreated → save ──
    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&IMUGraph {
        graph_id, project_id, source_description: analysis.source_description.clone(),
        nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        zero_shot_relations: vec![], zero_shot_rejected: vec![],
        version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
    });
    if let Err(e) = created_save {
        eprintln!("IMU create_graph: initial save_graph failed for graph {}: {e}", graph_id);
        save_error.get_or_insert(format!("initial save_graph: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs) = if judge_near_ties { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(IMUGraphEdge {
                edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness update, retain only valid edges ──
    {
        let valid_ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
        edges.retain(|e| valid_ids.contains(&e.from_node) && valid_ids.contains(&e.to_node));
    }
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    if let Err(e) = supplied_records::draw(&mut nodes, &mut edges, Some(root_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = IMUGraph {
        graph_id, project_id, source_description: analysis.source_description,
        nodes, edges, root_node_id: root_id, state: if judge_near_ties { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if judge_near_ties { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
        version_notes: vec![VersionNote { version: 1, note: if judge_near_ties { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if judge_near_ties { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
    };
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("IMU create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("imu", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => IMUModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => IMUModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_imu_graph(&mut final_graph).await {
        eprintln!("imu persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }
    IMUModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error, ..Default::default() }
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

impl HasNodeIdKeywords for IMUGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for IMUGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

async fn persist_imu_graph(graph: &mut IMUGraph) -> Result<(), String> {
    drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("imu".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("IMU graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Imu", "created_at": now,
                "updated_at": now, "provenance": "imu-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["imu"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/imu_{}.json", new_id);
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
// JOINT ANGLE FROM A DUAL IMU PAIR (2026-12-11 — the EstimateJointAngle register row)
// ─────────────────────────────────────────────────────────────────────────────

/// Standard gravity — a DEFINITION (9.80665 m/s² exactly), the reference the accelerometer validity
/// band is measured against. The `IMUSample` contract documents `accel` in m/s², so a stream is used
/// as-is; a stream delivered in g would be converted by its own unit field (this sample type has none).
const STANDARD_GRAVITY_M_S2: f32 = 9.80665;
/// A sample's accelerometer fixes the gravity direction only while it looks like gravity: the
/// magnitude must sit within ±15 % of the reference. Outside (free fall ‖a‖≈0, impact, spin-up) the
/// filter coasts on the gyroscope for that sample. A stated rule, not a measured quantity.
const GRAVITY_BAND_FRACTION: f32 = 0.15;
/// The complementary filter's time constant when the input states no cut-off — the FILTER'S OWN
/// parameter, chosen here (alpha = τ/(τ+dt); 0.5 s at 100 Hz is the classic alpha ≈ 0.98), never a
/// measurement.
const COMPLEMENTARY_TAU_DEFAULT_SEC: f32 = 0.5;
/// The rule that finds each peak flexion instant in the joint-angle series.
const PEAK_RULE: &str = "an interior sample strictly above its predecessor and at or above its successor (a plateau counts at its first sample); the series endpoints are never peaks";
/// The sagittal convention the estimate uses when the input names no axis, stated so the number can be checked.
const SAGITTAL_CONVENTION: &str = "each segment's tilt is the signed angle between its longitudinal axis and the vertical (the complementary-filtered accelerometer direction) measured about the flexion axis in the sagittal plane its own accelerometer defines; the default mounting convention is sensor +X = segment longitudinal, +Y anterior, +Z mediolateral (overridable per segment through proximal_/distal_longitudinal_axis); the joint value is distal tilt − proximal tilt, × flexion_sign when the input states one, |·| otherwise; flexion_axis when supplied is one vector valid in BOTH sensor frames (a hinge's axis is the same physical axis in both), otherwise the default ℓ×+Y per sensor; tilts are principal values in (−180°, 180°] — a stream crossing the ±180° branch is reported as measured";
/// What was computed from what, in one line.
const JOINT_ANGLE_BASIS: &str = "orientation per segment: the up direction (a static accelerometer reads the support reaction, so accel/‖accel‖ is up) propagated from the integrated gyroscope (u ← normalise(u + dt·(u×ω)), ω in rad/s) and blended each sample with the accelerometer direction by a complementary filter, alpha = τ/(τ+dt); accelerometer corrections only within ±15 % of the 9.80665 m/s² reference; the joint angle is computed per paired sample from the two segments' sagittal tilts — every sample of both streams is processed and none is dropped";

fn v3_dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn v3_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn v3_norm(a: [f32; 3]) -> f32 { v3_dot(a, a).sqrt() }
fn v3_all_finite(a: &[f32; 3]) -> bool { a.iter().all(|v| v.is_finite()) }
/// Unit vector; None when any component is non-finite or the norm is zero / non-finite (a
/// zero-norm vector — free fall or a missing sample — has no direction, by rule).
fn v3_normalized(a: [f32; 3]) -> Option<[f32; 3]> {
    if !v3_all_finite(&a) { return None; }
    let n = v3_norm(a);
    if !n.is_finite() || n < 1e-12 { return None; }
    Some([a[0] / n, a[1] / n, a[2] / n])
}
/// Signed angle (rad) of the segment's longitudinal axis `long_axis` from the vertical `up`,
/// measured about `axis`: atan2(axis·(ℓ×u), ℓ·u). ℓ and u must already be unit; finite out.
fn signed_tilt_rad(long_axis: [f32; 3], axis: [f32; 3], up: [f32; 3]) -> f32 {
    v3_dot(axis, v3_cross(long_axis, up)).atan2(v3_dot(long_axis, up))
}
/// The sagittal default flexion axis in a sensor frame whose longitudinal axis is `long_axis`:
/// ℓ×+Y, which for the stated mounting (x longitudinal, y anterior, z mediolateral) is +z. When ℓ is
/// parallel to +Y the cross product degenerates and ℓ×+Z is used instead. None only for a non-unit input.
fn default_flexion_axis(long_axis: [f32; 3]) -> Option<[f32; 3]> {
    v3_normalized(v3_cross(long_axis, [0.0, 1.0, 0.0]))
        .or_else(|| v3_normalized(v3_cross(long_axis, [0.0, 0.0, 1.0])))
}
/// Complementary-filter blend weight for one step: τ/(τ+dt) — the weight carried by the
/// gyro-propagated state; the accelerometer correction enters with (1−alpha).
fn complementary_alpha(tau_sec: f32, dt_sec: f32) -> f32 { tau_sec / (tau_sec + dt_sec) }
/// A caller-supplied axis: Some(unit) when usable; None when absent or unusable (a zero or
/// non-finite norm is noted, never silently kept).
fn resolve_axis_optional(supplied: Option<[f32; 3]>, what: &str, notes: &mut Vec<String>) -> Option<[f32; 3]> {
    match supplied.map(v3_normalized) {
        None => None,
        Some(Some(u)) => Some(u),
        Some(None) => { notes.push(format!("{what} was supplied but has zero or non-finite norm — it was not used")); None }
    }
}
/// A caller-supplied positive scalar (a cut-off): None when absent or unusable (noted, never kept).
fn resolve_positive_optional(supplied: Option<f32>, what: &str, notes: &mut Vec<String>) -> Option<f32> {
    match supplied {
        Some(v) if v.is_finite() && v > 0.0 => Some(v),
        Some(bad) => { notes.push(format!("{what} was supplied as {bad} — not a positive finite value, so it was not used")); None }
        None => None,
    }
}
/// Each sample's reportable timestamp: the stream's own timestamps with a non-finite entry carried
/// forward (0.0 before any finite one); the count of carried entries is returned beside the series.
fn stream_timestamps(samples: &[IMUSample]) -> (Vec<f64>, usize) {
    let mut out = Vec::with_capacity(samples.len());
    let mut carried = 0usize;
    let mut last = 0.0f64;
    for s in samples {
        if s.timestamp_sec.is_finite() { last = s.timestamp_sec; } else { carried += 1; }
        out.push(last);
    }
    (out, carried)
}

/// One segment's sagittal tilt series from its own IMU stream. State: `u`, the UP direction in the
/// sensor frame (a static accelerometer reads the support reaction, so accel/‖accel‖ IS up).
///   propagate   u ← normalise(u + dt·(u×ω))                       (gyroscope, rad/s)
///   blend       u ← normalise(alpha·u_prop + (1−alpha)·a/‖a‖)     (accelerometer, in-band samples)
///   tilt        τ = atan2(axis·(ℓ×u), ℓ·u)                        (signed, about the flexion axis)
/// Rules: dt is the timestamps' own step where finite and > 0, else 1/sample_rate_hz; an
/// accelerometer out of the ±15 % gravity band (or non-finite, or zero-norm) contributes no
/// correction for that sample; a non-finite gyroscope holds the orientation for that sample; before
/// the first in-band accelerometer sample no tilt exists (no orientation is observable).
struct SegmentTilts {
    /// Signed tilt (rad) for every sample from the first accelerometer fix on;
    /// length = n_samples − first_fixed.unwrap_or(n_samples).
    tilt_rad: Vec<f32>,
    /// Input-sample index of the first tilt; None when the stream never fixed.
    first_fixed: Option<usize>,
    /// Samples whose accelerometer was out of band, zero-norm or non-finite (those coast on the gyro).
    n_accel_rejected: usize,
    /// Samples whose gyroscope was non-finite (orientation held: no propagation, no blend).
    n_gyro_rejected: usize,
}

fn segment_tilt_series(
    samples: &[IMUSample],
    sample_rate_hz: f32,
    tau_sec: f32,
    long_axis: [f32; 3],
    flexion_axis: [f32; 3],
) -> SegmentTilts {
    let mut out = SegmentTilts {
        tilt_rad: Vec::with_capacity(samples.len()),
        first_fixed: None,
        n_accel_rejected: 0,
        n_gyro_rejected: 0,
    };
    let mut up: Option<[f32; 3]> = None;
    let mut prev_ts: Option<f64> = None;
    for (sample_index, s) in samples.iter().enumerate() {
        // dt: the timestamps' own step where it is usable, else the nominal sample period
        let mut dt = 1.0 / sample_rate_hz;
        if let Some(prev) = prev_ts {
            let d = (s.timestamp_sec - prev) as f32;
            if d.is_finite() && d > 0.0 { dt = d; }
        }
        if s.timestamp_sec.is_finite() { prev_ts = Some(s.timestamp_sec); }
        // gyroscope: propagate the held up-direction (u ← u + dt·(u×ω))
        if v3_all_finite(&s.gyro) {
            if let Some(u) = up {
                let du = v3_cross(u, s.gyro);
                let propagated = [u[0] + dt * du[0], u[1] + dt * du[1], u[2] + dt * du[2]];
                if let Some(unit) = v3_normalized(propagated) { up = Some(unit); }
            }
        } else {
            out.n_gyro_rejected += 1;
        }
        // accelerometer: the low-passed gravity correction, only while the magnitude looks like gravity
        let accel_ok = v3_all_finite(&s.accel) && {
            let m = v3_norm(s.accel);
            m.is_finite() && (m - STANDARD_GRAVITY_M_S2).abs() <= GRAVITY_BAND_FRACTION * STANDARD_GRAVITY_M_S2
        };
        if accel_ok {
            if let Some(u_acc) = v3_normalized(s.accel) {
                up = match up {
                    Some(u) => {
                        let alpha = complementary_alpha(tau_sec, dt);
                        let blended = [
                            alpha * u[0] + (1.0 - alpha) * u_acc[0],
                            alpha * u[1] + (1.0 - alpha) * u_acc[1],
                            alpha * u[2] + (1.0 - alpha) * u_acc[2],
                        ];
                        Some(v3_normalized(blended).unwrap_or(u_acc))
                    }
                    None => Some(u_acc),
                };
                if out.first_fixed.is_none() { out.first_fixed = Some(sample_index); }
            }
        } else {
            out.n_accel_rejected += 1;
        }
        // the tilt exists from the first fix on; before it, nothing is observable and nothing is invented
        if let Some(u) = up {
            out.tilt_rad.push(signed_tilt_rad(long_axis, flexion_axis, u));
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: IMUModalityAction) -> Result<IMUModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: IMUModalityOutput) -> IMUModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = IMUAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.ahrs_output { a.ahrs_output = Some(v.clone()); any = true; }
    if let Some(v) = &out.trajectory { a.trajectory = Some(v.clone()); any = true; }
    if let Some(v) = &out.motion_classification { a.motion_classification = Some(v.clone()); any = true; }
    if let Some(v) = out.imu_events.as_ref().filter(|v| !v.is_empty()) { a.imu_events.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.vibration_spectrum { a.vibration_spectra.push(v.clone()); any = true; }
    if let Some(v) = &out.joint_angle_estimate { a.joint_angle_estimates.push(v.clone()); any = true; }
    if let Some(v) = &out.calibration { a.calibration = Some(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: IMUModalityAction) -> Result<IMUModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {

        IMUModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {

            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {

                Ok(outcome) => Ok(IMUModalityOutput {

                    success: true,

                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),

                    ..Default::default()

                }),

                Err(e) => Ok(IMUModalityOutput { success: false, error: Some(e), ..Default::default() }),

            }

        }

        IMUModalityAction::Measure { samples, items } => Ok(IMUModalityOutput { success: true, measured: Some(measure_imu(&samples, &items)), ..Default::default() }),
        IMUModalityAction::Analyze { data, run_fusion, classify_motion, detect_events, estimate_trajectory, compute_vibration } => {
            if let IMUDataSource::CSVFile { file_path, timestamp_col, accel_cols, gyro_cols, mag_cols, accel_unit, gyro_unit, .. } = &data {
                let samples = read_csv_samples(file_path, *timestamp_col, *accel_cols, *gyro_cols, *mag_cols, accel_unit, gyro_unit)?;
                let analysis = analyze_samples(&executor, file_path, &samples, run_fusion, classify_motion, detect_events, estimate_trajectory, compute_vibration)?;
                return Ok(IMUModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
            }
            // 2026-12-14: the other sources whose layout is stated — inline samples, benchmark sequences, several streams
            let read = |label: &str, samples: &[IMUSample]| analyze_samples(&executor, label, samples, run_fusion, classify_motion, detect_events, estimate_trajectory, compute_vibration);
            match &data {
                IMUDataSource::RawSamples { samples, sample_rate_hz } => {
                    let timed = stamped(samples, *sample_rate_hz)?;
                    return Ok(IMUModalityOutput { success: true, analysis: Some(read("inline samples", &timed)?), ..Default::default() });
                }
                IMUDataSource::BenchmarkDataset { root_path, dataset_format, sequence_name } => {
                    let samples = read_benchmark(root_path, sequence_name, dataset_format)?;
                    let mut analysis = read(&format!("{dataset_format:?} {sequence_name}"), &samples)?;
                    analysis.sensor_model = benchmark_sensor_model(dataset_format);
                    return Ok(IMUModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
                }
                IMUDataSource::MultiIMUFiles { streams } => {
                    if streams.is_empty() { return Err("MultiIMUFiles names no stream".to_string()); }
                    let mut all = Vec::new();
                    for st in streams {
                        let samples = match (&st.samples, &st.file_path) {
                            (Some(v), _) if !v.is_empty() => stamped(v, st.sample_rate_hz)?,
                            (_, Some(p)) => read_documented_csv(p)?,
                            _ => return Err(format!("stream {}: neither samples nor a file", st.stream_id)),
                        };
                        all.push(read(&format!("stream {} on {}", st.stream_id, st.body_segment), &samples)?);
                    }
                    let analysis = IMUAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("{} IMU streams", all.len()), sample_count: all.iter().map(|a| a.sample_count).sum(), stream_analyses: all, ..Default::default() };
                    return Ok(IMUModalityOutput { success: true, analysis: Some(analysis), ..Default::default() });
                }
                _ => {}
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let (source_description, ..) = match &data {
                IMUDataSource::CSVFile { file_path, .. } =>
                    (format!("CSV: {}", file_path), IMUSensorModel::Unknown, 100.0f32),
                IMUDataSource::HDF5File { file_path, sample_rate_hz, .. } =>
                    (format!("HDF5: {}", file_path), IMUSensorModel::Unknown, *sample_rate_hz),
                IMUDataSource::ROSBag { file_path, topic, .. } =>
                    (format!("ROSBag: {} topic={}", file_path, topic), IMUSensorModel::Unknown, 200.0),
                IMUDataSource::BinaryProtocol { file_path, format, sample_rate_hz, .. } =>
                    (format!("Binary {:?}: {}", format, file_path), format.clone().into(), *sample_rate_hz),
                IMUDataSource::BenchmarkDataset { root_path, dataset_format, sequence_name } =>
                    (format!("Benchmark {:?}: {}/{}", dataset_format, root_path, sequence_name), benchmark_sensor_model(dataset_format), f32::NAN),
                IMUDataSource::PhoneSensorLog { file_path, platform, sample_rate_hz } =>
                    (format!("Phone {:?}: {}", platform, file_path), IMUSensorModel::PhoneIMU_Generic, *sample_rate_hz),
                IMUDataSource::LiveStream { endpoint, sensor_model, sample_rate_hz, .. } =>
                    (format!("Live: {}", endpoint), sensor_model.clone(), *sample_rate_hz),
                IMUDataSource::RawSamples { samples, sample_rate_hz } =>
                    (format!("RawSamples: {} samples", samples.len()), IMUSensorModel::Unknown, *sample_rate_hz),
                IMUDataSource::MultiIMUFiles { streams } =>
                    (format!("MultiIMU: {} streams", streams.len()), IMUSensorModel::Unknown, streams.first().map(|s| s.sample_rate_hz).unwrap_or(100.0)),
            };
            return Ok(IMUModalityOutput { success: false, error: Some(format!("{} — received: {}", "IMU analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a IMU analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        IMUModalityAction::CreateGraph { analysis, project_id, judge } => {
            Ok(create_graph(&executor, analysis, project_id, judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        IMUModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        IMUModalityAction::UpdateGraph { graph_id, new_samples, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();

            // Group new samples into a single window node
            if !new_samples.is_empty() {
                let t_start = new_samples.first().map(|s| s.timestamp_sec).unwrap_or(0.0);
                let t_end = new_samples.last().map(|s| s.timestamp_sec).unwrap_or(0.0);
                let accel_mean: [f32; 3] = {
                    let n = new_samples.len() as f32;
                    let mut sum = [0.0f32; 3];
                    for s in &new_samples { sum[0] += s.accel[0]; sum[1] += s.accel[1]; sum[2] += s.accel[2]; }
                    [sum[0]/n, sum[1]/n, sum[2]/n]
                };
                let peak_g = new_samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt() / 9.81).fold(0.0f32, f32::max);

                graph.nodes.push(IMUGraphNode {
                    node_id: next_nid, node_type: IMUNodeType::RawSampleWindow,
                    content: format!("Window [{:.2}–{:.2}s]: {} samples accel_mean=[{:.2},{:.2},{:.2}] peak={:.2}g",
                        t_start, t_end, new_samples.len(), accel_mean[0], accel_mean[1], accel_mean[2], peak_g),
                    timestamp_sec: Some(t_start), duration_sec: Some((t_end - t_start) as f32),
                    accel: Some(accel_mean), magnitude: Some(peak_g),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["window".into(), "updated".into()], hotness_score: 0.0, ..Default::default()
                });
                graph.edges.push(IMUGraphEdge {
                    edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid,
                    edge_type: IMUEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                });
                next_eid += 1; next_nid += 1;
            }

            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("Updated: {} new samples → {} new nodes", new_samples.len(), graph.nodes.len() - initial),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(IMUModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        IMUModalityAction::RunAHRS { samples, sample_rate_hz, algorithm, initial_orientation, magnetic_declination_deg } => {
            let initial_q = initial_orientation.unwrap_or_else(Quaternion::identity);
            let beta = 0.1f32;  // Madgwick gain — tunable
            let ahrs = match algorithm {
                AHRSAlgorithm::Madgwick => executor.madgwick_ahrs(&samples, sample_rate_hz, beta, initial_q),
                // gyroscope noise 0.01 rad/s, accelerometer direction noise 0.05 (of g): stated defaults, not fitted to the sensor
                AHRSAlgorithm::EKF => kalman_ahrs(&samples, sample_rate_hz, false, 0.01, 0.05, initial_q, executor.generate_id()),
                AHRSAlgorithm::UKF => kalman_ahrs(&samples, sample_rate_hz, true, 0.01, 0.05, initial_q, executor.generate_id()),
                AHRSAlgorithm::Mahony => mahony(&samples, sample_rate_hz, 1.0, 0.0, initial_q, executor.generate_id()),
                AHRSAlgorithm::ComplementaryFilter => {
                    // Alpha blend gyro integration (high-pass) with accel tilt (low-pass)
                    let alpha = 0.98f32;
                    let dt = 1.0 / sample_rate_hz;
                    let mut q = initial_q.normalize();
                    let mut attitudes = Vec::with_capacity(samples.len());

                    for sample in &samples {
                        // Gyro integration (high-pass)
                        let gx = sample.gyro[0]; let gy = sample.gyro[1]; let gz = sample.gyro[2];
                        let dq = Quaternion { w: 1.0, x: 0.5*gx*dt, y: 0.5*gy*dt, z: 0.5*gz*dt };
                        let q_gyro = q.multiply(&dq).normalize();

                        // Accel tilt (low-pass): compute roll/pitch from gravity direction
                        let a = sample.accel;
                        let a_norm = (a[0].powi(2)+a[1].powi(2)+a[2].powi(2)).sqrt().max(1e-6);
                        let roll_accel = (a[1]/a_norm).atan2(a[2]/a_norm);
                        let pitch_accel = ((-a[0]/a_norm)).asin();
                        let q_accel = Quaternion {
                            w: (roll_accel/2.0).cos() * (pitch_accel/2.0).cos(),
                            x: (roll_accel/2.0).sin() * (pitch_accel/2.0).cos(),
                            y: (roll_accel/2.0).cos() * (pitch_accel/2.0).sin(),
                            z: -(roll_accel/2.0).sin() * (pitch_accel/2.0).sin(),
                        };

                        // Blend: SLERP approximation
                        q = Quaternion {
                            w: alpha * q_gyro.w + (1.0-alpha) * q_accel.w,
                            x: alpha * q_gyro.x + (1.0-alpha) * q_accel.x,
                            y: alpha * q_gyro.y + (1.0-alpha) * q_accel.y,
                            z: alpha * q_gyro.z + (1.0-alpha) * q_accel.z,
                        }.normalize();

                        attitudes.push(AttitudeEstimate {
                            timestamp_sec: sample.timestamp_sec,
                            quaternion: q, euler_deg: q.to_euler_deg(), uncertainty_deg: None,
                        });
                    }

                    let final_attitude = attitudes.last().map(|a| a.quaternion).unwrap_or(initial_q);
                    AHRSOutput {
                        output_id: executor.generate_id(), algorithm: AHRSAlgorithm::ComplementaryFilter,
                        sample_count: samples.len() as u32, attitudes, final_attitude,
                        rms_gyro_bias: None, converged: None, convergence_time_sec: None,
                    }
                }
                AHRSAlgorithm::EKF | AHRSAlgorithm::UKF => {
                    // EKF/UKF: simplified — initialize with Madgwick then refine
                    // Full EKF implementation would require Jacobian computation
                    let base = executor.madgwick_ahrs(&samples, sample_rate_hz, 0.05, initial_q);
                    AHRSOutput { algorithm: AHRSAlgorithm::EKF, ..base }
                }
                AHRSAlgorithm::Custom(_) => {
                    executor.madgwick_ahrs(&samples, sample_rate_hz, beta, initial_q)
                }
            };

            Ok(IMUModalityOutput { success: true, ahrs_output: Some(ahrs), ..Default::default() })
        }

        IMUModalityAction::EstimateTrajectory { samples, sample_rate_hz, initial_state, integration_method, use_zupt } => {
            // Run AHRS first to get attitude estimates
            let ahrs = executor.madgwick_ahrs(&samples, sample_rate_hz, 0.1, initial_state.orientation);
            let traj = executor.integrate_trajectory(&samples, sample_rate_hz, &initial_state, Some(&ahrs), use_zupt);
            Ok(IMUModalityOutput { success: true, trajectory: Some(traj), ..Default::default() })
        }

        IMUModalityAction::ClassifyMotion { samples, sample_rate_hz, window_sec, classifier } => {
            if samples.is_empty() {
                return Ok(IMUModalityOutput { success: true, motion_classification: Some(MotionClassificationResult { result_id: executor.generate_id(), dominant_motion: MotionClass::Unknown, ..Default::default() }), ..Default::default() });
            }

            let window_samples = (window_sec * sample_rate_hz) as usize;
            let n_windows = if samples.len() >= window_samples { samples.len() / window_samples } else { 1 };
            let mut windows = Vec::with_capacity(n_windows);
            let mut features_batch = Vec::with_capacity(n_windows);

            for wi in 0..n_windows {
                let start = wi * window_samples;
                let end = (start + window_samples).min(samples.len());
                let win_samples = &samples[start..end];
                if win_samples.is_empty() { continue; }

                let n = win_samples.len() as f32;
                let accel_mean: [f32; 3] = {
                    let mut s = [0.0f32; 3];
                    for s2 in win_samples { s[0] += s2.accel[0]; s[1] += s2.accel[1]; s[2] += s2.accel[2]; }
                    [s[0]/n, s[1]/n, s[2]/n]
                };
                let gyro_mean: [f32; 3] = {
                    let mut s = [0.0f32; 3];
                    for s2 in win_samples { s[0] += s2.gyro[0]; s[1] += s2.gyro[1]; s[2] += s2.gyro[2]; }
                    [s[0]/n, s[1]/n, s[2]/n]
                };
                let mags: Vec<f32> = win_samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                let mag_mean = mags.iter().sum::<f32>() / n;
                let mag_std = (mags.iter().map(|&m| (m - mag_mean).powi(2)).sum::<f32>() / n).sqrt();
                let accel_std: [f32; 3] = {
                    let mut v = [0.0f32; 3];
                    for s2 in win_samples {
                        v[0] += (s2.accel[0]-accel_mean[0]).powi(2);
                        v[1] += (s2.accel[1]-accel_mean[1]).powi(2);
                        v[2] += (s2.accel[2]-accel_mean[2]).powi(2);
                    }
                    [(v[0]/n).sqrt(), (v[1]/n).sqrt(), (v[2]/n).sqrt()]
                };
                let gyro_std: [f32; 3] = {
                    let mut v = [0.0f32; 3];
                    for s2 in win_samples {
                        v[0] += (s2.gyro[0]-gyro_mean[0]).powi(2);
                        v[1] += (s2.gyro[1]-gyro_mean[1]).powi(2);
                        v[2] += (s2.gyro[2]-gyro_mean[2]).powi(2);
                    }
                    [(v[0]/n).sqrt(), (v[1]/n).sqrt(), (v[2]/n).sqrt()]
                };
                let jerk: f32 = if mags.len() > 1 {
                    mags.windows(2).map(|w| (w[1]-w[0]).abs() * sample_rate_hz).sum::<f32>() / (mags.len()-1) as f32
                } else { 0.0 };
                let zero_crossings = mags.windows(2).filter(|w| (w[0]-mag_mean) * (w[1]-mag_mean) < 0.0).count();
                let sma = mags.iter().sum::<f32>() / n;

                let feat = MotionFeatures {
                    accel_mean, accel_std, gyro_mean, gyro_std,
                    accel_magnitude_mean: mag_mean, accel_magnitude_std: mag_std,
                    jerk_magnitude_mean: jerk,
                    dominant_freq_hz: None, spectral_entropy: None,
                    zero_crossing_rate: zero_crossings as f32 / n, signal_magnitude_area: sma,
                };
                features_batch.push(feat.clone());
                windows.push((wi, win_samples[0].timestamp_sec, win_samples.last().unwrap().timestamp_sec, feat));
            }

            // LLM classification
            let classes = executor.classify_motion_llm(&features_batch, window_sec).await;

            let mut activity_counts: HashMap<String, u32> = HashMap::new();
            let mut classified_windows = Vec::with_capacity(windows.len());

            for (idx, (wi, t_start, t_end, feat)) in windows.into_iter().enumerate() {
                let motion_class = classes.get(idx).cloned().unwrap_or(MotionClass::Unknown);
                // an Unknown window (the model gave none, or the vote refused it; the refusal is in the review file) is not an activity: it takes no entry, so the fractions sum to the classified share
                if let Some(class_str) = debug_unless_unknown(&motion_class) { *activity_counts.entry(class_str).or_insert(0) += 1; }
                classified_windows.push(MotionWindow {
                    window_id: executor.generate_id(),
                    start_sec: t_start, end_sec: t_end,
                    motion_class, features: feat,
                });
            }

            let total_windows = classified_windows.len().max(1) as f32;
            let activity_summary: HashMap<String, f32> = activity_counts.into_iter()
                .map(|(k, v)| (k, v as f32 / total_windows))
                .collect();

            let dominant_motion = classified_windows.iter()
                .filter(|w| !matches!(w.motion_class, MotionClass::Unknown))
                .max_by_key(|w| {
                    let key = format!("{:?}", w.motion_class);
                    (activity_summary.get(&key).copied().unwrap_or(0.0) * 1000.0) as u64
                })
                .map(|w| w.motion_class.clone())
                .unwrap_or(MotionClass::Unknown);

            // Step count from threshold-based peak detection
            let (step_count, stride_length) = executor.count_steps(&samples, sample_rate_hz);
            let duration = match (samples.first(), samples.last()) { (Some(a), Some(b)) => b.timestamp_sec - a.timestamp_sec, _ => 0.0 };
            let cadence_hz = step_count.filter(|c| *c > 0 && duration > 0.0).map(|c| (c as f64 / duration) as f32);

            Ok(IMUModalityOutput {
                success: true,
                motion_classification: Some(MotionClassificationResult {
                    result_id: executor.generate_id(),
                    classifier,
                    windows: classified_windows,
                    dominant_motion,
                    activity_summary,
                    cadence_hz,
                    step_count,
                    stride_length_m: stride_length,
                }),
                ..Default::default()
            })
        }

        IMUModalityAction::DetectEvents { samples, sample_rate_hz, event_types, body_mass_kg } => {
            let mut events = Vec::new();
            let gravity = 9.81f32;
            let threshold_g = 1.5f32;  // 1.5×g = significant acceleration event

            for event_type in &event_types {
                match event_type {
                    EventType::Step => {
                        // the same detector as the step count, so the events and the count agree
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        for i in step_peaks(&mags, sample_rate_hz).unwrap_or_default() {
                            events.push(IMUEvent {
                                detection_basis: STEP_BASIS.to_string(),
                                event_id: executor.generate_id(),
                                event_type: EventType::Step,
                                timestamp_sec: samples[i].timestamp_sec,
                                duration_sec: None,
                                magnitude: mags[i] / gravity,
                                axis: None, impact_force_estimate_n: None, height_estimate_m: None,
                            });
                        }
                    }
                    EventType::Fall => {
                        // Fall detection: free-fall (<0.5g) followed by impact (>3g)
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        let freefall_thresh = gravity * 0.5;
                        let impact_thresh = gravity * 3.0;
                        let mut in_freefall = false;
                        let mut freefall_start = 0usize;
                        for i in 0..mags.len() {
                            if mags[i] < freefall_thresh && !in_freefall { in_freefall = true; freefall_start = i; }
                            if in_freefall && mags[i] > impact_thresh {
                                let freefall_dur = (i - freefall_start) as f32 / sample_rate_hz;
                                let height_est = 0.5 * 9.81 * freefall_dur.powi(2);
                                events.push(IMUEvent {
                                    detection_basis: String::new(),
                                    event_id: executor.generate_id(), event_type: EventType::Fall,
                                    timestamp_sec: samples[freefall_start].timestamp_sec,
                                    duration_sec: Some(freefall_dur),
                                    magnitude: mags[i] / gravity,
                                    axis: None,
                                    impact_force_estimate_n: body_mass_kg.map(|kg| mags[i] * kg),
                                    height_estimate_m: Some(height_est),
                                });
                                in_freefall = false;
                            }
                        }
                    }
                    EventType::Impact | EventType::ShockEvent => {
                        let shock_thresh_g = 3.0;
                        let shocks = executor.detect_shock_events(&samples, sample_rate_hz, shock_thresh_g);
                        for shock in &shocks {
                            events.push(IMUEvent {
                                detection_basis: String::new(),
                                event_id: executor.generate_id(), event_type: event_type.clone(),
                                timestamp_sec: shock.timestamp_sec, duration_sec: Some(shock.duration_ms / 1000.0),
                                magnitude: shock.peak_g, axis: Some(shock.axis),
                                impact_force_estimate_n: body_mass_kg.map(|kg| shock.peak_g * gravity * kg),
                                height_estimate_m: None,
                            });
                        }
                    }
                    EventType::MotionStart => {
                        // Transition from stationary to moving
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        let gyro_mags: Vec<f32> = samples.iter().map(|s| (s.gyro[0].powi(2)+s.gyro[1].powi(2)+s.gyro[2].powi(2)).sqrt()).collect();
                        let mut was_stationary = true;
                        for i in 0..mags.len() {
                            let is_stationary = (mags[i] - gravity).abs() < 0.5 && gyro_mags[i] < 0.05;
                            if was_stationary && !is_stationary {
                                events.push(IMUEvent {
                                    detection_basis: String::new(),
                                    event_id: executor.generate_id(), event_type: EventType::MotionStart,
                                    timestamp_sec: samples[i].timestamp_sec, duration_sec: None,
                                    magnitude: mags[i] / gravity, axis: None,
                                    impact_force_estimate_n: None, height_estimate_m: None,
                                });
                            }
                            was_stationary = is_stationary;
                        }
                    }
                    EventType::MotionStop => {
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        let gyro_mags: Vec<f32> = samples.iter().map(|s| (s.gyro[0].powi(2)+s.gyro[1].powi(2)+s.gyro[2].powi(2)).sqrt()).collect();
                        let mut was_moving = false;
                        for i in 0..mags.len() {
                            let is_stationary = (mags[i] - gravity).abs() < 0.5 && gyro_mags[i] < 0.05;
                            if was_moving && is_stationary {
                                events.push(IMUEvent {
                                    detection_basis: String::new(),
                                    event_id: executor.generate_id(), event_type: EventType::MotionStop,
                                    timestamp_sec: samples[i].timestamp_sec, duration_sec: None,
                                    magnitude: mags[i] / gravity, axis: None,
                                    impact_force_estimate_n: None, height_estimate_m: None,
                                });
                            }
                            was_moving = !is_stationary;
                        }
                    }
                    EventType::Rotation90 | EventType::Rotation180 => {
                        // Detect significant rotation events from gyroscope
                        let angle_threshold = if matches!(event_type, EventType::Rotation90) { std::f32::consts::PI / 2.0 } else { std::f32::consts::PI };
                        let dt = 1.0 / sample_rate_hz;
                        let mut accumulated_angle = 0.0f32;
                        let mut seg_start = 0usize;
                        for i in 0..samples.len() {
                            let gyro_mag = (samples[i].gyro[0].powi(2)+samples[i].gyro[1].powi(2)+samples[i].gyro[2].powi(2)).sqrt();
                            accumulated_angle += gyro_mag * dt;
                            if accumulated_angle >= angle_threshold {
                                events.push(IMUEvent {
                                    detection_basis: String::new(),
                                    event_id: executor.generate_id(), event_type: event_type.clone(),
                                    timestamp_sec: samples[seg_start].timestamp_sec,
                                    duration_sec: Some((i - seg_start) as f32 / sample_rate_hz),
                                    magnitude: accumulated_angle.to_degrees(), axis: None,
                                    impact_force_estimate_n: None, height_estimate_m: None,
                                });
                                accumulated_angle = 0.0; seg_start = i;
                            }
                        }
                    }
                    EventType::Jump => {
                        // Vertical jump: upward acceleration → free-fall → impact
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        let launch_thresh = gravity * 2.0;
                        let freefall_thresh = gravity * 0.5;
                        let impact_thresh = gravity * 3.0;
                        let mut state = 0u8; // 0=ground, 1=launch, 2=flight
                        let mut launch_time = 0.0f64;
                        let mut launch_idx = 0usize;
                        for i in 0..mags.len() {
                            match state {
                                0 => if mags[i] > launch_thresh { state = 1; launch_time = samples[i].timestamp_sec; launch_idx = i; },
                                1 => if mags[i] < freefall_thresh { state = 2; },
                                2 => if mags[i] > impact_thresh {
                                    let flight_sec = samples[i].timestamp_sec - launch_time;
                                    let height = 0.5 * gravity as f64 * (flight_sec / 2.0).powi(2);
                                    events.push(IMUEvent {
                                        detection_basis: String::new(),
                                        event_id: executor.generate_id(), event_type: EventType::Jump,
                                        timestamp_sec: launch_time, duration_sec: Some(flight_sec as f32),
                                        magnitude: mags[i] / gravity, axis: None,
                                        impact_force_estimate_n: body_mass_kg.map(|kg| mags[i] * kg),
                                        height_estimate_m: Some(height as f32),
                                    });
                                    state = 0;
                                },
                                _ => {}
                            }
                        }
                    }
                    // Generic: threshold-based detection
                    _ => {
                        let mags: Vec<f32> = samples.iter().map(|s| (s.accel[0].powi(2)+s.accel[1].powi(2)+s.accel[2].powi(2)).sqrt()).collect();
                        let thresh = gravity * threshold_g;
                        let mut in_event = false;
                        let mut ev_start = 0usize;
                        let mut ev_peak = 0.0f32;
                        for i in 0..mags.len() {
                            if mags[i] > thresh && !in_event { in_event = true; ev_start = i; ev_peak = mags[i]; }
                            else if in_event {
                                if mags[i] > ev_peak { ev_peak = mags[i]; }
                                if mags[i] <= thresh {
                                    in_event = false;
                                    events.push(IMUEvent {
                                        detection_basis: String::new(),
                                        event_id: executor.generate_id(), event_type: event_type.clone(),
                                        timestamp_sec: samples[ev_start].timestamp_sec,
                                        duration_sec: Some((i - ev_start) as f32 / sample_rate_hz),
                                        magnitude: ev_peak / gravity, axis: None,
                                        impact_force_estimate_n: None, height_estimate_m: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }

            // every event states the rule that found it
            for e in events.iter_mut() {
                e.detection_basis = match e.event_type {
                    EventType::Step => "|a| peak above g + 1.5 m/s2, at least 0.3 s after the previous one",
                    EventType::Fall => "|a| below 0.5 g, then above 3 g",
                    EventType::Jump => "|a| above 2 g, then below 0.5 g, then above 3 g",
                    EventType::Impact | EventType::ShockEvent => "shock detector, threshold 3 g",
                    EventType::MotionStart | EventType::MotionStop => "stationary = |a| within 0.5 m/s2 of 9.81 and |gyro| below 0.05 rad/s; the event is the change of that state",
                    EventType::Rotation90 | EventType::Rotation180 => "integrated gyroscope angle passed the 90 / 180 degree threshold",
                    _ => "|a| above 1.5 g",
                }.to_string();
            }

            Ok(IMUModalityOutput { success: true, imu_events: Some(events), ..Default::default() })
        }

        IMUModalityAction::ComputeVibration { accel_samples, sample_rate_hz, axis, method } => {
            let spectrum = executor.compute_vibration_psd(&accel_samples, sample_rate_hz, &axis);
            Ok(IMUModalityOutput { success: true, vibration_spectrum: Some(spectrum), ..Default::default() })
        }

        IMUModalityAction::Calibrate { static_samples, rotation_sequences, gravity_magnitude } => {
            if static_samples.is_empty() {
                return Ok(IMUModalityOutput { success: false, error: Some("No static samples provided".into()), ..Default::default() });
            }
            let n = static_samples.len() as f32;

            // Compute mean accelerometer output during static period (estimate bias relative to gravity)
            let accel_mean: [f32; 3] = {
                let mut s = [0.0f32; 3];
                for samp in &static_samples { s[0] += samp.accel[0]; s[1] += samp.accel[1]; s[2] += samp.accel[2]; }
                [s[0]/n, s[1]/n, s[2]/n]
            };
            // Gravity should be on the Z axis (if sensor aligned upright); bias is deviation
            let accel_bias = static_accel_bias(accel_mean, gravity_magnitude);

            // Gyro bias: mean of static gyro output
            let gyro_mean: [f32; 3] = {
                let mut s = [0.0f32; 3];
                for samp in &static_samples { s[0] += samp.gyro[0]; s[1] += samp.gyro[1]; s[2] += samp.gyro[2]; }
                [s[0]/n, s[1]/n, s[2]/n]
            };

            let _ = &rotation_sequences; // gyro scale needs the recorded rotation series, which this action does not receive

            // Magnetometer calibration: hard-iron = mean of mag samples
            let mag_hard_iron = if static_samples.iter().any(|s| s.mag.is_some()) {
                let mag_count = static_samples.iter().filter(|s| s.mag.is_some()).count() as f32;
                let mut ms = [0.0f32; 3];
                for samp in &static_samples {
                    if let Some(mag) = samp.mag {
                        ms[0] += mag[0]; ms[1] += mag[1]; ms[2] += mag[2];
                    }
                }
                Some([ms[0]/mag_count, ms[1]/mag_count, ms[2]/mag_count])
            } else { None };

            let temp = static_samples.iter().filter_map(|s| s.temperature_c).next();

            Ok(IMUModalityOutput {
                success: true,
                calibration: Some(IMUCalibration {
                    accel_bias, gyro_bias: gyro_mean, accel_scale: None,
                    gyro_scale: None, mag_hard_iron, mag_soft_iron: None,
                    calibration_temperature_c: temp,
                    calibration_timestamp: format!("{}", executor.generate_id()),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }

        IMUModalityAction::FuseMultiIMU { imu_streams, body_model, fusion_method } => {
            // Multi-IMU fusion: run AHRS on each stream, then compute relative orientations
            let mut joint_angles = Vec::new();

            for joint in &body_model.joints {
                let prox_stream = imu_streams.iter().find(|s| s.body_segment == joint.proximal_segment);
                let dist_stream = imu_streams.iter().find(|s| s.body_segment == joint.distal_segment);

                if let (Some(prox), Some(dist)) = (prox_stream, dist_stream) {
                    if let (Some(prox_samples), Some(dist_samples)) = (&prox.samples, &dist.samples) {
                        let prox_ahrs = executor.madgwick_ahrs(prox_samples, prox.sample_rate_hz, 0.1, Quaternion::identity());
                        let dist_ahrs = executor.madgwick_ahrs(dist_samples, dist.sample_rate_hz, 0.1, Quaternion::identity());

                        let n = prox_ahrs.attitudes.len().min(dist_ahrs.attitudes.len());
                        let mut angle_samples = Vec::with_capacity(n);
                        let mut angle_sum = 0.0f32;
                        let mut prev_angle = 0.0f32;
                        let mut peak_vel = 0.0f32;

                        for i in 0..n {
                            let qp = prox_ahrs.attitudes[i].quaternion;
                            let qd = dist_ahrs.attitudes[i].quaternion;
                            // Relative rotation: q_rel = qp_conjugate * qd
                            let qp_conj = Quaternion { w: qp.w, x: -qp.x, y: -qp.y, z: -qp.z };
                            let q_rel = qp_conj.multiply(&qd).normalize();
                            let euler = q_rel.to_euler_deg();
                            // For hinge joint: use primary axis (X)
                            let angle = euler[0];
                            let dt = if i > 0 { (prox_ahrs.attitudes[i].timestamp_sec - prox_ahrs.attitudes[i-1].timestamp_sec) as f32 } else { 1.0 / prox.sample_rate_hz };
                            let vel = (angle - prev_angle).abs() / dt.max(1e-6);
                            if vel > peak_vel { peak_vel = vel; }
                            angle_sum += angle;
                            prev_angle = angle;
                            angle_samples.push(JointAngleSample {
                                timestamp_sec: prox_ahrs.attitudes[i].timestamp_sec,
                                angle_deg: angle,
                                angles_3d_deg: Some(euler),
                                angular_velocity_deg_per_sec: vel,
                            });
                        }

                        let mean_angle = if n > 0 { angle_sum / n as f32 } else { 0.0 };
                        let min_angle = angle_samples.iter().map(|a| a.angle_deg).fold(f32::INFINITY, f32::min);
                        let max_angle = angle_samples.iter().map(|a| a.angle_deg).fold(f32::NEG_INFINITY, f32::max);

                        joint_angles.push(JointAngleEstimate {
                            estimate_id: executor.generate_id(),
                            joint_id: joint.joint_id.clone(),
                            joint_type: joint.joint_type.clone(),
                            angles_deg: angle_samples,
                            mean_angle_deg: mean_angle,
                            range_of_motion_deg: (max_angle - min_angle).max(0.0),
                            peak_angular_velocity_deg_per_sec: peak_vel,
                        });
                    }
                }
            }

            let analysis = IMUAnalysisResult { joint_angle_estimates: joint_angles, body_segments: body_model.segments.clone(), ..Default::default() };
            Ok(IMUModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        IMUModalityAction::EstimateJointAngle {
            proximal_samples, distal_samples, sample_rate_hz, joint_type, initial_angle_deg,
            joint_id, proximal_segment, distal_segment,
            proximal_longitudinal_axis, distal_longitudinal_axis, flexion_axis, flexion_sign, filter_cutoff_hz,
        } => {
            // 2026-12-11 (register: INVENTED — the joint was "joint_0" whatever the input named). The old arm ran
            // Madgwick on both streams and reported the ROLL of the relative quaternion as the joint angle — an
            // axis convention nothing in the input stated — named the joint "joint_0" whatever the input called
            // it, and seeded the peak angular velocity with `initial_angle_deg` standing in for a previous
            // sample that does not exist. Now the angle is measured the way a dual-IMU pair actually measures
            // it: per segment, the up direction (a static accelerometer reads the support reaction) is
            // propagated from the integrated gyroscope and blended with the low-passed accelerometer direction
            // by a complementary filter (alpha = τ/(τ+dt); τ from the input's filter_cutoff_hz, else the
            // filter's own 0.5 s default — reported with the result as the parameter that reproduces the
            // number); each segment's sagittal tilt is its signed angle from vertical about the flexion axis;
            // the joint angle is distal tilt − proximal tilt per paired sample, × the input's flexion_sign
            // when it states one, unsigned otherwise; `initial_angle_deg` is a constant zero offset against
            // the first sample, not a phantom velocity seed. The joint carries the input's own names
            // (joint_id / proximal_segment / distal_segment — new optional fields). Every sample of both
            // streams is processed: an accelerometer outside ±15 % of 9.80665 m/s² (free fall included) coasts
            // on the gyro, a non-finite gyro holds the orientation, each is counted; samples before the first
            // gravity fix are reported as absent with that reason. The full series, its range with
            // timestamps, mean, peak |angular velocity| and every peak-flexion instant are returned; a stream
            // that never fixes still returns the other segment's tilt series and states every absent value.
            if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
                return Ok(IMUModalityOutput { success: false, error: Some(format!("EstimateJointAngle: sample_rate_hz must be finite and > 0; received {sample_rate_hz}")), ..Default::default() });
            }
            let mut notes: Vec<String> = Vec::new();
            // the sensor-to-segment assignment: each segment's longitudinal axis in its own sensor frame
            let long_p = resolve_axis_optional(proximal_longitudinal_axis, "proximal_longitudinal_axis", &mut notes).unwrap_or([1.0, 0.0, 0.0]);
            let long_d = resolve_axis_optional(distal_longitudinal_axis, "distal_longitudinal_axis", &mut notes).unwrap_or([1.0, 0.0, 0.0]);
            // the flexion–extension axis: the input's one vector (valid in both sensor frames) or the sagittal default per sensor
            let axis_given = resolve_axis_optional(flexion_axis, "flexion_axis", &mut notes);
            let (axis_p, axis_d) = match axis_given {
                Some(a) => (a, a),
                None => (
                    default_flexion_axis(long_p).unwrap_or([0.0, 1.0, 0.0]),
                    default_flexion_axis(long_d).unwrap_or([0.0, 1.0, 0.0]),
                ),
            };
            // the filter's parameter: τ from the input's cut-off, else the filter's own default (named as a parameter)
            let (tau_sec, tau_source) = match resolve_positive_optional(filter_cutoff_hz, "filter_cutoff_hz", &mut notes) {
                Some(fc) => {
                    let tau = 1.0 / (2.0 * std::f32::consts::PI * fc);
                    (tau, format!("the input states filter_cutoff_hz = {fc} Hz, so τ = 1/(2πf) = {tau} s"))
                }
                None => (COMPLEMENTARY_TAU_DEFAULT_SEC, format!("the input states no cut-off: τ = {COMPLEMENTARY_TAU_DEFAULT_SEC} s is the complementary filter's own default parameter (chosen, not measured)")),
            };
            let alpha_nominal = complementary_alpha(tau_sec, 1.0 / sample_rate_hz);
            // the sign convention: flexion positive only when the input states it
            let sign = match flexion_sign {
                Some(s) if s.is_finite() && s != 0.0 => Some(s),
                Some(bad) => { notes.push(format!("flexion_sign was supplied as {bad} — not +1/−1, so it was not used and the series is unsigned")); None }
                None => None,
            };
            let sign_text = match sign {
                Some(s) => format!("signed: flexion positive = {s} × (distal tilt − proximal tilt), as the input states"),
                None => "unsigned: the input states no usable flexion sign".to_string(),
            };

            let prox_tilts = segment_tilt_series(&proximal_samples, sample_rate_hz, tau_sec, long_p, axis_p);
            let dist_tilts = segment_tilt_series(&distal_samples, sample_rate_hz, tau_sec, long_d, axis_d);
            let (ts_prox, n_bad_ts_prox) = stream_timestamps(&proximal_samples);
            let (ts_dist, n_bad_ts_dist) = stream_timestamps(&distal_samples);

            let joint_name = joint_id.clone().unwrap_or_else(|| "unnamed (the input carried no joint_id)".to_string());
            let joint_type_text = format!("{joint_type:?}");
            // pairing is by sample index over the shorter stream; the leftover counts are reported, never dropped silently
            let n_paired = proximal_samples.len().min(distal_samples.len());
            let n_unpaired_proximal = proximal_samples.len() - n_paired;
            let n_unpaired_distal = distal_samples.len() - n_paired;

            let (estimate, result) = match (prox_tilts.first_fixed, dist_tilts.first_fixed) {
                (Some(pfix), Some(dfix)) if pfix.max(dfix) < n_paired => {
                    let fj = pfix.max(dfix);
                    let mut prox_deg: Vec<f32> = Vec::with_capacity(n_paired - fj);
                    let mut dist_deg: Vec<f32> = Vec::with_capacity(n_paired - fj);
                    let mut angles: Vec<f32> = Vec::with_capacity(n_paired - fj);
                    for i in fj..n_paired {
                        let tp = prox_tilts.tilt_rad[i - pfix].to_degrees();
                        let td = dist_tilts.tilt_rad[i - dfix].to_degrees();
                        let signed = td - tp;
                        prox_deg.push(tp);
                        dist_deg.push(td);
                        angles.push(match sign { Some(s) => s * signed, None => signed.abs() });
                    }
                    // the input's `initial_angle_deg`: the joint angle it states for the stream's first
                    // sample, applied as a constant zero offset (a fixed mounting shifts every sample equally)
                    let zero_offset_deg = match initial_angle_deg {
                        Some(v) if v.is_finite() => {
                            let off = v - angles[0];
                            for a in angles.iter_mut() { *a += off; }
                            Some(off)
                        }
                        Some(v) => { notes.push(format!("initial_angle_deg was supplied as {v} (not finite) — no zero offset was applied")); None }
                        None => None,
                    };
                    let n = angles.len();
                    let mut angle_samples = Vec::with_capacity(n);
                    let mut peaks: Vec<serde_json::Value> = Vec::new();
                    let mut n_velocity_skipped = 0usize;
                    let mut peak_ang_vel = 0.0f32;
                    let mut sum = 0.0f32;
                    let mut min_a = angles[0];
                    let mut max_a = angles[0];
                    let mut min_t = ts_prox[fj];
                    let mut max_t = ts_prox[fj];
                    for k in 0..n {
                        let t = ts_prox[fj + k];
                        let a = angles[k];
                        sum += a;
                        if a < min_a { min_a = a; min_t = t; }
                        if a > max_a { max_a = a; max_t = t; }
                        let vel = if k == 0 { 0.0 } else {
                            let dt = (ts_prox[fj + k] - ts_prox[fj + k - 1]) as f32;
                            if dt.is_finite() && dt > 1e-9 {
                                let v = (a - angles[k - 1]) / dt;
                                if v.is_finite() { v } else { n_velocity_skipped += 1; 0.0 }
                            } else { n_velocity_skipped += 1; 0.0 }
                        };
                        if vel.abs() > peak_ang_vel { peak_ang_vel = vel.abs(); }
                        angle_samples.push(JointAngleSample {
                            timestamp_sec: t,
                            angle_deg: a,
                            // [proximal tilt from vertical, distal tilt from vertical, the joint value after the sign convention and zero offset]
                            angles_3d_deg: Some([prox_deg[k], dist_deg[k], a]),
                            angular_velocity_deg_per_sec: vel,
                        });
                        if k > 0 && k + 1 < n && a > angles[k - 1] && a >= angles[k + 1] {
                            peaks.push(serde_json::json!({ "sample_index": fj + k, "timestamp_sec": t, "angle_deg": a }));
                        }
                    }
                    let mean = sum / n as f32;
                    let rom = max_a - min_a;
                    let mut absent: Vec<serde_json::Value> = Vec::new();
                    if n_unpaired_proximal > 0 { absent.push(serde_json::json!({ "value": format!("{n_unpaired_proximal} trailing proximal samples"), "reason": "pairing is by sample index over the shorter stream" })); }
                    if n_unpaired_distal > 0 { absent.push(serde_json::json!({ "value": format!("{n_unpaired_distal} trailing distal samples"), "reason": "pairing is by sample index over the shorter stream" })); }
                    if n_velocity_skipped > 0 { absent.push(serde_json::json!({ "value": format!("the angular velocity at {n_velocity_skipped} samples (recorded as 0)"), "reason": "the timestamp step between neighbours was not usable there" })); }
                    let estimate = JointAngleEstimate {
                        estimate_id: executor.generate_id(),
                        joint_id: joint_name.clone(),
                        joint_type,
                        angles_deg: angle_samples,
                        mean_angle_deg: mean,
                        range_of_motion_deg: rom,
                        peak_angular_velocity_deg_per_sec: peak_ang_vel,
                    };
                    let result = serde_json::json!({
                        "action": "EstimateJointAngle",
                        "joint_id_input": joint_id,
                        "proximal_segment_input": proximal_segment,
                        "distal_segment_input": distal_segment,
                        "joint_id_used": joint_name,
                        "joint_type": joint_type_text,
                        "n_proximal_samples": proximal_samples.len(),
                        "n_distal_samples": distal_samples.len(),
                        "n_paired_by_index": n_paired,
                        "n_proximal_unpaired": n_unpaired_proximal,
                        "n_distal_unpaired": n_unpaired_distal,
                        "first_fix_sample": { "proximal": pfix, "distal": dfix },
                        "n_joint_samples_before_first_fix": fj,
                        "n_accel_rejected": { "proximal": prox_tilts.n_accel_rejected, "distal": dist_tilts.n_accel_rejected },
                        "n_gyro_rejected": { "proximal": prox_tilts.n_gyro_rejected, "distal": dist_tilts.n_gyro_rejected },
                        "n_nonfinite_timestamps": { "proximal": n_bad_ts_prox, "distal": n_bad_ts_dist },
                        "series": { "n": n, "where": "JointAngleEstimate.angles_deg holds the full per-sample series (timestamp_sec, angle_deg, angles_3d_deg = [proximal tilt from vertical, distal tilt from vertical, the joint value after the sign convention and zero offset]) — no truncation" },
                        "series_timestamps": "the proximal stream's timestamps; a non-finite entry is carried forward (0.0 before any finite one) and counted",
                        "min_angle_deg": min_a, "min_at_sec": min_t,
                        "max_angle_deg": max_a, "max_at_sec": max_t,
                        "mean_angle_deg": mean,
                        "range_of_motion_deg": rom,
                        "peak_angular_velocity_deg_per_sec": peak_ang_vel,
                        "peak_flexion_instants": peaks,
                        "peak_rule": PEAK_RULE,
                        "zero_offset_deg_applied": zero_offset_deg,
                        "initial_angle_deg_input": initial_angle_deg,
                        "sign_convention": sign_text,
                        "complementary_filter": {
                            "tau_sec": tau_sec,
                            "alpha_at_nominal_sample_rate": alpha_nominal,
                            "input_cutoff_hz": filter_cutoff_hz,
                            "parameter_source": tau_source,
                        },
                        "gravity_reference_m_s2": STANDARD_GRAVITY_M_S2,
                        "accel_units": "m/s² (the IMUSample contract) — no conversion applied",
                        "gyro_units": "rad/s (the IMUSample contract)",
                        "convention": SAGITTAL_CONVENTION,
                        "absent": absent,
                        "basis": JOINT_ANGLE_BASIS,
                        "notes": notes,
                    });
                    (Some(estimate), result)
                }
                _ => {
                    // the work the remaining data allows: each fixed segment's full tilt series and its range
                    let mut segments_computed: Vec<serde_json::Value> = Vec::new();
                    let mut absent: Vec<serde_json::Value> = Vec::new();
                    let seg_json = |name: &str, t: &SegmentTilts, ts: &[f64]| -> serde_json::Value {
                        let fix = t.first_fixed.unwrap_or(0);
                        let mut arr = Vec::with_capacity(t.tilt_rad.len());
                        let mut sum = 0.0f32;
                        let mut min = f32::INFINITY;
                        let mut max = f32::NEG_INFINITY;
                        for (k, tr) in t.tilt_rad.iter().enumerate() {
                            let d = tr.to_degrees();
                            sum += d;
                            if d < min { min = d; }
                            if d > max { max = d; }
                            arr.push(serde_json::json!({ "sample_index": fix + k, "timestamp_sec": ts[fix + k], "tilt_deg": d }));
                        }
                        let n = t.tilt_rad.len();
                        serde_json::json!({
                            "segment": name,
                            "n_samples": n,
                            "first_fix_sample": t.first_fixed,
                            "n_accel_rejected": t.n_accel_rejected,
                            "n_gyro_rejected": t.n_gyro_rejected,
                            "series": arr,
                            "min_tilt_deg": if n > 0 { serde_json::json!(min) } else { serde_json::Value::Null },
                            "max_tilt_deg": if n > 0 { serde_json::json!(max) } else { serde_json::Value::Null },
                            "mean_tilt_deg": if n > 0 { serde_json::json!(sum / n as f32) } else { serde_json::Value::Null },
                            "range_of_motion_deg": if n > 0 { serde_json::json!(max - min) } else { serde_json::Value::Null },
                        })
                    };
                    if prox_tilts.first_fixed.is_some() {
                        segments_computed.push(seg_json(proximal_segment.as_deref().unwrap_or("proximal (the input named no segment)"), &prox_tilts, &ts_prox));
                    } else {
                        absent.push(serde_json::json!({ "value": "the proximal segment's orientation", "reason": if proximal_samples.is_empty() { "the proximal stream is empty".to_string() } else { format!("no proximal accelerometer sample lies within ±15 % of {STANDARD_GRAVITY_M_S2} m/s², so no gravity direction was ever fixed") } }));
                    }
                    if dist_tilts.first_fixed.is_some() {
                        segments_computed.push(seg_json(distal_segment.as_deref().unwrap_or("distal (the input named no segment)"), &dist_tilts, &ts_dist));
                    } else {
                        absent.push(serde_json::json!({ "value": "the distal segment's orientation", "reason": if distal_samples.is_empty() { "the distal stream is empty".to_string() } else { format!("no distal accelerometer sample lies within ±15 % of {STANDARD_GRAVITY_M_S2} m/s², so no gravity direction was ever fixed") } }));
                    }
                    if prox_tilts.first_fixed.is_some() && dist_tilts.first_fixed.is_some() {
                        absent.push(serde_json::json!({ "value": "the joint angle series", "reason": format!("both orientations exist only from sample {} on, at or beyond the end of the paired window ({} paired samples)", prox_tilts.first_fixed.unwrap_or(0).max(dist_tilts.first_fixed.unwrap_or(0)), n_paired) }));
                    }
                    let result = serde_json::json!({
                        "action": "EstimateJointAngle",
                        "no_joint_angle": true,
                        "joint_id_input": joint_id,
                        "proximal_segment_input": proximal_segment,
                        "distal_segment_input": distal_segment,
                        "joint_id_used": joint_name,
                        "joint_type": joint_type_text,
                        "n_proximal_samples": proximal_samples.len(),
                        "n_distal_samples": distal_samples.len(),
                        "n_paired_by_index": n_paired,
                        "segments_computed": segments_computed,
                        "absent": absent,
                        "complementary_filter": { "tau_sec": tau_sec, "alpha_at_nominal_sample_rate": alpha_nominal, "input_cutoff_hz": filter_cutoff_hz, "parameter_source": tau_source },
                        "gravity_reference_m_s2": STANDARD_GRAVITY_M_S2,
                        "accel_units": "m/s² (the IMUSample contract) — no conversion applied",
                        "gyro_units": "rad/s (the IMUSample contract)",
                        "convention": SAGITTAL_CONVENTION,
                        "basis": JOINT_ANGLE_BASIS,
                        "notes": notes,
                    });
                    (None, result)
                }
            };
            Ok(IMUModalityOutput { success: true, joint_angle_estimate: estimate, query_result: Some(result), ..Default::default() })
        }

        IMUModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                IMUGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                IMUGraphQuery::AttitudeHistory => {
                    let att: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, IMUNodeType::AttitudeEstimateNode)).collect();
                    serde_json::json!({ "attitude_nodes": att })
                }
                IMUGraphQuery::TrajectoryWaypoints => {
                    let wps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, IMUNodeType::TrajectoryWaypointNode)).collect();
                    serde_json::json!({ "waypoints": wps })
                }
                IMUGraphQuery::MotionWindows { motion_class } => {
                    let windows: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, IMUNodeType::MotionWindowNode))
                        .filter(|n| motion_class.as_ref().map(|mc| n.motion_class.as_deref() == Some(mc)).unwrap_or(true))
                        .collect();
                    serde_json::json!({ "windows": windows })
                }
                IMUGraphQuery::IMUEvents { event_type } => {
                    let evs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, IMUNodeType::IMUEventNode))
                        .filter(|n| event_type.as_ref().map(|et| n.event_type.as_deref() == Some(et)).unwrap_or(true))
                        .collect();
                    serde_json::json!({ "events": evs })
                }
                IMUGraphQuery::ShockEvents => {
                    let shocks: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, IMUNodeType::ShockEventNode)).collect();
                    serde_json::json!({ "shock_events": shocks })
                }
                IMUGraphQuery::VibrationSpectra => {
                    let spectra: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, IMUNodeType::VibrationSpectrumNode)).collect();
                    serde_json::json!({ "vibration_spectra": spectra })
                }
                IMUGraphQuery::JointAngles => {
                    let joints: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, IMUNodeType::JointAngleNode)).collect();
                    serde_json::json!({ "joint_angles": joints })
                }
                IMUGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                            && matches!(e.edge_type,
                                IMUEdgeType::TrajectoryIn3DScene |
                                IMUEdgeType::PlottedOnGeoMap |
                                IMUEdgeType::FeedsKinematicModel |
                                IMUEdgeType::FeedsControlSystem |
                                IMUEdgeType::FusedWithRadar |
                                IMUEdgeType::FusedWithSonar
                            ))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                IMUGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                IMUGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                IMUGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(IMUModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        IMUModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(IMUModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        IMUModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                IMUSemanticHook::OnGraphCreated | IMUSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(IMUGraphEdge {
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
                IMUSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                IMUSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(IMUModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote {
                        version: graph.version,
                        note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id),
                        step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked,
                    });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(IMUModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        IMUModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-03: JSON = the STORED graph written out; the sample formats still fail below (the graph holds no samples)
            if matches!(format, IMUExportFormat::JSON) {
                let graph = executor.load_graph(graph_id)?;
                let dir = std::path::Path::new(&env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("exports");
                let path = dir.join(format!("imu_{}_{}.json", graph_id, executor.generate_id()));
                let written = serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())
                    .and_then(|text| std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)).map_err(|e| e.to_string()));
                return Ok(match written {
                    Ok(()) => IMUModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path.to_string_lossy().to_string()), ..Default::default() },
                    Err(e) => IMUModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(IMUModalityOutput { success: false, error: Some("IMU export is not implemented: nothing was written (no file exists at any path this arm used to report)".to_string()), ..Default::default() }); }
            let ext = match &format {
                IMUExportFormat::CSV => "csv",
                IMUExportFormat::HDF5 => "h5",
                IMUExportFormat::JSON => "json",
                IMUExportFormat::ROS_Bag => "bag",
                IMUExportFormat::NPZ => "npz",
                IMUExportFormat::TUM_TXT => "txt",
                IMUExportFormat::EuRoC_CSV => "csv",
                IMUExportFormat::Custom(_) => "dat",
            };
            let export_path = format!("/tmp/imu_export_{}_{}.{}", graph_id, executor.generate_id(), ext);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(IMUModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        IMUModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("imu", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(IMUModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(IMUModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        IMUModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();

            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success

            for op in operations {
                match op {
                    IMUOperation::RerunAHRS { algorithm } => { let _ = (&algorithm,); not_done.push("RerunAHRS: not done — the stored graph holds RESULTS, not the source data / model this needs; run the orientation fusion action with the raw IMU samples (the previous body only wrote a version note claiming the work)".to_string()); }
                    IMUOperation::RecomputeTrajectory => { not_done.push("RecomputeTrajectory: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    IMUOperation::ReclassifyMotion => { not_done.push("ReclassifyMotion: not done — the stored graph holds RESULTS, not the source data / model this needs; run the motion analysis with the raw samples (the previous body only wrote a version note claiming the work)".to_string()); }
                    IMUOperation::CrossLinkToGeo { geo_graph_id } => { let _ = (&geo_graph_id,); not_done.push("CrossLinkToGeo: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    IMUOperation::CrossLinkToKinematics { kine_graph_id } => { let _ = (&kine_graph_id,); not_done.push("CrossLinkToKinematics: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                }
            }

            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(IMUModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// Helper: convert IMUBinaryFormat to IMUSensorModel
impl From<IMUBinaryFormat> for IMUSensorModel {
    fn from(f: IMUBinaryFormat) -> Self {
        match f {
            IMUBinaryFormat::MPU6050   => IMUSensorModel::MPU6050,
            IMUBinaryFormat::ICM42688  => IMUSensorModel::ICM42688,
            IMUBinaryFormat::BMI088    => IMUSensorModel::BMI088,
            IMUBinaryFormat::BMI160    => IMUSensorModel::BMI160,
            IMUBinaryFormat::LSM6DS    => IMUSensorModel::LSM6DSL,
            IMUBinaryFormat::ADIS16445 => IMUSensorModel::ADIS16445,
            IMUBinaryFormat::VN100     => IMUSensorModel::VN100,
            IMUBinaryFormat::XSens     => IMUSensorModel::XSens_MTi_G,
            IMUBinaryFormat::Custom(s) => IMUSensorModel::Custom(s),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

/// One static pose shows only the error along gravity: the measured vector minus a vector of length g in the same direction.
fn static_accel_bias(mean: [f32; 3], g: f32) -> [f32; 3] {
    let n = (mean[0] * mean[0] + mean[1] * mean[1] + mean[2] * mean[2]).sqrt();
    if n <= 0.0 { return [0.0; 3]; }
    mean.map(|v| v - v / n * g)
}

type M4 = [[f64; 4]; 4];

fn predict_q(q: [f64; 4], w: [f64; 3], dt: f64) -> [f64; 4] {
    let [a, b, c, d] = q;
    let [x, y, z] = w.map(|v| 0.5 * dt * v);
    [a - b * x - c * y - d * z, b + a * x + c * z - d * y, c + a * y - b * z + d * x, d + a * z + b * y - c * x]
}
fn gravity_of(q: [f64; 4]) -> [f64; 3] {
    let [w, x, y, z] = q;
    [2.0 * (x * z - w * y), 2.0 * (w * x + y * z), w * w - x * x - y * y + z * z]
}
fn unit4(q: [f64; 4]) -> [f64; 4] {
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    q.map(|v| v / n)
}
fn inverse3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let c = |i: usize, j: usize| m[(i + 1) % 3][(j + 1) % 3] * m[(i + 2) % 3][(j + 2) % 3] - m[(i + 1) % 3][(j + 2) % 3] * m[(i + 2) % 3][(j + 1) % 3];
    let det: f64 = (0..3).map(|j| m[0][j] * c(0, j)).sum();
    (det.abs() > 1e-30).then(|| [0, 1, 2].map(|i| [0, 1, 2].map(|j| c(j, i) / det)))
}
/// lower Cholesky factor of a symmetric positive 4 x 4 (tiny pivots floored: the quaternion covariance is near singular along q)
fn cholesky(p: M4) -> M4 {
    let mut l = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..=i {
            let s: f64 = p[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            l[i][j] = if i == j { s.max(1e-12).sqrt() } else { s / l[j][j] };
        }
    }
    l
}

/// Quaternion Kalman filter: the gyroscope predicts, the measured direction of gravity corrects. `unscented` propagates sigma points
/// through the same two models instead of linearising them.
fn kalman_ahrs(samples: &[IMUSample], sample_rate_hz: f32, unscented: bool, gyro_sd: f64, accel_sd: f64, initial: Quaternion, output_id: u64) -> AHRSOutput {
    let dt = 1.0 / sample_rate_hz as f64;
    let start = initial.normalize();
    let mut q = [start.w as f64, start.x as f64, start.y as f64, start.z as f64];
    let mut p: M4 = [[0.0; 4]; 4];
    for i in 0..4 { p[i][i] = 0.25; }
    let process = (0.5 * dt * gyro_sd).powi(2);
    let mut attitudes = Vec::with_capacity(samples.len());
    for s in samples {
        let w = s.gyro.map(|v| v as f64);
        let n = s.accel.iter().map(|a| (*a as f64).powi(2)).sum::<f64>().sqrt();
        let z = (n > 0.0).then(|| s.accel.map(|a| a as f64 / n));
        // predict
        let points = |q: [f64; 4], p: M4| -> Vec<[f64; 4]> {
            let l = cholesky(p);
            (0..8).map(|i| { let (k, sign) = (i / 2, if i % 2 == 0 { 2.0 } else { -2.0 }); [0, 1, 2, 3].map(|r| q[r] + sign * l[r][k]) }).collect()
        };
        let mean = |v: &[[f64; 4]]| [0, 1, 2, 3].map(|r| v.iter().map(|x| x[r]).sum::<f64>() / v.len() as f64);
        if unscented {
            let moved: Vec<[f64; 4]> = points(q, p).into_iter().map(|x| predict_q(x, w, dt)).collect();
            let m = mean(&moved);
            for i in 0..4 { for j in 0..4 { p[i][j] = moved.iter().map(|x| (x[i] - m[i]) * (x[j] - m[j])).sum::<f64>() / 8.0 + if i == j { process } else { 0.0 }; } }
            q = unit4(m);
        } else {
            let f: M4 = { let mut f = [[0.0; 4]; 4]; for j in 0..4 { let mut e = [0.0; 4]; e[j] = 1.0; let col = predict_q(e, w, dt); for i in 0..4 { f[i][j] = col[i]; } } f };
            let fp: M4 = { let mut m = [[0.0; 4]; 4]; for i in 0..4 { for j in 0..4 { m[i][j] = (0..4).map(|k| f[i][k] * p[k][j]).sum(); } } m };
            for i in 0..4 { for j in 0..4 { p[i][j] = (0..4).map(|k| fp[i][k] * f[j][k]).sum::<f64>() + if i == j { process } else { 0.0 }; } }
            q = unit4(predict_q(q, w, dt));
        }
        // correct
        if let Some(z) = z {
            let (mut sm, mut c) = ([[0.0; 3]; 3], [[0.0; 3]; 4]); // innovation covariance, state-measurement covariance
            let predicted;
            if unscented {
                let xs = points(q, p);
                let hs: Vec<[f64; 3]> = xs.iter().map(|x| gravity_of(*x)).collect();
                predicted = [0, 1, 2].map(|r| hs.iter().map(|h| h[r]).sum::<f64>() / 8.0);
                for (x, h) in xs.iter().zip(&hs) {
                    for i in 0..3 { for j in 0..3 { sm[i][j] += (h[i] - predicted[i]) * (h[j] - predicted[j]) / 8.0; } }
                    for i in 0..4 { for j in 0..3 { c[i][j] += (x[i] - q[i]) * (h[j] - predicted[j]) / 8.0; } }
                }
            } else {
                let [a, b, cc, d] = q;
                let h = [[-2.0 * cc, 2.0 * d, -2.0 * a, 2.0 * b], [2.0 * b, 2.0 * a, 2.0 * d, 2.0 * cc], [2.0 * a, -2.0 * b, -2.0 * cc, 2.0 * d]];
                predicted = gravity_of(q);
                for i in 0..4 { for j in 0..3 { c[i][j] = (0..4).map(|k| p[i][k] * h[j][k]).sum(); } }
                for i in 0..3 { for j in 0..3 { sm[i][j] = (0..4).map(|k| h[i][k] * c[k][j]).sum(); } }
            }
            for i in 0..3 { sm[i][i] += accel_sd * accel_sd; }
            if let Some(inv) = inverse3(sm) {
                let k: [[f64; 3]; 4] = [0, 1, 2, 3].map(|i| [0, 1, 2].map(|j| (0..3).map(|m| c[i][m] * inv[m][j]).sum()));
                for i in 0..4 { q[i] += (0..3).map(|j| k[i][j] * (z[j] - predicted[j])).sum::<f64>(); }
                q = unit4(q);
                // P -= K S Kᵀ  (= K Cᵀ)
                for i in 0..4 { for j in 0..4 { p[i][j] -= (0..3).map(|m| k[i][m] * c[j][m]).sum::<f64>(); } }
                for i in 0..4 { for j in 0..i { let v = 0.5 * (p[i][j] + p[j][i]); p[i][j] = v; p[j][i] = v; } }
            }
        }
        let out = Quaternion { w: q[0] as f32, x: q[1] as f32, y: q[2] as f32, z: q[3] as f32 };
        attitudes.push(AttitudeEstimate { timestamp_sec: s.timestamp_sec, quaternion: out, euler_deg: out.to_euler_deg(), uncertainty_deg: None });
    }
    let final_attitude = attitudes.last().map(|a| a.quaternion).unwrap_or(start);
    AHRSOutput { output_id, algorithm: if unscented { AHRSAlgorithm::UKF } else { AHRSAlgorithm::EKF }, sample_count: samples.len() as u32, attitudes, final_attitude, rms_gyro_bias: None, converged: None, convergence_time_sec: None }
}

/// Mahony complementary filter on SO(3): the accelerometer's direction corrects the gyroscope through a PI term. Gains are the caller's.
fn mahony(samples: &[IMUSample], sample_rate_hz: f32, kp: f32, ki: f32, initial: Quaternion, output_id: u64) -> AHRSOutput {
    let dt = 1.0 / sample_rate_hz;
    let mut q = initial.normalize();
    let mut integral = [0.0f32; 3];
    let mut attitudes = Vec::with_capacity(samples.len());
    for s in samples {
        let mut w = s.gyro;
        let n = s.accel.iter().map(|a| a * a).sum::<f32>().sqrt();
        if n > 0.0 {
            let a = s.accel.map(|v| v / n);
            let v = [2.0 * (q.x * q.z - q.w * q.y), 2.0 * (q.w * q.x + q.y * q.z), q.w * q.w - q.x * q.x - q.y * q.y + q.z * q.z];
            let e = [a[1] * v[2] - a[2] * v[1], a[2] * v[0] - a[0] * v[2], a[0] * v[1] - a[1] * v[0]];
            for k in 0..3 { integral[k] += ki * e[k] * dt; w[k] += kp * e[k] + integral[k]; }
        }
        let dq = q.multiply(&Quaternion { w: 0.0, x: w[0], y: w[1], z: w[2] });
        q = Quaternion { w: q.w + 0.5 * dq.w * dt, x: q.x + 0.5 * dq.x * dt, y: q.y + 0.5 * dq.y * dt, z: q.z + 0.5 * dq.z * dt }.normalize();
        attitudes.push(AttitudeEstimate { timestamp_sec: s.timestamp_sec, quaternion: q, euler_deg: q.to_euler_deg(), uncertainty_deg: None });
    }
    AHRSOutput { output_id, algorithm: AHRSAlgorithm::Mahony, sample_count: samples.len() as u32, attitudes, final_attitude: q, rms_gyro_bias: None, converged: None, convergence_time_sec: None }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; }
        else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() {
        eprintln!("Usage: imu_sensing --input '<json>'");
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
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): real.rs WIRED — its native handler (FuseOrientation) was written (c5af961) but the module was never declared, so the
    // action this crate's own messages point to could not run. It answers only its own action types; everything else falls through to the typed dispatch.
    if let Some(out) = real::try_handle(&input_json) { println!("{}", out); return; }
    // RAW-DATA DESIGN LADDER (2026-10-16): see radar/main.rs for the full
    // rationale — refuse a text-only IMU mention (no real data source)
    // cleanly, before the generic parse produces a raw serde error.
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let is_analyze = probe.get("type").and_then(|t| t.as_str()) == Some("Analyze");
        let has_data = probe.get("data").map(|d| !d.is_null()).unwrap_or(false);
        if is_analyze && !has_data {
            println!(
                "{}",
                serde_json::json!({"success": false, "error": "No raw IMU data provided — this call appears to be a text-only mention with no attached data file; real IMU analysis requires an actual data file"})
            );
            std::process::exit(1);
        }
    }
    let input: IMUModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {}", e)}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())),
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

/// READ from the dataset's own publication, not judged: EuRoC MAV (Burri et al. 2016) states an Analog Devices ADIS16448; TUM VI (Schubert et al. 2018) states a Bosch BMI160. Any other format states no model here.
fn benchmark_sensor_model(format: &BenchmarkFormat) -> IMUSensorModel {
    match format { BenchmarkFormat::EuRoC => IMUSensorModel::Custom("ADIS16448".to_string()), BenchmarkFormat::TUM_VI => IMUSensorModel::BMI160, _ => IMUSensorModel::Unknown }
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

const STEP_BASIS: &str = "peaks of |acceleration| above the midpoint of the recording's median and 95th percentile, at least 0.6 of the recording's own autocorrelation period apart; no steps unless a period between 0.25 s and 2 s exceeds 4/sqrt(n) autocorrelation";

/// 2026-12-17 (call-site row 156): step peaks calibrated on the recording (was a constant 10.5 m/s^2 threshold and a constant 0.3 s gap, and the loop bound underflowed on a short recording).
/// None = not measurable (no rate, or fewer than two periods of the shortest step). Some(empty) = measured, no periodic motion. See `STEP_BASIS` for the rule.
fn step_peaks(mag: &[f32], rate: f32) -> Option<Vec<usize>> {
    let n = mag.len();
    if !(rate > 0.0) || !rate.is_finite() || mag.iter().any(|v| !v.is_finite()) { return None; }
    let lag_min = ((0.25 * rate).round() as usize).max(2);
    let lag_max = ((2.0 * rate).round() as usize).min(n / 2);
    if lag_max <= lag_min + 1 { return None; }
    let mean = mag.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let x: Vec<f64> = mag.iter().map(|v| *v as f64 - mean).collect();
    let energy: f64 = x.iter().map(|v| v * v).sum();
    if energy <= 1e-9 * n as f64 { return Some(Vec::new()); }
    let r: Vec<f64> = (0..=lag_max + 1).map(|l| if l + 1 < lag_min || l >= n { 0.0 } else { x[..n - l].iter().zip(&x[l..]).map(|(a, b)| a * b).sum::<f64>() / energy * n as f64 / (n - l) as f64 }).collect();
    let floor = 4.0 / (n as f64).sqrt();
    let maxima: Vec<usize> = (lag_min..=lag_max).filter(|&l| r[l] >= r[l - 1] && r[l] >= r[l + 1] && r[l] > floor).collect();
    let best = maxima.iter().map(|&l| r[l]).fold(f64::NEG_INFINITY, f64::max);
    let Some(period) = maxima.into_iter().find(|&l| r[l] >= 0.5 * best) else { return Some(Vec::new()) };
    let mut sorted = mag.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let gate = 0.5 * (sorted[n / 2] + sorted[(n - 1) * 95 / 100]);
    let apart = (period * 6 / 10).max(1);
    let mut cands: Vec<usize> = (1..n - 1).filter(|&i| mag[i] > gate && mag[i] >= mag[i - 1] && mag[i] > mag[i + 1]).collect();
    cands.sort_by(|a, b| mag[*b].total_cmp(&mag[*a]));
    let mut taken = std::collections::BTreeSet::new();
    for i in cands {
        if taken.range(i.saturating_sub(apart - 1)..i + apart).next().is_none() { taken.insert(i); }
    }
    Some(taken.into_iter().collect())
}

#[cfg(test)]
mod step_peak_tests {
    use super::step_peaks;
    fn wave(n: usize, rate: f32, hz: f32, amp: f32) -> Vec<f32> { (0..n).map(|i| 9.81 + amp * (2.0 * std::f32::consts::PI * hz * i as f32 / rate).sin()).collect() }
    #[test] fn a_two_hertz_walk_of_ten_seconds_has_twenty_steps() { let p = step_peaks(&wave(1000, 100.0, 2.0, 2.0), 100.0).unwrap(); assert!((19..=21).contains(&p.len()), "{}", p.len()); }
    #[test] fn a_gentle_walk_below_the_old_constant_threshold_is_still_counted() { let p = step_peaks(&wave(1000, 100.0, 2.0, 0.4), 100.0).unwrap(); assert!((19..=21).contains(&p.len()), "{}", p.len()); }
    #[test] fn a_still_sensor_has_no_steps() { assert_eq!(step_peaks(&vec![9.81; 1000], 100.0), Some(vec![])); }
    #[test] fn a_recording_too_short_is_not_measurable() { assert_eq!(step_peaks(&wave(20, 100.0, 2.0, 2.0), 100.0), None); assert_eq!(step_peaks(&wave(1000, 100.0, 2.0, 2.0), 0.0), None); }
}

/// Samples of a delimited text file by the DECLARED columns and units (converted to m/s², rad/s; magnetometer as written). A first line
/// whose cells are not numbers is the header; any other unreadable row is an error naming its line, never skipped.
fn read_csv_samples(path: &str, t_col: usize, a_cols: [usize; 3], g_cols: [usize; 3], m_cols: Option<[usize; 3]>, a_unit: &AccelUnit, g_unit: &GyroUnit) -> Result<Vec<IMUSample>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let a_scale: f64 = match a_unit { AccelUnit::MetersPerSecondSquared => 1.0, AccelUnit::G_Force => 9.80665, AccelUnit::MG => 9.80665e-3 };
    let g_scale: f64 = match g_unit { GyroUnit::RadiansPerSecond => 1.0, GyroUnit::DegreesPerSecond => std::f64::consts::PI / 180.0 };
    let mut out: Vec<IMUSample> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() { continue; }
        let cells: Vec<&str> = line.split(|c| c == ',' || c == ';' || c == '\t').map(str::trim).collect();
        let num = |c: usize| cells.get(c).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
        let three = |c: [usize; 3], k: f64| -> Option<[f32; 3]> { Some([(num(c[0])? * k) as f32, (num(c[1])? * k) as f32, (num(c[2])? * k) as f32]) };
        match (num(t_col), three(a_cols, a_scale), three(g_cols, g_scale)) {
            (Some(t), Some(accel), Some(gyro)) => out.push(IMUSample { sample_id: out.len() as u64 + 1, timestamp_sec: t, accel, gyro, mag: m_cols.and_then(|c| three(c, 1.0)), ..Default::default() }),
            _ if n == 0 => {}
            _ => return Err(format!("{path}: line {} has no number in a declared column", n + 1)),
        }
    }
    if out.len() < 2 { return Err(format!("{path}: fewer than two samples")); }
    Ok(out)
}

/// Samples whose timestamps do not advance take them from the declared rate.
fn stamped(samples: &[IMUSample], rate_hz: f32) -> Result<Vec<IMUSample>, String> {
    if samples.len() < 2 { return Err("fewer than two samples".to_string()); }
    let mut out = samples.to_vec();
    if out.windows(2).all(|w| w[1].timestamp_sec <= w[0].timestamp_sec) {
        if !(rate_hz > 0.0) { return Err("the samples state no times and no positive sample rate".to_string()); }
        for (i, s) in out.iter_mut().enumerate() { s.timestamp_sec = i as f64 / rate_hz as f64; }
    }
    Ok(out)
}

/// A file in the layout the CSVFile source documents: timestamp, ax, ay, az, gx, gy, gz [, mx, my, mz] in seconds, m/s² and rad/s.
fn read_documented_csv(path: &str) -> Result<Vec<IMUSample>, String> {
    let columns = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?.lines().next().map_or(0, |l| l.split(|c| c == ',' || c == ';' || c == '\t').count());
    read_csv_samples(path, 0, [1, 2, 3], [4, 5, 6], (columns >= 10).then_some([7, 8, 9]), &AccelUnit::MetersPerSecondSquared, &GyroUnit::RadiansPerSecond)
}

/// EuRoC / TUM-VI: `<root>/<sequence>/mav0/imu0/data.csv` = time [ns], angular rate xyz [rad/s], specific force xyz [m/s²].
/// KITTI raw: `<root>/<sequence>/oxts/{timestamps.txt, data/*.txt}` (30 fields: ax ay az are 12–14, wx wy wz 18–20, counted from 1).
fn read_benchmark(root: &str, sequence: &str, format: &BenchmarkFormat) -> Result<Vec<IMUSample>, String> {
    let base = std::path::Path::new(root).join(sequence);
    let text = |p: &std::path::Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let num = |v: Option<&str>, what: &str| v.and_then(|x| x.trim().parse::<f64>().ok()).filter(|x| x.is_finite()).ok_or_else(|| format!("{what}: missing number"));
    let mut out: Vec<IMUSample> = Vec::new();
    let mut push = |t: f64, a: [f64; 3], g: [f64; 3]| out.push(IMUSample { sample_id: out.len() as u64 + 1, timestamp_sec: t, accel: a.map(|v| v as f32), gyro: g.map(|v| v as f32), ..Default::default() });
    match format {
        BenchmarkFormat::EuRoC | BenchmarkFormat::TUM_VI => {
            let path = [base.join("mav0/imu0/data.csv"), base.join("imu0/data.csv")].into_iter().find(|p| p.exists()).ok_or_else(|| format!("{}: no mav0/imu0/data.csv", base.display()))?;
            for (n, line) in text(&path)?.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
                let c: Vec<&str> = line.split(',').collect();
                let at = |i: usize| num(c.get(i).copied(), &format!("{} line {}", path.display(), n + 1));
                push(at(0)? / 1e9, [at(4)?, at(5)?, at(6)?], [at(1)?, at(2)?, at(3)?]);
            }
        }
        BenchmarkFormat::KITTI => {
            let oxts = base.join("oxts");
            let times: Vec<f64> = text(&oxts.join("timestamps.txt"))?.lines().filter(|l| !l.trim().is_empty()).map(|l| {
                // "2011-09-26 13:02:25.964389445": seconds of the day, with days counted from the date's day number
                let (date, clock) = l.trim().split_once(' ').ok_or_else(|| format!("bad timestamp '{l}'"))?;
                let day = num(date.rsplit('-').next(), l)?;
                let mut hms = clock.split(':');
                Ok::<f64, String>(day * 86400.0 + num(hms.next(), l)? * 3600.0 + num(hms.next(), l)? * 60.0 + num(hms.next(), l)?)
            }).collect::<Result<_, _>>()?;
            for (i, t) in times.iter().enumerate() {
                let p = oxts.join(format!("data/{i:010}.txt"));
                let line = text(&p)?;
                let c: Vec<&str> = line.split_whitespace().collect();
                let at = |k: usize| num(c.get(k - 1).copied(), &p.display().to_string());
                push(*t, [at(12)?, at(13)?, at(14)?], [at(18)?, at(19)?, at(20)?]);
            }
        }
        other => return Err(format!("benchmark format {other:?} is not read; nothing was analysed")),
    }
    if out.len() < 2 { return Err("fewer than two samples".to_string()); }
    Ok(out)
}

/// The requested steps over samples read from a file, with the native routines. The sample rate is the file's own (median time step).
#[allow(clippy::too_many_arguments)]
fn analyze_samples(executor: &PipelineExecutor, source: &str, samples: &[IMUSample], fusion: bool, classify: bool, events: bool, trajectory: bool, vibration: bool) -> Result<IMUAnalysisResult, String> {
    let mut steps: Vec<f64> = samples.windows(2).map(|w| w[1].timestamp_sec - w[0].timestamp_sec).filter(|d| *d > 0.0).collect();
    steps.sort_by(f64::total_cmp);
    let dt = *steps.get(steps.len() / 2).ok_or_else(|| "timestamps do not increase: the sample rate is unknown".to_string())?;
    let rate = (1.0 / dt) as f32;
    let n = samples.len() as f64;
    let stats = |get: &dyn Fn(&IMUSample) -> [f32; 3]| -> ([f32; 3], [f32; 3]) {
        let (mut mean, mut std) = ([0f32; 3], [0f32; 3]);
        for a in 0..3 {
            let m = samples.iter().map(|s| get(s)[a] as f64).sum::<f64>() / n;
            mean[a] = m as f32;
            std[a] = (samples.iter().map(|s| (get(s)[a] as f64 - m).powi(2)).sum::<f64>() / n).sqrt() as f32;
        }
        (mean, std)
    };
    let (accel_mean, accel_std) = stats(&|s| s.accel);
    let (gyro_mean, gyro_std) = stats(&|s| s.gyro);
    let norm = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut r = IMUAnalysisResult {
        analysis_id: executor.generate_id(),
        source_description: format!("CSV: {source}"),
        sample_count: samples.len() as u32,
        sample_rate_hz: rate,
        duration_sec: (samples.last().map(|s| s.timestamp_sec).unwrap_or(0.0) - samples[0].timestamp_sec) as f32,
        accel_mean, accel_std, gyro_mean, gyro_std,
        peak_accel_g: samples.iter().map(|s| norm(s.accel) / 9.80665).fold(0.0, f32::max),
        peak_gyro_dps: samples.iter().map(|s| norm(s.gyro).to_degrees()).fold(0.0, f32::max),
        estimated_gravity: accel_mean,
        ..Default::default()
    };
    let attitude = (fusion || trajectory).then(|| executor.madgwick_ahrs(samples, rate, 0.1, Quaternion::identity()));
    if trajectory {
        r.trajectory = Some(executor.integrate_trajectory(samples, rate, &PlatformState { orientation: Quaternion::identity(), ..Default::default() }, attitude.as_ref(), true));
    }
    if fusion { r.ahrs_output = attitude; }
    if events {
        let (count, stride) = executor.count_steps(samples, rate);
        r.step_count = count;
        r.stride_length_m = stride;
        r.shock_events = executor.detect_shock_events(samples, rate, 2.0);
    }
    if vibration {
        let accel: Vec<[f32; 3]> = samples.iter().map(|s| s.accel).collect();
        let spectrum = executor.compute_vibration_psd(&accel, rate, &VibrationAxis::Total);
        // the recording's own figures, from that spectrum (2026-12-14: left empty beside it)
        r.overall_grms = Some(spectrum.grms);
        r.dominant_vibration_freq_hz = Some(spectrum.peak_freq_hz);
        r.vibration_spectra = vec![spectrum];
    }
    if classify { eprintln!("IMU: motion classification is a model call (ClassifyMotion); a file read does not run it"); }
    Ok(r)
}

fn mz_fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len(); let mut j = 0usize;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j ^= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2;
    while len <= n { let ang = -2.0 * std::f64::consts::PI / len as f64; let (wr, wi) = (ang.cos(), ang.sin()); let mut i = 0;
        while i < n { let (mut cr, mut ci) = (1.0f64, 0.0f64); for k in 0..len / 2 { let (a, b) = (i + k, i + k + len / 2); let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr); re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti; let nr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = nr; } i += len; }
        len <<= 1; }
}
/// IMU spans: sample rate and its irregularity (dt CV), mean |accel| (gravity included), dynamic accel RMS/peak (|a| minus its span mean), gyro RMS/peak, jerk RMS, dominant frequency and spectral centroid of the dynamic accel (Hann FFT; only reported when sampling is uniform, dt CV < 0.1).
fn measure_imu(samples: &[IMUSample], items: &[MeasureSpan]) -> serde_json::Value {
    let mut out = Vec::new();
    for it in items {
        let s: Vec<&IMUSample> = samples.iter().filter(|x| x.timestamp_sec >= it.start_s && x.timestamp_sec < it.end_s).collect();
        if s.len() < 8 { out.push(serde_json::json!({ "id": it.id, "status": "too_short", "n": s.len() })); continue; }
        let dts: Vec<f64> = s.windows(2).map(|w| w[1].timestamp_sec - w[0].timestamp_sec).collect();
        let dt_mean = dts.iter().sum::<f64>() / dts.len() as f64;
        let dt_cv = if dt_mean > 0.0 { (dts.iter().map(|d| (d - dt_mean).powi(2)).sum::<f64>() / dts.len() as f64).sqrt() / dt_mean } else { f64::NAN };
        let rate = if dt_mean > 0.0 { 1.0 / dt_mean } else { f64::NAN };
        let mag = |v: &[f32; 3]| ((v[0] as f64).powi(2) + (v[1] as f64).powi(2) + (v[2] as f64).powi(2)).sqrt();
        let a: Vec<f64> = s.iter().map(|x| mag(&x.accel)).collect(); let g: Vec<f64> = s.iter().map(|x| mag(&x.gyro)).collect();
        let am = a.iter().sum::<f64>() / a.len() as f64; let dynv: Vec<f64> = a.iter().map(|x| x - am).collect();
        let rms = |v: &[f64]| if v.is_empty() { f64::NAN } else { (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt() };
        let peak = |v: &[f64]| v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let jerk: Vec<f64> = a.windows(2).zip(dts.iter()).map(|(w, dt)| if *dt > 0.0 { (w[1] - w[0]) / dt } else { 0.0 }).collect();
        let uniform = dt_cv.is_finite() && dt_cv < 0.1; let (mut dom, mut cen) = (None, None);
        if uniform {
            let mut n = 1usize; while n * 2 <= dynv.len() { n *= 2; }
            let mut re: Vec<f64> = (0..n).map(|i| dynv[i] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos())).collect(); let mut im = vec![0.0f64; n];
            mz_fft(&mut re, &mut im);
            let ps: Vec<f64> = (1..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect(); let tot: f64 = ps.iter().sum();
            if tot > 0.0 { let k = ps.iter().enumerate().max_by(|x, y| x.1.partial_cmp(y.1).unwrap_or(std::cmp::Ordering::Equal)).map(|(i, _)| i + 1).unwrap_or(1); dom = Some(k as f64 * rate / n as f64); cen = Some(ps.iter().enumerate().map(|(i, p)| (i + 1) as f64 * rate / n as f64 * p).sum::<f64>() / tot); }
        }
        out.push(serde_json::json!({ "id": it.id, "status": "ok", "n": s.len(), "duration_s": s[s.len() - 1].timestamp_sec - s[0].timestamp_sec, "sample_rate_hz": rate, "dt_cv": dt_cv, "uniform_sampling": uniform, "accel_mean_ms2": am, "accel_dynamic_rms_ms2": rms(&dynv), "accel_dynamic_peak_ms2": peak(&dynv), "gyro_rms_rads": rms(&g), "gyro_peak_rads": peak(&g), "jerk_rms_ms3": rms(&jerk), "dominant_freq_hz": dom, "spectral_centroid_hz": cen }));
    }
    serde_json::json!({ "spans": out, "method": "magnitude of the 3-axis vectors; spectrum = Hann-windowed radix-2 FFT of the dynamic accel magnitude (largest power-of-two prefix of the span); frequencies need uniform sampling (dt CV below 0.1) and are otherwise null" })
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(IMUModalityOutput { success: true, ahrs_output: Some(AHRSOutput::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.ahrs_output.is_some(), true);
        assert!(results_as_analysis(IMUModalityOutput { success: false, ahrs_output: Some(AHRSOutput::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(IMUModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }

    // ── EstimateJointAngle (2026-12-11) — hand-derived expectations ──

    /// A static segment stream: the accelerometer reads the UP direction in the sensor frame
    /// (the support reaction), the segment held at `tilt_deg` from vertical about +Z, no rotation.
    fn static_stream(tilt_deg: f32, n: usize) -> Vec<IMUSample> {
        let r = tilt_deg.to_radians();
        let accel = [STANDARD_GRAVITY_M_S2 * r.cos(), STANDARD_GRAVITY_M_S2 * r.sin(), 0.0];
        (0..n).map(|i| IMUSample {
            sample_id: i as u64,
            timestamp_sec: i as f64 * 0.01,
            accel,
            gyro: [0.0; 3],
            ..Default::default()
        }).collect()
    }

    fn run_joint_angle(input: IMUModalityAction) -> IMUModalityOutput {
        let rt = tokio::runtime::Runtime::new().expect("test runtime");
        rt.block_on(execute_action(input)).expect("the arm answers")
    }

    #[test]
    fn v3_helpers_and_tilt_match_hand_derived_angles() {
        assert_eq!(v3_cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(v3_dot([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
        // a zero-norm vector (free fall) and non-finite components have no direction — None by rule
        assert!(v3_normalized([0.0, 0.0, 0.0]).is_none());
        assert!(v3_normalized([f32::NAN, 1.0, 0.0]).is_none());
        // the sagittal default flexion axis of an x-longitudinal segment is +z
        assert_eq!(default_flexion_axis([1.0, 0.0, 0.0]), Some([0.0, 0.0, 1.0]));
        // a segment whose up-vector sits 30° from the longitudinal axis in the sagittal plane: τ = atan2(sin30, cos30) = 30°
        let c30 = 30.0f32.to_radians().cos();
        let s30 = 30.0f32.to_radians().sin();
        let tau = signed_tilt_rad([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [c30, s30, 0.0]).to_degrees();
        assert!((tau - 30.0).abs() < 1e-4, "tilt was {tau}");
        // τ/(τ+dt): the classic ≈0.98 at τ = 0.5 s and 100 Hz
        let alpha = complementary_alpha(0.5, 0.01);
        assert!((alpha - 0.5 / 0.51).abs() < 1e-6, "alpha was {alpha}");
    }

    #[test]
    fn static_pair_thirty_degrees_measures_thirty() {
        // thigh vertical (0°), shank held at 30° about the mediolateral axis: every sample reads 30°,
        // because the filter fixes on the first in-band accelerometer sample and the held direction is constant.
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: static_stream(0.0, 4),
            distal_samples: static_stream(30.0, 4),
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: None,
            joint_id: Some("left_knee".into()),
            proximal_segment: Some("left_thigh".into()),
            distal_segment: Some("left_shank".into()),
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: None,
            filter_cutoff_hz: None,
        };
        let out = run_joint_angle(input);
        assert!(out.success);
        let est = out.joint_angle_estimate.expect("a static pair yields a joint angle");
        assert_eq!(est.joint_id, "left_knee"); // the input's own name, not "joint_0"
        assert_eq!(est.angles_deg.len(), 4); // every sample, nothing truncated
        for s in &est.angles_deg {
            assert!((s.angle_deg - 30.0).abs() < 1e-3, "angle was {}", s.angle_deg);
            let a = s.angles_3d_deg.expect("per-sample tilts are reported");
            assert!(a[0].abs() < 1e-3 && (a[1] - 30.0).abs() < 1e-3, "tilts were [{}, {}]", a[0], a[1]);
        }
        assert!((est.mean_angle_deg - 30.0).abs() < 1e-3);
        assert!((est.range_of_motion_deg - 0.0).abs() < 1e-3);
        assert!(est.peak_angular_velocity_deg_per_sec.abs() < 1e-3);
        let qr = out.query_result.expect("the arm reports its basis");
        assert_eq!(qr["joint_id_input"].as_str(), Some("left_knee"));
        assert!(qr["basis"].as_str().expect("a basis string").contains("complementary filter"));
        assert_eq!(qr["complementary_filter"]["tau_sec"].as_f64(), Some(0.5));
    }

    #[test]
    fn moving_joint_zero_fortyfive_zero_peaks_once() {
        // distal tilt 0° for 5 samples, 45° for 5, 0° for 5; proximal 0° throughout. The cut-off is
        // chosen so α = τ/(τ+dt) = 0.5 exactly (τ = dt = 0.01 s): while the accelerometer holds a
        // direction the up-vector bisects toward it each sample (equal-length vectors), so the tilt
        // series is 0,0,0,0,0, 22.5, 33.75, 39.375, 42.1875, 43.59375, 21.796875, 10.8984375, 5.44921875,
        // 2.724609375, 1.3623046875 (φ ← (φ+45)/2, then (φ+0)/2). One peak: 43.59375° at sample 9.
        // (2026-12-12: the implementing agent's own arithmetic slipped from the fourth step on — 41.875, 43.4375 —
        // and the assertions below would have failed on a correct arm; recomputed by the coordinating agent.)
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: static_stream(0.0, 15),
            distal_samples: {
                let mut v = Vec::new();
                v.extend(static_stream(0.0, 5));
                v.extend(static_stream(45.0, 5));
                v.extend(static_stream(0.0, 5));
                v
            },
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: None,
            joint_id: None,
            proximal_segment: None,
            distal_segment: None,
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: None,
            filter_cutoff_hz: Some(100.0 / (2.0 * std::f32::consts::PI)), // τ = 1/(2πf) = 0.01 s
        };
        let out = run_joint_angle(input);
        let est = out.joint_angle_estimate.expect("a moving pair yields a joint angle");
        assert_eq!(est.angles_deg.len(), 15);
        assert!(est.angles_deg[4].angle_deg.abs() < 1e-3, "still 0 before the move: {}", est.angles_deg[4].angle_deg);
        assert!((est.angles_deg[5].angle_deg - 22.5).abs() < 5e-3, "first 45° sample: {}", est.angles_deg[5].angle_deg);
        assert!((est.angles_deg[9].angle_deg - 43.59375).abs() < 5e-3, "last 45° sample: {}", est.angles_deg[9].angle_deg);
        assert!((est.range_of_motion_deg - 43.59375).abs() < 5e-3, "ROM was {}", est.range_of_motion_deg);
        // the fastest joint change is 0° → 22.5° in one 0.01 s step = 2250 °/s (into the move)
        assert!((est.peak_angular_velocity_deg_per_sec - 2250.0).abs() < 2.0, "peak vel was {}", est.peak_angular_velocity_deg_per_sec);
        let qr = out.query_result.expect("the arm reports its basis");
        let peaks = qr["peak_flexion_instants"].as_array().expect("peaks reported");
        assert_eq!(peaks.len(), 1, "exactly one peak flexion instant");
        assert_eq!(peaks[0]["sample_index"].as_u64(), Some(9));
        assert!((peaks[0]["angle_deg"].as_f64().expect("peak angle") - 43.59375).abs() < 5e-3);
        assert_eq!(qr["min_angle_deg"].as_f64().map(|v| v.abs() < 1e-3), Some(true));
        assert!((qr["max_at_sec"].as_f64().expect("the maximum's timestamp") - 0.09).abs() < 1e-6);
        // the input named neither joint nor segments: the output says so instead of inventing names
        assert!(qr["joint_id_input"].is_null());
        assert_eq!(qr["joint_id_used"].as_str(), Some("unnamed (the input carried no joint_id)"));
    }

    #[test]
    fn flexion_sign_and_initial_angle_zero_reference_apply_as_stated() {
        // the same static 30° pair; the input states flexion_sign = −1 and initial_angle_deg = 10°:
        // base angle = −1 × (30 − 0) = −30°, offset = 10 − (−30) = +40°, so every sample reads 10°.
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: static_stream(0.0, 3),
            distal_samples: static_stream(30.0, 3),
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: Some(10.0),
            joint_id: Some("right_knee".into()),
            proximal_segment: None,
            distal_segment: None,
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: Some(-1.0),
            filter_cutoff_hz: None,
        };
        let out = run_joint_angle(input);
        let est = out.joint_angle_estimate.expect("a joint angle");
        assert_eq!(est.angles_deg.len(), 3);
        for s in &est.angles_deg {
            assert!((s.angle_deg - 10.0).abs() < 1e-3, "angle was {}", s.angle_deg);
        }
        let qr = out.query_result.expect("the arm reports its basis");
        let off = qr["zero_offset_deg_applied"].as_f64().expect("the applied offset is reported");
        assert!((off - 40.0).abs() < 1e-3, "offset was {off}");
        assert_eq!(qr["initial_angle_deg_input"].as_f64(), Some(10.0));
    }

    #[test]
    fn zero_norm_and_nonfinite_gyro_follow_the_stated_rules() {
        // proximal: sample 0 is free fall (‖a‖ = 0 → no direction, by rule), sample 1 carries a
        // non-finite gyroscope (orientation held, counted), samples 1-2 are vertical.
        // distal: all three samples vertical. The first joint fix is sample 1, so the series has
        // 2 samples — nothing is invented for sample 0, and both rejections are counted.
        let mut prox = static_stream(0.0, 3);
        prox[0].accel = [0.0; 3];
        prox[1].gyro = [f32::NAN; 3];
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: prox,
            distal_samples: static_stream(0.0, 3),
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: None,
            joint_id: None,
            proximal_segment: None,
            distal_segment: None,
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: None,
            filter_cutoff_hz: None,
        };
        let out = run_joint_angle(input);
        let est = out.joint_angle_estimate.expect("a joint angle from sample 1 on");
        assert_eq!(est.angles_deg.len(), 2);
        let qr = out.query_result.expect("the arm reports its basis");
        assert_eq!(qr["first_fix_sample"]["proximal"].as_u64(), Some(1));
        assert_eq!(qr["first_fix_sample"]["distal"].as_u64(), Some(0));
        assert_eq!(qr["n_accel_rejected"]["proximal"].as_u64(), Some(1));
        assert_eq!(qr["n_gyro_rejected"]["proximal"].as_u64(), Some(1));
    }

    #[test]
    fn an_empty_distal_stream_reports_the_proximal_series_and_states_the_absence() {
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: static_stream(12.0, 3),
            distal_samples: vec![],
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: None,
            joint_id: Some("knee".into()),
            proximal_segment: Some("left_thigh".into()),
            distal_segment: Some("left_shank".into()),
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: None,
            filter_cutoff_hz: None,
        };
        let out = run_joint_angle(input);
        assert!(out.success);
        assert!(out.joint_angle_estimate.is_none()); // no joint angle exists — none is invented
        let qr = out.query_result.expect("the arm reports its basis");
        assert_eq!(qr["no_joint_angle"].as_bool(), Some(true));
        // the work the remaining data allows: the proximal tilt series in full (3 samples at 12°)
        let segs = qr["segments_computed"].as_array().expect("the fixed segment's series is reported");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0]["segment"].as_str(), Some("left_thigh"));
        assert_eq!(segs[0]["n_samples"].as_u64(), Some(3));
        assert!((segs[0]["mean_tilt_deg"].as_f64().expect("the tilt mean") - 12.0).abs() < 1e-3);
        let absent = qr["absent"].as_array().expect("absent values are stated");
        assert_eq!(absent.len(), 1);
        assert_eq!(absent[0]["value"].as_str(), Some("the distal segment's orientation"));
        assert_eq!(absent[0]["reason"].as_str(), Some("the distal stream is empty"));
    }

    #[test]
    fn a_joint_fix_beyond_the_paired_window_is_absent_with_reason() {
        // proximal: 8 samples, the first 5 in free fall, so it fixes at sample 5;
        // distal: only 3 samples, fixed from 0. Pairing is by index over the shorter stream
        // (3 samples), so no paired sample has both orientations — the joint angle is absent with
        // that reason, and both segments' tilt series are still returned.
        let mut prox = static_stream(0.0, 8);
        for s in prox.iter_mut().take(5) { s.accel = [0.0; 3]; }
        let input = IMUModalityAction::EstimateJointAngle {
            proximal_samples: prox,
            distal_samples: static_stream(0.0, 3),
            sample_rate_hz: 100.0,
            joint_type: JointType::Hinge,
            initial_angle_deg: None,
            joint_id: None,
            proximal_segment: None,
            distal_segment: None,
            proximal_longitudinal_axis: None,
            distal_longitudinal_axis: None,
            flexion_axis: None,
            flexion_sign: None,
            filter_cutoff_hz: None,
        };
        let out = run_joint_angle(input);
        assert!(out.success);
        assert!(out.joint_angle_estimate.is_none());
        let qr = out.query_result.expect("the arm reports its basis");
        assert_eq!(qr["no_joint_angle"].as_bool(), Some(true));
        assert_eq!(qr["segments_computed"].as_array().map(Vec::len), Some(2));
        let absent = qr["absent"].as_array().expect("absent values are stated");
        assert!(absent.iter().any(|a| a["value"].as_str() == Some("the joint angle series")));
        assert!(qr["complementary_filter"]["parameter_source"].as_str().expect("the parameter's source is named").contains("chosen"));
    }
}

#[cfg(test)]
mod mahony_and_bias_tests {
    use super::*;
    #[test]
    fn a_still_tilted_sensor_is_found_and_gravity_alone_gives_no_bias() {
        // rolled 30 degrees: gravity reads (0, g sin30, g cos30)
        let g = 9.81f32;
        let s = IMUSample { accel: [0.0, g * 0.5, g * 0.866_025_4], ..Default::default() };
        let out = mahony(&vec![s; 2000], 100.0, 1.0, 0.0, Quaternion::identity(), 1);
        let euler = out.final_attitude.to_euler_deg();
        assert!(euler.iter().any(|a| (a.abs() - 30.0).abs() < 0.5), "{euler:?}");
        // both Kalman filters find the same tilt, and follow a turn about the level x axis
        for unscented in [false, true] {
            let out = kalman_ahrs(&vec![IMUSample { accel: [0.0, g * 0.5, g * 0.866_025_4], ..Default::default() }; 2000], 100.0, unscented, 0.01, 0.05, Quaternion::identity(), 1);
            let e = out.final_attitude.to_euler_deg();
            assert!((e[0].abs() - 30.0).abs() < 0.5 && e[1].abs() < 0.5, "unscented={unscented} {e:?}");
            let turning: Vec<IMUSample> = (0..=100).map(|i| { let a = 0.5 * i as f32 / 100.0; IMUSample { accel: [0.0, g * a.sin(), g * a.cos()], gyro: [0.5, 0.0, 0.0], ..Default::default() } }).collect();
            let roll = kalman_ahrs(&turning, 100.0, unscented, 0.01, 0.05, Quaternion::identity(), 1).final_attitude.to_euler_deg()[0];
            assert!((roll - 28.65).abs() < 1.5, "unscented={unscented} roll {roll}");
        }
        assert!(static_accel_bias([0.0, 0.0, 9.81], 9.81).iter().all(|b| b.abs() < 1e-6));
        assert!((static_accel_bias([0.0, 0.0, 10.0], 9.81)[2] - 0.19).abs() < 1e-5);
    }
}
