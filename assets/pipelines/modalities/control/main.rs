//! ControlSystems — Pipeline #122
//!
//! Classical and modern control theory: plant modeling, controller design,
//! stability analysis, transfer functions, state-space models, PID tuning,
//! optimal control (LQR/LQG/MPC), adaptive control, feedback/feedforward,
//! system identification, simulation, and verification.
//!
//! DISTINCT FROM:
//!   - Kinematics (121): geometry and motion chains; Control Systems adds
//!     the feedback loop, stability theory, controller synthesis, and
//!     closed-loop dynamics that make systems track and reject disturbances.
//!   - Network Topology (123): communication routing; Control Systems is
//!     the physics-level closed-loop regulation.
//!
//! CROSS-LINKS:
//!   109 (3D)       → robot model ↔ controller (FK/IK feeds plant model)
//!   116 (IMU)      → IMU sensor provides state feedback
//!   121 (Kine)     → kinematic chain is the plant
//!   118 (EM)       → RF link quality affects control loop timing
//!   124 (Radar)    → radar tracks target, feeds guidance controller
//!   125 (Sonar)    → sonar provides AUV navigation feedback
//!   117 (Geo)      → waypoints define reference trajectory
//!   101 (Code)     → control software implementation
//!   105 (Math)     → stability proofs, Lyapunov functions
//!
//! STORAGE: ZSEI containers under /Modalities/ControlSystems/

#[path = "../../shared/matfile.rs"]
#[allow(dead_code)]
mod matfile;   // native MATLAB v5 reader, shared
#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // 2026-12-16: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // 2026-12-16: model-proposed relations and labels are voted on
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/capture.rs"]
mod capture;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ControlModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze a control system description (model, specs, data)
    Analyze {
        data: ControlDataSource,
        analyze_stability: bool,
        analyze_performance: bool,
        analyze_robustness: bool,
        identify_system: bool,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: ControlAnalysisResult,
        project_id: u64,
    },
    /// Update graph with new measurements or design changes
    UpdateGraph {
        graph_id: u64,
        updates: Vec<ControlUpdate>,
        project_id: u64,
    },
    /// Design a controller for a given plant
    DesignController {
        plant_model: PlantModel,
        requirements: ControlRequirements,
        method: ControlDesignMethod,
    },
    /// Tune PID controller parameters
    TunePID {
        plant_model: PlantModel,
        method: PIDTuningMethod,
        performance_spec: PIDPerformanceSpec,
    },
    /// Compute transfer function from state-space model
    StateSpaceToTransferFunction {
        a_matrix: Vec<Vec<f64>>,
        b_matrix: Vec<Vec<f64>>,
        c_matrix: Vec<Vec<f64>>,
        d_matrix: Vec<Vec<f64>>,
    },
    /// Convert transfer function to state-space
    TransferFunctionToStateSpace {
        numerator: Vec<f64>,
        denominator: Vec<f64>,
        form: StateSpaceForm,
    },
    /// Analyze stability of a closed-loop system
    /// 2026-12-11 (register: an invented verdict): the optional fields below are READ — every model the input
    /// and the stored graph carry is analysed, and with no model anywhere the action fails and names what a
    /// stability analysis needs instead of answering `is_stable: false, Unknown` with `success: true`.
    AnalyzeStability {
        system: SystemModel,
        method: StabilityMethod,
        /// The element in the feedback path H of a single loop. Read only with `close_loop = true`; without it
        /// the closure is unity feedback. Absent = unity (never assumed when a loop was not declared).
        #[serde(default)]
        feedback: Option<TransferFunctionModel>,
        /// When true, `system.transfer_function` is the OPEN loop L and the closed-loop characteristic polynomial
        /// D·D_h ± k·N·N_h is analysed. When false the given transfer function is assessed as it stands.
        #[serde(default)]
        close_loop: bool,
        /// Feedback sign: false = negative feedback (the standard convention); true = positive (1 − LH). Read only when `close_loop`.
        #[serde(default)]
        feedback_positive: bool,
        /// Proportional gain swept into the loop before closure (L' = k·L); absent = 1.0 (read, never dropped).
        #[serde(default)]
        loop_gain: Option<f64>,
        /// A stored control graph to read loop models from when the input is thin: PlantNode content parsed as
        /// StateSpaceModel/TransferFunctionModel JSON (the SimulateResponse precedent), ControllerNode kp/ki/kd,
        /// FeedbackLoopNode + Controls/ClosedLoopWith edges.
        #[serde(default)]
        graph_id: Option<u64>,
        /// Root-finding step tolerance for Durand–Kerner (default 1e-13, relative to the coefficient scale).
        #[serde(default)]
        tolerance: Option<f64>,
    },
    /// Compute frequency response (Bode / Nyquist)
    FrequencyResponse {
        system: SystemModel,
        freq_start_rad_s: f64,
        freq_end_rad_s: f64,
        points: u32,
        response_type: FrequencyResponseType,
    },
    /// Simulate system step response
    SimulateResponse {
        graph_id: u64,
        input_type: SimulationInput,
        duration_sec: f64,
        dt_sec: f64,
        initial_state: Option<Vec<f64>>,
        /// Plant to simulate. When absent, a PlantNode whose `content` is a StateSpaceModel JSON is used;
        /// otherwise the action fails honestly (no default plant is ever substituted).
        #[serde(default)]
        state_space: Option<StateSpaceModel>,
    },
    /// Design LQR optimal controller
    DesignLQR {
        a_matrix: Vec<Vec<f64>>,
        b_matrix: Vec<Vec<f64>>,
        q_matrix: Vec<Vec<f64>>,
        r_matrix: Vec<Vec<f64>>,
    },
    /// Design Model Predictive Controller
    DesignMPC {
        plant_model: PlantModel,
        prediction_horizon: u32,
        control_horizon: u32,
        constraints: MPCConstraints,
        objective: MPCObjective,
    },
    /// Identify system from input/output data
    IdentifySystem {
        input_data: Vec<f64>,
        output_data: Vec<f64>,
        dt_sec: f64,
        method: SystemIdentificationMethod,
        model_order: Option<u32>,
    },
    /// Verify control system properties (stability, performance)
    Verify {
        graph_id: u64,
        specifications: Vec<ControlSpecification>,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: ControlGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: ControlSemanticHook,
    },
    /// Export control system products
    ExportProduct {
        graph_id: u64,
        format: ControlExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: ControlDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<ControlOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlDataSource {
    /// MATLAB/Octave .mat or .m file containing system matrices
    MatlabFile {
        file_path: String,
        system_variable: Option<String>,
    },
    /// Simulink model file
    Simulink {
        file_path: String,
        subsystem_path: Option<String>,
    },
    /// Modelica / FMU model
    ModelicaFMU {
        file_path: String,
        model_name: String,
    },
    /// Python control library pickle or numpy arrays
    PythonControl {
        file_path: String,
        format: PythonControlFormat,
    },
    /// Raw state-space matrices (JSON or CSV)
    StateSpaceMatrices {
        a_file: String,
        b_file: String,
        c_file: String,
        d_file: String,
        dt_sec: Option<f64>,  // None = continuous time
    },
    /// Transfer function coefficients (JSON)
    TransferFunctionCoefficients {
        file_path: String,
        is_discrete: bool,
        sample_time: Option<f64>,
    },
    /// Time-series measurement data (input/output pairs)
    TimeSeries {
        file_path: String,
        format: TimeSeriesFormat,
        input_columns: Vec<String>,
        output_columns: Vec<String>,
        sample_rate_hz: f64,
    },
    /// URDF/MJCF robot description (plant = robot)
    RobotDescription {
        file_path: String,
        format: RobotDescriptionFormat,
        end_effector: Option<String>,
    },
    /// ROS2 bag file (recorded sensor/actuator data)
    ROS2Bag {
        file_path: String,
        topics: Vec<String>,
    },
    /// Inline plant model specification
    InlinePlant { plant: PlantModel },
    /// Live telemetry stream
    LiveStream { endpoint: String, protocol: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PythonControlFormat { Pickle, Numpy_NPZ, JSON, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TimeSeriesFormat { CSV, HDF5, Parquet, ROS2_CSV, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RobotDescriptionFormat { URDF, MJCF, SDF, Custom(String) }

// ─────────────────────────────────────────────────────────────────────────────
// CORE MODEL TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlantModel {
    pub plant_id: u64,
    pub name: String,
    pub model_type: PlantModelType,
    pub n_states: u32,
    pub n_inputs: u32,
    pub n_outputs: u32,
    pub is_discrete: bool,
    pub sample_time_sec: Option<f64>,
    pub state_space: Option<StateSpaceModel>,
    pub transfer_functions: Vec<TransferFunctionModel>,
    pub nonlinear_description: Option<String>,
    pub operating_point: Option<OperatingPoint>,
    pub physical_domain: PhysicalDomain,
    pub units: PlantUnits,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PlantModelType {
    #[default] Unknown,
    LinearTimeInvariant,
    LinearTimeVarying,
    Nonlinear,
    PiecewiseAffine,
    HybridSystem,
    DiscreteLTI,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StateSpaceModel {
    pub a_matrix: Vec<Vec<f64>>,     // n_states × n_states
    pub b_matrix: Vec<Vec<f64>>,     // n_states × n_inputs
    pub c_matrix: Vec<Vec<f64>>,     // n_outputs × n_states
    pub d_matrix: Vec<Vec<f64>>,     // n_outputs × n_inputs
    pub state_names: Vec<String>,
    pub input_names: Vec<String>,
    pub output_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TransferFunctionModel {
    pub tf_id: u64,
    pub name: String,
    pub input_index: u32,
    pub output_index: u32,
    pub numerator: Vec<f64>,         // highest power first
    pub denominator: Vec<f64>,
    pub is_discrete: bool,
    pub sample_time: Option<f64>,
    pub poles: Vec<ComplexNumber>,
    pub zeros: Vec<ComplexNumber>,
    pub dc_gain: Option<f64>,
    pub relative_degree: i32,        // degree(denominator) - degree(numerator)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ComplexNumber {
    pub real: f64,
    pub imag: f64,
}

impl ComplexNumber {
    fn magnitude(&self) -> f64 { (self.real * self.real + self.imag * self.imag).sqrt() }
    fn phase_deg(&self) -> f64 { self.imag.atan2(self.real).to_degrees() }
    fn is_stable_pole(&self) -> bool { self.real < 0.0 }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OperatingPoint {
    pub state_equilibrium: Vec<f64>,
    pub input_equilibrium: Vec<f64>,
    pub output_equilibrium: Vec<f64>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhysicalDomain {
    #[default] Generic,
    Mechanical, Electrical, Hydraulic, Thermal, Chemical,
    Robotic, Aerospace, Automotive, ProcessControl,
    PowerElectronics, BioMedical, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlantUnits {
    pub states: Vec<String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StateSpaceForm {
    #[default] Controllable, Observable, Balanced, Jordan, Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// CONTROLLER TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Controller {
    pub controller_id: u64,
    pub name: String,
    pub controller_type: ControllerType,
    pub n_inputs: u32,
    pub n_outputs: u32,
    pub is_discrete: bool,
    pub sample_time_sec: Option<f64>,
    pub parameters: ControllerParameters,
    pub state_space: Option<StateSpaceModel>,
    pub transfer_functions: Vec<TransferFunctionModel>,
    pub design_method: String,
    pub performance_achieved: Option<ClosedLoopPerformance>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ControllerType {
    #[default] Unknown, PID, PI, PD, P, Lead, Lag, LeadLag,
    LQR, LQG, H_Infinity, H_Two, MPC, Adaptive, Sliding_Mode,
    Feedforward, Cascade, Decoupling, Fuzzy, NeuralNetwork,
    GainScheduled, Robust_H_Inf, L1_Adaptive, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControllerParameters {
    // PID parameters
    pub kp: Option<f64>,
    pub ki: Option<f64>,
    pub kd: Option<f64>,
    pub n_filter: Option<f64>,         // derivative filter coefficient
    pub anti_windup: Option<AntiWindupType>,
    pub integral_limit: Option<(f64, f64)>,

    // Lead/Lag parameters
    pub gain: Option<f64>,
    pub zero_rad_s: Option<f64>,
    pub pole_rad_s: Option<f64>,

    // LQR parameters
    pub q_matrix: Option<Vec<Vec<f64>>>,
    pub r_matrix: Option<Vec<Vec<f64>>>,
    pub lqr_gain: Option<Vec<Vec<f64>>>,

    // H-infinity
    pub gamma: Option<f64>,

    // Gain schedule breakpoints
    pub schedule_variable: Option<String>,
    pub schedule_breakpoints: Option<Vec<f64>>,
    pub schedule_gains: Option<Vec<Vec<f64>>>,

    // Generic custom parameters
    pub custom: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AntiWindupType { #[default] None, Clamping, BackCalculation, ConditionalIntegration }

// ─────────────────────────────────────────────────────────────────────────────
// SENSORS AND ACTUATORS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Sensor {
    pub sensor_id: u64,
    pub name: String,
    pub sensor_type: SensorType,
    pub measured_quantity: String,
    pub measurement_range: (f64, f64),
    pub noise_std: f64,
    pub sample_rate_hz: f64,
    pub latency_ms: f64,
    pub transfer_function: Option<TransferFunctionModel>,
    pub quantization_bits: Option<u32>,
    pub cross_modal_source: Option<String>,   // e.g. "imu:116", "radar:124", "sonar:125"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SensorType {
    #[default] Generic, Encoder, IMU, GPS, LiDAR, Camera, ForceTorque,
    PressureTransducer, TemperatureSensor, StrainGauge, Potentiometer,
    Tachometer, Accelerometer, Gyroscope, Magnetometer, Radar, Sonar,
    ProximitySensor, CurrentSensor, VoltageSensor, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Actuator {
    pub actuator_id: u64,
    pub name: String,
    pub actuator_type: ActuatorType,
    pub controlled_quantity: String,
    pub output_range: (f64, f64),
    pub bandwidth_hz: f64,
    pub saturation_limits: (f64, f64),
    pub rate_limit: Option<f64>,
    pub dead_zone: Option<f64>,
    pub backlash: Option<f64>,
    pub transfer_function: Option<TransferFunctionModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ActuatorType {
    #[default] Generic, DCMotor, BrushlessMotor, ServoMotor, Hydraulic,
    Pneumatic, LinearActuator, Solenoid, Thruster, ControlSurface,
    Valve, Heater, Cooler, VFD, StepperMotor, PiezoActuator, Custom(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// LOOP ARCHITECTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FeedbackLoop {
    pub loop_id: u64,
    pub name: String,
    pub loop_type: LoopType,
    pub plant_id: u64,
    pub controller_id: u64,
    pub sensor_ids: Vec<u64>,
    pub actuator_ids: Vec<u64>,
    pub reference_signal: ReferenceSignal,
    pub disturbance_channels: Vec<DisturbanceChannel>,
    pub noise_channels: Vec<NoiseChannel>,
    pub loop_delay_ms: f64,
    pub sample_rate_hz: f64,
    pub is_inner_loop: bool,
    pub outer_loop_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LoopType {
    #[default] SingleInput_SingleOutput,
    MultiInput_MultiOutput,
    Cascade, Feedforward, IMC, Smith_Predictor,
    Decoupled, Adaptive, Hybrid,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReferenceSignal {
    pub signal_type: String,         // "step", "ramp", "sinusoidal", "trajectory"
    pub amplitude: f64,
    pub units: String,
    pub source: Option<String>,      // "operator", "trajectory_planner", "waypoint_list"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisturbanceChannel {
    pub name: String,
    pub entry_point: DisturbanceEntryPoint,
    pub psd_model: Option<String>,   // power spectral density model description
    pub max_amplitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DisturbanceEntryPoint { #[default] PlantInput, PlantOutput, SensorOutput }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NoiseChannel {
    pub sensor_id: u64,
    pub noise_type: NoiseType,
    pub variance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NoiseType { #[default] Gaussian_White, Colored, Quantization, Bias }

// ─────────────────────────────────────────────────────────────────────────────
// STABILITY AND PERFORMANCE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StabilityAnalysis {
    pub analysis_id: u64,
    pub system_name: String,
    pub method: StabilityMethod,
    pub is_stable: bool,
    pub stability_type: StabilityType,
    pub poles: Vec<Pole>,
    pub gain_margin_db: Option<f64>,
    pub phase_margin_deg: Option<f64>,
    pub gain_crossover_freq_rad_s: Option<f64>,
    pub phase_crossover_freq_rad_s: Option<f64>,
    pub delay_margin_sec: Option<f64>,
    pub disk_margin: Option<f64>,
    pub lyapunov_function: Option<String>,
    pub routh_array: Option<Vec<Vec<f64>>>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StabilityMethod {
    #[default] EigenvalueAnalysis, RouthHurwitz, NyquistCriterion, BodeAnalysis,
    LyapunovDirect, LyapunovIndirect, CircleCriterion, Popov, InputToState,
    SumOfSquares, DiskMargin, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StabilityType {
    #[default] Unknown, AsymptoticallyStable, BIBO_Stable, MarginallySatble, Unstable,
    ExponentiallyStable, InputToStateStable,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Pole {
    pub value: ComplexNumber,
    pub is_stable: bool,
    pub natural_freq_rad_s: f64,
    pub damping_ratio: f64,
    pub decay_rate: f64,
    pub is_dominant: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClosedLoopPerformance {
    pub performance_id: u64,
    pub rise_time_sec: Option<f64>,
    pub settling_time_sec: Option<f64>,
    pub overshoot_percent: Option<f64>,
    pub peak_time_sec: Option<f64>,
    pub steady_state_error: Option<f64>,
    pub bandwidth_hz: Option<f64>,
    pub control_effort_rms: Option<f64>,
    pub ise: Option<f64>,            // integral squared error
    pub iae: Option<f64>,            // integral absolute error
    pub itae: Option<f64>,           // integral time-weighted absolute error
    pub isv: Option<f64>,            // integral of squared variation (control)
    pub meets_spec: bool,
    pub violations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrequencyResponseData {
    pub freq_response_id: u64,
    pub frequencies_rad_s: Vec<f64>,
    pub magnitude_db: Vec<f64>,
    pub phase_deg: Vec<f64>,
    pub response_type: FrequencyResponseType,
    pub bandwidth_3db_rad_s: Option<f64>,
    pub resonant_freq_rad_s: Option<f64>,
    pub resonant_peak_db: Option<f64>,
    pub roll_off_db_per_decade: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FrequencyResponseType { #[default] OpenLoop, ClosedLoop, Sensitivity, ComplementarySensitivity, LoadDisturbance }

// ─────────────────────────────────────────────────────────────────────────────
// DESIGN TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlRequirements {
    pub rise_time_max_sec: Option<f64>,
    pub settling_time_max_sec: Option<f64>,
    pub overshoot_max_percent: Option<f64>,
    pub steady_state_error_max: Option<f64>,
    pub bandwidth_min_hz: Option<f64>,
    pub gain_margin_min_db: Option<f64>,
    pub phase_margin_min_deg: Option<f64>,
    pub disturbance_rejection_db: Option<f64>,
    pub noise_attenuation_db: Option<f64>,
    pub robustness_margin: Option<f64>,
    pub sample_rate_hz: Option<f64>,
    pub actuation_limit: Option<f64>,
    pub custom: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ControlDesignMethod {
    #[default] PoleZeroPlacement, RootLocus, FrequencyDomain_Bode, Ziegler_Nichols,
    LQR, LQG, H_Infinity, H_Two, MPC_Design, Robust, GainScheduling,
    Flatness_Based, Backstepping, Sliding_Mode, Adaptive_MIT, Adaptive_MRAS,
    Reinforcement_Learning, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PIDTuningMethod {
    #[default] ZieglerNichols_Step, ZieglerNichols_Ultimate, CohenCoon,
    IMC_Based, Lambda_Tuning, ITAE_Optimal, ISE_Optimal, CHR, Tyreus_Luyben,
    AutoTune_Relay, Model_Based, Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PIDPerformanceSpec {
    pub target_settling_time_sec: Option<f64>,
    pub target_overshoot_percent: Option<f64>,
    pub target_rise_time_sec: Option<f64>,
    pub disturbance_rejection_weight: f64,
    pub noise_sensitivity_weight: f64,
    pub anti_windup: bool,
    pub derivative_filter: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// MPC TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MPCConstraints {
    pub state_lower: Option<Vec<f64>>,
    pub state_upper: Option<Vec<f64>>,
    pub input_lower: Vec<f64>,
    pub input_upper: Vec<f64>,
    pub input_rate_lower: Option<Vec<f64>>,
    pub input_rate_upper: Option<Vec<f64>>,
    pub output_lower: Option<Vec<f64>>,
    pub output_upper: Option<Vec<f64>>,
    pub terminal_constraint: bool,
    pub terminal_set: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MPCObjective {
    pub q_state_weights: Vec<f64>,       // running cost on state deviation
    pub r_input_weights: Vec<f64>,       // running cost on control effort
    pub p_terminal_weights: Vec<f64>,    // terminal cost weights
    pub delta_u_weights: Option<Vec<f64>>, // penalise control changes
    pub soft_constraint_penalty: Option<f64>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SYSTEM IDENTIFICATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SystemIdentificationMethod {
    #[default] ARX, ARMAX, OE, BJ_Box_Jenkins, N4SID_Subspace,
    PEM, MOESP, Hammerstein, Wiener, NARX, SINDy, Neural_SS,
    CorrelationAnalysis, FrequencyDomain_Empirical,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IdentifiedModel {
    pub model_id: u64,
    pub method: SystemIdentificationMethod,
    pub model_order: u32,
    pub fit_percent: f64,          // Normalized RMSE as percentage
    pub aic: f64,                  // Akaike information criterion
    pub bic: f64,                  // Bayesian information criterion
    pub state_space: Option<StateSpaceModel>,
    pub transfer_function: Option<TransferFunctionModel>,
    /// Ljung-Box whiteness p-value; None = not computed (never a fabricated value).
    pub residuals_whiteness_p_value: Option<f64>,
    pub cross_validation_fit_percent: Option<f64>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SIMULATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SimulationInput {
    Step { amplitude: f64, step_time_sec: f64 },
    Ramp { slope: f64 },
    Sinusoidal { amplitude: f64, frequency_hz: f64 },
    ImpulseAt { time_sec: f64, amplitude: f64 },
    Arbitrary { time: Vec<f64>, values: Vec<f64> },
    White_Noise { variance: f64, seed: u64 },
}

// Manual Default: #[derive(Default)] can't mark a data-carrying variant
// (#[default] is unit-only), but the containing request struct needs one —
// a unit 1.0-amplitude step at t=0 is the canonical control-theory input.
impl Default for SimulationInput {
    fn default() -> Self {
        Self::Step { amplitude: 1.0, step_time_sec: 0.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SimulationResult {
    /// 2026-12-03: the plant that was simulated, when the simulation took it from a stored plant node (or the caller states it)
    #[serde(default)]
    pub plant_id: Option<u64>,
    pub sim_id: u64,
    pub time: Vec<f64>,
    pub state_trajectory: Vec<Vec<f64>>,    // [time_step][state_index]
    pub output_trajectory: Vec<Vec<f64>>,   // [time_step][output_index]
    pub control_trajectory: Vec<Vec<f64>>,  // [time_step][input_index]
    pub performance: ClosedLoopPerformance,
    pub diverged: bool,
    pub diverge_time: Option<f64>,
}

// ─────────────────────────────────────────────────────────────────────────────
// VERIFICATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlSpecification {
    pub spec_id: u64,
    pub spec_type: ControlSpecType,
    pub parameter: String,
    pub bound_type: BoundType,
    pub bound_value: f64,
    pub units: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ControlSpecType {
    #[default] Stability, GainMargin, PhaseMargin, Bandwidth, Overshoot,
    SettlingTime, RiseTime, SteadyStateError, ControlEffort, Robustness,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BoundType { #[default] Maximum, Minimum, Equality }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VerificationResult {
    pub spec_id: u64,
    pub passed: bool,
    pub measured_value: f64,
    pub bound_value: f64,
    pub margin: f64,
    pub notes: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// An output a loop regulates to zero
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RegulationTarget {
    pub loop_id: u64,
    pub output: String,
}

/// The variable a controller's gains are scheduled on
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GainSchedule {
    pub controller_id: u64,
    pub variable: String,
}

/// Design intent the model states
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ControlStatedLinks {
    pub regulation_to_zero: Vec<RegulationTarget>,
    pub gain_schedules: Vec<GainSchedule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    pub system_name: String,
    pub physical_domain: PhysicalDomain,

    // MODELS
    pub plants: Vec<PlantModel>,
    pub controllers: Vec<Controller>,
    pub sensors: Vec<Sensor>,
    pub actuators: Vec<Actuator>,
    pub feedback_loops: Vec<FeedbackLoop>,
    pub identified_models: Vec<IdentifiedModel>,

    // ANALYSIS
    pub stability_analyses: Vec<StabilityAnalysis>,
    pub frequency_responses: Vec<FrequencyResponseData>,
    pub simulation_results: Vec<SimulationResult>,
    pub verification_results: Vec<VerificationResult>,

    // DESIGN
    pub designed_controllers: Vec<Controller>,
    pub mpc_problems: Vec<MPCProblem>,
    pub lqr_solutions: Vec<LQRSolution>,

    // METADATA
    pub processing_notes: Vec<String>,
    /// fork H 2026-12-03
    #[serde(default)]
    pub stated_links: ControlStatedLinks,
    /// 2026-12-16: the recording / run this analysis belongs to, AS THE SOURCE STATES IT (never made up). When set it is stamped into the `properties` of every node, which is what a cross-modal
    /// time nominator reads to pair this graph with another of the same session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// 2026-12-16: references to something in another modality, as the source states them (target modality + name or id); each becomes a CrossModalRef placeholder node that a judged cross-modal link can resolve. None are inferred.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cross_modal_refs: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MPCProblem {
    pub mpc_id: u64,
    pub prediction_horizon: u32,
    pub control_horizon: u32,
    pub constraints: MPCConstraints,
    pub objective: MPCObjective,
    pub controller_id: u64,
    pub solve_time_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LQRSolution {
    pub lqr_id: u64,
    pub feedback_gain: Vec<Vec<f64>>,
    pub riccati_solution: Vec<Vec<f64>>,
    pub closed_loop_poles: Vec<ComplexNumber>,
    pub optimal_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemModel {
    pub name: String,
    pub state_space: Option<StateSpaceModel>,
    pub transfer_function: Option<TransferFunctionModel>,
    pub is_discrete: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ControlNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] ControlSystem,          // root: entire control architecture
    PlantNode,                         // physical system being controlled
    ControllerNode,                    // control law / algorithm
    SensorNode,                        // measurement device
    ActuatorNode,                      // execution device
    FeedbackLoopNode,                  // closed-loop architecture
    SetPointNode,                      // reference/desired value
    TransferFunctionNode,              // TF or state-space block
    PoleNode,                          // individual pole in complex plane
    ZeroNode,                          // individual zero in complex plane
    StabilityAnalysisNode,             // stability result
    FrequencyResponseNode,             // Bode/Nyquist data
    SimulationResultNode,              // step/impulse response
    VerificationResultNode,            // spec compliance check
    DisturbanceNode,                   // disturbance source
    NoiseSourceNode,                   // measurement noise
    IdentifiedModelNode,               // system-identified model
    LQRSolutionNode,                   // LQR optimal gain
    MPCProblemNode,                    // MPC formulation
    CrossModalRef,                     // reference to another modality
    /// fork H 2026-12-03: a gain-scheduling variable
    ScheduleVariableNode,
    /// fork H 2026-12-03: a regulation target of zero
    ZeroTargetNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlGraphNode {
    pub node_id: u64,
    pub node_type: ControlNodeType,
    pub content: String,

    // CONTROL-SPECIFIC
    pub n_states: Option<u32>,
    pub n_inputs: Option<u32>,
    pub n_outputs: Option<u32>,
    pub is_stable: Option<bool>,
    pub bandwidth_hz: Option<f64>,
    pub gain_margin_db: Option<f64>,
    pub phase_margin_deg: Option<f64>,
    pub sample_rate_hz: Option<f64>,
    pub kp: Option<f64>,
    pub ki: Option<f64>,
    pub kd: Option<f64>,
    pub is_discrete: Option<bool>,
    pub physical_domain: Option<String>,
    /// 2026-12-15: every stated value of the analysis this node stands for that has no typed field of its own (a stability analysis's crossover frequencies, delay and disk margins, Lyapunov function, Routh array and notes were never in the graph); additive, omitted when empty
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub properties: HashMap<String, serde_json::Value>,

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
pub enum ControlEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, PartOf, Precedes,

    // ── CONTROL-SPECIFIC ──
    Controls,                    // controller → plant (command signal)
    Stabilizes,                  // controller stabilizes plant
    OutputsTrajectory,           // plant outputs to feedback
    FeedbackFrom,                // feedback signal from sensor to controller
    FeedforwardTo,               // feedforward path to plant
    MeasuredBy,                  // plant/output measured by sensor
    ActuatedBy,                  // plant actuated by actuator
    DisturbedBy,                 // plant disturbed by disturbance
    NoisyFrom,                   // measurement corrupted by noise
    ClosedLoopWith,              // plant + controller form closed loop
    CascadeInner,                // inner loop in cascade
    CascadeOuter,                // outer loop in cascade
    OutputToPole,                // transfer function has this pole
    OutputToZero,                // transfer function has this zero
    SimulatedBy,                 // system simulated by result
    VerifiedBy,                  // system verified by spec check
    IdentifiedAs,                // plant identified as this model
    OptimalGainFor,              // LQR gain for this plant
    MPCSolvesFor,                // MPC controller for this plant
    SetPointFor,                 // reference signal for this loop
    GainScheduledBy,             // controller gain scheduled by variable
    AnalyzedFor,                 // stability analysis for this system

    // ── CROSS-MODAL ──
    /// Robot kinematic chain is the plant (121)
    PlantIsKinematicChain,
    /// IMU sensor feeds state feedback (116)
    FedByIMUSensor,
    /// 3D scene robot receives control commands (109)
    CommandsRobot3D,
    /// Radar target tracks feed guidance (124)
    TrackFromRadar,
    /// Sonar navigation feedback for AUV (125)
    NavigationFromSonar,
    /// Waypoint reference from geospatial (117)
    WaypointFromGeo,
    /// Controller code in code graph (101)
    ImplementedInCode,
    /// Stability proof in math graph (105)
    ProvenInMath,
    /// RF link quality from EM (118)
    LinkQualityFromEM,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: ControlEdgeType,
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
pub struct ControlGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<ControlGraphNode>,
    pub edges: Vec<ControlGraphEdge>,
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
pub enum ControlGraphQuery {
    NodeDetail { node_id: u64 },
    ClosedLoopPoles,
    StabilityResults,
    PerformanceSummary,
    CrossModalLinks { node_id: u64 },
    PIDControllers,
    ActuatorSaturation,
    SensorList,
    VerificationResults,
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlExportFormat {
    MATLAB_M,           // MATLAB .m script
    Python_Control,     // Python control library
    Simulink_SLX,       // Simulink model
    ACADO,              // ACADO optimal control
    Casadi_Python,      // CasADi for MPC
    JSON_Schema,        // JSON serialization
    CSV_Bode,           // Bode plot data
    CSV_StepResponse,   // Step response data
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlDisplayMode {
    BlockDiagram,       // control loop block diagram
    BodePlot,           // frequency response
    NyquistPlot,        // Nyquist diagram
    RootLocusPlot,      // root locus
    StepResponse,       // time response
    PoleZeroMap,        // pole-zero plot
    StateTraj,          // state trajectory
    ControlEffort,      // actuator signal over time
    SensitivityFunctions, // S, T, CS functions
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlOperation {
    ReanalyzeStability,
    RetunePID { method: PIDTuningMethod },
    ResimulateStep,
    CrossLinkToKinematics { kin_graph_id: u64 },
    CrossLinkToIMU { imu_graph_id: u64 },
    ExportToMatlab,
}

// ─────────────────────────────────────────────────────────────────────────────
// UPDATE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlUpdate {
    UpdatePlant       { plant: PlantModel },
    UpdateController  { controller: Controller },
    AddSensor         { sensor: Sensor },
    UpdateSimResult   { result: SimulationResult },
    AddVerification   { result: VerificationResult },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControlModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<ControlGraph>,
    pub analysis: Option<ControlAnalysisResult>,
    pub designed_controller: Option<Controller>,
    pub stability_result: Option<StabilityAnalysis>,
    pub frequency_response: Option<FrequencyResponseData>,
    pub simulation_result: Option<SimulationResult>,
    pub verification_results: Option<Vec<VerificationResult>>,
    pub identified_model: Option<IdentifiedModel>,
    pub lqr_solution: Option<LQRSolution>,
    pub state_space: Option<StateSpaceModel>,
    pub transfer_function: Option<TransferFunctionModel>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"control:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Control systems analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("control", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }
    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/control_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &ControlGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/control_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/ctrl_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/control_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<ControlGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/control_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/ctrl_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }
    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    async fn infer_system_description(&self, analysis: &ControlAnalysisResult) -> Option<String> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<String> = self.infer_system_description_proposed(analysis).await.into_iter().collect();
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("control:system_description", proposed, |x| Some((evidence.clone(), x.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.into_iter().next()
    }

    async fn infer_system_description_proposed(&self, analysis: &ControlAnalysisResult) -> Option<String> {
        let summary = serde_json::json!({
            "plant_count": analysis.plants.len(),
            "controller_count": analysis.controllers.len(),
            "loop_count": analysis.feedback_loops.len(),
            "sensor_count": analysis.sensors.len(),
            "actuator_count": analysis.actuators.len(),
            "physical_domain": format!("{:?}", analysis.physical_domain),
            "plant_name": analysis.plants.first().map(|p| p.name.as_str()),   // null when there is no plant: "unknown" was a name nobody stated
        });
        let prompt = format!(r#"
Describe in one sentence the purpose of this control system.
{}
Return ONLY the description string, nothing else."#, serde_json::to_string(&summary).unwrap_or_default());
        // 2026-12-01 (no silent default): a failed call used to become "Control system" — an invented label written into the graph as if judged. Now
        // absent (None): the caller says the classification failed and adds no keyword.
        self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    /// E9 (2026-12-01): was "the first 25 nodes" (nodes past 25 were never related — a silent cut). Relationship call → the established
    /// overlapping relation windows (semantic_relations::windows_for), sized to the reading model; duplicate (from,to) pairs removed.
    /// The earlier form (pairs only), kept as in the other pipelines; the validated call below is what runs.
    #[allow(dead_code)]
    async fn infer_semantic_relationships(&self, nodes: &[ControlGraphNode]) -> Vec<(u64, u64, ControlEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[ControlGraphNode]) -> (Vec<(u64, u64, ControlEdgeType, String)>, semantic_relations::Validated) {
        let mut validated_all = semantic_relations::Validated::default();
        let mut all: Vec<(u64, u64, ControlEdgeType, String)> = Vec::new();
        if nodes.len() < 2 { return (all, validated_all); }
        let sizes: Vec<usize> = nodes.iter().map(|n| n.content.len() + 80).collect();
        for (a, b) in semantic_relations::windows_for(&sizes) {
            let (edges, validated) = self.infer_semantic_relationships_window(&nodes[a..b]).await;
            for e in edges {
                if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1) { all.push(e); }
            }
            validated_all.accepted.extend(validated.accepted);
            validated_all.rejected.extend(validated.rejected);
        }
        // NOMINATION -> JUDGE (2026-12-16): these were written as edges after a structural check only. Each is voted on; a NO is no edge, and its accepted record goes with it (the update path persists `accepted`).
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (all, refused) = crate::judge::vote_relations("control:proposed_relation", all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[ControlGraphNode]) -> (Vec<(u64, u64, ControlEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content, // E9 2026-12-01: full content (the relation windows are sized by it; was cut at 80 chars)
            "is_stable": n.is_stable, "bandwidth_hz": n.bandwidth_hz,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these control system graph nodes.

Nodes:
{}

Available edge_type values: Controls, Stabilizes, FeedbackFrom, MeasuredBy, ActuatedBy,
DisturbedBy, ClosedLoopWith, Affects, CausedBy, Enables, DerivedFrom,
FunctionalRole, TemporalPrecedes, SimilarTo

Also give each item "relation" (one of: {}) and "evidence" (a short reason naming what the two nodes share).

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
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected does not become an edge — endpoint
                // existence alone (the old gate) is not evidence the relation
                // itself is real.
                let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                    .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                    .collect();
                let edges = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_ctrl_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (edges, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()), // the failed call is captured under its site name
        }
    }

    /// Routh-Hurwitz: asymptotically stable iff every first-column entry has the sign of the leading
/// coefficient (no sign changes, no zero entries). A zero pivot or an all-zero row means a root on
/// the imaginary axis or in a symmetric pair: reported as NOT asymptotically stable.
    fn routh_hurwitz(coefficients: &[f64]) -> (bool, Vec<Vec<f64>>) {
        let n = coefficients.len();
        if n < 2 || coefficients[0].abs() < 1e-300 { return (false, vec![]); }
        let lead = coefficients[0].signum();
        let same_sign = coefficients.iter().all(|&c| c * lead > 0.0);
        let rows = n;
        let cols = (n + 1) / 2;
        let mut routh: Vec<Vec<f64>> = vec![vec![0.0; cols]; rows];
        for (i, &c) in coefficients.iter().enumerate() {
            if i % 2 == 0 { routh[0][i / 2] = c; } else { routh[1][i / 2] = c; }
        }
        let mut degenerate = false;
        for row in 2..rows {
            let r1 = row - 2;
            let r2 = row - 1;
            if routh[r2].iter().all(|v| v.abs() < 1e-12) { degenerate = true; break; }
            if routh[r2][0].abs() < 1e-12 { degenerate = true; routh[r2][0] = 1e-12; }
            for col in 0..cols.saturating_sub(1) {
                routh[row][col] = (routh[r2][0] * routh[r1][col + 1] - routh[r1][0] * routh[r2][col + 1]) / routh[r2][0];
            }
        }
        let stable = same_sign && !degenerate && routh.iter().all(|row| row[0] * lead > 0.0);
        (stable, routh)
    }

    /// Compute poles from denominator polynomial coefficients using companion matrix eigenvalues (simplified)
    fn compute_poles_from_denominator(denominator: &[f64]) -> Vec<ComplexNumber> {
        let n = denominator.len().saturating_sub(1);
        if n == 0 { return vec![]; }
        let leading = denominator[0];
        if leading.abs() < 1e-12 { return vec![]; }

        // For 1st and 2nd order, compute analytically
        match n {
            1 => {
                let p = -denominator[1] / leading;
                vec![ComplexNumber { real: p, imag: 0.0 }]
            }
            2 => {
                let a = leading;
                let b = denominator[1];
                let c = denominator[2];
                let discriminant = b * b - 4.0 * a * c;
                if discriminant >= 0.0 {
                    let sqrt_d = discriminant.sqrt();
                    vec![
                        ComplexNumber { real: (-b + sqrt_d) / (2.0 * a), imag: 0.0 },
                        ComplexNumber { real: (-b - sqrt_d) / (2.0 * a), imag: 0.0 },
                    ]
                } else {
                    let sqrt_d = (-discriminant).sqrt();
                    vec![
                        ComplexNumber { real: -b / (2.0 * a), imag:  sqrt_d / (2.0 * a) },
                        ComplexNumber { real: -b / (2.0 * a), imag: -sqrt_d / (2.0 * a) },
                    ]
                }
            }
            _ => {
                // Order ≥ 3: Durand–Kerner root finding; empty (absent) when it does not converge.
                poly_roots(denominator).unwrap_or_default()
            }
        }
    }

    /// Simulate an LTI state-space system with RK4 (input held constant per step = zero-order hold).
    /// The same scalar input signal drives every input channel. Performance metrics are computed
    /// from the output trajectory (10–90% rise time, ±2% settling, peak overshoot, ISE/IAE/ITAE for steps).
    fn simulate_lti(
        ss: &StateSpaceModel,
        input: &SimulationInput,
        duration_sec: f64,
        dt: f64,
        initial_state: Option<&[f64]>,
    ) -> SimulationResult {
        let n_steps = ((duration_sec / dt).ceil() as usize).max(1);
        let n_states = ss.a_matrix.len();
        let n_inputs = ss.b_matrix.first().map(|r| r.len()).unwrap_or(1).max(1);
        let n_outputs = ss.c_matrix.len();

        let mut x = vec![0.0f64; n_states];
        if let Some(x0) = initial_state { for (i, v) in x0.iter().enumerate().take(n_states) { x[i] = *v; } }

        // Deterministic xorshift64* → Box–Muller (seeded; reproducible white noise).
        let mut rng: u64 = match input {
            SimulationInput::White_Noise { seed, .. } => seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) | 1,
            _ => 1,
        };
        let mut uniform = || -> f64 {
            rng ^= rng >> 12; rng ^= rng << 25; rng ^= rng >> 27;
            let v = rng.wrapping_mul(0x2545F4914F6CDD1D);
            ((v >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0)
        };

        let mut time = Vec::with_capacity(n_steps);
        let mut x_traj: Vec<Vec<f64>> = Vec::with_capacity(n_steps);
        let mut y_traj: Vec<Vec<f64>> = Vec::with_capacity(n_steps);
        let mut u_traj: Vec<Vec<f64>> = Vec::with_capacity(n_steps);
        let mut diverged = false;
        let mut diverge_time = None;

        let deriv = |x: &[f64], u: &[f64]| -> Vec<f64> {
            let mut d = vec![0.0f64; n_states];
            for i in 0..n_states {
                for j in 0..n_states.min(ss.a_matrix[i].len()) { d[i] += ss.a_matrix[i][j] * x[j]; }
                if i < ss.b_matrix.len() { for j in 0..n_inputs.min(ss.b_matrix[i].len()) { d[i] += ss.b_matrix[i][j] * u[j]; } }
            }
            d
        };

        for step in 0..n_steps {
            let t = step as f64 * dt;
            time.push(t);
            let u_val = match input {
                SimulationInput::Step { amplitude, step_time_sec } => if t >= *step_time_sec { *amplitude } else { 0.0 },
                SimulationInput::Ramp { slope } => slope * t,
                SimulationInput::Sinusoidal { amplitude, frequency_hz } => amplitude * (2.0 * std::f64::consts::PI * frequency_hz * t).sin(),
                SimulationInput::ImpulseAt { time_sec, amplitude } => if t >= *time_sec && t < *time_sec + dt { amplitude / dt } else { 0.0 },
                SimulationInput::Arbitrary { time: tt, values } => {
                    let m = tt.len().min(values.len());
                    if m == 0 { 0.0 }
                    else if t <= tt[0] { values[0] }
                    else if t >= tt[m - 1] { values[m - 1] }
                    else {
                        let k = (1..m).find(|&k| tt[k] >= t).unwrap_or(m - 1);
                        let span = tt[k] - tt[k - 1];
                        if span.abs() < 1e-300 { values[k] } else { values[k - 1] + (values[k] - values[k - 1]) * (t - tt[k - 1]) / span }
                    }
                }
                SimulationInput::White_Noise { variance, .. } => {
                    let (u1, u2) = (uniform(), uniform());
                    variance.max(0.0).sqrt() * (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
                }
            };
            let u = vec![u_val; n_inputs];

            let mut y = vec![0.0f64; n_outputs];
            for i in 0..n_outputs {
                for j in 0..n_states.min(ss.c_matrix[i].len()) { y[i] += ss.c_matrix[i][j] * x[j]; }
                if i < ss.d_matrix.len() { for j in 0..n_inputs.min(ss.d_matrix[i].len()) { y[i] += ss.d_matrix[i][j] * u[j]; } }
            }
            x_traj.push(x.clone());
            y_traj.push(y);
            u_traj.push(u.clone());

            if x.iter().any(|&v| v.abs() > 1e6 || v.is_nan() || v.is_infinite()) {
                diverged = true;
                diverge_time = Some(t);
                break;
            }

            let k1 = deriv(&x, &u);
            let x2: Vec<f64> = (0..n_states).map(|i| x[i] + 0.5 * dt * k1[i]).collect();
            let k2 = deriv(&x2, &u);
            let x3: Vec<f64> = (0..n_states).map(|i| x[i] + 0.5 * dt * k2[i]).collect();
            let k3 = deriv(&x3, &u);
            let x4: Vec<f64> = (0..n_states).map(|i| x[i] + dt * k3[i]).collect();
            let k4 = deriv(&x4, &u);
            for i in 0..n_states { x[i] += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]); }
        }

        // ── performance metrics (all computed; absent when not defined for the input) ──
        let y1: Vec<f64> = y_traj.iter().map(|y| y.first().copied().unwrap_or(0.0)).collect();
        let u1v: Vec<f64> = u_traj.iter().map(|u| u.first().copied().unwrap_or(0.0)).collect();
        let final_value = y1.last().copied().unwrap_or(0.0);
        let step_amp = match input { SimulationInput::Step { amplitude, .. } => Some(*amplitude), _ => None };
        let measurable = step_amp.is_some() && !diverged && final_value.abs() > 1e-12 && y1.len() > 2;

        let (mut rise_time, mut settling_time, mut overshoot, mut peak_time) = (None, None, None, None);
        if measurable {
            let sgn = final_value.signum();
            let r = final_value.abs();
            let ys: Vec<f64> = y1.iter().map(|v| v * sgn).collect();
            let t10 = ys.iter().position(|&v| v >= 0.1 * r).map(|i| time[i]);
            let t90 = ys.iter().position(|&v| v >= 0.9 * r).map(|i| time[i]);
            rise_time = match (t10, t90) { (Some(a), Some(b)) => Some(b - a), _ => None };
            let band = 0.02 * r;
            let last_out = ys.iter().rposition(|&v| (v - r).abs() > band);
            settling_time = match last_out {
                None => Some(time[0]),
                Some(i) if i + 1 < ys.len() => Some(time[i + 1]),
                Some(_) => None, // still outside the band at the end of the run: did not settle
            };
            let (pi, pk) = ys.iter().enumerate().fold((0usize, f64::NEG_INFINITY), |(bi, bv), (i, &v)| if v > bv { (i, v) } else { (bi, bv) });
            overshoot = Some(((pk - r) / r * 100.0).max(0.0));
            peak_time = Some(time[pi]);
        }
        let (mut steady_state_error, mut ise, mut iae, mut itae) = (None, None, None, None);
        if let (Some(a), false) = (step_amp, diverged) {
            steady_state_error = Some((a - final_value).abs());
            let (mut s_ise, mut s_iae, mut s_itae) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..y1.len() { let e = a - y1[i]; s_ise += e * e * dt; s_iae += e.abs() * dt; s_itae += time[i] * e.abs() * dt; }
            ise = Some(s_ise); iae = Some(s_iae); itae = Some(s_itae);
        }
        let control_effort_rms = if u1v.is_empty() { None } else { Some((u1v.iter().map(|v| v * v).sum::<f64>() / u1v.len() as f64).sqrt()) };

        SimulationResult {
            plant_id: None,
            sim_id: 0,
            time,
            state_trajectory: x_traj,
            output_trajectory: y_traj,
            control_trajectory: u_traj,
            performance: ClosedLoopPerformance {
                performance_id: 0,
                rise_time_sec: rise_time,
                settling_time_sec: settling_time,
                overshoot_percent: overshoot,
                peak_time_sec: peak_time,
                steady_state_error,
                control_effort_rms,
                ise, iae, itae,
                meets_spec: !diverged,
                violations: if diverged { vec!["System diverged".into()] } else { vec![] },
                ..Default::default()
            },
            diverged,
            diverge_time,
        }
    }

    /// Compute Bode plot data for a transfer function
    fn compute_bode(
        numerator: &[f64],
        denominator: &[f64],
        freq_start: f64,
        freq_end: f64,
        n_points: u32,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let freqs: Vec<f64> = (0..n_points).map(|i| {
            let t = i as f64 / (n_points - 1).max(1) as f64;
            freq_start * (freq_end / freq_start).powf(t)
        }).collect();

        let mut magnitudes_db = Vec::with_capacity(n_points as usize);
        let mut phases_deg = Vec::with_capacity(n_points as usize);

        for &w in &freqs {
            // Evaluate H(jw) = N(jw) / D(jw)
            let n_deg = numerator.len().saturating_sub(1);
            let d_deg = denominator.len().saturating_sub(1);

            let eval_poly = |coeffs: &[f64], jw_real: f64, jw_imag: f64| -> (f64, f64) {
                let mut re = 0.0f64;
                let mut im = 0.0f64;
                let n = coeffs.len();
                // Horner's method for complex evaluation
                for (k, &c) in coeffs.iter().enumerate() {
                    let power = (n - 1 - k) as i32;
                    // (jw)^power: we track real/imag via repeated multiplication
                    let mut pw_re = 1.0f64;
                    let mut pw_im = 0.0f64;
                    for _ in 0..power {
                        let new_re = pw_re * jw_real - pw_im * jw_imag;
                        let new_im = pw_re * jw_imag + pw_im * jw_real;
                        pw_re = new_re; pw_im = new_im;
                    }
                    re += c * pw_re;
                    im += c * pw_im;
                }
                (re, im)
            };

            let (nr, ni) = eval_poly(numerator, 0.0, w);
            let (dr, di) = eval_poly(denominator, 0.0, w);

            // H = (nr + j*ni) / (dr + j*di)
            let denom_sq = dr * dr + di * di;
            if denom_sq < 1e-30 {
                magnitudes_db.push(f64::INFINITY);
                phases_deg.push(0.0);
            } else {
                let hr = (nr * dr + ni * di) / denom_sq;
                let hi = (ni * dr - nr * di) / denom_sq;
                let magnitude = (hr * hr + hi * hi).sqrt();
                let phase = hi.atan2(hr).to_degrees();
                magnitudes_db.push(20.0 * magnitude.log10().max(-200.0));
                phases_deg.push(phase);
            }
        }

        // Unwrap the phase (atan2 wraps at ±180°; margins need the continuous curve).
        for i in 1..phases_deg.len() {
            while phases_deg[i] - phases_deg[i - 1] > 180.0 { phases_deg[i] -= 360.0; }
            while phases_deg[i] - phases_deg[i - 1] < -180.0 { phases_deg[i] += 360.0; }
        }
        (freqs, magnitudes_db, phases_deg)
    }

    /// Find gain and phase margins from Bode data
    fn find_margins(freqs: &[f64], mag_db: &[f64], phase_deg: &[f64]) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
        // Phase crossover: frequency where phase = -180 deg
        let mut phase_crossover_freq = None;
        let mut gain_margin_db = None;
        for i in 1..phase_deg.len() {
            if (phase_deg[i - 1] > -180.0 && phase_deg[i] <= -180.0) || (phase_deg[i - 1] < -180.0 && phase_deg[i] >= -180.0) {
                let alpha = (phase_deg[i - 1] + 180.0) / (phase_deg[i - 1] - phase_deg[i]);
                let pc_freq = freqs[i - 1] + alpha * (freqs[i] - freqs[i - 1]);
                let gm = -(mag_db[i - 1] + alpha * (mag_db[i] - mag_db[i - 1]));
                phase_crossover_freq = Some(pc_freq);
                gain_margin_db = Some(gm);
                break;
            }
        }
        // Gain crossover: frequency where |H(jw)| = 0 dB
        let mut gain_crossover_freq = None;
        let mut phase_margin_deg = None;
        for i in 1..mag_db.len() {
            if (mag_db[i - 1] > 0.0 && mag_db[i] <= 0.0) || (mag_db[i - 1] < 0.0 && mag_db[i] >= 0.0) {
                let alpha = mag_db[i - 1] / (mag_db[i - 1] - mag_db[i]);
                let gc_freq = freqs[i - 1] + alpha * (freqs[i] - freqs[i - 1]);
                let phase_at_gc = phase_deg[i - 1] + alpha * (phase_deg[i] - phase_deg[i - 1]);
                gain_crossover_freq = Some(gc_freq);
                phase_margin_deg = Some(phase_at_gc + 180.0);
                break;
            }
        }
        (gain_margin_db, phase_margin_deg, gain_crossover_freq, phase_crossover_freq)
    }
}

fn map_ctrl_edge_str(s: &str) -> ControlEdgeType {
    match s {
        "Controls"              => ControlEdgeType::Controls,
        "Stabilizes"            => ControlEdgeType::Stabilizes,
        "OutputsTrajectory"     => ControlEdgeType::OutputsTrajectory,
        "FeedbackFrom"          => ControlEdgeType::FeedbackFrom,
        "FeedforwardTo"         => ControlEdgeType::FeedforwardTo,
        "MeasuredBy"            => ControlEdgeType::MeasuredBy,
        "ActuatedBy"            => ControlEdgeType::ActuatedBy,
        "DisturbedBy"           => ControlEdgeType::DisturbedBy,
        "NoisyFrom"             => ControlEdgeType::NoisyFrom,
        "ClosedLoopWith"        => ControlEdgeType::ClosedLoopWith,
        "CascadeInner"          => ControlEdgeType::CascadeInner,
        "CascadeOuter"          => ControlEdgeType::CascadeOuter,
        "OptimalGainFor"        => ControlEdgeType::OptimalGainFor,
        "MPCSolvesFor"          => ControlEdgeType::MPCSolvesFor,
        "SetPointFor"           => ControlEdgeType::SetPointFor,
        "AnalyzedFor"           => ControlEdgeType::AnalyzedFor,
        "PlantIsKinematicChain" => ControlEdgeType::PlantIsKinematicChain,
        "FedByIMUSensor"        => ControlEdgeType::FedByIMUSensor,
        "CommandsRobot3D"       => ControlEdgeType::CommandsRobot3D,
        "ImplementedInCode"     => ControlEdgeType::ImplementedInCode,
        "ProvenInMath"          => ControlEdgeType::ProvenInMath,
        "Affects"               => ControlEdgeType::Affects,
        "CausedBy"              => ControlEdgeType::CausedBy,
        "Enables"               => ControlEdgeType::Enables,
        "Prevents"              => ControlEdgeType::Prevents,
        "TemporalPrecedes"      => ControlEdgeType::TemporalPrecedes,
        "DerivedFrom"           => ControlEdgeType::DerivedFrom,
        "SimilarTo"             => ControlEdgeType::SimilarTo,
        "FunctionalRole"        => ControlEdgeType::FunctionalRole,
        "PartOf"                => ControlEdgeType::PartOf,
        _                       => ControlEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-16: the text of a value, or None when it is the `Unknown` variant (not stated). An Unknown is never written into a node as if it were a value; the gap goes to the notes.
fn debug_unless_unknown<T: std::fmt::Debug>(v: &T) -> Option<String> { let s = format!("{:?}", v); if s == "Unknown" { None } else { Some(s) } }

/// 2026-12-16: a type the supplier left Unknown is READ from what the record carries (no judge is needed, and none could add a fact the record does not hold):
/// a plant given as constant matrices or transfer functions is linear time-invariant by definition; one given only as a nonlinear description is nonlinear;
/// a controller whose only parameters are kp / ki / kd is P, PI, PD or PID. Anything else (both a linearisation and a nonlinear description, other parameters) stays Unknown.
fn read_unknown_types(analysis: &mut ControlAnalysisResult) {
    for p in analysis.plants.iter_mut().filter(|p| matches!(p.model_type, PlantModelType::Unknown)) {
        let has_nonlinear = p.nonlinear_description.as_deref().map_or(false, |d| !d.trim().is_empty());
        let has_linear = p.state_space.is_some() || !p.transfer_functions.is_empty();
        match (has_nonlinear, has_linear) { (true, false) => p.model_type = PlantModelType::Nonlinear, (false, true) => p.model_type = PlantModelType::LinearTimeInvariant, _ => {} }
    }
    for c in analysis.controllers.iter_mut().filter(|c| matches!(c.controller_type, ControllerType::Unknown)) {
        let q = &c.parameters;
        let only_pid = q.gain.is_none() && q.zero_rad_s.is_none() && q.pole_rad_s.is_none() && q.q_matrix.is_none() && q.r_matrix.is_none() && q.lqr_gain.is_none() && q.gamma.is_none()
            && q.schedule_variable.is_none() && q.schedule_breakpoints.is_none() && q.schedule_gains.is_none() && q.custom.is_empty() && c.state_space.is_none() && c.transfer_functions.is_empty();
        if !only_pid { continue; }
        match (q.kp.is_some(), q.ki.is_some(), q.kd.is_some()) {
            (true, false, false) => c.controller_type = ControllerType::P, (true, true, false) => c.controller_type = ControllerType::PI,
            (true, false, true) => c.controller_type = ControllerType::PD, (true, true, true) => c.controller_type = ControllerType::PID, _ => {}
        }
    }
}

async fn create_graph(
    executor: &PipelineExecutor,
    mut analysis: ControlAnalysisResult,
    project_id: u64,
) -> ControlModalityOutput {
    read_unknown_types(&mut analysis);
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("zeros", "ZeroNode"), ("identified_models", "IdentifiedModelNode"), ("cross_modal_refs", "CrossModalRef")]);
    let mut supplied = supplied_records::records(&analysis, &["designed_controllers", "lyapunov_function", "zeros", "identified_models", "cross_modal_refs", "processing_notes"]);
    let graph_id = executor.generate_id();
    let now = executor.now_iso8601();
    let mut nodes: Vec<ControlGraphNode> = Vec::new();
    let mut edges: Vec<ControlGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    let system_desc_opt = executor.infer_system_description(&analysis).await;
    let system_desc = system_desc_opt.clone().unwrap_or_else(|| "unclassified (the model call failed; no label)".to_string());

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(ControlGraphNode {
        node_id: root_id, node_type: ControlNodeType::ControlSystem,
        content: format!("ControlSystem [{:?}]: {} | plants={} controllers={} loops={} sensors={} actuators={}",
            analysis.physical_domain, system_desc,
            analysis.plants.len(), analysis.controllers.len(),
            analysis.feedback_loops.len(), analysis.sensors.len(), analysis.actuators.len()),
        physical_domain: Some(format!("{:?}", analysis.physical_domain)),
        materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["control".into(), "system".into(), format!("{:?}", analysis.physical_domain).to_lowercase()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // Build lookup maps
    let mut plant_nid: HashMap<u64, u64> = HashMap::new();
    let mut ctrl_nid: HashMap<u64, u64> = HashMap::new();
    let mut sensor_nid: HashMap<u64, u64> = HashMap::new();
    let mut actuator_nid: HashMap<u64, u64> = HashMap::new();
    let mut loop_nid: HashMap<u64, u64> = HashMap::new();
    let mut stability_nid: HashMap<u64, u64> = HashMap::new();
    let mut sim_nid: HashMap<u64, u64> = HashMap::new();

    // ── PLANT NODES ──
    for plant in &analysis.plants {
        if debug_unless_unknown(&plant.model_type).is_none() { supplied.push(("processing_notes".to_string(), serde_json::json!(format!("plant model type of \"{}\" not stated by the source: none is written", plant.name)))); }
        let pid = node_id;
        nodes.push(ControlGraphNode {
            node_id: pid, node_type: ControlNodeType::PlantNode,
            content: format!("Plant: {}{} states={} in={} out={} discrete={}",
                plant.name, debug_unless_unknown(&plant.model_type).map(|s| format!(" [{s}]")).unwrap_or_default(), plant.n_states, plant.n_inputs, plant.n_outputs, plant.is_discrete),
            n_states: Some(plant.n_states), n_inputs: Some(plant.n_inputs), n_outputs: Some(plant.n_outputs),
            is_discrete: Some(plant.is_discrete), sample_rate_hz: plant.sample_time_sec.map(|dt| 1.0 / dt),
            physical_domain: Some(format!("{:?}", plant.physical_domain)),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Plant/{}", project_id, graph_id, plant.plant_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["plant".into(), plant.name.to_lowercase(), format!("{:?}", plant.physical_domain).to_lowercase()],
            hotness_score: 0.0,
            embedding_hint: Some(format!("plant {} domain:{:?} states:{}", plant.name, plant.physical_domain, plant.n_states)),
            ..Default::default()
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
                let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "control",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "PlantNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        plant_nid.insert(plant.plant_id, pid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Plant transfer function nodes
        for tf in &plant.transfer_functions {
            let tf_nid = node_id + 1;
            let poles = if tf.poles.is_empty() {
                PipelineExecutor::compute_poles_from_denominator(&tf.denominator)
            } else { tf.poles.clone() };
            let all_stable = poles.iter().all(|p| p.is_stable_pole());

            nodes.push(ControlGraphNode {
                node_id: tf_nid, node_type: ControlNodeType::TransferFunctionNode,
                content: format!("TF {}/{}: num_deg={} den_deg={} dc_gain={:?} rel_deg={}",
                    tf.input_index, tf.output_index,
                    tf.numerator.len().saturating_sub(1), tf.denominator.len().saturating_sub(1),
                    tf.dc_gain, tf.relative_degree),
                is_stable: Some(all_stable),
                materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Plant/{}/TF/{}", project_id, graph_id, plant.plant_id, tf.tf_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["transfer-function".into(), "plant".into()],
                hotness_score: 0.0, ..Default::default()
            });
            edges.push(ControlGraphEdge { edge_id, from_node: pid, to_node: tf_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;

            // Pole nodes
            for pole in &poles {
                let pole_nid = node_id + 2;
                let wn = (pole.real * pole.real + pole.imag * pole.imag).sqrt();
                let zeta = if wn > 1e-12 { -pole.real / wn } else { 0.0 };
                nodes.push(ControlGraphNode {
                    node_id: pole_nid, node_type: ControlNodeType::PoleNode,
                    content: format!("Pole: {:.4}+{:.4}j |stable={} wn={:.3} zeta={:.3}",
                        pole.real, pole.imag, pole.is_stable_pole(), wn, zeta),
                    is_stable: Some(pole.is_stable_pole()),
                    materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Pole/{}", project_id, graph_id, pole_nid)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: if pole.is_stable_pole() { vec!["pole".into(), "stable".into()] } else { vec!["pole".into(), "unstable".into()] },
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(ControlGraphEdge { edge_id, from_node: tf_nid, to_node: pole_nid, edge_type: ControlEdgeType::OutputToPole, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
                node_id += 1;
            }
            node_id += 2;
        }

        // Cross-modal: plant is kinematic chain (121)
        if matches!(plant.physical_domain, PhysicalDomain::Robotic) {
            edges.push(ControlGraphEdge {
                edge_id, from_node: pid, to_node: pid,
                edge_type: ControlEdgeType::PlantIsKinematicChain, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("kinematics")); p },
                ..Default::default()
            });
            edge_id += 1;
            // Cross-modal: commands robot 3D (109)
            edges.push(ControlGraphEdge {
                edge_id, from_node: pid, to_node: pid,
                edge_type: ControlEdgeType::CommandsRobot3D, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── CONTROLLER NODES ──
    for ctrl in &analysis.controllers {
        if debug_unless_unknown(&ctrl.controller_type).is_none() { supplied.push(("processing_notes".to_string(), serde_json::json!(format!("controller type of \"{}\" not stated by the source: none is written", ctrl.name)))); }
        let cid = node_id;
        let kp = ctrl.parameters.kp;
        let ki = ctrl.parameters.ki;
        let kd = ctrl.parameters.kd;
        nodes.push(ControlGraphNode {
            node_id: cid, node_type: ControlNodeType::ControllerNode,
            content: format!("Controller{}: {} in={} out={} discrete={} Kp={:?} Ki={:?} Kd={:?}",
                debug_unless_unknown(&ctrl.controller_type).map(|s| format!(" {s}")).unwrap_or_default(), ctrl.name, ctrl.n_inputs, ctrl.n_outputs, ctrl.is_discrete,
                kp.map(|v| format!("{:.4}",v)), ki.map(|v| format!("{:.4}",v)), kd.map(|v| format!("{:.4}",v))),
            n_inputs: Some(ctrl.n_inputs), n_outputs: Some(ctrl.n_outputs),
            is_discrete: Some(ctrl.is_discrete), kp, ki, kd,
            sample_rate_hz: ctrl.sample_time_sec.map(|dt| 1.0 / dt),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Controller/{}", project_id, graph_id, ctrl.controller_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: { let mut k = vec!["controller".to_string()]; if let Some(s) = debug_unless_unknown(&ctrl.controller_type) { k.push(s.to_lowercase()); } k },
            hotness_score: 0.0, ..Default::default()
        });
        ctrl_nid.insert(ctrl.controller_id, cid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cross-modal: controller code (101)
        edges.push(ControlGraphEdge {
            edge_id, from_node: cid, to_node: cid,
            edge_type: ControlEdgeType::ImplementedInCode, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("code")); p },
            ..Default::default()
        });
        edge_id += 1;
        node_id += 1;
    }

    // ── SENSOR NODES ──
    for sensor in &analysis.sensors {
        let sid = node_id;
        nodes.push(ControlGraphNode {
            node_id: sid, node_type: ControlNodeType::SensorNode,
            content: format!("Sensor {:?}: {} measures={} range=[{:.2},{:.2}] noise={:.4} rate={:.1}Hz",
                sensor.sensor_type, sensor.name, sensor.measured_quantity,
                sensor.measurement_range.0, sensor.measurement_range.1,
                sensor.noise_std, sensor.sample_rate_hz),
            sample_rate_hz: Some(sensor.sample_rate_hz),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Sensor/{}", project_id, graph_id, sensor.sensor_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["sensor".into(), format!("{:?}", sensor.sensor_type).to_lowercase(), sensor.measured_quantity.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        sensor_nid.insert(sensor.sensor_id, sid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cross-modal: IMU sensor (116)
        if matches!(sensor.sensor_type, SensorType::IMU | SensorType::Accelerometer | SensorType::Gyroscope) {
            edges.push(ControlGraphEdge {
                edge_id, from_node: sid, to_node: sid,
                edge_type: ControlEdgeType::FedByIMUSensor, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("imu")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        if matches!(sensor.sensor_type, SensorType::Radar) {
            edges.push(ControlGraphEdge {
                edge_id, from_node: sid, to_node: sid,
                edge_type: ControlEdgeType::TrackFromRadar, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("radar")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        if matches!(sensor.sensor_type, SensorType::Sonar) {
            edges.push(ControlGraphEdge {
                edge_id, from_node: sid, to_node: sid,
                edge_type: ControlEdgeType::NavigationFromSonar, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("sonar")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── ACTUATOR NODES ──
    for actuator in &analysis.actuators {
        let aid = node_id;
        nodes.push(ControlGraphNode {
            node_id: aid, node_type: ControlNodeType::ActuatorNode,
            content: format!("Actuator {:?}: {} controls={} range=[{:.2},{:.2}] bw={:.1}Hz",
                actuator.actuator_type, actuator.name, actuator.controlled_quantity,
                actuator.output_range.0, actuator.output_range.1, actuator.bandwidth_hz),
            bandwidth_hz: Some(actuator.bandwidth_hz),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Actuator/{}", project_id, graph_id, actuator.actuator_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["actuator".into(), format!("{:?}", actuator.actuator_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        actuator_nid.insert(actuator.actuator_id, aid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: aid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── FEEDBACK LOOP NODES ──
    for floop in &analysis.feedback_loops {
        let lid = node_id;
        nodes.push(ControlGraphNode {
            node_id: lid, node_type: ControlNodeType::FeedbackLoopNode,
            content: format!("Loop {:?}: {} plant={} ctrl={} sensors={} delay={:.1}ms rate={:.1}Hz inner={}",
                floop.loop_type, floop.name, floop.plant_id, floop.controller_id,
                floop.sensor_ids.len(), floop.loop_delay_ms, floop.sample_rate_hz, floop.is_inner_loop),
            sample_rate_hz: Some(floop.sample_rate_hz),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Loop/{}", project_id, graph_id, floop.loop_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["feedback-loop".into(), format!("{:?}", floop.loop_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        loop_nid.insert(floop.loop_id, lid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: lid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Loop → plant
        if let Some(&p_nid) = plant_nid.get(&floop.plant_id) {
            edges.push(ControlGraphEdge { edge_id, from_node: lid, to_node: p_nid, edge_type: ControlEdgeType::ClosedLoopWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // Loop → controller
        if let Some(&c_nid) = ctrl_nid.get(&floop.controller_id) {
            edges.push(ControlGraphEdge { edge_id, from_node: c_nid, to_node: lid, edge_type: ControlEdgeType::Controls, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // Loop → sensors (feedback path)
        for &sensor_id in &floop.sensor_ids {
            if let Some(&s_nid) = sensor_nid.get(&sensor_id) {
                edges.push(ControlGraphEdge { edge_id, from_node: lid, to_node: s_nid, edge_type: ControlEdgeType::FeedbackFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Loop → actuators
        for &actuator_id in &floop.actuator_ids {
            if let Some(&a_nid) = actuator_nid.get(&actuator_id) {
                edges.push(ControlGraphEdge { edge_id, from_node: lid, to_node: a_nid, edge_type: ControlEdgeType::ActuatedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `MeasuredBy` — the loop's plant is measured by each of the loop's sensors (exact plant / sensor ids)
        if let Some(&p_nid) = plant_nid.get(&floop.plant_id) { for sid_ in &floop.sensor_ids { if let Some(&s_nid) = sensor_nid.get(sid_) {
            edges.push(ControlGraphEdge { edge_id, from_node: p_nid, to_node: s_nid, edge_type: ControlEdgeType::MeasuredBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        } } }
        // Cascade loop hierarchy
        if let Some(outer_id) = floop.outer_loop_id {
            if let Some(&outer_nid) = loop_nid.get(&outer_id) {
                edges.push(ControlGraphEdge { edge_id, from_node: outer_nid, to_node: lid, edge_type: ControlEdgeType::CascadeInner, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
                // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): stored inverse — inner loop → its outer loop
                edges.push(ControlGraphEdge { edge_id, from_node: lid, to_node: outer_nid, edge_type: ControlEdgeType::CascadeOuter, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
        // SET POINT (2026-12-15): the reference this loop follows, only when the loop STATES one (an empty signal_type is absent, not a zero reference). It is its own node, linked SetPointFor the loop.
        if !floop.reference_signal.signal_type.trim().is_empty() {
            let sp = node_id;
            nodes.push(ControlGraphNode {
                node_id: sp, node_type: ControlNodeType::SetPointNode,
                content: format!("Set point of loop {}: {} amplitude {} {} source {}", floop.name, floop.reference_signal.signal_type, floop.reference_signal.amplitude, floop.reference_signal.units, floop.reference_signal.source.as_deref().unwrap_or("not stated")),
                materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/SetPoint/{}", project_id, graph_id, floop.loop_id)),
                provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["set-point".into(), floop.reference_signal.signal_type.to_lowercase()],
                hotness_score: 0.0, ..Default::default()
            });
            edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: sp, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            edges.push(ControlGraphEdge { edge_id, from_node: sp, to_node: lid, edge_type: ControlEdgeType::SetPointFor, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }
    }

    // ── STABILITY ANALYSIS NODES ──
    for stab in &analysis.stability_analyses {
        if debug_unless_unknown(&stab.stability_type).is_none() { supplied.push(("processing_notes".to_string(), serde_json::json!(format!("stability analysis {}: no stability type could be decided from the stated model (see its notes)", stab.analysis_id)))); }
        let sid = node_id;
        nodes.push(ControlGraphNode {
            node_id: sid, node_type: ControlNodeType::StabilityAnalysisNode,
            content: format!("Stability{}: {:?} GM={:?}dB PM={:?}° method={:?}",
                debug_unless_unknown(&stab.stability_type).map(|s| format!(" [{s}]")).unwrap_or_else(|| " [not decided]".to_string()), stab.is_stable,
                stab.gain_margin_db.map(|v| format!("{:.2}",v)),
                stab.phase_margin_deg.map(|v| format!("{:.1}",v)),
                stab.method),
            is_stable: Some(stab.is_stable),
            gain_margin_db: stab.gain_margin_db,
            phase_margin_deg: stab.phase_margin_deg,
            properties: match serde_json::to_value(stab) { Ok(serde_json::Value::Object(m)) => m.into_iter().filter(|(k, _)| !matches!(k.as_str(), "is_stable" | "gain_margin_db" | "phase_margin_deg" | "poles")).filter(|(k, v)| !(k == "stability_type" && v.as_str() == Some("Unknown"))).collect(), _ => HashMap::new() },   // poles are PoleNodes of their own
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Stability/{}", project_id, graph_id, stab.analysis_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["stability".into(), format!("{:?}", stab.method).to_lowercase()]; if stab.is_stable { kw.push("stable".into()); } else { kw.push("unstable".into()); } kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        stability_nid.insert(stab.analysis_id, sid);
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: ControlEdgeType::AnalyzedFor, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cross-modal: stability proof → math (105)
        edges.push(ControlGraphEdge {
            edge_id, from_node: sid, to_node: sid,
            edge_type: ControlEdgeType::ProvenInMath, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("math")); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
    }

    // ── FREQUENCY RESPONSE NODES ──
    for fr in &analysis.frequency_responses {
        let frid = node_id;
        nodes.push(ControlGraphNode {
            node_id: frid, node_type: ControlNodeType::FrequencyResponseNode,
            content: format!("FreqResp [{:?}]: bw={:?}rad/s resonant_peak={:?}dB points={}",
                fr.response_type,
                fr.bandwidth_3db_rad_s.map(|v| format!("{:.3}", v)),
                fr.resonant_peak_db.map(|v| format!("{:.2}", v)),
                fr.frequencies_rad_s.len()),
            bandwidth_hz: fr.bandwidth_3db_rad_s.map(|w| w / (2.0 * std::f64::consts::PI)),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/FreqResp/{}", project_id, graph_id, fr.freq_response_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["frequency-response".into(), format!("{:?}", fr.response_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: frid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SIMULATION RESULT NODES ──
    for sim in &analysis.simulation_results {
        let sim_node_id = node_id;
        nodes.push(ControlGraphNode {
            node_id: sim_node_id, node_type: ControlNodeType::SimulationResultNode,
            content: format!("Simulation: rise={:?}s settling={:?}s overshoot={:?}% sse={:?} diverged={}",
                sim.performance.rise_time_sec.map(|v| format!("{:.3}", v)),
                sim.performance.settling_time_sec.map(|v| format!("{:.3}", v)),
                sim.performance.overshoot_percent.map(|v| format!("{:.1}", v)),
                sim.performance.steady_state_error.map(|v| format!("{:.4}", v)),
                sim.diverged),
            is_stable: Some(!sim.diverged),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Sim/{}", project_id, graph_id, sim.sim_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: if sim.diverged { vec!["simulation".into(), "diverged".into()] } else { vec!["simulation".into(), "stable".into()] },
            hotness_score: 0.0,
            ..Default::default()
        });
        sim_nid.insert(sim.sim_id, sim_node_id);
        // OutputsTrajectory (2026-12-03): the simulated plant → this result's output trajectory
        if let Some(&p) = sim.plant_id.as_ref().and_then(|id| plant_nid.get(id)) {
            if !sim.output_trajectory.is_empty() {
                let mut properties = HashMap::new();
                properties.insert("samples".to_string(), serde_json::json!(sim.output_trajectory.len()));
                edges.push(ControlGraphEdge { edge_id, from_node: p, to_node: sim_node_id, edge_type: ControlEdgeType::OutputsTrajectory, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: sim_node_id, edge_type: ControlEdgeType::SimulatedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── VERIFICATION RESULT NODES ──
    for vr in &analysis.verification_results {
        let vrid = node_id;
        nodes.push(ControlGraphNode {
            node_id: vrid, node_type: ControlNodeType::VerificationResultNode,
            content: format!("Verify [{:?}]: {} {} measured={:.4} bound={:.4} margin={:.4}",
                vr.spec_type_from_spec_id(&analysis), if vr.passed { "PASS" } else { "FAIL" },
                vr.parameter_from_id(&analysis),
                vr.measured_value, vr.bound_value, vr.margin),
            is_stable: Some(vr.passed),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Verify/{}", project_id, graph_id, vr.spec_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: if vr.passed { vec!["verification".into(), "pass".into()] } else { vec!["verification".into(), "fail".into()] },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: vrid, edge_type: ControlEdgeType::VerifiedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── LQR SOLUTION NODES ──
    for lqr in &analysis.lqr_solutions {
        let lqr_nid = node_id;
        let all_cl_stable = lqr.closed_loop_poles.iter().all(|p| p.real < 0.0);
        nodes.push(ControlGraphNode {
            node_id: lqr_nid, node_type: ControlNodeType::LQRSolutionNode,
            content: format!("LQR: cost={:.4} cl_poles={} all_stable={}", lqr.optimal_cost, lqr.closed_loop_poles.len(), all_cl_stable),
            is_stable: Some(all_cl_stable),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/LQR/{}", project_id, graph_id, lqr.lqr_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["lqr".into(), "optimal".into()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: lqr_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // LQR → first plant (OptimalGainFor)
        if let Some(&p_nid) = plant_nid.values().next() {
            edges.push(ControlGraphEdge { edge_id, from_node: lqr_nid, to_node: p_nid, edge_type: ControlEdgeType::OptimalGainFor, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── MPC PROBLEM NODES ──
    for mpc in &analysis.mpc_problems {
        let mpc_nid = node_id;
        nodes.push(ControlGraphNode {
            node_id: mpc_nid, node_type: ControlNodeType::MPCProblemNode,
            content: format!("MPC: horizon={}/{} solve={:?}ms soft={}",
                mpc.prediction_horizon, mpc.control_horizon,
                mpc.solve_time_ms.map(|t| format!("{:.2}", t)),
                mpc.constraints.terminal_constraint),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/MPC/{}", project_id, graph_id, mpc.mpc_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["mpc".into(), "optimal-control".into()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: mpc_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // MPC → associated controller
        if let Some(&c_nid) = ctrl_nid.get(&mpc.controller_id) {
            edges.push(ControlGraphEdge { edge_id, from_node: mpc_nid, to_node: c_nid, edge_type: ControlEdgeType::MPCSolvesFor, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── IDENTIFIED MODEL NODES ──
    for id_model in &analysis.identified_models {
        let im_nid = node_id;
        nodes.push(ControlGraphNode {
            node_id: im_nid, node_type: ControlNodeType::PlantNode,
            content: format!("IdentifiedModel [{:?}]: order={} fit={:.1}% AIC={:.2} val_fit={:?}%",
                id_model.method, id_model.model_order, id_model.fit_percent, id_model.aic,
                id_model.cross_validation_fit_percent.map(|v| format!("{:.1}", v))),
            n_states: Some(id_model.model_order),
            materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/IdModel/{}", project_id, graph_id, id_model.model_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["system-identification".into(), format!("{:?}", id_model.method).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ControlGraphEdge { edge_id, from_node: root_id, to_node: im_nid, edge_type: ControlEdgeType::IdentifiedAs, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── DISTURBANCE NODES ──
    for floop in &analysis.feedback_loops {
        for dist in &floop.disturbance_channels {
            let did = node_id;
            nodes.push(ControlGraphNode {
                node_id: did, node_type: ControlNodeType::DisturbanceNode,
                content: format!("Disturbance: {} [{:?}] max_amp={:.3}", dist.name, dist.entry_point, dist.max_amplitude),
                materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Dist/{}", project_id, graph_id, did)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["disturbance".into(), format!("{:?}", dist.entry_point).to_lowercase()],
                hotness_score: 0.0, ..Default::default()
            });
            if let Some(&l_nid) = loop_nid.get(&floop.loop_id) {
                edges.push(ControlGraphEdge { edge_id, from_node: did, to_node: l_nid, edge_type: ControlEdgeType::DisturbedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
            node_id += 1;
        }
    }

    // 2026-12-02: stated loop facts that had no edge
    {
        let link = |edges: &mut Vec<ControlGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ControlEdgeType, basis: &str| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(basis));
            edges.push(ControlGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for floop in &analysis.feedback_loops {
            if let (Some(&c), Some(&p)) = (ctrl_nid.get(&floop.controller_id), plant_nid.get(&floop.plant_id)) {
                if matches!(floop.loop_type, LoopType::Feedforward) { link(&mut edges, &mut edge_id, c, p, ControlEdgeType::FeedforwardTo, "the loop is declared a feedforward loop"); }
                if analysis.stability_analyses.iter().any(|s| s.is_stable && s.system_name == floop.name) {
                    link(&mut edges, &mut edge_id, c, p, ControlEdgeType::Stabilizes, "a stability analysis of this loop (same name) found it stable");
                }
            }
            for noise in &floop.noise_channels {
                let Some(&s) = sensor_nid.get(&noise.sensor_id) else { continue };
                let nn = node_id;
                node_id += 1;
                nodes.push(ControlGraphNode { node_id: nn, node_type: ControlNodeType::NoiseSourceNode, content: format!("Noise {:?} variance={}", noise.noise_type, noise.variance), materialized_path: Some(format!("/Modalities/ControlSystems/Project_{}/Graph_{}/Loop/{}/Noise/{}", project_id, graph_id, floop.loop_id, noise.sensor_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["noise".into()], hotness_score: 0.0, ..Default::default() });
                link(&mut edges, &mut edge_id, root_id, nn, ControlEdgeType::Contains, "noise channel of a loop");
                link(&mut edges, &mut edge_id, s, nn, ControlEdgeType::NoisyFrom, "the loop's noise channel names this sensor");
            }
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<ControlGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<ControlGraphNode>, edges: &mut Vec<ControlGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: ControlNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/ControlSystems/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(ControlGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(ControlGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<ControlGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ControlEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(ControlGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for r in &analysis.stated_links.regulation_to_zero {
            let Some(l) = by(&nodes, format!("/Loop/{}", r.loop_id)) else { continue };
            let z = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ControlNodeType::ZeroTargetNode, format!("Zero/{}", r.output), format!("Regulation target: {} = 0", r.output));
            link(&mut edges, &mut edge_id, l, z, ControlEdgeType::OutputToZero, serde_json::json!("stated regulation target"));
        }
        for g in &analysis.stated_links.gain_schedules {
            let Some(ctl) = by(&nodes, format!("/Controller/{}", g.controller_id)) else { continue };
            let v = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ControlNodeType::ScheduleVariableNode, format!("Schedule/{}", g.variable), format!("Scheduling variable {}", g.variable));
            link(&mut edges, &mut edge_id, ctl, v, ControlEdgeType::GainScheduledBy, serde_json::json!("stated gain schedule"));
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&ControlGraph {
        zero_shot_relations: Vec::new(), zero_shot_rejected: Vec::new(), // checkpoint before inference
        graph_id, project_id, source_description: analysis.source_description.clone(),
        nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
    }) {
        eprintln!("control save_graph failed: file=assets/pipelines/modalities/control/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    let (inferred, zs) = executor.infer_semantic_relationships_validated(&nodes).await;
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(ControlGraphEdge {
                edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness + prune cross-modal self-loops ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes {
        if let Some(&d) = deg.get(&n.node_id) {
            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }
    // Keep self-loop cross-modal markers, remove accidental self-loops from hook
    edges.retain(|e| e.from_node != e.to_node ||
        matches!(e.edge_type,
            ControlEdgeType::PlantIsKinematicChain | ControlEdgeType::FedByIMUSensor |
            ControlEdgeType::CommandsRobot3D | ControlEdgeType::TrackFromRadar |
            ControlEdgeType::NavigationFromSonar | ControlEdgeType::WaypointFromGeo |
            ControlEdgeType::ImplementedInCode | ControlEdgeType::ProvenInMath |
            ControlEdgeType::LinkQualityFromEM
        )
    );

    let session_id = analysis.session_id.clone();
    let mut final_graph = ControlGraph {
        zero_shot_relations: zs.accepted, zero_shot_rejected: zs.rejected,
        graph_id, project_id, source_description: analysis.source_description,
        nodes, edges, root_node_id: root_id, state: GraphStateType::SemanticEnriched,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::SemanticEnriched, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Semantic enrichment complete".into(), step_index: None, timestamp: now, change_type: ChangeType::EnrichedBySemantic }],
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    // SESSION IDENTITY (2026-12-16): stamped only where the source states one
    if let Some(sid) = &session_id { for n in final_graph.nodes.iter_mut() { n.properties.insert("session_id".to_string(), serde_json::json!(sid)); } }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("control save_graph failed: file=assets/pipelines/modalities/control/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    if let Err(e) = persist_control_graph(&mut final_graph).await {
        eprintln!("control persist: graph built but ZSEI persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    ControlModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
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
async fn persist_control_graph(graph: &mut ControlGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("control".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Control graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "ControlSystems", "created_at": now,
                "updated_at": now, "provenance": "control-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["control"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/control_{}.json", new_id);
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
// HELPER TRAIT — gives VerificationResult friendly display from analysis context
// ─────────────────────────────────────────────────────────────────────────────

trait VerificationDisplay {
    fn spec_type_from_spec_id(&self, analysis: &ControlAnalysisResult) -> String;
    fn parameter_from_id(&self, analysis: &ControlAnalysisResult) -> String;
}

impl VerificationDisplay for VerificationResult {
    fn spec_type_from_spec_id(&self, analysis: &ControlAnalysisResult) -> String {
        // Find matching spec in analysis — if not found return generic label
        "Spec".into()
    }
    fn parameter_from_id(&self, analysis: &ControlAnalysisResult) -> String {
        "parameter".into()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: ControlModalityAction) -> Result<ControlModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: ControlModalityOutput) -> ControlModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = ControlAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.designed_controller { a.controllers.push(v.clone()); any = true; }
    if let Some(v) = &out.designed_controller { a.designed_controllers.push(v.clone()); any = true; }
    if let Some(v) = &out.stability_result { a.stability_analyses.push(v.clone()); any = true; }
    if let Some(v) = &out.frequency_response { a.frequency_responses.push(v.clone()); any = true; }
    if let Some(v) = &out.simulation_result { a.simulation_results.push(v.clone()); any = true; }
    if let Some(v) = out.verification_results.as_ref().filter(|v| !v.is_empty()) { a.verification_results.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.identified_model { a.identified_models.push(v.clone()); any = true; }
    if let Some(v) = &out.lqr_solution { a.lqr_solutions.push(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: ControlModalityAction) -> Result<ControlModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        ControlModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(ControlModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(ControlModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        ControlModalityAction::Analyze { data, analyze_stability, analyze_performance, analyze_robustness, identify_system } => {
            // 2026-12-03: a source that STATES the model is analysed (an inline plant; state-space matrices as files of numbers). Every other source still fails below.
            if let Some(stated) = stated_model(&data) {
                return Ok(match stated {
                    Ok((plant, source)) => {
                        let not_done: Vec<&str> = [(analyze_performance, "performance"), (analyze_robustness, "robustness"), (identify_system, "system identification")].iter().filter(|x| x.0).map(|x| x.1).collect();
                        let mut processing_notes = vec!["the stated model is carried as given".to_string()];
                        if !not_done.is_empty() { processing_notes.push(format!("requested and NOT performed by this action: {}", not_done.join(", "))); }
                        let stability_analyses = if analyze_stability {
                            match stability_of(&plant, executor.generate_id()) { Some(st) => vec![st], None => { processing_notes.push("stability not computed: no square A matrix or denominator whose roots converge".to_string()); Vec::new() } }
                        } else { Vec::new() };
                        ControlModalityOutput { success: true, analysis: Some(ControlAnalysisResult { analysis_id: executor.generate_id(), source_description: source, system_name: plant.name.clone(), plants: vec![plant], stability_analyses, processing_notes, ..Default::default() }), ..Default::default() }
                    }
                    Err(e) => ControlModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                ControlDataSource::MatlabFile { file_path, .. }        => format!("MATLAB: {}", file_path),
                ControlDataSource::Simulink { file_path, .. }          => format!("Simulink: {}", file_path),
                ControlDataSource::ModelicaFMU { file_path, model_name } => format!("FMU: {} ({})", file_path, model_name),
                ControlDataSource::PythonControl { file_path, .. }     => format!("Python: {}", file_path),
                ControlDataSource::StateSpaceMatrices { a_file, .. }   => format!("SS matrices: {}", a_file),
                ControlDataSource::TransferFunctionCoefficients { file_path, .. } => format!("TF: {}", file_path),
                ControlDataSource::TimeSeries { file_path, .. }        => format!("TimeSeries: {}", file_path),
                ControlDataSource::RobotDescription { file_path, format, .. } => format!("Robot {:?}: {}", format, file_path),
                ControlDataSource::ROS2Bag { file_path, topics }       => format!("ROS2Bag: {} ({} topics)", file_path, topics.len()),
                ControlDataSource::InlinePlant { plant }               => format!("InlinePlant: {}", plant.name),
                ControlDataSource::LiveStream { endpoint, .. }         => format!("LiveStream: {}", endpoint),
            };
            return Ok(ControlModalityOutput { success: false, error: Some(format!("{} — received: {}", "control analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a control analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        ControlModalityAction::CreateGraph { analysis, project_id } => {
            Ok(create_graph(&executor, analysis, project_id).await)
        }

        ControlModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial_count = graph.nodes.len();

            for update in &updates {
                match update {
                    ControlUpdate::UpdatePlant { plant } => {
                        // Find existing plant node or add new one
                        if let Some(n) = graph.nodes.iter_mut().find(|n| matches!(n.node_type, ControlNodeType::PlantNode) && n.content.contains(&plant.name)) {
                            n.n_states = Some(plant.n_states);
                            n.n_inputs = Some(plant.n_inputs);
                            n.n_outputs = Some(plant.n_outputs);
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("Plant updated: {}", plant.name), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        } else {
                            graph.nodes.push(ControlGraphNode {
                                node_id: next_nid, node_type: ControlNodeType::PlantNode,
                                content: format!("Plant: {} states={} in={} out={}", plant.name, plant.n_states, plant.n_inputs, plant.n_outputs),
                                n_states: Some(plant.n_states), n_inputs: Some(plant.n_inputs), n_outputs: Some(plant.n_outputs),
                                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                                keywords: vec!["plant".into(), plant.name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                            });
                            graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                            next_eid += 1; next_nid += 1;
                        }
                    }
                    ControlUpdate::UpdateController { controller } => {
                        graph.nodes.push(ControlGraphNode {
                            node_id: next_nid, node_type: ControlNodeType::ControllerNode,
                            content: format!("Controller{}: {}", debug_unless_unknown(&controller.controller_type).map(|s| format!(" {s}")).unwrap_or_default(), controller.name),
                            kp: controller.parameters.kp, ki: controller.parameters.ki, kd: controller.parameters.kd,
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: { let mut k = vec!["controller".to_string()]; if let Some(s) = debug_unless_unknown(&controller.controller_type) { k.push(s.to_lowercase()); } k }, hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    ControlUpdate::AddSensor { sensor } => {
                        graph.nodes.push(ControlGraphNode {
                            node_id: next_nid, node_type: ControlNodeType::SensorNode,
                            content: format!("Sensor {:?}: {} measures={}", sensor.sensor_type, sensor.name, sensor.measured_quantity),
                            sample_rate_hz: Some(sensor.sample_rate_hz),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["sensor".into(), sensor.name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ControlEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    ControlUpdate::UpdateSimResult { result } => {
                        graph.nodes.push(ControlGraphNode {
                            node_id: next_nid, node_type: ControlNodeType::SimulationResultNode,
                            content: format!("Simulation: overshoot={:?}% settling={:?}s diverged={}", result.performance.overshoot_percent.map(|v| format!("{:.1}",v)), result.performance.settling_time_sec.map(|v| format!("{:.3}",v)), result.diverged),
                            is_stable: Some(!result.diverged),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["simulation".into()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ControlEdgeType::SimulatedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    ControlUpdate::AddVerification { result } => {
                        graph.nodes.push(ControlGraphNode {
                            node_id: next_nid, node_type: ControlNodeType::VerificationResultNode,
                            content: format!("Verify: {} measured={:.4} bound={:.4} margin={:.4}", if result.passed { "PASS" } else { "FAIL" }, result.measured_value, result.bound_value, result.margin),
                            is_stable: Some(result.passed),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: if result.passed { vec!["verification".into(), "pass".into()] } else { vec!["verification".into(), "fail".into()] },
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: ControlEdgeType::VerifiedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                }
            }

            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("{} updates applied ({} new nodes)", updates.len(), graph.nodes.len() - initial_count), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(ControlModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ControlModalityAction::DesignController { plant_model, requirements, method } => {
            // LLM-assisted controller design
            let prompt = format!(r#"
Design a controller for this plant:
Plant: {} states={} inputs={} outputs={} domain={:?}
Method: {:?}
Requirements: settling_time≤{:?}s overshoot≤{:?}% bandwidth≥{:?}Hz GM≥{:?}dB PM≥{:?}°

Return ONLY valid JSON:
{{
    "controller_type": "PID|LQR|LeadLag|H_Infinity|MPC",
    "kp": null_or_number, "ki": null_or_number, "kd": null_or_number,
    "gain": null_or_number, "zero_rad_s": null_or_number, "pole_rad_s": null_or_number,
    "design_notes": "brief design rationale"
}}"#,
                plant_model.name, plant_model.n_states, plant_model.n_inputs, plant_model.n_outputs,
                plant_model.physical_domain, method,
                requirements.settling_time_max_sec, requirements.overshoot_max_percent,
                requirements.bandwidth_min_hz, requirements.gain_margin_min_db, requirements.phase_margin_min_deg);

            let ctrl_type;
            let mut params = ControllerParameters::default();

            match executor.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
                Ok(raw) => {
                    let json_str = PipelineExecutor::extract_json_object_static(&raw);
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json_str) {
                        params.kp = v["kp"].as_f64();
                        params.ki = v["ki"].as_f64();
                        params.kd = v["kd"].as_f64();
                        params.gain = v["gain"].as_f64();
                        params.zero_rad_s = v["zero_rad_s"].as_f64();
                        params.pole_rad_s = v["pole_rad_s"].as_f64();
                        ctrl_type = match v["controller_type"].as_str().unwrap_or("PID") {
                            "LQR"       => ControllerType::LQR,
                            "LeadLag"   => ControllerType::LeadLag,
                            "Lead"      => ControllerType::Lead,
                            "Lag"       => ControllerType::Lag,
                            "H_Infinity"=> ControllerType::H_Infinity,
                            "MPC"       => ControllerType::MPC,
                            _           => ControllerType::PID,
                        };
                    } else {
                        return Ok(ControlModalityOutput { success: false, error: Some("controller design unavailable: the model answer was not valid JSON; no default gains are substituted".into()), ..Default::default() });
                    }
                }
                Err(_) => {
                    return Ok(ControlModalityOutput { success: false, error: Some("controller design unavailable: no model answer; no default gains are substituted".into()), ..Default::default() });
                }
            }

            let controller = Controller {
                controller_id: executor.generate_id(),
                name: format!("{:?}_for_{}", ctrl_type, plant_model.name),
                controller_type: ctrl_type,
                n_inputs: plant_model.n_outputs,
                n_outputs: plant_model.n_inputs,
                is_discrete: requirements.sample_rate_hz.is_some(),
                sample_time_sec: requirements.sample_rate_hz.map(|r| 1.0 / r),
                parameters: params,
                design_method: format!("{:?} (LLM-suggested, unverified: run AnalyzeStability/SimulateResponse before trusting)", method),
                ..Default::default()
            };
            Ok(ControlModalityOutput { success: true, designed_controller: Some(controller), ..Default::default() })
        }

        ControlModalityAction::TunePID { plant_model, method, performance_spec } => {
            // Rule-based tuning needs a plant model; nothing is guessed when it is missing.
            let tf = match plant_model.transfer_functions.first() {
                Some(tf) if tf.denominator.len() >= 2 => tf,
                _ => return Ok(ControlModalityOutput { success: false, error: Some("PID tuning needs a plant transfer function (denominator degree ≥ 1) in plant_model.transfer_functions".into()), ..Default::default() }),
            };
            let tuned: Result<(f64, f64, f64, &'static str), String> = match method {
                PIDTuningMethod::ZieglerNichols_Step => fopdt_from_tf(&tf.numerator, &tf.denominator).and_then(|(k, l, t)| {
                    if l < 1e-9 { return Err("no measurable dead time L: Ziegler–Nichols step rules (Kp = 1.2 T/(K L)) are undefined".to_string()); }
                    let kp = 1.2 * t / (k * l);
                    Ok((kp, kp / (2.0 * l), kp * 0.5 * l, "Ziegler–Nichols step (tangent-method FOPDT fit)"))
                }),
                PIDTuningMethod::ZieglerNichols_Ultimate | PIDTuningMethod::Tyreus_Luyben => {
                    let (freqs, mag, phase) = PipelineExecutor::compute_bode(&tf.numerator, &tf.denominator, 1e-3, 1e4, 4000);
                    let (gm_db, _pm, _gc, pc) = PipelineExecutor::find_margins(&freqs, &mag, &phase);
                    match (gm_db, pc) {
                        (Some(gm), Some(wpc)) if wpc > 0.0 => {
                            let ku = 10f64.powf(gm / 20.0);
                            let pu = 2.0 * std::f64::consts::PI / wpc;
                            if matches!(method, PIDTuningMethod::ZieglerNichols_Ultimate) {
                                let kp = 0.6 * ku;
                                Ok((kp, kp / (0.5 * pu), kp * pu / 8.0, "Ziegler–Nichols ultimate (frequency-response Ku, Pu)"))
                            } else {
                                let kp = ku / 2.2;
                                Ok((kp, kp / (2.2 * pu), kp * pu / 6.3, "Tyreus–Luyben (frequency-response Ku, Pu)"))
                            }
                        }
                        _ => Err("phase never crosses −180° in 1e-3..1e4 rad/s: no ultimate gain/period exists for this plant".to_string()),
                    }
                }
                PIDTuningMethod::IMC_Based | PIDTuningMethod::Lambda_Tuning => match performance_spec.target_settling_time_sec {
                    None => Err("IMC/lambda tuning needs performance_spec.target_settling_time_sec (λ = ts/4); no default is assumed".to_string()),
                    Some(ts) => fopdt_from_tf(&tf.numerator, &tf.denominator).map(|(k, l, t)| {
                        let lambda = ts / 4.0;
                        let kp = t / (k * (lambda + l));
                        (kp, kp / t, 0.0, "IMC/lambda PI on a tangent-method FOPDT fit")
                    }),
                },
                _ => Err(format!("tuning method {:?} is not implemented; no gains are guessed", method)),
            };
            let (kp, ki, kd, design_note) = match tuned {
                Ok(v) => v,
                Err(e) => return Ok(ControlModalityOutput { success: false, error: Some(e), ..Default::default() }),
            };

            let mut params = ControllerParameters::default();
            params.kp = Some(kp); params.ki = Some(ki);
            if performance_spec.derivative_filter || kd.abs() > 1e-10 { params.kd = Some(kd); }
            if performance_spec.anti_windup { params.anti_windup = Some(AntiWindupType::BackCalculation); }

            let controller = Controller {
                controller_id: executor.generate_id(),
                name: format!("PID_{:?}_{}", method, plant_model.name),
                controller_type: if ki.abs() < 1e-10 { ControllerType::PD } else if kd.abs() < 1e-10 { ControllerType::PI } else { ControllerType::PID },
                n_inputs: plant_model.n_outputs,
                n_outputs: plant_model.n_inputs,
                is_discrete: false,
                parameters: params,
                design_method: format!("{:?}: {}", method, design_note),
                ..Default::default()
            };
            Ok(ControlModalityOutput { success: true, designed_controller: Some(controller), ..Default::default() })
        }

        ControlModalityAction::StateSpaceToTransferFunction { a_matrix, b_matrix, c_matrix, d_matrix } => {
            match ss_siso_to_tf(&a_matrix, &b_matrix, &c_matrix, &d_matrix) {
                Err(e) => Ok(ControlModalityOutput { success: false, error: Some(e), ..Default::default() }),
                Ok((numerator, denominator)) => {
                    let poles = poly_roots(&denominator).unwrap_or_default();
                    let zeros = if numerator.len() > 1 { poly_roots(&numerator).unwrap_or_default() } else { vec![] };
                    let relative_degree = denominator.len() as i32 - numerator.len() as i32;
                    let dc_gain = match (numerator.last(), denominator.last()) {
                        (Some(n0), Some(d0)) if d0.abs() > 1e-12 => Some(n0 / d0),
                        _ => None,
                    };
                    Ok(ControlModalityOutput {
                        success: true,
                        transfer_function: Some(TransferFunctionModel {
                            tf_id: executor.generate_id(),
                            name: "ss2tf".into(),
                            numerator, denominator, poles, zeros, dc_gain, relative_degree,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                }
            }
        }

        ControlModalityAction::TransferFunctionToStateSpace { numerator, denominator, form } => {
            // Controllable canonical form
            let n = denominator.len().saturating_sub(1);
            if n == 0 {
                return Ok(ControlModalityOutput { success: false, error: Some("Denominator must have degree ≥ 1".into()), ..Default::default() });
            }
            let leading = denominator[0];
            let a_coeffs: Vec<f64> = denominator[1..].iter().map(|&c| -c / leading).collect();
            let m = numerator.len().saturating_sub(1);

            // Build companion (controllable canonical) A matrix
            let mut a = vec![vec![0.0f64; n]; n];
            for j in 0..n { a[0][j] = a_coeffs.get(j).copied().unwrap_or(0.0); }
            for i in 1..n { a[i][i - 1] = 1.0; }

            // B = [1, 0, 0, ..., 0]^T
            let mut b = vec![vec![0.0f64]; n];
            b[0][0] = 1.0 / leading;

            // C and D depend on numerator relative to denominator
            let mut c = vec![vec![0.0f64; n]];
            let mut d = vec![vec![0.0f64]];
            let rel_deg = n as i32 - m as i32;
            if rel_deg > 0 {
                // Strictly proper: D = 0, C from numerator coefficients
                for j in 0..n.min(numerator.len()) {
                    c[0][n - 1 - j] = numerator[numerator.len() - 1 - j] / leading;
                }
            } else {
                // Improper or biproper: D = b0/a0
                d[0][0] = numerator[0] / leading;
                let num_adj: Vec<f64> = numerator[1..].iter().enumerate()
                    .map(|(i, &ni)| ni - d[0][0] * denominator.get(i + 1).copied().unwrap_or(0.0))
                    .collect();
                for j in 0..n.min(num_adj.len()) {
                    c[0][n - 1 - j] = num_adj[num_adj.len() - 1 - j] / leading;
                }
            }

            Ok(ControlModalityOutput {
                success: true,
                state_space: Some(StateSpaceModel {
                    a_matrix: a, b_matrix: b, c_matrix: c, d_matrix: d,
                    state_names: (0..n).map(|i| format!("x{}", i + 1)).collect(),
                    input_names: vec!["u".into()],
                    output_names: vec!["y".into()],
                }),
                ..Default::default()
            })
        }

        ControlModalityAction::AnalyzeStability { system, method, feedback, close_loop, feedback_positive, loop_gain, graph_id, tolerance } => {
            // 2026-12-11 (register: an invented verdict — STATIC_VS_CALL_SITES_2026-12-05, row `AnalyzeStability`).
            // With no transfer function and no state space in the input the old body answered `is_stable: false`,
            // type `Unknown`, `success: true` — a verdict about nothing; for Lyapunov/Circle/Popov/… it asked a
            // language model and presented the reply as an analysis. NOW every model the input carries and every
            // model a stored graph carries is read and analysed (compute_stability below): loop closure by
            // polynomial convolution (unity feedback: D + k·N; with H: D·D_h ± k·N·N_h), poles by Durand–Kerner
            // with a stated tolerance and iteration ceiling (a ceiling hit reports the residual), the
            // characteristic polynomial of A by Faddeev–LeVerrier, the continuous case cross-checked against the
            // Routh–Hurwitz array (a zero first element and an all-zero row are distinguished and named), gain/
            // phase margins on a stated log grid refined by bisection, the steady-state error constants
            // (Kp/Kv/Ka with the system type), a Nyquist encirclement count when the method asks for one, and a
            // real Lyapunov certificate (AᵀP + PA = −I / AᵀPA − P = −I, Q = I) for the Lyapunov methods. With no
            // model anywhere the action FAILS and names what it needs.
            let analysis_id = executor.generate_id();
            let mut notes: Vec<String> = Vec::new();
            let mut absent: Vec<String> = Vec::new();
            let mut requests: Vec<StabilityRequest> = Vec::new();

            // ── every model the action input carries ──
            let tf_usable = system.transfer_function.as_ref().map_or(false, |t| tf_coeffs(t).is_some());
            let ss_usable = system.state_space.as_ref().map_or(false, |s| !s.a_matrix.is_empty());
            if system.transfer_function.is_some() && !tf_usable {
                notes.push("system.transfer_function carries no usable polynomial (no denominator with a nonzero leading coefficient and no poles with a dc_gain) — see the loop report for what is absent".into());
            }
            if system.state_space.is_some() && !ss_usable {
                notes.push("system.state_space has an empty A matrix — not usable".into());
            }
            if tf_usable || ss_usable {
                requests.push(StabilityRequest {
                    system_name: system.name.clone(),
                    tf: system.transfer_function.clone(),
                    ss: if ss_usable { system.state_space.clone() } else { None },
                    feedback: feedback.clone(),
                    close_loop,
                    feedback_positive,
                    loop_gain,
                    discrete: system.is_discrete || system.transfer_function.as_ref().map_or(false, |t| t.is_discrete),
                    sample_time: system.transfer_function.as_ref().and_then(|t| t.sample_time),
                    method: method.clone(),
                    tolerance,
                    provenance: "the action input (system.transfer_function / system.state_space)".into(),
                });
            }
            // ── every model the stored graph holds (SimulateResponse's precedent: PlantNode content as model JSON) ──
            if graph_id.is_some() {
                match graph_id.map(|gid| executor.load_graph(gid)) {
                    Some(Ok(graph)) => {
                        if tf_usable || ss_usable { notes.push("a stored graph was named alongside an input model: both are analysed (the input model is the first loop below)".into()); }
                        let (loop_reqs, mut loop_notes) = loops_from_graph(&graph);
                        notes.append(&mut loop_notes);
                        if loop_reqs.is_empty() && (tf_usable || ss_usable) {
                            absent.push("the stored graph holds no closable loop (see read_notes); the input model still carries the analysis".into());
                        } else if loop_reqs.is_empty() {
                            absent.push("the stored graph holds no closable loop (see read_notes)".into());
                        }
                        requests.extend(loop_reqs);
                    }
                    Some(Err(e)) => notes.push(format!("the stored graph could not be loaded: {e}")),
                    None => {}
                }
            } else if requests.is_empty() {
                notes.push("no graph_id was given: there is nothing stored to read".into());
            }

            if requests.is_empty() {
                return Ok(ControlModalityOutput {
                    success: false,
                    error: Some("stability analysis needs a model of the loop dynamics and received none: a transfer function in system.transfer_function (numerator + denominator, or zeros/poles with dc_gain), a square state-space model in system.state_space, or a stored control graph named by graph_id whose PlantNode content holds the StateSpaceModel/TransferFunctionModel JSON and whose FeedbackLoopNode ties plant and controller through ClosedLoopWith/Controls edges. Nothing was invented (the previous body answered is_stable=false, Unknown, success=true here — register row 2026-12-05); pass a model or a graph_id and the analysis runs".to_string()),
                    ..Default::default()
                });
            }

            // ── analyse every request; the first carries the typed result, ALL are reported ──
            let mut outcomes: Vec<StabilityOutcome> = Vec::new();
            for req in &requests {
                let mut oc = compute_stability(req);
                oc.analysis.analysis_id = if outcomes.is_empty() { analysis_id } else { executor.generate_id() };
                outcomes.push(oc);
            }
            let fatals: Vec<String> = outcomes.iter().filter_map(|o| o.fatal.clone()).collect();
            let first_had_fatal = outcomes[0].fatal.is_some();
            let mut stab = std::mem::take(&mut outcomes[0].analysis);
            let mut all_stable = stab.is_stable && !first_had_fatal;
            let mut worst = type_rank(stab.stability_type.clone());
            let mut loop_summaries: Vec<serde_json::Value> = Vec::new();
            for oc in outcomes.iter() {
                loop_summaries.push(serde_json::json!({
                    "system": oc.analysis.system_name,
                    "fatal": oc.fatal,
                    "is_stable": if oc.fatal.is_none() { oc.analysis.is_stable } else { false },
                    "stability_type": debug_unless_unknown(&oc.analysis.stability_type),
                    "open_loop": oc.open_loop_json,
                }));
            }
            for oc in outcomes.iter().skip(1) {
                stab.poles.extend(oc.analysis.poles.iter().cloned());
                match &oc.fatal {
                    None => {
                        all_stable = all_stable && oc.analysis.is_stable;
                        worst = worst.max(type_rank(oc.analysis.stability_type.clone()));
                        stab.notes.push(format!("[{}] is_stable = {} ({}); {}", oc.analysis.system_name, oc.analysis.is_stable, debug_unless_unknown(&oc.analysis.stability_type).unwrap_or_else(|| "stability type not decided".to_string()), oc.analysis.notes.join(" | ")));
                    }
                    Some(f) => stab.notes.push(format!("[{}] FAILED: {}", oc.analysis.system_name, f)),
                }
            }
            if outcomes.len() > 1 {
                stab.is_stable = all_stable;
                stab.stability_type = rank_to_type(worst);
                stab.notes.push(format!("{} models were analysed; is_stable is the conjunction over all of them and stability_type the worst case; the margin fields, the Routh array and any Lyapunov function belong to the first ('{}')", outcomes.len(), stab.system_name));
            }
            let basis = outcomes.iter().map(|o| o.basis.as_str()).collect::<Vec<&str>>().join(" || ");
            Ok(ControlModalityOutput {
                success: fatals.is_empty(),
                error: if fatals.is_empty() { None } else { Some(fatals.join(" | ")) },
                stability_result: Some(stab),
                query_result: Some(serde_json::json!({
                    "action": "AnalyzeStability",
                    "basis": basis,
                    "loops": loop_summaries,
                    "read_notes": notes,
                    "absent": absent,
                })),
                ..Default::default()
            })
        }

        ControlModalityAction::FrequencyResponse { system, freq_start_rad_s, freq_end_rad_s, points, response_type } => {
            let fr_id = executor.generate_id();
            let pair: Option<(Vec<f64>, Vec<f64>)> = if let Some(ref tf) = system.transfer_function {
                Some((tf.numerator.clone(), tf.denominator.clone()))
            } else if let Some(ref ss) = system.state_space {
                ss_siso_to_tf(&ss.a_matrix, &ss.b_matrix, &ss.c_matrix, &ss.d_matrix).ok()
            } else { None };
            let (num_c, den_c) = match pair {
                Some(p) => p,
                None => return Ok(ControlModalityOutput { success: false, error: Some("frequency response needs a transfer function or a SISO state-space model; no response is fabricated".into()), ..Default::default() }),
            };
            let (freqs, mag, phase) = PipelineExecutor::compute_bode(&num_c, &den_c, freq_start_rad_s, freq_end_rad_s, points);

            // −3 dB bandwidth is relative to the low-frequency magnitude, not to 0 dB.
            let ref_db = mag.first().copied().unwrap_or(0.0);
            let bw = freqs.iter().zip(mag.iter()).find(|(_, &m)| m <= ref_db - 3.0).map(|(&w, _)| w);
            let (res_peak, res_freq) = mag.iter().zip(freqs.iter()).fold((f64::NEG_INFINITY, 0.0), |(mp, mf), (&m, &f)| if m > mp { (m, f) } else { (mp, mf) });
            let res_rel = res_peak - ref_db;
            // Roll-off: slope over the last decade (or the whole span when shorter), dB per decade.
            let roll_off = if mag.len() >= 2 {
                let last = mag.len() - 1;
                let target_f = freqs[last] / 10.0;
                let j = freqs.iter().position(|&f| f >= target_f).unwrap_or(0).min(last - 1);
                let decades = (freqs[last] / freqs[j]).log10();
                if decades > 1e-9 && mag[last].is_finite() && mag[j].is_finite() { Some((mag[last] - mag[j]) / decades) } else { None }
            } else { None };

            Ok(ControlModalityOutput {
                success: true,
                frequency_response: Some(FrequencyResponseData {
                    freq_response_id: fr_id,
                    frequencies_rad_s: freqs,
                    magnitude_db: mag,
                    phase_deg: phase,
                    response_type,
                    bandwidth_3db_rad_s: bw,
                    resonant_freq_rad_s: if res_rel > 1e-6 { Some(res_freq) } else { None },
                    resonant_peak_db: if res_rel > 1e-6 { Some(res_rel) } else { None },
                    roll_off_db_per_decade: roll_off,
                }),
                ..Default::default()
            })
        }

        ControlModalityAction::SimulateResponse { graph_id, input_type, duration_sec, dt_sec, initial_state, state_space } => {
            let graph = executor.load_graph(graph_id)?;
            let mut simulated_plant: Option<u64> = None;
            let ss: Option<StateSpaceModel> = state_space.or_else(|| {
                graph.nodes.iter()
                    .filter(|n| matches!(n.node_type, ControlNodeType::PlantNode))
                    .find_map(|n| serde_json::from_str::<StateSpaceModel>(&n.content).ok().map(|m| {
                        simulated_plant = n.materialized_path.as_deref().and_then(|p| p.rsplit("/Plant/").next()).and_then(|id| id.parse().ok());
                        m
                    }))
            });
            let ss = match ss {
                Some(m) => m,
                None => return Ok(ControlModalityOutput { success: false, error: Some("no state-space model available: pass `state_space`, or store the plant's StateSpaceModel JSON in a PlantNode's content; no default plant is substituted".into()), ..Default::default() }),
            };
            if !(dt_sec > 0.0) || !(duration_sec > 0.0) || duration_sec / dt_sec > 2_000_000.0 {
                return Ok(ControlModalityOutput { success: false, error: Some("need duration_sec > 0, dt_sec > 0 and at most 2,000,000 steps".into()), ..Default::default() });
            }
            let mut result = PipelineExecutor::simulate_lti(&ss, &input_type, duration_sec, dt_sec, initial_state.as_deref());
            result.sim_id = executor.generate_id();
            result.plant_id = simulated_plant;
            Ok(ControlModalityOutput { success: true, simulation_result: Some(result), ..Default::default() })
        }

        ControlModalityAction::DesignLQR { a_matrix, b_matrix, q_matrix, r_matrix } => {
            let lqr_id = executor.generate_id();
            // Continuous-time LQR: Riccati ODE integrated to its stationary solution (see solve_care_lqr).
            match solve_care_lqr(&a_matrix, &b_matrix, &q_matrix, &r_matrix) {
                Err(e) => Ok(ControlModalityOutput { success: false, error: Some(e), ..Default::default() }),
                Ok((k_gain, p, cl_poles)) => {
                    // optimal_cost = trace(P): the optimal cost summed over the n unit-vector initial states
                    // (for a specific x0 the cost is x0ᵀ P x0).
                    let optimal_cost: f64 = (0..p.len()).map(|i| p[i][i]).sum();
                    Ok(ControlModalityOutput {
                        success: true,
                        lqr_solution: Some(LQRSolution { lqr_id, feedback_gain: k_gain, riccati_solution: p, closed_loop_poles: cl_poles, optimal_cost }),
                        ..Default::default()
                    })
                }
            }
        }

        ControlModalityAction::DesignMPC { plant_model, prediction_horizon, control_horizon, constraints, objective } => {
            // No QP solver exists in this pipeline: answer honestly instead of returning an empty "MPC" controller.
            let _ = (&plant_model, prediction_horizon, control_horizon, &constraints, &objective);
            Ok(ControlModalityOutput { success: false, error: Some("MPC design is not implemented: no quadratic-programming solver is available, so no controller is produced".into()), ..Default::default() })
        }

        ControlModalityAction::IdentifySystem { input_data, output_data, dt_sec, method, model_order } => {
            let model_id = executor.generate_id();
            let n = input_data.len().min(output_data.len());
            if n < 10 {
                return Ok(ControlModalityOutput { success: false, error: Some("Need ≥10 samples for system identification".into()), ..Default::default() });
            }

            let order = model_order.unwrap_or(2) as usize;

            // ARX: minimize ||Y - Phi*theta||^2
            // Build regressor matrix Phi for ARX(na, nb)
            let na = order; let nb = order;
            let n_reg = na + nb;
            let n_valid = n - na.max(nb);
            if n_valid < n_reg {
                return Ok(ControlModalityOutput { success: false, error: Some("Not enough data for this model order".into()), ..Default::default() });
            }

            // Phi rows: [-y(k-1)...-y(k-na), u(k-1)...u(k-nb)]
            let mut phi = vec![vec![0.0f64; n_reg]; n_valid];
            let mut y_vec = vec![0.0f64; n_valid];
            for k in 0..n_valid {
                let ki = k + na.max(nb);
                y_vec[k] = output_data[ki];
                for i in 0..na { phi[k][i] = -output_data[ki - i - 1]; }
                for i in 0..nb { phi[k][na + i] = input_data[ki - i - 1]; }
            }

            // Least squares: theta = (Phi'Phi)^{-1} Phi'Y
            // For small n_reg, compute via normal equations
            let mut phi_t_phi = vec![vec![0.0f64; n_reg]; n_reg];
            let mut phi_t_y = vec![0.0f64; n_reg];
            for k in 0..n_valid {
                for i in 0..n_reg {
                    phi_t_y[i] += phi[k][i] * y_vec[k];
                    for j in 0..n_reg { phi_t_phi[i][j] += phi[k][i] * phi[k][j]; }
                }
            }

            // Solve via Gaussian elimination (small system)
            let theta = match gaussian_elimination(&phi_t_phi, &phi_t_y) {
                Some(t) => t,
                None => return Ok(ControlModalityOutput { success: false, error: Some("normal equations are singular: the data are not persistently exciting for this model order; no parameters are fabricated".into()), ..Default::default() }),
            };

            // Compute fit
            let y_pred: Vec<f64> = (0..n_valid).map(|k| phi[k].iter().zip(theta.iter()).map(|(p, t)| p * t).sum()).collect();
            let y_mean = y_vec.iter().sum::<f64>() / n_valid as f64;
            let ss_tot: f64 = y_vec.iter().map(|&y| (y - y_mean).powi(2)).sum();
            let ss_res: f64 = y_vec.iter().zip(y_pred.iter()).map(|(y, yp)| (y - yp).powi(2)).sum();
            if ss_tot <= 1e-12 {
                return Ok(ControlModalityOutput { success: false, error: Some("output has no variance: fit percent is undefined".into()), ..Default::default() });
            }
            let fit = 100.0 * (1.0 - ss_res / ss_tot);

            // Convert ARX theta to transfer function: G(z) = B(z^{-1}) / A(z^{-1})
            let a_coeffs: Vec<f64> = std::iter::once(1.0).chain(theta[..na].iter().copied()).collect();
            let b_coeffs: Vec<f64> = theta[na..na+nb].to_vec();

            let n_params = n_reg as f64;
            let ss_res_pos = ss_res.max(1e-300);
            let aic = (n_valid as f64) * (ss_res_pos / n_valid as f64).ln() + 2.0 * n_params;
            let bic = (n_valid as f64) * (ss_res_pos / n_valid as f64).ln() + n_params * (n_valid as f64).ln();

            Ok(ControlModalityOutput {
                success: true,
                identified_model: Some(IdentifiedModel {
                    model_id,
                    method,
                    model_order: order as u32,
                    fit_percent: fit.max(0.0),
                    aic, bic,
                    transfer_function: Some(TransferFunctionModel {
                        tf_id: executor.generate_id(),
                        name: "identified".into(),
                        numerator: b_coeffs.clone(),
                        denominator: a_coeffs.clone(),
                        is_discrete: true,
                        sample_time: Some(dt_sec),
                        poles: poly_roots(&a_coeffs).unwrap_or_default(),
                        zeros: if b_coeffs.len() > 1 { poly_roots(&b_coeffs).unwrap_or_default() } else { vec![] },
                        ..Default::default()
                    }),
                    residuals_whiteness_p_value: None, // Ljung-Box test not implemented — absent, not fabricated
                    ..Default::default()
                }),
                ..Default::default()
            })
        }

        ControlModalityAction::Verify { graph_id, specifications } => {
            let graph = executor.load_graph(graph_id)?;
            // Pull stability/performance data from graph nodes
            let stab_node = graph.nodes.iter().find(|n| matches!(n.node_type, ControlNodeType::StabilityAnalysisNode));
            let sim_node = graph.nodes.iter().find(|n| matches!(n.node_type, ControlNodeType::SimulationResultNode));

            let results: Vec<VerificationResult> = specifications.iter().map(|spec| {
                let (measured, passed) = match spec.spec_type {
                    ControlSpecType::Stability => {
                        let v = stab_node.and_then(|n| n.is_stable).unwrap_or(false);
                        (if v { 1.0 } else { 0.0 }, v)
                    }
                    ControlSpecType::GainMargin => {
                        let gm = stab_node.and_then(|n| n.gain_margin_db).unwrap_or(0.0);
                        let bound = spec.bound_value;
                        (gm, match spec.bound_type { BoundType::Minimum => gm >= bound, BoundType::Maximum => gm <= bound, _ => (gm - bound).abs() < 1e-6 })
                    }
                    ControlSpecType::PhaseMargin => {
                        let pm = stab_node.and_then(|n| n.phase_margin_deg).unwrap_or(0.0);
                        let bound = spec.bound_value;
                        (pm, match spec.bound_type { BoundType::Minimum => pm >= bound, _ => pm <= bound })
                    }
                    ControlSpecType::Bandwidth => {
                        let bw = stab_node.and_then(|n| n.bandwidth_hz).unwrap_or(0.0);
                        let bound = spec.bound_value;
                        (bw, match spec.bound_type { BoundType::Minimum => bw >= bound, _ => bw <= bound })
                    }
                    _ => (0.0, false),
                };
                // A value the graph does not carry is NOT measured: the 0.0 above is a placeholder, never evidence.
                let available = match spec.spec_type {
                    ControlSpecType::Stability => stab_node.and_then(|n| n.is_stable).is_some(),
                    ControlSpecType::GainMargin => stab_node.and_then(|n| n.gain_margin_db).is_some(),
                    ControlSpecType::PhaseMargin => stab_node.and_then(|n| n.phase_margin_deg).is_some(),
                    ControlSpecType::Bandwidth => stab_node.and_then(|n| n.bandwidth_hz).is_some(),
                    _ => false,
                };
                let passed = passed && available;
                let margin = match spec.bound_type {
                    BoundType::Minimum => measured - spec.bound_value,
                    BoundType::Maximum => spec.bound_value - measured,
                    BoundType::Equality => -(measured - spec.bound_value).abs(),
                };
                VerificationResult { spec_id: spec.spec_id, passed, measured_value: measured, bound_value: spec.bound_value, margin, notes: if !available { "NOT MEASURED: the graph carries no value for this specification (measured_value 0.0 is a placeholder, not evidence)".to_string() } else if passed { "Specification met".to_string() } else { format!("Specification violated: measured={:.4}", measured) } }
            }).collect();

            Ok(ControlModalityOutput { success: true, verification_results: Some(results), ..Default::default() })
        }

        ControlModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                ControlGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                ControlGraphQuery::ClosedLoopPoles => {
                    let poles: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::PoleNode)).collect();
                    let unstable: Vec<_> = poles.iter().filter(|n| n.is_stable == Some(false)).collect();
                    serde_json::json!({ "poles": poles, "unstable_count": unstable.len() })
                }
                ControlGraphQuery::StabilityResults => {
                    let stabs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::StabilityAnalysisNode)).collect();
                    serde_json::json!({ "stability_analyses": stabs })
                }
                ControlGraphQuery::PerformanceSummary => {
                    let sims: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::SimulationResultNode)).collect();
                    let freq_resps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::FrequencyResponseNode)).collect();
                    serde_json::json!({ "simulations": sims, "frequency_responses": freq_resps })
                }
                ControlGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, ControlEdgeType::PlantIsKinematicChain | ControlEdgeType::FedByIMUSensor | ControlEdgeType::CommandsRobot3D | ControlEdgeType::TrackFromRadar | ControlEdgeType::NavigationFromSonar | ControlEdgeType::WaypointFromGeo | ControlEdgeType::ImplementedInCode | ControlEdgeType::ProvenInMath | ControlEdgeType::LinkQualityFromEM)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                ControlGraphQuery::PIDControllers => {
                    let pids: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::ControllerNode) && (n.kp.is_some() || n.ki.is_some() || n.kd.is_some())).collect();
                    serde_json::json!({ "pid_controllers": pids })
                }
                ControlGraphQuery::ActuatorSaturation => {
                    let acts: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::ActuatorNode)).collect();
                    serde_json::json!({ "actuators": acts })
                }
                ControlGraphQuery::SensorList => {
                    let sensors: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::SensorNode)).collect();
                    serde_json::json!({ "sensors": sensors })
                }
                ControlGraphQuery::VerificationResults => {
                    let vrs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ControlNodeType::VerificationResultNode)).collect();
                    let fails: Vec<_> = vrs.iter().filter(|n| n.is_stable == Some(false)).collect();
                    serde_json::json!({ "results": vrs, "fail_count": fails.len() })
                }
                ControlGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                ControlGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                ControlGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(ControlModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        ControlModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(ControlModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ControlModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                ControlSemanticHook::OnGraphCreated | ControlSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                ControlSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| e.from_node == e.to_node || (valid.contains(&e.from_node) && valid.contains(&e.to_node)));
                }
                ControlSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(ControlModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ControlModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ControlModalityAction::ExportProduct { graph_id, format } => {
            // SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): the body below was already HONEST (it writes the graph for JSON_Schema with real error handling and refuses
            // every other format by name) but sat unreachable behind the X1 early return, so even the working JSON export was disabled. The early return is removed.
            let ext = match &format {
                ControlExportFormat::MATLAB_M         => "m",
                ControlExportFormat::Python_Control   => "py",
                ControlExportFormat::Simulink_SLX     => "slx",
                ControlExportFormat::ACADO            => "cpp",
                ControlExportFormat::Casadi_Python    => "py",
                ControlExportFormat::JSON_Schema      => "json",
                ControlExportFormat::CSV_Bode         => "csv",
                ControlExportFormat::CSV_StepResponse => "csv",
                ControlExportFormat::Custom(s)        => "dat",
            };
            // Only the JSON export is implemented; every other format answers honestly instead of
            // returning a path to a file that was never written.
            if !matches!(format, ControlExportFormat::JSON_Schema) {
                return Ok(ControlModalityOutput { success: false, error: Some(format!("export format {:?} is not implemented; no file was written", format)), ..Default::default() });
            }
            let graph = executor.load_graph(graph_id)?;
            let export_path = std::env::temp_dir().join(format!("ctrl_export_{}.{}", graph_id, ext)).to_string_lossy().to_string();
            let body = serde_json::to_string_pretty(&graph).map_err(|e| format!("export serialization failed: {}", e))?;
            std::fs::write(&export_path, body).map_err(|e| format!("export write failed: {}", e))?;
            Ok(ControlModalityOutput { success: true, export_path: Some(export_path), ..Default::default() })
        }

        ControlModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("control_systems", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(ControlModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(ControlModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        ControlModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    ControlOperation::ReanalyzeStability => { not_done.push("ReanalyzeStability: not done — the stored graph holds RESULTS, not the source data / model this needs; run AnalyzeStability with the system model (the previous body only wrote a version note claiming the work)".to_string()); }
                    ControlOperation::RetunePID { method } => { let _ = (&method,); not_done.push("RetunePID: not done — the stored graph holds RESULTS, not the source data / model this needs; run TunePID with the plant model (the previous body only wrote a version note claiming the work)".to_string()); }
                    ControlOperation::ResimulateStep => { not_done.push("ResimulateStep: not done — the stored graph holds RESULTS, not the source data / model this needs; run the step simulation with the system model (the previous body only wrote a version note claiming the work)".to_string()); }
                    ControlOperation::CrossLinkToKinematics { kin_graph_id } => { let _ = (&kin_graph_id,); not_done.push("CrossLinkToKinematics: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    ControlOperation::CrossLinkToIMU { imu_graph_id } => { let _ = (&imu_graph_id,); not_done.push("CrossLinkToIMU: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    ControlOperation::ExportToMatlab => {
                        // 2026-11-26: reported in not_done instead of an early return that discarded the other operations' changes.
                        not_done.push("ExportToMatlab: not implemented (no .mat writer)".to_string());
                    }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ControlModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// HELPER: static version of extract_json_object for use in non-async contexts
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    fn extract_json_object_static(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: reviewed (shared/llm_review.rs)
}

// ─────────────────────────────────────────────────────────────────────────────
// GAUSSIAN ELIMINATION — for system identification least squares
// ─────────────────────────────────────────────────────────────────────────────

fn gaussian_elimination(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a.len();
    if n == 0 || b.len() != n { return None; }

    // Augmented matrix [A | b]
    let mut aug: Vec<Vec<f64>> = a.iter().enumerate().map(|(i, row)| {
        let mut r = row.clone();
        r.push(b[i]);
        r
    }).collect();

    for col in 0..n {
        // Partial pivot
        let max_row = (col..n).max_by(|&r1, &r2| aug[r1][col].abs().partial_cmp(&aug[r2][col].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        aug.swap(col, max_row);
        let pivot = aug[col][col];
        if pivot.abs() < 1e-12 { return None; }
        for j in col..=n { aug[col][j] /= pivot; }
        for row in 0..n {
            if row != col {
                let factor = aug[row][col];
                for j in col..=n { aug[row][j] -= factor * aug[col][j]; }
            }
        }
    }

    Some((0..n).map(|i| aug[i][n]).collect())
}


// ─────────────────────────────────────────────────────────────────────────────
// PURE-MATH HELPERS (honesty pass 2026-10-31, fork G): real linear algebra and
// polynomial root finding so no result is canned or silently empty.
// compiles since 2026-12-14 (built locally; was marked pending the EU build gate).
// ─────────────────────────────────────────────────────────────────────────────

fn mat_mul(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    let m = b.first().map(|r| r.len()).unwrap_or(0);
    let mut out = vec![vec![0.0f64; m]; n];
    for i in 0..n {
        for l in 0..b.len().min(a[i].len()) {
            let v = a[i][l];
            if v == 0.0 { continue; }
            for j in 0..m { out[i][j] += v * b[l][j]; }
        }
    }
    out
}

fn mat_transpose(a: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    let m = a.first().map(|r| r.len()).unwrap_or(0);
    let mut t = vec![vec![0.0f64; n]; m];
    for i in 0..n { for j in 0..m { t[j][i] = a[i][j]; } }
    t
}

/// Gauss-Jordan inverse with partial pivoting; None when singular or not square.
fn mat_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return None; }
    let mut aug: Vec<Vec<f64>> = (0..n).map(|i| {
        let mut r = a[i].clone();
        r.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
        r
    }).collect();
    for col in 0..n {
        let mut piv = col;
        for r in (col + 1)..n { if aug[r][col].abs() > aug[piv][col].abs() { piv = r; } }
        if aug[piv][col].abs() < 1e-12 { return None; }
        aug.swap(col, piv);
        let p = aug[col][col];
        for j in 0..(2 * n) { aug[col][j] /= p; }
        for r in 0..n {
            if r != col {
                let f = aug[r][col];
                if f != 0.0 { for j in 0..(2 * n) { aug[r][j] -= f * aug[col][j]; } }
            }
        }
    }
    Some(aug.into_iter().map(|r| r[n..].to_vec()).collect())
}

fn trim_leading_zeros(mut c: Vec<f64>) -> Vec<f64> {
    let scale = c.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let eps = 1e-12 * scale.max(1e-300);
    while c.len() > 1 && c[0].abs() <= eps { c.remove(0); }
    c
}

/// Faddeev–LeVerrier: characteristic polynomial coefficients det(sI−A) =
/// c[0] s^n + c[1] s^(n−1) + … (c[0] = 1) and the adjugate coefficient matrices
/// M_0..M_(n−1) with adj(sI−A) = Σ M_k s^(n−1−k).
fn faddeev_leverrier(a: &[Vec<f64>]) -> Option<(Vec<f64>, Vec<Vec<Vec<f64>>>)> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return None; }
    let ident: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    let mut c = vec![1.0f64];
    let mut ms: Vec<Vec<Vec<f64>>> = vec![ident];
    for k in 1..=n {
        let am = mat_mul(a, &ms[k - 1]);
        let tr: f64 = (0..n).map(|i| am[i][i]).sum();
        let ck = -tr / k as f64;
        c.push(ck);
        if k < n {
            let mut mk = am;
            for i in 0..n { mk[i][i] += ck; }
            ms.push(mk);
        }
    }
    Some((c, ms))
}

/// SISO state-space → (numerator, denominator), highest power first.
fn ss_siso_to_tf(a: &[Vec<f64>], b: &[Vec<f64>], c: &[Vec<f64>], d: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let n = a.len();
    if n == 0 || b.len() != n || b.iter().any(|r| r.len() != 1) || c.len() != 1 || c[0].len() != n {
        return Err("only SISO state-space models (A n×n, B n×1, C 1×n) convert to one transfer function; convert MIMO per input/output channel".to_string());
    }
    let dval = d.first().and_then(|r| r.first()).copied().unwrap_or(0.0);
    let (den, ms) = faddeev_leverrier(a).ok_or_else(|| "A must be square and non-empty".to_string())?;
    let mut num = vec![0.0f64; n + 1];
    for j in 0..=n {
        num[j] = dval * den[j];
        if j >= 1 {
            let mb = mat_mul(&ms[j - 1], b);
            let cmb: f64 = (0..n).map(|i| c[0][i] * mb[i][0]).sum();
            num[j] += cmb;
        }
    }
    Ok((trim_leading_zeros(num), den))
}

/// Strictly-proper-or-proper transfer function → controllable canonical form (SISO).
fn tf_to_ss_siso(num: &[f64], den: &[f64]) -> Result<StateSpaceModel, String> {
    let den = trim_leading_zeros(den.to_vec());
    let num = trim_leading_zeros(num.to_vec());
    let n = den.len().saturating_sub(1);
    if n == 0 { return Err("denominator must have degree ≥ 1".to_string()); }
    if num.len() > den.len() { return Err("improper transfer function (numerator degree > denominator degree)".to_string()); }
    let lead = den[0];
    if lead.abs() < 1e-300 { return Err("zero leading denominator coefficient".to_string()); }
    let a_c: Vec<f64> = den[1..].iter().map(|v| v / lead).collect();
    let mut b_c = vec![0.0f64; n + 1];
    let off = (n + 1) - num.len();
    for (i, v) in num.iter().enumerate() { b_c[off + i] = v / lead; }
    let mut a_m = vec![vec![0.0f64; n]; n];
    for j in 0..n { a_m[0][j] = -a_c[j]; }
    for i in 1..n { a_m[i][i - 1] = 1.0; }
    let mut b_m = vec![vec![0.0f64]; n];
    b_m[0][0] = 1.0;
    let c_m = vec![(0..n).map(|j| b_c[j + 1] - a_c[j] * b_c[0]).collect::<Vec<f64>>()];
    let d_m = vec![vec![b_c[0]]];
    Ok(StateSpaceModel {
        a_matrix: a_m, b_matrix: b_m, c_matrix: c_m, d_matrix: d_m,
        state_names: (1..=n).map(|i| format!("x{}", i)).collect(),
        input_names: vec!["u".into()],
        output_names: vec!["y".into()],
    })
}

fn cx_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn cx_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

/// Polynomial roots (coefficients highest power first) by Durand–Kerner.
/// None when the iteration does not converge (e.g. repeated roots) — absent, never guessed.
fn poly_roots(coeffs: &[f64]) -> Option<Vec<ComplexNumber>> {
    let mut c = trim_leading_zeros(coeffs.to_vec());
    let mut zero_roots = 0usize;
    while c.len() > 1 && c.last().map_or(false, |v| v.abs() < 1e-14) { c.pop(); zero_roots += 1; }
    let deg = c.len().saturating_sub(1);
    let mut out: Vec<ComplexNumber> = (0..zero_roots).map(|_| ComplexNumber { real: 0.0, imag: 0.0 }).collect();
    if deg == 0 { return Some(out); }
    let lead = c[0];
    if lead.abs() < 1e-300 { return None; }
    let mon: Vec<f64> = c.iter().map(|v| v / lead).collect();
    let r = 1.0 + mon[1..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut z: Vec<(f64, f64)> = (0..deg).map(|k| {
        let ang = 2.0 * std::f64::consts::PI * (k as f64) / (deg as f64) + 0.4;
        (0.5 * r * ang.cos(), 0.5 * r * ang.sin())
    }).collect();
    let eval = |x: (f64, f64)| -> (f64, f64) {
        let mut acc = (1.0f64, 0.0f64);
        for &co in &mon[1..] { acc = cx_mul(acc, x); acc.0 += co; }
        acc
    };
    let mut converged = false;
    for _ in 0..3000 {
        let mut maxd = 0.0f64;
        for i in 0..deg {
            let p = eval(z[i]);
            let mut den = (1.0f64, 0.0f64);
            for j in 0..deg { if j != i { den = cx_mul(den, (z[i].0 - z[j].0, z[i].1 - z[j].1)); } }
            if den.0.abs() + den.1.abs() < 1e-300 { continue; }
            let delta = cx_div(p, den);
            z[i].0 -= delta.0;
            z[i].1 -= delta.1;
            maxd = maxd.max(delta.0.abs() + delta.1.abs());
        }
        if !maxd.is_finite() { return None; }
        if maxd < 1e-13 * r.max(1.0) { converged = true; break; }
        // 2026-11-30: BACKWARD-ERROR stop. A root of multiplicity m is attainable only to ~eps^(1/m) (a triple root: ~6e-6), so the step-size
        // test above can never pass for repeated roots ((s+1)^3 "did not converge"). Every root whose residual |p(z)| is at rounding level
        // (<= 8·eps·Σ|a_k||z|^k, the standard Horner error bound) is as exact as f64 allows.
        if z.iter().all(|&zi| {
            let p = eval(zi);
            let az = (zi.0 * zi.0 + zi.1 * zi.1).sqrt();
            let bound = mon.iter().fold(0.0f64, |acc, co| acc * az + co.abs());
            (p.0 * p.0 + p.1 * p.1).sqrt() <= 8.0 * f64::EPSILON * bound
        }) { converged = true; break; }
    }
    if !converged { return None; }
    for (re, im) in z {
        out.push(ComplexNumber {
            real: if re.abs() < 1e-12 * r { 0.0 } else { re },
            imag: if im.abs() < 1e-10 * r { 0.0 } else { im },
        });
    }
    Some(out)
}

/// Eigenvalues of a square matrix via its characteristic polynomial (exact coefficients,
/// then root finding). None when A is not square or root finding did not converge.
fn eigenvalues(a: &[Vec<f64>]) -> Option<Vec<ComplexNumber>> {
    let (cp, _) = faddeev_leverrier(a)?;
    poly_roots(&cp)
}

/// One matrix row per line, numbers separated by commas, semicolons or blanks; empty lines and lines starting with `#` or `%` are comments.
fn parse_matrix(text: &str) -> Result<Vec<Vec<f64>>, String> {
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('%') { continue; }
        let row: Result<Vec<f64>, _> = line.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|t| !t.is_empty()).map(|t| t.parse::<f64>()).collect();
        let row = row.map_err(|_| format!("line {}: `{line}` is not a row of numbers", i + 1))?;
        if rows.first().map_or(false, |r| r.len() != row.len()) { return Err(format!("line {}: {} values where the first row has {}", i + 1, row.len(), rows[0].len())); }
        rows.push(row);
    }
    if rows.is_empty() { return Err("no matrix row".to_string()); }
    Ok(rows)
}

/// The plant a data source STATES, if it is one of the kinds that state one.
fn stated_model(data: &ControlDataSource) -> Option<Result<(PlantModel, String), String>> {
    match data {
        ControlDataSource::InlinePlant { plant } => Some(Ok((plant.clone(), format!("InlinePlant: {}", plant.name)))),
        ControlDataSource::StateSpaceMatrices { a_file, b_file, c_file, d_file, dt_sec } => Some((|| -> Result<(PlantModel, String), String> {
            let read = |path: &str| -> Result<Vec<Vec<f64>>, String> { parse_matrix(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| format!("{path}: {e}")) };
            let (a, b, c, d) = (read(a_file)?, read(b_file)?, read(c_file)?, read(d_file)?);
            let n = a.len();
            let (m, p) = (b[0].len(), c.len());
            if a[0].len() != n || b.len() != n || c[0].len() != n || d.len() != p || d[0].len() != m {
                return Err(format!("matrix sizes do not fit: A {}×{}, B {}×{}, C {}×{}, D {}×{}", a.len(), a[0].len(), b.len(), b[0].len(), c.len(), c[0].len(), d.len(), d[0].len()));
            }
            let name = std::path::Path::new(a_file).file_stem().and_then(|x| x.to_str()).unwrap_or("state-space plant").to_string();
            let plant = PlantModel {
                plant_id: 1, name, model_type: if dt_sec.is_some() { PlantModelType::DiscreteLTI } else { PlantModelType::LinearTimeInvariant },
                n_states: n as u32, n_inputs: m as u32, n_outputs: p as u32, is_discrete: dt_sec.is_some(), sample_time_sec: *dt_sec,
                state_space: Some(StateSpaceModel { a_matrix: a, b_matrix: b, c_matrix: c, d_matrix: d, ..Default::default() }), ..Default::default()
            };
            Ok((plant, format!("state-space matrices {a_file}, {b_file}, {c_file}, {d_file}")))
        })()),
        // 2026-12-14: the other sources that STATE a linear model
        ControlDataSource::TransferFunctionCoefficients { file_path, is_discrete, sample_time } => Some(tf_file(file_path).and_then(|named| plant_from(named, file_path, *is_discrete, *sample_time))),
        ControlDataSource::MatlabFile { file_path, system_variable } => Some(mat_named(file_path, system_variable.as_deref()).and_then(|named| { let dt = named_dt(&named); plant_from(named, file_path, dt.is_some(), dt) })),
        ControlDataSource::PythonControl { file_path, format: PythonControlFormat::JSON } => Some(json_named(file_path).and_then(|named| { let dt = named_dt(&named); plant_from(named, file_path, dt.is_some(), dt) })),
        _ => None,
    }
}

/// Matrices and coefficient rows by lower-case name (a, b, c, d, numerator, denominator, dt), as a source file states them.
type Named = std::collections::BTreeMap<String, Vec<Vec<f64>>>;

/// The sample time a source states: positive seconds (0 or absent = continuous).
fn named_dt(n: &Named) -> Option<f64> { n.get("dt").and_then(|v| v.first()?.first().copied()).filter(|t| *t > 0.0) }

fn canonical(key: &str) -> String {
    match key.to_ascii_lowercase().as_str() { "num" | "numerator" => "numerator".into(), "den" | "denominator" => "denominator".into(), "ts" | "dt" | "sample_time" => "dt".into(), k => k.to_string() }
}

/// A JSON object with A/B/C/D or numerator/denominator, or a text file of two coefficient rows (numerator, then denominator).
fn tf_file(path: &str) -> Result<Named, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    if text.trim_start().starts_with('{') { return json_named(path); }
    let rows: Vec<Vec<f64>> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('%'))
        .map(|l| l.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|t| !t.is_empty()).map(|t| t.parse::<f64>().map_err(|_| format!("{path}: `{l}` is not a row of numbers"))).collect())
        .collect::<Result<_, _>>()?;
    if rows.len() != 2 { return Err(format!("{path}: a coefficient file has two rows (numerator, denominator), this one has {}", rows.len())); }
    Ok([("numerator".to_string(), vec![rows[0].clone()]), ("denominator".to_string(), vec![rows[1].clone()])].into())
}

fn json_named(path: &str) -> Result<Named, String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| format!("{path}: not JSON: {e}"))?;
    let obj = v.as_object().ok_or_else(|| format!("{path}: not a JSON object"))?;
    let mut out = Named::new();
    for (k, x) in obj {
        let row = |x: &serde_json::Value| -> Option<Vec<f64>> { x.as_array()?.iter().map(|n| n.as_f64()).collect() };
        let m = x.as_f64().map(|n| vec![vec![n]]).or_else(|| row(x).map(|r| vec![r])).or_else(|| x.as_array()?.iter().map(row).collect());
        if let Some(m) = m { out.insert(canonical(k), m); }
    }
    Ok(out)
}

/// The model variables of a `.mat` file: from the named struct variable, else from the top level.
fn mat_named(path: &str, variable: Option<&str>) -> Result<Named, String> {
    use matfile::MatVal;
    let all = matfile::read(path)?;
    let vars: std::collections::BTreeMap<String, MatVal> = match variable {
        Some(n) => match all.get(n).ok_or_else(|| format!("{path}: no variable '{n}' (variables: {})", all.keys().cloned().collect::<Vec<_>>().join(", ")))? {
            MatVal::Struct { elems, .. } => elems.first().cloned().ok_or_else(|| format!("{path}: '{n}' is an empty struct"))?,
            _ => return Err(format!("{path}: '{n}' is not a struct (a MATLAB state-space object is opaque to readers: save its A, B, C, D matrices)")),
        },
        None => all,
    };
    let mut out = Named::new();
    for (k, v) in &vars {
        if let MatVal::Num { dims, re, im: None, .. } = v {
            if dims.len() != 2 || dims[0] * dims[1] != re.len() { continue; }
            let (r, c) = (dims[0], dims[1]);
            out.insert(canonical(k), (0..r).map(|i| (0..c).map(|j| re[j * r + i]).collect()).collect());   // stored column by column
        }
    }
    Ok(out)
}

/// A plant from stated matrices or coefficients; sizes must fit, nothing is completed.
fn plant_from(n: Named, path: &str, discrete: bool, sample_time: Option<f64>) -> Result<(PlantModel, String), String> {
    let name = std::path::Path::new(path).file_stem().and_then(|x| x.to_str()).unwrap_or("plant").to_string();
    let base = PlantModel { plant_id: 1, name: name.clone(), model_type: if discrete { PlantModelType::DiscreteLTI } else { PlantModelType::LinearTimeInvariant }, is_discrete: discrete, sample_time_sec: sample_time, ..Default::default() };
    if let (Some(a), Some(b), Some(c), Some(d)) = (n.get("a"), n.get("b"), n.get("c"), n.get("d")) {
        let states = a.len();
        let (inputs, outputs) = (b.first().map_or(0, Vec::len), c.len());
        if states == 0 || inputs == 0 || outputs == 0 || a.iter().any(|r| r.len() != states) || b.len() != states || b.iter().any(|r| r.len() != inputs) || c.iter().any(|r| r.len() != states) || d.len() != outputs || d.iter().any(|r| r.len() != inputs) {
            return Err(format!("{path}: matrix sizes do not fit (A {}×{}, B {}×{inputs}, C {outputs}×{}, D {}×{})", states, a.first().map_or(0, Vec::len), b.len(), c.first().map_or(0, Vec::len), d.len(), d.first().map_or(0, Vec::len)));
        }
        let plant = PlantModel { n_states: states as u32, n_inputs: inputs as u32, n_outputs: outputs as u32, state_space: Some(StateSpaceModel { a_matrix: a.clone(), b_matrix: b.clone(), c_matrix: c.clone(), d_matrix: d.clone(), ..Default::default() }), ..base };
        return Ok((plant, format!("state-space model from {path}")));
    }
    let row = |k: &str| -> Option<Vec<f64>> { let m = n.get(k)?; if m.len() == 1 { Some(m[0].clone()) } else if m.iter().all(|r| r.len() == 1) { Some(m.iter().map(|r| r[0]).collect()) } else { None } };
    match (row("numerator"), row("denominator")) {
        (Some(num), Some(den)) if !num.is_empty() && den.first().is_some_and(|x| *x != 0.0) => {
            let tf = TransferFunctionModel { tf_id: 1, name, numerator: num, denominator: den.clone(), is_discrete: discrete, sample_time, ..Default::default() };
            let plant = PlantModel { n_states: (den.len() - 1) as u32, n_inputs: 1, n_outputs: 1, transfer_functions: vec![tf], ..base };
            Ok((plant, format!("transfer function from {path}")))
        }
        _ => Err(format!("{path}: states neither A, B, C, D nor numerator and denominator (found: {})", n.keys().cloned().collect::<Vec<_>>().join(", "))),
    }
}

/// Stability from the poles: eigenvalues of A, or without a state-space form the roots of every transfer-function denominator. None when no pole could be computed.
fn stability_of(plant: &PlantModel, analysis_id: u64) -> Option<StabilityAnalysis> {
    let discrete = plant.is_discrete;
    let roots: Vec<ComplexNumber> = match &plant.state_space {
        Some(ss) => eigenvalues(&ss.a_matrix)?,
        None => {
            let mut all = Vec::new();
            for tf in &plant.transfer_functions { all.extend(poly_roots(&tf.denominator)?); }
            all
        }
    };
    if roots.is_empty() { return None; }
    let mut poles: Vec<Pole> = roots.into_iter().map(|p| pole_from(p, discrete)).collect();
    mark_dominant(&mut poles, discrete);
    let is_stable = poles.iter().all(|p| p.is_stable);
    let notes = vec![if discrete { "computed from the poles; discrete time: stable inside the unit circle".to_string() } else { "computed from the poles; continuous time: stable in the open left half-plane".to_string() }];
    Some(StabilityAnalysis { analysis_id, system_name: plant.name.clone(), method: StabilityMethod::EigenvalueAnalysis, is_stable, stability_type: if is_stable { StabilityType::AsymptoticallyStable } else { StabilityType::Unstable }, poles, notes, ..Default::default() })
}

#[cfg(test)]
mod stated_model_tests {
    use super::*;
    #[test]
    fn matrices_parse_and_a_plant_is_stable_by_its_eigenvalues() {
        assert_eq!(parse_matrix("# A\n0, 1\n-2 -3\n").unwrap(), vec![vec![0.0, 1.0], vec![-2.0, -3.0]]);
        assert!(parse_matrix("1 2\n3").is_err() && parse_matrix("a b").is_err() && parse_matrix("").is_err());
        let plant = |a: Vec<Vec<f64>>| PlantModel { name: "p".into(), state_space: Some(StateSpaceModel { a_matrix: a, ..Default::default() }), ..Default::default() };
        assert!(stability_of(&plant(vec![vec![0.0, 1.0], vec![-2.0, -3.0]]), 1).unwrap().is_stable);
        assert!(!stability_of(&plant(vec![vec![1.0, 0.0], vec![0.0, -1.0]]), 1).unwrap().is_stable);
        assert!(stability_of(&PlantModel::default(), 1).is_none());
    }
}

fn pole_from(p: ComplexNumber, discrete: bool) -> Pole {
    let wn = (p.real * p.real + p.imag * p.imag).sqrt();
    if discrete {
        // z-plane pole: stable inside the unit circle; ω_n/ζ need the sample time (not in the model) → 0 and noted by the caller.
        return Pole { is_stable: wn < 1.0, natural_freq_rad_s: 0.0, damping_ratio: 0.0, decay_rate: 0.0, is_dominant: false, value: p };
    }
    let zeta = if wn > 1e-12 { -p.real / wn } else { 0.0 };
    Pole { is_stable: p.real < 0.0, natural_freq_rad_s: wn, damping_ratio: zeta, decay_rate: -p.real, is_dominant: false, value: p }
}

fn mark_dominant(poles: &mut [Pole], discrete: bool) {
    let key = |p: &Pole| if discrete { p.value.real.hypot(p.value.imag) } else { p.value.real };
    let best = poles.iter().filter(|p| p.is_stable).map(|p| key(p)).fold(f64::NEG_INFINITY, f64::max);
    if best.is_finite() { for p in poles.iter_mut() { if p.is_stable && (key(p) - best).abs() < 1e-9 { p.is_dominant = true; } } }
}

/// Continuous-time LQR: integrate the Riccati ODE P' = AᵀP + PA − P B R⁻¹ Bᵀ P + Q from P = 0
/// (RK4) until stationary. Returns (K, P, closed-loop poles) or an honest error.
fn solve_care_lqr(a: &[Vec<f64>], b: &[Vec<f64>], q: &[Vec<f64>], r: &[Vec<f64>]) -> Result<(Vec<Vec<f64>>, Vec<Vec<f64>>, Vec<ComplexNumber>), String> {
    let n = a.len();
    let m = b.first().map(|x| x.len()).unwrap_or(0);
    if n == 0 || m == 0 || a.iter().any(|x| x.len() != n) || b.len() != n || b.iter().any(|x| x.len() != m)
        || q.len() != n || q.iter().any(|x| x.len() != n) || r.len() != m || r.iter().any(|x| x.len() != m) {
        return Err("dimension mismatch: need A n×n, B n×m, Q n×n, R m×m".to_string());
    }
    let rinv = mat_inverse(r).ok_or_else(|| "R must be invertible (positive definite)".to_string())?;
    let bt = mat_transpose(b);
    let s = mat_mul(&mat_mul(b, &rinv), &bt);
    let at = mat_transpose(a);
    let deriv = |p: &Vec<Vec<f64>>| -> Vec<Vec<f64>> {
        let t1 = mat_mul(&at, p);
        let t2 = mat_mul(p, a);
        let t3 = mat_mul(&mat_mul(p, &s), p);
        let mut o = vec![vec![0.0f64; n]; n];
        for i in 0..n { for j in 0..n { o[i][j] = t1[i][j] + t2[i][j] - t3[i][j] + q[i][j]; } }
        o
    };
    let norm = a.iter().map(|row| row.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0f64, f64::max);
    let h = 0.02 / (1.0 + norm);
    let max_steps = ((2.0e8 / ((n * n * n) as f64 * 12.0)) as usize).clamp(2_000, 400_000);
    let mut p = vec![vec![0.0f64; n]; n];
    let mut converged = false;
    for step in 0..max_steps {
        let k1 = deriv(&p);
        let add = |base: &Vec<Vec<f64>>, k: &Vec<Vec<f64>>, f: f64| -> Vec<Vec<f64>> {
            (0..n).map(|i| (0..n).map(|j| base[i][j] + f * k[i][j]).collect()).collect()
        };
        let k2 = deriv(&add(&p, &k1, h / 2.0));
        let k3 = deriv(&add(&p, &k2, h / 2.0));
        let k4 = deriv(&add(&p, &k3, h));
        for i in 0..n { for j in 0..n { p[i][j] += h / 6.0 * (k1[i][j] + 2.0 * k2[i][j] + 2.0 * k3[i][j] + k4[i][j]); } }
        if p.iter().any(|row| row.iter().any(|v| !v.is_finite())) { return Err("Riccati integration diverged: (A,B) is probably not stabilizable for this Q,R".to_string()); }
        if step % 50 == 0 {
            let d = deriv(&p);
            let dmax = d.iter().flat_map(|row| row.iter()).fold(0.0f64, |m, v| m.max(v.abs()));
            let pmax = p.iter().flat_map(|row| row.iter()).fold(0.0f64, |m, v| m.max(v.abs()));
            if dmax < 1e-10 * (1.0 + pmax) { converged = true; break; }
        }
    }
    if !converged { return Err(format!("Riccati iteration did not converge in {} steps (slow modes, or not stabilizable/detectable)", max_steps)); }
    let k_gain = mat_mul(&mat_mul(&rinv, &bt), &p);
    let bk = mat_mul(b, &k_gain);
    let acl: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| a[i][j] - bk[i][j]).collect()).collect();
    let poles = eigenvalues(&acl).ok_or_else(|| "closed-loop eigenvalues could not be computed (root finding did not converge)".to_string())?;
    if poles.iter().any(|z| z.real >= -1e-9) { return Err("closed loop is not asymptotically stable: (A,B) not stabilizable or Q not detectable".to_string()); }
    Ok((k_gain, p, poles))
}

/// First-order-plus-dead-time (K, L, T) from the unit-step response of a stable SISO
/// transfer function, by the tangent-at-steepest-slope method.
fn fopdt_from_tf(num: &[f64], den: &[f64]) -> Result<(f64, f64, f64), String> {
    let ss = tf_to_ss_siso(num, den)?;
    let poles = poly_roots(den).ok_or_else(|| "denominator roots did not converge".to_string())?;
    let slowest = poles.iter().map(|p| -p.real).fold(f64::INFINITY, f64::min);
    if poles.is_empty() || poles.iter().any(|p| p.real >= 0.0) || !slowest.is_finite() || slowest <= 0.0 {
        return Err("step-response tuning needs a strictly stable plant (all poles in the open left half-plane)".to_string());
    }
    let tmax = 10.0 / slowest;
    let dt = tmax / 5000.0;
    let sim = PipelineExecutor::simulate_lti(&ss, &SimulationInput::Step { amplitude: 1.0, step_time_sec: 0.0 }, tmax, dt, None);
    let y: Vec<f64> = sim.output_trajectory.iter().map(|v| v.first().copied().unwrap_or(0.0)).collect();
    if y.len() < 10 { return Err("step response too short".to_string()); }
    // 2026-11-30: the DC gain is EXACT for a stable plant: G(0) = num(0)/den(0) (coefficients highest power first: the constant term is last).
    // The final simulated sample was used before; at 10/slowest-pole it has not settled for repeated poles ((s+1)^3: 0.9972, not 1).
    // no fallback to the simulated value: a plant whose den(0) is 0 has a pole at the origin (not strictly stable, refused above) — an error, said
    let k = match (num.last(), den.last()) { (Some(n0), Some(d0)) if d0.abs() > 1e-300 => n0 / d0, _ => return Err("DC gain undefined: den(0) = 0 (a pole at the origin)".to_string()) };
    if k.abs() < 1e-9 { return Err("zero DC gain: cannot fit a first-order-plus-dead-time model".to_string()); }
    let mut best_i = 1usize;
    let mut best_s = f64::NEG_INFINITY;
    for i in 1..y.len() { let sl = (y[i] - y[i - 1]) / dt * k.signum(); if sl > best_s { best_s = sl; best_i = i; } }
    if best_s <= 1e-12 { return Err("no rising slope in the step response".to_string()); }
    let t_ip = sim.time[best_i];
    let y_ip = y[best_i];
    let slope = (y[best_i] - y[best_i - 1]) / dt;
    let l = (t_ip - y_ip / slope).max(0.0);
    let t1 = t_ip + (k - y_ip) / slope;
    let t_const = t1 - l;
    if t_const <= 0.0 { return Err("could not fit a positive time constant".to_string()); }
    Ok((k, l, t_const))
}

// ─────────────────────────────────────────────────────────────────────────────
// STABILITY ANALYSIS HELPERS (2026-12-11, register row `AnalyzeStability`):
// loop closure by convolution, Durand–Kerner with a stated tolerance and
// iteration ceiling, Routh–Hurwitz with the degenerate rows distinguished,
// bisection-refined margins on a stated grid, steady-state error constants,
// a Nyquist encirclement count and the LTI Lyapunov equation. No new
// dependency: everything below is hand-rolled on f64 pairs over the existing
// cx_mul/cx_div, trim_leading_zeros, faddeev_leverrier, mat_mul/mat_transpose
// and gaussian_elimination helpers.
// ─────────────────────────────────────────────────────────────────────────────

/// Durand–Kerner step tolerance relative to the coefficient scale (the same order the superseded
/// inline finder inside `poly_roots` used).
const DK_DEFAULT_TOL: f64 = 1e-13;
/// Durand–Kerner iteration ceiling. An algorithm parameter, not a results cap: when it is reached
/// the run reports `ceiling_reached` and the max residual |p(z)| at the returned roots.
const DK_DEFAULT_MAX_ITER: u32 = 3000;
/// Frequency grid for gain/phase margins (a named algorithm parameter, stated in every report).
const MARGIN_GRID_START_RAD_S: f64 = 1e-4;
const MARGIN_GRID_END_RAD_S: f64 = 1e6;
const MARGIN_GRID_POINTS: u32 = 1201;
/// Bisection refinement ceiling per crossover (relative half-width target 1e-10).
const BISECT_MAX_ITER: u32 = 80;
/// Boundary classification width: a pole within this of Re = 0 (continuous) or |z| = 1 (discrete)
/// counts as ON the stability boundary (marginal), neither inside nor outside.
const AXIS_TOL_DEFAULT: f64 = 1e-9;
/// Relative pivot/zero threshold for the Routh array.
const EPS_PIVOT_REL: f64 = 1e-12;

/// One Durand–Kerner run: the roots plus the bookkeeping the caller reports verbatim.
#[derive(Debug, Clone)]
struct RootSolve {
    roots: Vec<ComplexNumber>,
    converged: bool,
    /// True when convergence came from the backward-error (residual) criterion rather than the
    /// step tolerance — the case for repeated roots, which f64 attains only to ~eps^(1/multiplicity).
    residual_converged: bool,
    ceiling_reached: bool,
    /// The iteration stopped early because the step became non-finite (divergence).
    diverged: bool,
    iterations: u32,
    /// Max |p(z)| over the returned roots; −1.0 when every residual was non-finite.
    max_residual: f64,
}

/// Polynomial roots (coefficients highest power first) by Durand–Kerner with a caller-settable
/// step tolerance and iteration ceiling; every run reports its iteration count and the max
/// residual |p(z)| at the returned roots. Supersedes `poly_roots` for AnalyzeStability (which
/// cannot report a ceiling hit or a residual); `poly_roots` stays for its other callers.
fn durand_kerner(coeffs: &[f64], tol: f64, max_iter: u32) -> RootSolve {
    let scale = coeffs.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let strip_eps = 1e-14 * scale.max(1e-300);
    let mut c = trim_leading_zeros(coeffs.to_vec());
    let mut zero_roots = 0usize;
    while c.len() > 1 && c.last().map_or(false, |v| v.abs() < strip_eps) { c.pop(); zero_roots += 1; }
    let deg = c.len().saturating_sub(1);
    let mut out: Vec<ComplexNumber> = (0..zero_roots).map(|_| ComplexNumber { real: 0.0, imag: 0.0 }).collect();
    if deg == 0 {
        return RootSolve { roots: out, converged: true, residual_converged: false, ceiling_reached: false, diverged: false, iterations: 0, max_residual: 0.0 };
    }
    let lead = c[0];
    if lead.abs() < 1e-300 {
        return RootSolve { roots: out, converged: false, residual_converged: false, ceiling_reached: true, diverged: false, iterations: 0, max_residual: scale };
    }
    let mon: Vec<f64> = c.iter().map(|v| v / lead).collect();
    let r = 1.0 + mon[1..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut z: Vec<(f64, f64)> = (0..deg).map(|k| {
        let ang = 2.0 * std::f64::consts::PI * (k as f64) / (deg as f64) + 0.4;
        (0.5 * r * ang.cos(), 0.5 * r * ang.sin())
    }).collect();
    let eval = |x: (f64, f64)| -> (f64, f64) {
        let mut acc = (1.0f64, 0.0f64);
        for &co in &mon[1..] { acc = cx_mul(acc, x); acc.0 += co; }
        acc
    };
    let residual_of = |x: (f64, f64)| -> f64 {
        let p = eval(x);
        (p.0 * p.0 + p.1 * p.1).sqrt()
    };
    let mut converged = false;
    let mut residual_converged = false;
    let mut diverged = false;
    let mut iters_used = 0u32;
    for it in 1..=max_iter {
        iters_used = it;
        let mut maxd = 0.0f64;
        for i in 0..deg {
            let p = eval(z[i]);
            let mut den = (1.0f64, 0.0f64);
            for j in 0..deg { if j != i { den = cx_mul(den, (z[i].0 - z[j].0, z[i].1 - z[j].1)); } }
            if den.0.abs() + den.1.abs() < 1e-300 { continue; }
            let delta = cx_div(p, den);
            z[i].0 -= delta.0;
            z[i].1 -= delta.1;
            maxd = maxd.max(delta.0.abs() + delta.1.abs());
        }
        if !maxd.is_finite() { diverged = true; break; }
        if maxd < tol * r.max(1.0) { converged = true; break; }
        // Backward-error stop (same criterion as the 2026-11-30 note inside poly_roots): a root of
        // multiplicity m is attainable only to ~eps^(1/m), so repeated roots meet the residual
        // criterion, never the step one.
        if z.iter().all(|&zi| {
            let p = eval(zi);
            let az = (zi.0 * zi.0 + zi.1 * zi.1).sqrt();
            let bound = mon.iter().fold(0.0f64, |acc, co| acc * az + co.abs());
            (p.0 * p.0 + p.1 * p.1).sqrt() <= 8.0 * f64::EPSILON * bound
        }) { converged = true; residual_converged = true; break; }
    }
    let mut max_residual = 0.0f64;
    let mut any_finite = false;
    for &zi in &z {
        let res = residual_of(zi);
        if res.is_finite() { max_residual = max_residual.max(res); any_finite = true; }
    }
    if !any_finite { max_residual = -1.0; } // every residual non-finite: the iteration diverged
    if converged {
        for (re, im) in z {
            out.push(ComplexNumber {
                real: if re.abs() < 1e-12 * r { 0.0 } else { re },
                imag: if im.abs() < 1e-10 * r { 0.0 } else { im },
            });
        }
    } else {
        // Unconverged (ceiling reached or divergence): return only the finite estimates, flagged —
        // the caller reports the ceiling, the iteration count and the residual, and never presents
        // these estimates as a verdict on their own.
        for (re, im) in z {
            if re.is_finite() && im.is_finite() { out.push(ComplexNumber { real: re, imag: im }); }
        }
    }
    RootSolve { roots: out, converged, residual_converged, ceiling_reached: !converged, diverged, iterations: iters_used, max_residual }
}

/// Polynomial helpers (highest power first): convolution product, padded add/sub, scale.
fn poly_mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() { return Vec::new(); }
    let mut out = vec![0.0f64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() { out[i + j] += x * y; }
    }
    out
}

fn poly_pad_add(a: &[f64], b: &[f64], sign: f64) -> Vec<f64> {
    let n = a.len().max(b.len());
    let mut out = vec![0.0f64; n];
    for (i, &v) in a.iter().enumerate() { out[i + (n - a.len())] += v; }
    for (i, &v) in b.iter().enumerate() { out[i + (n - b.len())] += sign * v; }
    out
}

fn poly_add(a: &[f64], b: &[f64]) -> Vec<f64> { poly_pad_add(a, b, 1.0) }
fn poly_sub(a: &[f64], b: &[f64]) -> Vec<f64> { poly_pad_add(a, b, -1.0) }

fn poly_scale(a: &[f64], k: f64) -> Vec<f64> { a.iter().map(|v| v * k).collect() }

/// Evaluate a polynomial (highest power first) at a complex point by Horner.
fn poly_eval_c(coeffs: &[f64], re: f64, im: f64) -> (f64, f64) {
    let mut acc = (0.0f64, 0.0f64);
    for &c in coeffs { acc = cx_mul(acc, (re, im)); acc.0 += c; }
    acc
}

/// Transfer function N/D evaluated at a complex point; None when D vanishes there (a pole on the
/// evaluation point is an absence, never an infinite magnitude).
fn tf_eval(num: &[f64], den: &[f64], re: f64, im: f64) -> Option<(f64, f64)> {
    let n = poly_eval_c(num, re, im);
    let d = poly_eval_c(den, re, im);
    let d2 = d.0 * d.0 + d.1 * d.1;
    if !(d2 > 1e-300) || !d2.is_finite() { return None; }
    Some(cx_div(n, d))
}

/// Π (s − root) expanded into real coefficients (highest power first) through the conjugate
/// pairs cancelling; None when the roots were not conjugate-symmetric (imaginary leakage).
fn complex_poly_from_factors(roots: &[ComplexNumber]) -> Option<Vec<f64>> {
    let mut c: Vec<(f64, f64)> = vec![(1.0, 0.0)];
    for r in roots {
        let mut next = vec![(0.0f64, 0.0f64); c.len() + 1];
        for (k, &ck) in c.iter().enumerate() {
            next[k].0 += ck.0; next[k].1 += ck.1;              // × s
            next[k + 1].0 -= ck.0 * r.real - ck.1 * r.imag;    // × (−r)
            next[k + 1].1 -= ck.0 * r.imag + ck.1 * r.real;
        }
        c = next;
    }
    let max_abs = c.iter().map(|v| v.0.abs()).fold(0.0f64, f64::max).max(1e-300);
    let max_imag = c.iter().map(|v| v.1.abs()).fold(0.0f64, f64::max);
    if max_imag > 1e-9 * max_abs { return None; }
    Some(c.iter().map(|v| v.0).collect())
}

/// Zeros/poles/gain form → (numerator, denominator) polynomials, highest power first.
fn zp_to_tf(zeros: &[ComplexNumber], poles: &[ComplexNumber], gain: f64) -> Option<(Vec<f64>, Vec<f64>)> {
    let num = complex_poly_from_factors(zeros)?;
    let den = complex_poly_from_factors(poles)?;
    Some((poly_scale(&num, gain), den))
}

/// The polynomial form of a TransferFunctionModel: its numerator/denominator when the denominator
/// leads with a nonzero coefficient, else the zeros/poles/dc_gain expansion. None (absent — the
/// caller states the reason) when neither form exists.
fn tf_coeffs(tf: &TransferFunctionModel) -> Option<(Vec<f64>, Vec<f64>)> {
    if !tf.denominator.is_empty() && tf.denominator[0].abs() > 1e-300 {
        let num = if tf.numerator.is_empty() { vec![0.0] } else { tf.numerator.clone() };
        return Some((num, tf.denominator.clone()));
    }
    if !tf.poles.is_empty() {
        let gain = tf.dc_gain?;
        if gain.is_finite() { return zp_to_tf(&tf.zeros, &tf.poles, gain); }
        return None;
    }
    None
}

/// Gain/phase margins of an open loop L on a stated logarithmic grid, each crossover refined by
/// bisection on the exact L(jω). Every absent margin carries its reason in `absent_reasons`.
struct MarginReport {
    gain_margin_db: Option<f64>,
    phase_margin_deg: Option<f64>,
    gain_crossover_freq_rad_s: Option<f64>,
    phase_crossover_freq_rad_s: Option<f64>,
    delay_margin_sec: Option<f64>,
    gain_crossovers_found: usize,
    phase_crossovers_found: usize,
    grid_note: String,
    absent_reasons: Vec<String>,
}

/// Bisect a scalar function on a sign change; None when it fails to evaluate or the ends share a
/// sign. Ceiling BISECT_MAX_ITER, relative half-width target 1e-10 (algorithm parameters).
fn bisect_scalar(f: &dyn Fn(f64) -> Option<f64>, mut lo: f64, mut hi: f64) -> Option<f64> {
    let f_lo = f(lo)?;
    let f_hi = f(hi)?;
    if f_lo == 0.0 { return Some(lo); }
    if f_hi == 0.0 { return Some(hi); }
    if f_lo * f_hi > 0.0 { return None; }
    for _ in 0..BISECT_MAX_ITER {
        let mid = 0.5 * (lo + hi);
        let f_mid = f(mid)?;
        if f_mid == 0.0 || (hi - lo).abs() <= 1e-10 * mid.max(1.0) { return Some(mid); }
        if (f_lo < 0.0) == (f_mid < 0.0) { lo = mid; } else { hi = mid; }
    }
    Some(0.5 * (lo + hi))
}

fn wrap_pm(pm: f64) -> f64 {
    let mut pm = pm;
    while pm > 180.0 { pm -= 360.0; }
    while pm <= -180.0 { pm += 360.0; }
    pm
}

fn open_loop_margins(num: &[f64], den: &[f64], discrete: bool, sample_time: Option<f64>) -> MarginReport {
    let mut rep = MarginReport {
        gain_margin_db: None, phase_margin_deg: None,
        gain_crossover_freq_rad_s: None, phase_crossover_freq_rad_s: None,
        delay_margin_sec: None, gain_crossovers_found: 0, phase_crossovers_found: 0,
        grid_note: String::new(), absent_reasons: Vec::new(),
    };
    let (w_start, w_end): (f64, f64) = if discrete {
        match sample_time {
            Some(t) if t > 0.0 && t.is_finite() => { let wn = std::f64::consts::PI / t; (wn * MARGIN_GRID_START_RAD_S, wn) }
            _ => {
                rep.absent_reasons.push("margins for a discrete-time loop need the sample time (the grid must stop at the Nyquist frequency π/T); the model carries none".into());
                return rep;
            }
        }
    } else { (MARGIN_GRID_START_RAD_S, MARGIN_GRID_END_RAD_S) };
    rep.grid_note = format!(
        "log-spaced {:.2e}..{:.2e} rad/s, {} points; L evaluated exactly at jω{}; crossovers refined by bisection ({} iterations max, relative half-width 1e-10)",
        w_start, w_end, MARGIN_GRID_POINTS,
        if discrete { format!(" = e^(jωT), T = {:.3e} s", sample_time.unwrap_or(1.0)) } else { String::new() },
        BISECT_MAX_ITER);
    let eval_at = |w: f64| -> Option<(f64, f64)> {
        let (sre, sim) = if discrete {
            let wt = w * sample_time.unwrap_or(1.0);
            (wt.cos(), wt.sin())
        } else { (0.0, w) };
        tf_eval(num, den, sre, sim)
    };
    let grid_w = |i: u32| w_start * (w_end / w_start).powf(i as f64 / (MARGIN_GRID_POINTS - 1) as f64);

    // gain crossovers: |L| = 1 → one phase margin per crossing, the smallest reported
    let mut pm_list: Vec<(f64, f64)> = Vec::new(); // (phase margin deg, ω)
    let mut prev: Option<(f64, f64)> = None;       // (|L| − 1, ω)
    for i in 0..MARGIN_GRID_POINTS {
        let w = grid_w(i);
        let m = eval_at(w).map(|l| (l.0 * l.0 + l.1 * l.1).sqrt() - 1.0);
        if let (Some((m0, w0)), Some(m1)) = (prev, m) {
            if m0 * m1 < 0.0 {
                let mag = |x: f64| eval_at(x).map(|l| (l.0 * l.0 + l.1 * l.1).sqrt() - 1.0);
                if let Some(wf) = bisect_scalar(&mag, w0, w) {
                    if let Some(l) = eval_at(wf) {
                        pm_list.push((wrap_pm(180.0 + l.1.atan2(l.0).to_degrees()), wf));
                    }
                }
            }
        }
        prev = m.map(|mv| (mv, w));
    }
    rep.gain_crossovers_found = pm_list.len();
    if pm_list.is_empty() {
        rep.absent_reasons.push("no gain crossover: |L(jω)| never crosses 1 on the stated grid — the phase margin is unbounded, reported absent".into());
    } else {
        let (pm, wg) = pm_list.iter().copied().fold((f64::INFINITY, 0.0f64), |best, v| if v.0 < best.0 { v } else { best });
        rep.phase_margin_deg = Some(pm);
        rep.gain_crossover_freq_rad_s = Some(wg);
    }

    // phase crossovers: Im L = 0 with Re L ≤ 0 (the −180° crossing, not the 0° one) → one gain margin per crossing
    let mut gm_list: Vec<(f64, f64)> = Vec::new(); // (gain margin dB, ω)
    let mut prev: Option<(f64, f64)> = None;       // (Im L, ω)
    for i in 0..MARGIN_GRID_POINTS {
        let w = grid_w(i);
        let im = eval_at(w).map(|l| l.1);
        if let (Some((i0, w0)), Some(i1)) = (prev, im) {
            if i0 * i1 < 0.0 {
                let imf = |x: f64| eval_at(x).map(|l| l.1);
                if let Some(wf) = bisect_scalar(&imf, w0, w) {
                    if let Some(l) = eval_at(wf) {
                        if l.0 <= 0.0 {
                            let mag = (l.0 * l.0 + l.1 * l.1).sqrt();
                            if mag > 1e-300 { gm_list.push((-20.0 * mag.log10(), wf)); }
                            else { rep.absent_reasons.push(format!("the loop magnitude is 0 at the phase crossover ω = {:.3e} rad/s: the gain margin there is unbounded", wf)); }
                        }
                    }
                }
            }
        }
        prev = im.map(|iv| (iv, w));
    }
    rep.phase_crossovers_found = gm_list.len();
    if gm_list.is_empty() {
        rep.absent_reasons.push("no phase crossover: the phase of L never crosses −180° on the negative real axis within the stated grid — the gain margin is unbounded, reported absent".into());
    } else {
        let (gm, wp) = gm_list.iter().copied().fold((f64::INFINITY, 0.0f64), |best, v| if v.0 < best.0 { v } else { best });
        rep.gain_margin_db = Some(gm);
        rep.phase_crossover_freq_rad_s = Some(wp);
    }
    // delay margin (continuous only): the phase margin expressed as a time at the gain crossover
    if let (Some(pm), Some(wg)) = (rep.phase_margin_deg, rep.gain_crossover_freq_rad_s) {
        if discrete {
            rep.absent_reasons.push("delay margin: computed only for continuous-time loops (a discrete delay is an integer number of samples T, not a continuous phase offset)".into());
        } else if wg > 0.0 {
            rep.delay_margin_sec = Some(pm.to_radians().max(0.0) / wg);
        }
    }
    rep
}

/// Routh–Hurwitz with the degenerate rows handled and NAMED: an all-zero row is replaced by
/// d/ds of the auxiliary polynomial built from the row above (roots symmetric about the origin),
/// a zero first element by a small ε. Supersedes `PipelineExecutor::routh_hurwitz` for
/// AnalyzeStability (which could not say WHICH degenerate case it hit); the old function stays
/// (algorithms are superseded, never removed).
struct RouthReport {
    /// Asymptotic stability per the array: no coefficient or first-column sign changes, no
    /// special row, no zero in the first column. A special row means symmetric/axis roots.
    stable: bool,
    array: Vec<Vec<f64>>,
    sign_changes: usize,
    coeff_sign_changes: usize,
    special: Option<String>,
    zeros_in_first_col: usize,
}

fn routh_report(coefficients: &[f64]) -> RouthReport {
    let scale = coefficients.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let zero_tol = EPS_PIVOT_REL * scale.max(1e-300);
    let eps = zero_tol * 10.0;
    let n_deg = coefficients.len().saturating_sub(1);
    let rows = coefficients.len();
    let cols = (coefficients.len() + 1) / 2;
    let nonzero: Vec<f64> = coefficients.iter().copied().filter(|v| v.abs() > zero_tol).collect();
    let coeff_sign_changes = nonzero.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    let mut arr = vec![vec![0.0f64; cols]; rows];
    for (i, &c) in coefficients.iter().enumerate() {
        if i % 2 == 0 { arr[0][i / 2] = c; } else { arr[1][i / 2] = c; }
    }
    let mut special: Option<String> = None;
    for row in 2..rows {
        let (r1, r2) = (row - 2, row - 1);
        if arr[r2].iter().all(|v| v.abs() <= zero_tol) {
            // all-zero row: continue with d/ds of the auxiliary polynomial from the row above
            let mut replaced = false;
            let row_above = arr[r1].clone(); // a copy: the loop writes into another row of the same array
            for (j, &v) in row_above.iter().enumerate() {
                let power = n_deg as i64 - r1 as i64 - 2 * j as i64;
                if v.abs() > zero_tol && power > 0 { arr[r2][j] = power as f64 * v; replaced = true; }
            }
            if special.is_none() {
                special = Some(if replaced {
                    format!("all-zero row at s^{}: replaced by d/ds of the auxiliary polynomial from the s^{} row — roots symmetric about the origin (an imaginary-axis pair or a symmetric real pair); NOT asymptotically stable", n_deg.saturating_sub(r2), n_deg.saturating_sub(r1))
                } else {
                    format!("all-zero row at s^{} and the row above yields no auxiliary polynomial: the array cannot continue", n_deg.saturating_sub(r2))
                });
            }
            if !replaced { break; }
        } else if arr[r2][0].abs() <= zero_tol {
            arr[r2][0] = eps;
            if special.is_none() {
                special = Some(format!("zero first element at s^{}: replaced by ε = {:.0e} — a root pair symmetric about the origin or on the imaginary axis is indicated", n_deg.saturating_sub(r2), eps));
            }
        }
        if arr[r2][0].abs() <= zero_tol { break; } // the ε/auxiliary replacement failed (degenerate coefficients)
        for col in 0..cols.saturating_sub(1) {
            arr[row][col] = (arr[r2][0] * arr[r1][col + 1] - arr[r1][0] * arr[r2][col + 1]) / arr[r2][0];
        }
    }
    let first_col: Vec<f64> = (0..rows).map(|k| arr[k][0]).collect();
    let zeros_in_first_col = first_col.iter().filter(|v| v.abs() <= zero_tol).count();
    let seq: Vec<f64> = first_col.iter().copied().filter(|v| v.abs() > zero_tol).collect();
    let sign_changes = seq.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    let stable = rows >= 2 && coeff_sign_changes == 0 && sign_changes == 0 && special.is_none() && zeros_in_first_col == 0;
    RouthReport { stable, array: arr, sign_changes, coeff_sign_changes, special, zeros_in_first_col }
}

/// The LTI Lyapunov equation solved for the symmetric P: AᵀP + PA = −Q with Q = I (continuous) or
/// AᵀPA − P = −Q (discrete). The unknowns are the m = n(n+1)/2 entries of the symmetric P; the
/// operator maps symmetric matrices to symmetric matrices, so those entries give a square system
/// solved by gaussian_elimination. Err when the system is singular (eigenvalue pairs λ_i + λ_j = 0,
/// continuous, or products λ_iλ_j = 1, discrete — marginal modes) or when P is not positive
/// definite (the certificate does not hold). Q = I is the canonical choice of the method.
fn lyapunov_p(a: &[Vec<f64>], discrete: bool) -> Result<Vec<Vec<f64>>, String> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return Err("A must be square and non-empty".into()); }
    let m = n * (n + 1) / 2;
    // pair_of enumerates the upper triangle row-major and inverts itself: (i, j) with i ≤ j.
    let pair_of = |k: usize| -> (usize, usize) {
        let mut next = 0usize;
        for j in 0..n { for i in 0..=j { if next == k { return (i, j); } next += 1; } }
        (0, 0)
    };
    let at = mat_transpose(a);
    let mut mat = vec![vec![0.0f64; m]; m];
    let mut rhs = vec![0.0f64; m];
    for r in 0..m { let (ri, rj) = pair_of(r); rhs[r] = if ri == rj { -1.0 } else { 0.0 }; }
    for col in 0..m {
        let (i, j) = pair_of(col);
        let mut e = vec![vec![0.0f64; n]; n];
        e[i][j] = 1.0; e[j][i] = 1.0;
        let op: Vec<Vec<f64>> = if discrete {
            let t = mat_mul(&mat_mul(&at, &e), a);
            (0..n).map(|r| (0..n).map(|c| t[r][c] - e[r][c]).collect()).collect()
        } else {
            let t1 = mat_mul(&at, &e);
            let t2 = mat_mul(&e, a);
            (0..n).map(|r| (0..n).map(|c| t1[r][c] + t2[r][c]).collect()).collect()
        };
        for r in 0..m { let (ri, rj) = pair_of(r); mat[r][col] = op[ri][rj]; }
    }
    let sol = gaussian_elimination(&mat, &rhs).ok_or_else(|| "the Lyapunov equation is singular (eigenvalue pairs summing to zero, continuous, or products equal to 1, discrete — marginal modes): no P".to_string())?;
    let mut p = vec![vec![0.0f64; n]; n];
    for col in 0..m {
        let (i, j) = pair_of(col);
        p[i][j] = sol[col]; p[j][i] = sol[col];
    }
    if p.iter().any(|r| r.iter().any(|v| !v.is_finite())) { return Err("the Lyapunov solve produced non-finite entries".into()); }
    let (cp, _) = faddeev_leverrier(&p).ok_or_else(|| "the solved P lost its squareness (internal error)".to_string())?;
    let rs = durand_kerner(&cp, DK_DEFAULT_TOL, DK_DEFAULT_MAX_ITER);
    if !rs.converged { return Err(format!("the eigenvalues of P did not converge (max residual {:.3e}): positive definiteness is unknown", rs.max_residual)); }
    let scale_p = p.iter().flat_map(|r| r.iter()).fold(0.0f64, |m0, v| m0.max(v.abs()));
    let pd_tol = 1e-9 * scale_p.max(1.0);
    let pd = rs.roots.iter().all(|z| z.imag.abs() <= pd_tol * 1e3 && z.real > pd_tol);
    if !pd { return Err("P is not positive definite within tolerance: A is not Hurwitz (continuous) / not Schur (discrete) for Q = I".into()); }
    Ok(p)
}

/// Value of a polynomial at z = 1 (the sum of the coefficients).
fn value_at_1(c: &[f64]) -> f64 { c.iter().sum() }

/// Divide by (z − 1) (synthetic division, highest power first); the caller checks |p(1)| first.
fn poly_div_z_minus_1(c: &[f64]) -> Vec<f64> {
    if c.len() < 2 { return Vec::new(); }
    let mut q = Vec::with_capacity(c.len() - 1);
    q.push(c[0]);
    for k in 1..c.len() - 1 { q.push(c[k] + q[k - 1]); }
    q
}

/// Strip the s^k factors hiding in trailing ~zero coefficients (continuous). Returns (reduced, k).
fn strip_s_factors(c: &[f64]) -> (Vec<f64>, usize) {
    let scale = c.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let eps = EPS_PIVOT_REL * scale.max(1e-300);
    let mut k = 0usize;
    while k < c.len() && c[c.len() - 1 - k].abs() <= eps { k += 1; }
    (c[..c.len() - k].to_vec(), k)
}

/// Steady-state error constants of the open loop L (position Kp = lim L, velocity Kv = lim s·L,
/// acceleration Ka = lim s²·L for continuous; evaluated at z = 1 with the 1/T, 1/T² factors of the
/// discrete definitions), with the system type (integrator count). An unbounded ideal limit is
/// reported absent with that reason, never as an infinite or NaN value; a limit of exactly 0 is a
/// finite result and is reported as 0.0.
fn steady_state_constants(num: &[f64], den: &[f64], discrete: bool, sample_time: Option<f64>) -> serde_json::Value {
    let lim = |m: usize, n_r: &[f64], zc: usize, d_r: &[f64], pc: usize, at1: bool| -> serde_json::Value {
        // lim s^m·L = lim s^(m+zc−pc)·N_r(0)/D_r(0); D_r(0) ≠ 0 after the reduction
        let e = (m + zc) as i64 - pc as i64;
        let n0 = if at1 { value_at_1(n_r) } else { *n_r.last().unwrap_or(&0.0) };
        let d0 = if at1 { value_at_1(d_r) } else { *d_r.last().unwrap_or(&0.0) };
        if e > 0 {
            serde_json::json!({ "value": 0.0, "reason": "the limit is 0 (more poles than (m + zeros) at the origin)" })
        } else if e < 0 {
            serde_json::json!({ "value": serde_json::Value::Null, "reason": "unbounded: the ideal limit is infinite (the loop has too few integrators for this input)" })
        } else if d0.abs() > 1e-300 {
            serde_json::json!({ "value": n0 / d0, "reason": "the limit evaluated at the reduced origin" })
        } else {
            serde_json::json!({ "value": serde_json::Value::Null, "reason": "the reduced denominator vanishes at the origin" })
        }
    };
    if discrete {
        // reduce both polynomials by their (z − 1) factors (deflation at z = 1)
        let d_scale = den.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
        let n_scale = num.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
        let mut d_r = den.to_vec();
        let mut pc = 0usize;
        while d_r.len() > 1 && value_at_1(&d_r).abs() <= EPS_PIVOT_REL * d_scale { d_r = poly_div_z_minus_1(&d_r); pc += 1; }
        let mut n_r = num.to_vec();
        let mut zc = 0usize;
        while n_r.len() > 1 && value_at_1(&n_r).abs() <= EPS_PIVOT_REL * n_scale { n_r = poly_div_z_minus_1(&n_r); zc += 1; }
        let kp = lim(0, &n_r, zc, &d_r, pc, true);
        let kv0 = lim(1, &n_r, zc, &d_r, pc, true);
        let ka0 = lim(2, &n_r, zc, &d_r, pc, true);
        let rescale = |v: serde_json::Value, power: u32| -> serde_json::Value {
            match sample_time {
                Some(t) if t > 0.0 && t.is_finite() => match v.get("value").and_then(|x| x.as_f64()) {
                    Some(x) => serde_json::json!({ "value": x / t.powi(power as i32), "reason": v["reason"], "note": format!("divided by T^{} (T = {:.3e} s)", power, t) }),
                    None => v,
                },
                _ => match v.get("value").and_then(|x| x.as_f64()) {
                    // a limit of 0 and an absence do not depend on T: either is reported as it stands
                    // (2026-12-12: a limit of 0 was first reported as needing the sample time)
                    Some(x) if x == 0.0 => v,
                    None => v,
                    Some(_) => serde_json::json!({ "value": serde_json::Value::Null, "reason": "needs the sample time (the discrete velocity/acceleration constants carry a 1/T, respectively 1/T², factor); the model carries none" }),
                },
            }
        };
        let kv = rescale(kv0, 1);
        let ka = rescale(ka0, 2);
        serde_json::json!({ "system_type": pc, "Kp": kp, "Kv": kv, "Ka": ka, "note": "steady-state error constants of the open loop L(z), evaluated at z = 1 (Kv, Ka carry the 1/T, 1/T² factors of the discrete definitions)" })
    } else {
        let (n_r, zc) = strip_s_factors(num);
        let (d_r, pc) = strip_s_factors(den);
        if d_r.is_empty() {
            return serde_json::json!({ "value": serde_json::Value::Null, "reason": "the denominator is identically zero: L is not a valid transfer function" });
        }
        let kp = lim(0, &n_r, zc, &d_r, pc, false);
        let kv = lim(1, &n_r, zc, &d_r, pc, false);
        let ka = lim(2, &n_r, zc, &d_r, pc, false);
        serde_json::json!({ "system_type": pc, "Kp": kp, "Kv": kv, "Ka": ka, "note": "steady-state error constants of the open loop L(s): e_p = 1/(1+Kp) for a step, e_v = 1/Kv for a ramp, e_a = 1/Ka for a parabola (unity feedback)" })
    }
}

/// Wrap an angle difference to (−π, π].
fn wrap_pi(d: f64) -> f64 {
    let mut d = d;
    while d > std::f64::consts::PI { d -= 2.0 * std::f64::consts::PI; }
    while d < -std::f64::consts::PI { d += 2.0 * std::f64::consts::PI; }
    d
}

fn pole_outside(p: &ComplexNumber, discrete: bool, tol: f64) -> bool {
    if discrete { p.real.hypot(p.imag) > 1.0 + tol } else { p.real > tol }
}

fn pole_on_axis(p: &ComplexNumber, discrete: bool, tol: f64) -> bool {
    if discrete { (p.real.hypot(p.imag) - 1.0).abs() <= tol } else { p.real.abs() <= tol }
}

/// Nyquist encirclement count of −1 by L over the stated grid (positive frequencies, doubled by
/// the conjugate mirror). Returns (encirclements, P, grid note), the encirclements counted
/// COUNTER-clockwise positive — the winding of L + 1 around the origin — which the caller turns
/// into the criterion's clockwise N. Err when the contour cannot be evaluated — a loop that is not
/// strictly proper (its arc at infinity is not counted), an open-loop pole ON the contour
/// (indentation not implemented) or unconverged poles (P unknown).
fn nyquist_encirclements(num: &[f64], den: &[f64], discrete: bool, sample_time: Option<f64>) -> Result<(i32, usize, String), String> {
    if num.len() >= den.len() {
        return Err("L is not strictly proper (its numerator's degree is not below its denominator's): the contour's arc at infinity contributes encirclements this count does not see — not computed; the pole verdict stands".into());
    }
    let poles = durand_kerner(den, DK_DEFAULT_TOL, DK_DEFAULT_MAX_ITER);
    if !poles.converged { return Err(format!("the open-loop poles did not converge (max residual {:.3e}): the unstable-pole count P is unknown", poles.max_residual)); }
    let p_rhp = poles.roots.iter().filter(|p| pole_outside(p, discrete, AXIS_TOL_DEFAULT)).count();
    if poles.roots.iter().any(|p| pole_on_axis(p, discrete, AXIS_TOL_DEFAULT)) {
        return Err("an open-loop pole lies on the contour (the imaginary axis / the unit circle): the Nyquist indentation around it is not implemented, so the encirclement count is not computed — the pole verdict stands".into());
    }
    let (w_start, w_end) = if discrete {
        let t = sample_time.filter(|t| *t > 0.0 && t.is_finite()).ok_or_else(|| "discrete-time Nyquist needs the sample time".to_string())?;
        let wn = std::f64::consts::PI / t;
        (wn * MARGIN_GRID_START_RAD_S, wn)
    } else { (MARGIN_GRID_START_RAD_S, MARGIN_GRID_END_RAD_S) };
    let mut total = 0.0f64;
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..MARGIN_GRID_POINTS {
        let w = w_start * (w_end / w_start).powf(i as f64 / (MARGIN_GRID_POINTS - 1) as f64);
        let (sre, sim) = if discrete {
            let wt = w * sample_time.unwrap_or(1.0);
            (wt.cos(), wt.sin())
        } else { (0.0, w) };
        let l = tf_eval(num, den, sre, sim).ok_or_else(|| format!("L has a pole on the grid at ω = {:.6} rad/s: the contour cannot be evaluated", w))?;
        let pt = (l.0 + 1.0, l.1); // winding of L around −1 ⇔ winding of L+1 around the origin
        if let Some(p0) = prev { total += wrap_pi(pt.1.atan2(pt.0) - p0.1.atan2(p0.0)); }
        prev = Some(pt);
    }
    let n_enc = (total * 2.0 / std::f64::consts::TAU).round() as i32;
    let grid_note = format!("encirclements counted over {:.2e}..{:.2e} rad/s ({} log points), doubled by the conjugate mirror; the arc at |ω| → ∞ contributes nothing for a strictly proper L", w_start, w_end, MARGIN_GRID_POINTS);
    Ok((n_enc, p_rhp, grid_note))
}

fn type_rank(t: StabilityType) -> u8 {
    match t { StabilityType::Unstable => 3, StabilityType::MarginallySatble => 2, StabilityType::AsymptoticallyStable => 1, _ => 0 }
}

fn rank_to_type(r: u8) -> StabilityType {
    match r { 3 => StabilityType::Unstable, 2 => StabilityType::MarginallySatble, 1 => StabilityType::AsymptoticallyStable, _ => StabilityType::Unknown }
}

/// Everything AnalyzeStability needs, gathered from the action input and/or a stored graph.
/// Nothing is defaulted silently: an absent model is an absent field with a stated reason.
struct StabilityRequest {
    system_name: String,
    tf: Option<TransferFunctionModel>,
    ss: Option<StateSpaceModel>,
    feedback: Option<TransferFunctionModel>,
    close_loop: bool,
    feedback_positive: bool,
    loop_gain: Option<f64>,
    discrete: bool,
    sample_time: Option<f64>,
    method: StabilityMethod,
    tolerance: Option<f64>,
    provenance: String,
}

/// One analysis outcome: the (id-less) StabilityAnalysis, the open-loop report for query_result,
/// the basis sentence, and a fatal error when NO verdict could be computed (the action then
/// fails instead of reporting work it did not do).
struct StabilityOutcome {
    analysis: StabilityAnalysis,
    open_loop_json: serde_json::Value,
    basis: String,
    fatal: Option<String>,
}

/// The AnalyzeStability computation over one gathered request: closure by convolution, poles by
/// Faddeev–LeVerrier + Durand–Kerner, the Routh cross-check (continuous), margins by bisection on
/// a stated grid, the error constants, and the method-specific extras (Nyquist count, Lyapunov
/// certificate). Every absence carries its reason; a fatal means NO verdict was computed.
fn compute_stability(req: &StabilityRequest) -> StabilityOutcome {
    let root_tol = req.tolerance.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(DK_DEFAULT_TOL);
    let axis_tol = AXIS_TOL_DEFAULT;
    let discrete = req.discrete;
    let mut notes: Vec<String> = Vec::new();
    let mut absent: Vec<String> = Vec::new();
    let mut fatal: Option<String> = None;
    notes.push(format!("models read from {}", req.provenance));
    if let Some(t) = req.tolerance {
        notes.push(format!("the caller tolerance {t} is honoured as the Durand–Kerner step tolerance (default {:.0e} relative to the coefficient scale); the boundary classification width is {:.0e}", DK_DEFAULT_TOL, axis_tol));
    }
    if req.ss.as_ref().map_or(false, |s| s.a_matrix.is_empty()) { notes.push("the state-space model has an empty A matrix — not usable".into()); }
    let ss: Option<&StateSpaceModel> = req.ss.as_ref().filter(|s| !s.a_matrix.is_empty());

    // ── forward path: the transfer function if usable, else the SISO state-space conversion ──
    let mut fwd: Option<(Vec<f64>, Vec<f64>)> = req.tf.as_ref().and_then(tf_coeffs);
    if req.tf.is_some() && fwd.is_none() {
        notes.push("the transfer-function model carries neither a denominator with a nonzero leading coefficient nor poles with a dc_gain to expand — unusable".into());
    }
    if fwd.is_none() {
        if let Some(s) = ss {
            match ss_siso_to_tf(&s.a_matrix, &s.b_matrix, &s.c_matrix, &s.d_matrix) {
                Ok((n, d)) => {
                    fwd = Some((n, d));
                    notes.push("the state-space model was converted to its SISO transfer function (ss_siso_to_tf: numerator from the Faddeev–LeVerrier adjugate) for the loop algebra".into());
                }
                Err(e) => absent.push(format!("no transfer function from the state-space model ({e}): pole analysis on A still runs; margins and error constants are absent")),
            }
        }
    } else if ss.is_some() {
        notes.push("both a transfer function and a state-space model were given: the loop algebra uses the transfer function; the poles of A are computed as a cross-check".into());
    }

    // ── the open loop L and the characteristic polynomial ──
    let k = match req.loop_gain { Some(v) if v.is_finite() => v, Some(_) => { absent.push("loop_gain was not a finite number: treated as absent (k = 1)".into()); 1.0 } None => 1.0 };
    let h: Option<(Vec<f64>, Vec<f64>)> = req.feedback.as_ref().and_then(tf_coeffs);
    if req.feedback.is_some() {
        if h.is_none() {
            if req.close_loop {
                fatal = Some("close_loop was declared with a feedback element H, but H carries no usable polynomial (no denominator with a nonzero leading coefficient and no poles with a dc_gain): the closure was not fabricated".into());
            } else {
                notes.push("a feedback element H was given but close_loop = false: H was read and NOT applied (set close_loop = true to close the loop through it)".into());
            }
        }
    } else if req.close_loop {
        notes.push("no feedback element was given: the closure uses unity feedback (H = 1)".into());
    }
    let (l_num, l_den) = match (&fwd, &h) {
        (Some((n, d)), Some((nh, dh))) => (poly_scale(&poly_mul(n, nh), k), poly_mul(d, dh)),
        (Some((n, d)), None) => (poly_scale(n, k), d.clone()),
        _ => (Vec::new(), Vec::new()),
    };
    let closure_stmt: String;
    let char_poly: Option<Vec<f64>>;
    if !req.close_loop {
        match &fwd {
            Some((_, d)) => { closure_stmt = "not closed: the poles of the transfer function AS GIVEN are the analysed poles (close_loop = false)".to_string(); char_poly = Some(d.clone()); }
            None => { closure_stmt = "no forward transfer function: the poles come from the state-space A matrix".to_string(); char_poly = None; }
        }
    } else {
        match (&fwd, &h) {
            (Some((n, d)), Some((nh, dh))) => {
                closure_stmt = format!("closed loop through H with {} feedback: characteristic polynomial = D·D_h {} k·N·N_h, with k = {}, all products by convolution", if req.feedback_positive { "POSITIVE" } else { "negative" }, if req.feedback_positive { "−" } else { "+" }, k);
                let ddh = poly_mul(d, dh);
                let nnh = poly_scale(&poly_mul(n, nh), k);
                char_poly = Some(if req.feedback_positive { poly_sub(&ddh, &nnh) } else { poly_add(&ddh, &nnh) });
            }
            (Some((n, d)), None) => {
                closure_stmt = format!("closed loop with unity {} feedback (H = 1): characteristic polynomial = D {} k·N, with k = {}", if req.feedback_positive { "POSITIVE" } else { "negative" }, if req.feedback_positive { "−" } else { "+" }, k);
                let kn = poly_scale(n, k);
                char_poly = Some(if req.feedback_positive { poly_sub(d, &kn) } else { poly_add(d, &kn) });
            }
            _ => { closure_stmt = "no forward transfer function: the poles come from the state-space A matrix (closing a state-space loop needs a controller model, which was not given)".to_string(); char_poly = None; }
        }
    }

    // ── poles: Durand–Kerner on the characteristic polynomial; Faddeev–LeVerrier + Durand–Kerner on A ──
    let char_roots = char_poly.as_ref().map(|c| durand_kerner(c, root_tol, DK_DEFAULT_MAX_ITER));
    let ss_roots = ss.and_then(|s| faddeev_leverrier(&s.a_matrix)).map(|(cp, _)| durand_kerner(&cp, root_tol, DK_DEFAULT_MAX_ITER));
    let mut used_src = "no characteristic polynomial and no state-space A produced roots".to_string();
    let used: Option<&RootSolve> = if let Some(c) = char_roots.as_ref().filter(|c| c.converged) {
        used_src = "the roots of the characteristic polynomial".to_string(); Some(c)
    } else if let Some(s) = ss_roots.as_ref().filter(|s| s.converged) {
        used_src = "the eigenvalues of A".to_string();
        if char_roots.is_some() { notes.push("the characteristic-polynomial roots did not converge; the verdict uses the eigenvalues of A".into()); }
        Some(s)
    } else if let Some(c) = char_roots.as_ref() { used_src = "the UNCONVERGED roots of the characteristic polynomial".to_string(); Some(c) }
    else if let Some(s) = ss_roots.as_ref() { used_src = "the UNCONVERGED eigenvalues of A".to_string(); Some(s) }
    else { None };
    // (2026-12-12: the eigenvalues of A are compared with the characteristic roots only while the
    // loop is NOT closed — a closed loop's characteristic polynomial is D ± k·N by construction and
    // never equals the open-loop A's eigenvalues. The first version compared them always and
    // reported a disagreement on every consistent closed-loop model.)
    if let (Some(c), Some(s)) = (char_roots.as_ref(), ss_roots.as_ref()) {
        if !req.close_loop && c.converged && s.converged && !c.roots.is_empty() && c.roots.len() == s.roots.len() {
            let mut matched = 0usize;
            for a in &s.roots {
                let scale = 1.0 + a.real.hypot(a.imag);
                if c.roots.iter().any(|b| (a.real - b.real).hypot(a.imag - b.imag) <= 1e-6 * scale) { matched += 1; }
            }
            if matched == s.roots.len() {
                notes.push(format!("cross-check: all {} eigenvalue(s) of A match the characteristic-polynomial roots within 1e-6 (relative)", matched));
            } else {
                notes.push(format!("CROSS-CHECK DISAGREEMENT: only {matched} of {} eigenvalue(s) of A match the characteristic-polynomial roots — the two models differ; the transfer function carries the verdict", s.roots.len()));
            }
        }
    }

    // ── verdict from the computed poles (continuous: Re < 0; discrete: |z| < 1); boundary poles are marginal ──
    let mut is_stable = false;
    let mut stype = StabilityType::Unknown;
    let mut verdict_src = "no verdict: nothing converged".to_string();
    if let Some(rs) = used {
        if !rs.converged {
            let dk_why = if rs.diverged { "the iteration diverged to non-finite values".to_string() }
                else if rs.max_residual < 0.0 { format!("the {}-iteration ceiling was reached and every residual is non-finite", DK_DEFAULT_MAX_ITER) }
                else { format!("the {}-iteration ceiling was reached with a max residual |p(z)| of {:.3e}", DK_DEFAULT_MAX_ITER, rs.max_residual) };
            notes.push(format!("Durand–Kerner did not converge: {dk_why}; the returned pole estimates are flagged, not a verdict"));
            if discrete && matches!(stype, StabilityType::Unknown) {
                fatal = Some(format!("no stability verdict could be computed: the discrete-time poles did not converge ({dk_why}), and Routh–Hurwitz does not apply in the z-plane — nothing is invented"));
            }
        } else {
            if rs.residual_converged {
                notes.push("the roots converged by the backward-error (residual) criterion rather than the step tolerance — repeated roots are attained only to ~eps^(1/multiplicity), the residuals are at rounding level".into());
            }
            if rs.roots.is_empty() {
                is_stable = true;
                stype = StabilityType::AsymptoticallyStable;
                verdict_src = "the characteristic polynomial has degree 0 (a static gain, no dynamics): vacuously stable".to_string();
            } else {
                let outside = rs.roots.iter().filter(|p| pole_outside(p, discrete, axis_tol)).count();
                let on_axis = rs.roots.iter().filter(|p| pole_on_axis(p, discrete, axis_tol)).count();
                if outside > 0 { stype = StabilityType::Unstable; }
                else if on_axis > 0 { stype = StabilityType::MarginallySatble; }
                else { is_stable = true; stype = StabilityType::AsymptoticallyStable; }
                verdict_src = format!("{} computed pole(s) (Durand–Kerner step tolerance {:.0e}, ceiling {} iterations, converged in {} iterations, max residual {:.3e}; {} pole(s) on the stability boundary)", rs.roots.len(), root_tol, DK_DEFAULT_MAX_ITER, rs.iterations, rs.max_residual, on_axis);
            }
        }
    }

    // ── Routh–Hurwitz: the continuous cross-check (primary when the pole iteration failed) ──
    let mut routh_array: Option<Vec<Vec<f64>>> = None;
    if discrete {
        // said in both places: the typed result's notes and the open-loop report's absent list
        // (2026-12-12: it was in the absent list only, so the result a caller reads said nothing)
        let why = "Routh–Hurwitz cross-check: it applies to continuous-time s-domain polynomials; this system is discrete-time — the z-plane pole magnitudes carry the verdict";
        absent.push(why.into());
        notes.push(why.into());
    } else if let Some(cp) = &char_poly {
        if cp.len() >= 2 {
            let rr = routh_report(cp);
            let special_txt = rr.special.as_deref().map(|s| format!("; {}", s)).unwrap_or_default();
            let routh_stable = rr.stable;
            if matches!(stype, StabilityType::Unknown) {
                if rr.sign_changes > 0 || rr.coeff_sign_changes > 0 { stype = StabilityType::Unstable; }
                else if rr.special.is_some() || rr.zeros_in_first_col > 0 { stype = StabilityType::MarginallySatble; }
                else if routh_stable { is_stable = true; stype = StabilityType::AsymptoticallyStable; }
                verdict_src = format!("the Routh–Hurwitz first column (the pole iteration did not converge: {} first-column sign change(s){})", rr.sign_changes, special_txt);
            } else if routh_stable != is_stable {
                notes.push(format!("CROSS-CHECK DISAGREEMENT: the poles say is_stable = {} ({}), the Routh array says asymptotically stable = {} ({} first-column sign change(s){})", is_stable, verdict_src, routh_stable, rr.sign_changes, special_txt));
                notes.push("the pole verdict stands; the Routh array is attached for inspection".into());
            } else {
                notes.push(format!("Routh–Hurwitz cross-check agrees (is_stable = {}{}); the array is attached", is_stable, special_txt));
            }
            routh_array = Some(rr.array);
        }
    }

    // ── margins on the open loop (bisection-refined) and the steady-state error constants ──
    let margins = if l_den.len() >= 2 {
        Some(open_loop_margins(&l_num, &l_den, discrete, req.sample_time))
    } else {
        if l_den.is_empty() {
            absent.push("gain/phase margins absent: no transfer function for the open loop (a state-space model yields one only when it is SISO, and a closure needs a declared loop)".into());
        } else {
            absent.push("gain/phase margins absent: the open-loop transfer function has no dynamics (degree 0)".into());
        }
        None
    };
    let err_consts = if l_den.len() >= 2 {
        steady_state_constants(&l_num, &l_den, discrete, req.sample_time)
    } else {
        serde_json::json!({ "value": serde_json::Value::Null, "reason": "no dynamic open-loop transfer function" })
    };

    // ── what the caller's method asked for ──
    let method_name = format!("{:?}", req.method);
    let mut nyquist_json = serde_json::Value::Null;
    if matches!(req.method, StabilityMethod::NyquistCriterion) {
        if l_den.len() >= 2 {
            match nyquist_encirclements(&l_num, &l_den, discrete, req.sample_time) {
                Ok((n_enc, p_rhp, grid)) => {
                    // the winding counted above is counter-clockwise positive; the criterion's N is CLOCKWISE
                    // (2026-12-12: the first version added the counter-clockwise winding as N — it called
                    // L = 8/((s−1)(s+2)(s+3)), whose closed loop is stable, unstable, and the K = 20 loop stable)
                    let n_cw = -n_enc;
                    let z_enc = n_cw + p_rhp as i32;
                    nyquist_json = serde_json::json!({ "encirclements_N_clockwise": n_cw, "winding_counter_clockwise": n_enc, "open_loop_unstable_poles_P": p_rhp, "Z_equals_N_plus_P": z_enc, "stable_because_Z_is_zero": z_enc == 0, "grid": grid });
                    notes.push(format!("Nyquist cross-check: N = {} clockwise encirclement(s) of −1, P = {} open-loop unstable pole(s) → Z = N + P = {} closed-loop unstable root(s): {}", n_cw, p_rhp, z_enc, if z_enc == 0 { "consistent with stability" } else { "consistent with instability" }));
                    if (z_enc == 0) != is_stable && !matches!(stype, StabilityType::Unknown) {
                        notes.push("CROSS-CHECK DISAGREEMENT: the Nyquist count and the pole verdict disagree (grid resolution, or a conditionally stable loop); the pole verdict stands".into());
                    }
                }
                Err(e) => { nyquist_json = serde_json::json!({ "not_computed": e }); notes.push(format!("Nyquist encirclements not computed: {e}")); }
            }
        } else {
            notes.push("the Nyquist criterion needs a transfer function for the loop; none is available".into());
        }
    }
    let mut lyapunov_function: Option<String> = None;
    if matches!(req.method, StabilityMethod::LyapunovDirect | StabilityMethod::LyapunovIndirect) {
        match ss.map(|s| lyapunov_p(&s.a_matrix, discrete)) {
            Some(Ok(p)) => {
                lyapunov_function = Some(format!("V(x) = xᵀ·P·x solves {} with Q = I; P is positive definite (all eigenvalues > 1e-9·scale): {:?}", if discrete { "Aᵀ·P·A − P = −Q" } else { "Aᵀ·P + P·A = −Q" }, p));
                if matches!(stype, StabilityType::Unknown) {
                    is_stable = true;
                    stype = StabilityType::AsymptoticallyStable;
                    verdict_src = "the Lyapunov certificate (P positive definite)".to_string();
                } else if !is_stable {
                    notes.push("CROSS-CHECK DISAGREEMENT: the Lyapunov equation returned a positive-definite P (a stability certificate) while the pole verdict says unstable; the pole verdict stands".into());
                } else {
                    notes.push("the Lyapunov certificate agrees with the pole verdict".into());
                }
            }
            Some(Err(e)) => notes.push(format!("the Lyapunov equation produced no certificate: {e}")),
            None => notes.push("the Lyapunov method needs a square state-space A; the request carries none — no V(x) is claimed".into()),
        }
    }
    match req.method {
        StabilityMethod::EigenvalueAnalysis | StabilityMethod::RouthHurwitz | StabilityMethod::BodeAnalysis
        | StabilityMethod::NyquistCriterion | StabilityMethod::LyapunovDirect | StabilityMethod::LyapunovIndirect => {}
        _ => notes.push(format!("the method {method_name} is not implemented numerically in this pipeline: the verdict above comes from the computed poles/Routh of the given model, NOT from {method_name} (no language model was asked)")),
    }
    if matches!(req.method, StabilityMethod::BodeAnalysis) {
        notes.push("the Bode margin test presupposes an open-loop-stable L; the closed-loop pole verdict is the authoritative one here".into());
    }

    // ── the result object ──
    let mut poles: Vec<Pole> = used.map(|rs| rs.roots.iter().cloned().map(|p| pole_from(p, discrete)).collect()).unwrap_or_default();
    mark_dominant(&mut poles, discrete);
    if discrete { notes.push("discrete time: stable strictly inside the unit circle; ω_n/ζ are 0 (pole_from leaves them 0 — they need the sample time)".into()); }
    if matches!(stype, StabilityType::Unknown) && fatal.is_none() {
        fatal = Some(format!("no stability verdict could be computed from the given models ({}): {}{}", req.provenance, used_src, if discrete { " (discrete time — Routh–Hurwitz does not apply)" } else { "" }));
    }
    absent.push("disk margin: not implemented (it needs the peak-sensitivity optimisation); the gain and phase margins are reported instead".into());
    let routh_attached = routh_array.is_some();
    let analysis = StabilityAnalysis {
        analysis_id: 0, // set by the caller (executor id)
        system_name: req.system_name.clone(),
        method: req.method.clone(),
        is_stable,
        stability_type: stype,
        poles,
        gain_margin_db: margins.as_ref().and_then(|m| m.gain_margin_db),
        phase_margin_deg: margins.as_ref().and_then(|m| m.phase_margin_deg),
        gain_crossover_freq_rad_s: margins.as_ref().and_then(|m| m.gain_crossover_freq_rad_s),
        phase_crossover_freq_rad_s: margins.as_ref().and_then(|m| m.phase_crossover_freq_rad_s),
        delay_margin_sec: margins.as_ref().and_then(|m| m.delay_margin_sec),
        disk_margin: None,
        lyapunov_function,
        routh_array,
        notes,
    };
    let open_loop_json = serde_json::json!({
        "closure": closure_stmt,
        "open_loop_tf": if l_den.is_empty() { serde_json::Value::Null } else { serde_json::json!({ "numerator": l_num, "denominator": l_den }) },
        "margins": margins.map(|m| serde_json::json!({
            "gain_margin_db": m.gain_margin_db,
            "phase_margin_deg": m.phase_margin_deg,
            "gain_crossover_freq_rad_s": m.gain_crossover_freq_rad_s,
            "phase_crossover_freq_rad_s": m.phase_crossover_freq_rad_s,
            "delay_margin_sec": m.delay_margin_sec,
            "gain_crossovers_found": m.gain_crossovers_found,
            "phase_crossovers_found": m.phase_crossovers_found,
            "grid": m.grid_note,
            "absent": m.absent_reasons,
        })).unwrap_or(serde_json::Value::Null),
        "steady_state_constants": err_consts,
        "nyquist": nyquist_json,
        "absent": absent,
    });
    let basis = format!("{} | {} | verdict from {} | routh cross-check {}", req.provenance, closure_stmt, verdict_src, if routh_attached { "attached" } else { "not applicable (discrete time or no polynomial)" });
    StabilityOutcome { analysis, open_loop_json, basis, fatal }
}

/// Every stored loop of a control graph, as a StabilityRequest each: PlantNode content parsed as
/// StateSpaceModel or TransferFunctionModel JSON (the SimulateResponse precedent), ControllerNode
/// kp/ki/kd read as the ideal PID polynomial C(s) = (kd·s² + kp·s + ki)/s^m, and the loop tie from
/// the FeedbackLoopNode's ClosedLoopWith (loop → plant) and Controls (controller → loop) edges.
/// The stored loop is closed with unity feedback because the SensorNodes carry no coefficients
/// (their content is a textual summary) — stated in the notes. Everything that cannot be read is
/// reported in the notes, never silently skipped.
fn loops_from_graph(graph: &ControlGraph) -> (Vec<StabilityRequest>, Vec<String>) {
    let mut notes: Vec<String> = Vec::new();
    let mut plants: HashMap<u64, (Option<StateSpaceModel>, Option<TransferFunctionModel>, Option<bool>, Option<f64>)> = HashMap::new();
    for n in &graph.nodes {
        if !matches!(n.node_type, ControlNodeType::PlantNode) { continue; }
        let ss = serde_json::from_str::<StateSpaceModel>(&n.content).ok();
        let tf = serde_json::from_str::<TransferFunctionModel>(&n.content).ok();
        if ss.is_none() && tf.is_none() {
            notes.push(format!("PlantNode {}: its content is not a StateSpaceModel/TransferFunctionModel JSON (create_graph writes a textual summary there) — this plant's coefficients are absent", n.node_id));
        }
        plants.insert(n.node_id, (ss, tf, n.is_discrete, n.sample_rate_hz.filter(|r| *r > 0.0).map(|r| 1.0 / r)));
    }
    let mut ctrls: HashMap<u64, (Option<(Vec<f64>, Vec<f64>)>, Option<bool>)> = HashMap::new();
    for n in &graph.nodes {
        if !matches!(n.node_type, ControlNodeType::ControllerNode) { continue; }
        let (kp, ki, kd) = (n.kp, n.ki, n.kd);
        if kp.is_none() && ki.is_none() && kd.is_none() {
            notes.push(format!("ControllerNode {}: stores no kp/ki/kd — no controller polynomial (its transfer_functions live in the analysis result, not in the node)", n.node_id));
            ctrls.insert(n.node_id, (None, n.is_discrete));
        } else {
            // ideal PID structure: C(s) = kd·s + kp + ki/s = (kd·s² + kp·s + ki)/s; without an integral
            // or derivative term it is the plain gain kp (denominator [1], not [1, 0])
            // the integrator exists only with ki; a derivative term alone makes a numerator of degree 1
            // (2026-12-12: the first version put a denominator of s under every controller that had a kd)
            let m = if ki.is_some() { 1usize } else { 0 };
            let num = if ki.is_some() {
                trim_leading_zeros(vec![kd.unwrap_or(0.0), kp.unwrap_or(0.0), ki.unwrap_or(0.0)])
            } else if kd.is_some() {
                trim_leading_zeros(vec![kd.unwrap_or(0.0), kp.unwrap_or(0.0)])
            } else {
                vec![kp.unwrap_or(0.0)]
            };
            let mut den = vec![1.0f64];
            for _ in 0..m { den.push(0.0); }
            ctrls.insert(n.node_id, (Some((num, den)), n.is_discrete));
        }
    }
    let mut reqs: Vec<StabilityRequest> = Vec::new();
    for n in &graph.nodes {
        if !matches!(n.node_type, ControlNodeType::FeedbackLoopNode) { continue; }
        let label = format!("loop {} ({})", n.node_id, n.content);
        // the builder (create_graph) writes ClosedLoopWith FROM the loop node TO the plant and Controls
        // from the controller to the loop (2026-12-12: this first looked for ClosedLoopWith edges INTO
        // the loop, the opposite direction, and so found no stored loop at all)
        let plant_edges: Vec<&ControlGraphEdge> = graph.edges.iter().filter(|e| e.from_node == n.node_id && matches!(e.edge_type, ControlEdgeType::ClosedLoopWith)).collect();
        if plant_edges.len() > 1 {
            notes.push(format!("{label}: {} ClosedLoopWith edges name several plants; the first stored one is analysed (cascade composition is not performed)", plant_edges.len()));
        }
        let ctrl_edge = graph.edges.iter().find(|e| e.to_node == n.node_id && matches!(e.edge_type, ControlEdgeType::Controls));
        let plant = plant_edges.first().and_then(|e| plants.get(&e.to_node)).cloned();
        let Some((p_ss, p_tf, p_disc, p_st)) = plant else {
            notes.push(format!("{label}: no plant reachable through a ClosedLoopWith edge — the loop cannot be analysed"));
            continue;
        };
        let (c_poly, c_disc) = ctrl_edge.and_then(|e| ctrls.get(&e.from_node)).cloned().unwrap_or((None, None));
        if p_ss.is_none() && p_tf.as_ref().map_or(true, |t| tf_coeffs(t).is_none()) {
            notes.push(format!("{label}: the plant carries no usable model (no StateSpaceModel/TransferFunctionModel JSON) — the loop is skipped"));
            continue;
        }
        let discrete = p_disc.unwrap_or(false);
        let mixed_rate = c_disc.map_or(false, |cd| cd != discrete);
        if mixed_rate { notes.push(format!("{label}: controller and plant disagree on discrete/continuous time (mixed-rate) — the loop is not closed; the plant is analysed as given")); }
        if !mixed_rate && c_poly.is_some() && discrete {
            notes.push(format!("{label}: the controller is stored as gains only, so its polynomial is the ideal continuous-time form (kd·s + kp + ki/s) used here in z — an approximation, since no difference equation is stored on the node"));
        }
        if c_poly.is_none() && !mixed_rate {
            notes.push(format!("{label}: no controller gains stored — the plant is analysed as given (no closure); a closure needs a ControllerNode with kp/ki/kd"));
        }
        if let Some(pt) = &p_tf {
            match tf_coeffs(pt) {
                Some((pn, pd)) => {
                    let fwd_tf = if !mixed_rate {
                        c_poly.as_ref().map(|(cn, cdn)| TransferFunctionModel { numerator: poly_mul(cn, &pn), denominator: poly_mul(cdn, &pd), ..Default::default() })
                    } else { None };
                    let closing = fwd_tf.is_some(); // read before the model is moved into the request
                    reqs.push(StabilityRequest {
                        system_name: label,
                        tf: Some(fwd_tf.unwrap_or_else(|| pt.clone())),
                        ss: None,
                        feedback: None,
                        close_loop: closing,
                        feedback_positive: false,
                        loop_gain: None,
                        discrete,
                        sample_time: p_st,
                        method: StabilityMethod::EigenvalueAnalysis,
                        tolerance: None,
                        provenance: format!("the stored control graph ({})", graph.source_description),
                    });
                }
                None => notes.push(format!("{label}: the plant's TransferFunctionModel JSON has neither a denominator with a nonzero leading coefficient nor poles with a dc_gain — unusable, the loop is skipped")),
            }
        } else if let Some(ps) = &p_ss {
            match (ss_siso_to_tf(&ps.a_matrix, &ps.b_matrix, &ps.c_matrix, &ps.d_matrix), &c_poly) {
                (Ok((pn, pd)), Some((cn, cdn))) if !mixed_rate => {
                    notes.push(format!("{label}: closed with unity feedback — the loop's ClosedLoopWith/Controls edges declare it, and the stored SensorNodes carry no coefficients (their content is a textual summary), so no feedback element H exists to apply"));
                    reqs.push(StabilityRequest {
                        system_name: label,
                        tf: Some(TransferFunctionModel { numerator: poly_mul(cn, &pn), denominator: poly_mul(cdn, &pd), ..Default::default() }),
                        ss: None,
                        feedback: None,
                        close_loop: true,
                        feedback_positive: false,
                        loop_gain: None,
                        discrete,
                        sample_time: p_st,
                        method: StabilityMethod::EigenvalueAnalysis,
                        tolerance: None,
                        provenance: format!("the stored control graph ({})", graph.source_description),
                    });
                }
                (Ok((pn, pd)), _) => {
                    notes.push(format!("{label}: no controller gains (or mixed rates) — the plant's SISO transfer function is analysed as given (no closure)"));
                    reqs.push(StabilityRequest {
                        system_name: label,
                        tf: Some(TransferFunctionModel { numerator: pn, denominator: pd, ..Default::default() }),
                        ss: None,
                        feedback: None,
                        close_loop: false,
                        feedback_positive: false,
                        loop_gain: None,
                        discrete,
                        sample_time: p_st,
                        method: StabilityMethod::EigenvalueAnalysis,
                        tolerance: None,
                        provenance: format!("the stored control graph ({})", graph.source_description),
                    });
                }
                (Err(e), _) => {
                    notes.push(format!("{label}: the plant state-space model is not SISO ({e}) — poles of A are analysed without loop algebra"));
                    reqs.push(StabilityRequest {
                        system_name: label,
                        tf: None,
                        ss: Some(ps.clone()),
                        feedback: None,
                        close_loop: false,
                        feedback_positive: false,
                        loop_gain: None,
                        discrete,
                        sample_time: p_st,
                        method: StabilityMethod::EigenvalueAnalysis,
                        tolerance: None,
                        provenance: format!("the stored control graph ({})", graph.source_description),
                    });
                }
            }
        }
    }
    (reqs, notes)
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("control", source_graph::record_starts, judge::confirm_blocking) {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; } else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() {
        eprintln!("Usage: control_systems --input '<json>'");
        std::process::exit(1);
    }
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
            println!("{}", serde_json::json!({"success":false,"error":"No raw control-systems data provided — this call appears to be a text-only mention with no attached data file; real control-systems analysis requires an actual data file"}));
            std::process::exit(1);
        }
    }
    let input: ControlModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":format!("Parse error: {}",e)})); std::process::exit(1); }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())),
        Err(e) => { println!("{}", serde_json::json!({"success":false,"error":e})); std::process::exit(1); }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// TESTS for the pure-math helpers (honesty pass 2026-10-31; written, not yet run)
// ─────────────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod math_tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() < tol }

    #[test]
    fn poly_roots_real_cubic() {
        let mut r: Vec<f64> = poly_roots(&[1.0, 6.0, 11.0, 6.0]).expect("converges").iter().map(|z| z.real).collect();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(close(r[0], -3.0, 1e-6) && close(r[1], -2.0, 1e-6) && close(r[2], -1.0, 1e-6));
    }

    #[test]
    fn poly_roots_complex_pair_and_zero_root() {
        let r = poly_roots(&[1.0, 2.0, 5.0, 0.0]).expect("converges"); // s(s²+2s+5)
        assert_eq!(r.len(), 3);
        assert!(r.iter().any(|z| z.real == 0.0 && z.imag == 0.0));
        assert!(r.iter().any(|z| close(z.real, -1.0, 1e-6) && close(z.imag.abs(), 2.0, 1e-6)));
    }

    #[test]
    fn higher_order_poles_are_no_longer_empty() {
        let p = PipelineExecutor::compute_poles_from_denominator(&[1.0, 6.0, 11.0, 6.0]);
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn routh_stable_and_unstable_cubics() {
        assert!(PipelineExecutor::routh_hurwitz(&[1.0, 2.0, 3.0, 4.0]).0); // 2·3 > 1·4
        assert!(!PipelineExecutor::routh_hurwitz(&[1.0, 1.0, 2.0, 8.0]).0); // 1·2 < 8
        assert!(!PipelineExecutor::routh_hurwitz(&[1.0, 0.0, 1.0]).0); // imaginary-axis roots are not asymptotically stable
        assert!(!PipelineExecutor::routh_hurwitz(&[1.0, -1.0, 1.0]).0); // sign change
    }

    #[test]
    fn faddeev_leverrier_charpoly_and_ss2tf() {
        let a = vec![vec![0.0, 1.0], vec![-2.0, -3.0]];
        let (cp, _) = faddeev_leverrier(&a).unwrap();
        assert!(close(cp[0], 1.0, 1e-12) && close(cp[1], 3.0, 1e-12) && close(cp[2], 2.0, 1e-12));
        let (num, den) = ss_siso_to_tf(&a, &vec![vec![0.0], vec![1.0]], &vec![vec![1.0, 0.0]], &vec![vec![0.0]]).unwrap();
        assert_eq!(num.len(), 1);
        assert!(close(num[0], 1.0, 1e-9));
        assert!(close(den[1], 3.0, 1e-9) && close(den[2], 2.0, 1e-9));
    }

    #[test]
    fn ss2tf_rejects_mimo_honestly() {
        let r = ss_siso_to_tf(&vec![vec![0.0]], &vec![vec![1.0, 1.0]], &vec![vec![1.0]], &vec![vec![0.0]]);
        assert!(r.is_err());
    }

    #[test]
    fn third_order_ss2tf_has_real_denominator() {
        // companion form of s³ + 6s² + 11s + 6
        let a = vec![vec![0.0, 1.0, 0.0], vec![0.0, 0.0, 1.0], vec![-6.0, -11.0, -6.0]];
        let (cp, _) = faddeev_leverrier(&a).unwrap();
        assert!(close(cp[1], 6.0, 1e-9) && close(cp[2], 11.0, 1e-9) && close(cp[3], 6.0, 1e-9));
    }

    #[test]
    fn mat_inverse_diag() {
        let inv = mat_inverse(&[vec![2.0, 0.0], vec![0.0, 4.0]]).unwrap();
        assert!(close(inv[0][0], 0.5, 1e-12) && close(inv[1][1], 0.25, 1e-12));
        assert!(mat_inverse(&[vec![1.0, 2.0], vec![2.0, 4.0]]).is_none());
    }

    #[test]
    fn lqr_scalar_matches_closed_form() {
        // A=0, B=1, Q=1, R=1 → P = 1, K = 1, closed-loop pole −1
        let (k, p, poles) = solve_care_lqr(&[vec![0.0]], &[vec![1.0]], &[vec![1.0]], &[vec![1.0]]).unwrap();
        assert!(close(p[0][0], 1.0, 1e-6) && close(k[0][0], 1.0, 1e-6));
        assert!(close(poles[0].real, -1.0, 1e-6));
    }

    #[test]
    fn lqr_unstabilizable_fails_honestly() {
        // unstable mode not reachable (B = 0): the Riccati solution does not exist
        let r = solve_care_lqr(&[vec![1.0]], &[vec![0.0]], &[vec![1.0]], &[vec![1.0]]);
        assert!(r.is_err());
    }

    #[test]
    fn first_order_step_metrics_are_computed() {
        let ss = tf_to_ss_siso(&[1.0], &[1.0, 1.0]).unwrap();
        let sim = PipelineExecutor::simulate_lti(&ss, &SimulationInput::Step { amplitude: 1.0, step_time_sec: 0.0 }, 12.0, 0.001, None);
        assert!(!sim.diverged);
        let y = sim.output_trajectory.last().unwrap()[0];
        assert!(close(y, 1.0, 1e-3));
        let ts = sim.performance.settling_time_sec.expect("settles");
        assert!(ts > 3.7 && ts < 4.1, "settling {}", ts); // ≈ 3.91 s for 1/(s+1)
        assert!(sim.performance.overshoot_percent.unwrap() < 1e-6);
        let tr = sim.performance.rise_time_sec.unwrap();
        assert!(tr > 2.0 && tr < 2.4, "rise {}", tr); // 10–90% ≈ 2.197 s
    }

    #[test]
    fn simulation_honors_initial_state_and_arbitrary_input() {
        let ss = tf_to_ss_siso(&[1.0], &[1.0, 1.0]).unwrap();
        let sim = PipelineExecutor::simulate_lti(&ss, &SimulationInput::Arbitrary { time: vec![0.0, 1.0], values: vec![0.0, 0.0] }, 1.0, 0.01, Some(&[1.0]));
        let y_end = sim.output_trajectory.last().unwrap()[0];
        assert!(close(y_end, (-1.0f64).exp(), 5e-3)); // free decay of x0 = 1
    }

    #[test]
    fn white_noise_is_reproducible_for_a_seed() {
        let ss = tf_to_ss_siso(&[1.0], &[1.0, 1.0]).unwrap();
        let a = PipelineExecutor::simulate_lti(&ss, &SimulationInput::White_Noise { variance: 1.0, seed: 7 }, 1.0, 0.01, None);
        let b = PipelineExecutor::simulate_lti(&ss, &SimulationInput::White_Noise { variance: 1.0, seed: 7 }, 1.0, 0.01, None);
        assert_eq!(a.output_trajectory, b.output_trajectory);
    }

    #[test]
    fn fopdt_fit_on_third_order_lag() {
        let (k, l, t) = fopdt_from_tf(&[1.0], &[1.0, 3.0, 3.0, 1.0]).unwrap(); // 1/(s+1)³
        assert!(close(k, 1.0, 1e-3));
        assert!(l > 0.3 && l < 1.2, "L {}", l);
        assert!(t > 1.0 && t < 4.0, "T {}", t);
    }

    // ── AnalyzeStability (2026-12-11): closure, root finding, Routh, margins, constants ──

    fn req_tf(num: &[f64], den: &[f64], close_loop: bool) -> StabilityRequest {
        StabilityRequest {
            system_name: "test".into(),
            tf: Some(TransferFunctionModel { numerator: num.to_vec(), denominator: den.to_vec(), ..Default::default() }),
            ss: None, feedback: None, close_loop, feedback_positive: false, loop_gain: None,
            discrete: false, sample_time: None,
            method: StabilityMethod::EigenvalueAnalysis, tolerance: None,
            provenance: "test".into(),
        }
    }

    #[test]
    fn unity_feedback_closure_moves_the_pole() {
        // L = 1/(s+1), unity negative feedback: char = (s+1) + 1 = s + 2 → pole at −2 (hand-derived)
        let out = compute_stability(&req_tf(&[1.0], &[1.0, 1.0], true));
        assert!(out.fatal.is_none());
        assert!(out.analysis.is_stable);
        assert!(matches!(out.analysis.stability_type, StabilityType::AsymptoticallyStable));
        assert_eq!(out.analysis.poles.len(), 1);
        assert!(close(out.analysis.poles[0].value.real, -2.0, 1e-7), "pole {:?}", out.analysis.poles[0].value);
        assert!(out.analysis.routh_array.is_some()); // continuous → the Routh cross-check is attached
    }

    #[test]
    fn feedback_sign_flips_the_closure() {
        // L = 1/(s+1), POSITIVE feedback: char = (s+1) − 1 = s → pole at 0 → marginal, not asymptotic
        let mut req = req_tf(&[1.0], &[1.0, 1.0], true);
        req.feedback_positive = true;
        let out = compute_stability(&req);
        assert!(out.fatal.is_none());
        assert!(matches!(out.analysis.stability_type, StabilityType::MarginallySatble));
        assert!(close(out.analysis.poles[0].value.real, 0.0, 1e-7));
    }

    #[test]
    fn imaginary_axis_pair_is_marginal_not_stable() {
        // L = 1/(s²+1), unity feedback: char = s² + 2 → poles ±j√2 on the imaginary axis → marginal
        let out = compute_stability(&req_tf(&[1.0], &[1.0, 0.0, 1.0], true));
        assert!(out.fatal.is_none());
        assert!(!out.analysis.is_stable);
        assert!(matches!(out.analysis.stability_type, StabilityType::MarginallySatble));
        // Routh on s²+2 = [1, 0, 2]: the all-zero s¹ row is replaced by d/ds of the auxiliary polynomial
        let rr = routh_report(&[1.0, 0.0, 2.0]);
        assert!(!rr.stable);
        assert!(rr.special.as_ref().unwrap().contains("all-zero row"), "{}", rr.special.as_ref().unwrap());
    }

    #[test]
    fn discrete_pole_outside_the_unit_circle_is_unstable() {
        // char z − 1.5 (transfer function as given, close_loop = false): |1.5| > 1 → unstable
        let mut req = req_tf(&[1.0], &[1.0, -1.5], false);
        req.discrete = true;
        req.tf.as_mut().unwrap().is_discrete = true;
        let out = compute_stability(&req);
        assert!(out.fatal.is_none());
        assert!(!out.analysis.is_stable);
        assert!(matches!(out.analysis.stability_type, StabilityType::Unstable));
        assert!(close(out.analysis.poles[0].value.real, 1.5, 1e-9));
        assert!(out.analysis.routh_array.is_none()); // discrete → Routh absent with the reason
        assert!(out.analysis.notes.iter().any(|n| n.contains("Routh")));
    }

    #[test]
    fn state_space_closure_faddeev_then_durand_kerner() {
        // A = [[0,1],[−2,−3]] → G = 1/(s²+3s+2); unity feedback: char = s²+3s+3
        // poles (−3 ± j√3)/2 = −1.5 ± 0.8660j; ωn = √3, ζ = 3/(2√3) ≈ 0.8660 (hand-derived)
        let req = StabilityRequest {
            system_name: "ss".into(),
            tf: None,
            ss: Some(StateSpaceModel {
                a_matrix: vec![vec![0.0, 1.0], vec![-2.0, -3.0]],
                b_matrix: vec![vec![0.0], vec![1.0]],
                c_matrix: vec![vec![1.0, 0.0]],
                d_matrix: vec![vec![0.0]],
                ..Default::default()
            }),
            feedback: None, close_loop: true, feedback_positive: false, loop_gain: None,
            discrete: false, sample_time: None,
            method: StabilityMethod::EigenvalueAnalysis, tolerance: None,
            provenance: "test".into(),
        };
        let out = compute_stability(&req);
        assert!(out.fatal.is_none() && out.analysis.is_stable);
        let p = &out.analysis.poles;
        assert_eq!(p.len(), 2);
        assert!(p.iter().all(|z| close(z.value.real, -1.5, 1e-6)), "{:?}", p.iter().map(|z| z.value.real).collect::<Vec<_>>());
        assert!(p.iter().all(|z| close(z.value.imag.abs(), (3.0f64).sqrt() / 2.0, 1e-6)));
        assert!(p.iter().all(|z| close(z.natural_freq_rad_s, 3.0f64.sqrt(), 1e-6)));
        assert!(p.iter().all(|z| close(z.damping_ratio, 3.0 / (2.0 * 3.0f64.sqrt()), 1e-6)));
    }

    #[test]
    fn margins_of_twelve_over_cubic_and_error_constants() {
        // L = 12/(s+2)³ = 12/(s³+6s²+12s+8), assessed as given (close_loop = false)
        // ω_pc = 2√3 (three equal lags of 60°), |L(ω_pc)| = 12/64 → GM = 20·log10(64/12) ≈ 14.54 dB
        // |L| = 1 at ω_gc = √(12^{2/3} − 4) ≈ 1.114; PM = 180 − 3·atan(ω_gc/2) ≈ 92.7°
        // type 0: Kp = 12/8 = 1.5; Kv, Ka finite zeros of 0 (more poles at the origin than asked)
        let out = compute_stability(&req_tf(&[12.0], &[1.0, 6.0, 12.0, 8.0], false));
        assert!(out.fatal.is_none() && out.analysis.is_stable); // (s+2)³: triple root, backward-error convergence
        let gm = out.analysis.gain_margin_db.expect("gm");
        assert!(close(gm, 20.0 * (64.0f64 / 12.0).log10(), 0.05), "gm {gm}");
        let wpc = out.analysis.phase_crossover_freq_rad_s.expect("wpc");
        assert!(close(wpc, 2.0 * 3.0f64.sqrt(), 0.01), "wpc {wpc}");
        let pm = out.analysis.phase_margin_deg.expect("pm");
        assert!(pm > 90.0 && pm < 95.0, "pm {pm}");
        let wg = out.analysis.gain_crossover_freq_rad_s.expect("wg");
        assert!(close(wg, ((12.0f64).powf(2.0 / 3.0) - 4.0).sqrt(), 0.01), "wg {wg}");
        let delay = out.analysis.delay_margin_sec.expect("delay");
        assert!(delay > 0.0);
        let consts = &out.open_loop_json["steady_state_constants"];
        assert_eq!(consts["system_type"], 0);
        assert_eq!(consts["Kp"]["value"].as_f64(), Some(1.5));
        assert_eq!(consts["Kv"]["value"].as_f64(), Some(0.0));
        assert_eq!(consts["Ka"]["value"].as_f64(), Some(0.0));
    }

    #[test]
    fn type_one_velocity_constant() {
        // L = 5/(s(s+2)): den = s² + 2s = [1, 2, 0]; one integrator → type 1
        // Kv = 5/2 = 2.5; Kp unbounded (absent with the reason); Ka = 0 (finite)
        let out = compute_stability(&req_tf(&[5.0], &[1.0, 2.0, 0.0], false));
        let c = &out.open_loop_json["steady_state_constants"];
        assert_eq!(c["system_type"], 1);
        assert_eq!(c["Kv"]["value"].as_f64(), Some(2.5));
        assert!(c["Kp"]["value"].is_null(), "Kp {:?}", c["Kp"]);
        assert_eq!(c["Ka"]["value"].as_f64(), Some(0.0));
        // the char poly (as given) is s²+2s → poles 0 and −2 → a pole at the origin: marginal
        assert!(matches!(out.analysis.stability_type, StabilityType::MarginallySatble));
    }

    #[test]
    fn routh_reports_which_special_case() {
        // s³+s²+s+1 = (s+1)(s²+1): the s¹ row comes out zero throughout (its one genuine entry and its
        // padding), which is the array's all-zero case; continuing from d/ds of the s² row gives the
        // first column 1, 1, 2, 1 — the same signs the textbook ε form gives. No sign change, a
        // special row → not asymptotically stable. (2026-12-12: this first expected the ε label here.)
        let rr = routh_report(&[1.0, 1.0, 1.0, 1.0]);
        assert!(!rr.stable && rr.sign_changes == 0);
        assert!(rr.special.as_ref().unwrap().contains("all-zero row"), "{}", rr.special.as_ref().unwrap());
        // the ε case — a zero FIRST element with a nonzero entry beside it: s⁴+2s³+2s²+4s+1 has the
        // s² row [0, 1] (b1 = (2·2 − 1·4)/2 = 0, b2 = (2·1 − 1·0)/2 = 1)
        let rr_eps = routh_report(&[1.0, 2.0, 2.0, 4.0, 1.0]);
        assert!(!rr_eps.stable);
        assert!(rr_eps.special.as_ref().unwrap().contains("zero first element"), "{}", rr_eps.special.as_ref().unwrap());
        // s⁴+2s²+1 = (s²+1)²: the s³ row vanishes entirely → auxiliary-polynomial replacement
        let rr2 = routh_report(&[1.0, 0.0, 2.0, 0.0, 1.0]);
        assert!(!rr2.stable);
        assert!(rr2.special.as_ref().unwrap().contains("all-zero row"), "{}", rr2.special.as_ref().unwrap());
        // a plain unstable cubic: 1·2 < 8 → two sign changes in the first column
        let rr3 = routh_report(&[1.0, 1.0, 2.0, 8.0]);
        assert!(!rr3.stable && rr3.sign_changes == 2);
        // and a stable one: 2·3 > 1·4
        let rr4 = routh_report(&[1.0, 2.0, 3.0, 4.0]);
        assert!(rr4.stable && rr4.sign_changes == 0 && rr4.special.is_none());
    }

    #[test]
    fn durand_kerner_reports_ceiling_and_residual() {
        // ceiling 1 on the double-root (s+1)²: cannot meet the step tolerance → flagged with a residual
        let rs = durand_kerner(&[1.0, 2.0, 1.0], 1e-13, 1);
        assert!(!rs.converged && rs.ceiling_reached);
        assert_eq!(rs.iterations, 1);
        assert!(rs.max_residual.is_finite() && rs.max_residual >= 0.0);
        // with the full ceiling the double root converges by the backward-error criterion
        let rs2 = durand_kerner(&[1.0, 2.0, 1.0], 1e-13, DK_DEFAULT_MAX_ITER);
        assert!(rs2.converged);
        assert!(rs2.roots.iter().all(|z| close(z.real, -1.0, 1e-4) && z.imag.abs() < 1e-4), "{:?}", rs2.roots);
    }

    #[test]
    fn lyapunov_direct_solves_for_p() {
        // AᵀP + PA = −I for A = [[0,1],[−2,−3]], solved by hand: P = [[1.25, 0.25], [0.25, 0.25]]
        let p = lyapunov_p(&[vec![0.0, 1.0], vec![-2.0, -3.0]], false).unwrap();
        assert!(close(p[0][0], 1.25, 1e-9) && close(p[0][1], 0.25, 1e-9) && close(p[1][1], 0.25, 1e-9), "{:?}", p);
        // A = [[1]] (unstable): 2p = −1 → p = −0.5, not positive definite → honest error
        assert!(lyapunov_p(&[vec![1.0]], false).is_err());
        // discrete A = [[0.5]]: 0.25p − p = −1 → p = 4/3, positive → certificate
        let pd = lyapunov_p(&[vec![0.5]], true).unwrap();
        assert!(close(pd[0][0], 4.0 / 3.0, 1e-9));
    }

    #[test]
    fn no_model_anywhere_is_a_failure_not_a_verdict() {
        let req = StabilityRequest {
            system_name: "empty".into(),
            tf: None, ss: None, feedback: None, close_loop: false, feedback_positive: false,
            loop_gain: None, discrete: false, sample_time: None,
            method: StabilityMethod::EigenvalueAnalysis, tolerance: None,
            provenance: "test".into(),
        };
        let out = compute_stability(&req);
        let f = out.fatal.expect("fatal");
        assert!(f.contains("no stability verdict") && f.contains("state-space"), "{f}");
        assert!(matches!(out.analysis.stability_type, StabilityType::Unknown));
    }

    #[test]
    fn zeros_poles_gain_expand_into_polynomials() {
        // G = 2(s+3)/((s+1)(s+2)) = (2s+6)/(s²+3s+2) (hand-multiplied)
        let z = vec![ComplexNumber { real: -3.0, imag: 0.0 }];
        let p = vec![ComplexNumber { real: -1.0, imag: 0.0 }, ComplexNumber { real: -2.0, imag: 0.0 }];
        let (num, den) = zp_to_tf(&z, &p, 2.0).unwrap();
        assert_eq!(num, vec![2.0, 6.0]);
        assert_eq!(den, vec![1.0, 3.0, 2.0]);
    }

    #[test]
    fn nyquist_counts_zero_encirclements_for_a_stable_loop() {
        // L = 12/(s+2)³: GM > 0, PM > 0 → the Nyquist plot stays off −1 → N = 0, P = 0, Z = 0
        let (n, p, _grid) = nyquist_encirclements(&[12.0], &[1.0, 6.0, 12.0, 8.0], false, None).unwrap();
        assert_eq!((n, p), (0, 0));
    }

    #[test]
    fn nyquist_sign_is_clockwise_so_an_unstable_plant_counts_right() {
        // L = K/((s−1)(s+2)(s+3)) = K/(s³+4s²+s−6): one unstable open-loop pole, P = 1. The count is
        // counter-clockwise positive and the criterion's N is clockwise, Z = N + P.
        // K = 8: the closed loop is s³+4s²+s+2, first column 1, 4, 0.5, 2 — stable, Z = 0 — and the
        //        plot winds once counter-clockwise (it runs from −1.333 under −1 to −0.8 at ω = 1).
        // K = 20: s³+4s²+s+14, first column 1, 4, −2.5, 14 — two sign changes, Z = 2 — one clockwise
        //        turn (the curve stays west of −1 up to ω = 1 and passes over it at ω ≈ 1.85).
        // K = 4: it starts at −0.667, right of −1, and never encircles it: N = 0, Z = 1.
        // (2026-12-12: the first version of the count added the winding as N, so it called the K = 8
        // loop unstable and the K = 20 loop stable.)
        let den = [1.0, 4.0, 1.0, -6.0];
        let (n8, p8, _) = nyquist_encirclements(&[8.0], &den, false, None).unwrap();
        assert_eq!((n8, p8), (1, 1), "the K = 8 loop winds once counter-clockwise");
        let (n20, p20, _) = nyquist_encirclements(&[20.0], &den, false, None).unwrap();
        assert_eq!((n20, p20), (-1, 1), "the K = 20 loop winds once clockwise");
        let (n4, _) = match nyquist_encirclements(&[4.0], &den, false, None) { Ok((n, p, _)) => (n, p), Err(e) => panic!("{e}") };
        assert_eq!(n4, 0, "the K = 4 loop does not encircle −1");
        // and the full analysis agrees with Routh for the stable one: Z = 0
        let mut req = req_tf(&[8.0], &den, true);
        req.method = StabilityMethod::NyquistCriterion;
        let out = compute_stability(&req);
        assert!(out.fatal.is_none() && out.analysis.is_stable);
        assert_eq!(out.open_loop_json["nyquist"]["Z_equals_N_plus_P"], 0);
        assert_eq!(out.open_loop_json["nyquist"]["encirclements_N_clockwise"], -1);
    }

    #[test]
    fn caller_tolerance_is_reported_not_dropped() {
        let mut req = req_tf(&[1.0], &[1.0, 1.0], true);
        req.tolerance = Some(1e-10);
        let out = compute_stability(&req);
        assert!(out.analysis.notes.iter().any(|n| n.contains("tolerance") && n.contains("honoured")), "{:?}", out.analysis.notes);
    }

    #[test]
    fn graph_loop_closure_with_controller_gain() {
        // PlantNode content = StateSpaceModel JSON for 1/(s+1); ControllerNode kp = 1; one FeedbackLoopNode
        // → L = 1·1/(s+1) closed with unity feedback: char = s + 2 → stable at −2 (hand-derived)
        let plant_json = serde_json::to_string(&StateSpaceModel {
            a_matrix: vec![vec![-1.0]], b_matrix: vec![vec![1.0]], c_matrix: vec![vec![1.0]], d_matrix: vec![vec![0.0]],
            ..Default::default()
        }).unwrap();
        let mut graph = ControlGraph::default();
        graph.nodes = vec![
            ControlGraphNode { node_id: 1, node_type: ControlNodeType::FeedbackLoopNode, content: "Loop".into(), ..Default::default() },
            ControlGraphNode { node_id: 2, node_type: ControlNodeType::PlantNode, content: plant_json, ..Default::default() },
            ControlGraphNode { node_id: 3, node_type: ControlNodeType::ControllerNode, content: "Controller".into(), kp: Some(1.0), ..Default::default() },
        ];
        graph.edges = vec![
            ControlGraphEdge { edge_id: 1, from_node: 1, to_node: 2, edge_type: ControlEdgeType::ClosedLoopWith, ..Default::default() },
            ControlGraphEdge { edge_id: 2, from_node: 3, to_node: 1, edge_type: ControlEdgeType::Controls, ..Default::default() },
        ];
        let (reqs, notes) = loops_from_graph(&graph);
        // exactly one note: the unity-feedback statement for the stored loop (the stored SensorNodes carry no coefficients)
        assert_eq!(notes.len(), 1, "{:?}", notes);
        assert!(notes[0].contains("unity feedback"), "{}", notes[0]);
        assert_eq!(reqs.len(), 1);
        assert!(reqs[0].close_loop);
        let out = compute_stability(&reqs[0]);
        assert!(out.fatal.is_none() && out.analysis.is_stable);
        assert!(close(out.analysis.poles[0].value.real, -2.0, 1e-7));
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
        let a = results_as_analysis(ControlModalityOutput { success: true, designed_controller: Some(Controller::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.controllers.len(), 1);
        assert!(results_as_analysis(ControlModalityOutput { success: false, designed_controller: Some(Controller::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(ControlModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod unknown_type_read_tests {
    use super::*;
    fn controller(kp: bool, ki: bool, kd: bool) -> Controller { let mut c = Controller::default(); c.parameters.kp = kp.then_some(1.0); c.parameters.ki = ki.then_some(0.1); c.parameters.kd = kd.then_some(0.01); c }
    #[test] fn only_kp_ki_kd_give_the_pid_family() {
        let mut a = ControlAnalysisResult::default();
        a.controllers = vec![controller(true, false, false), controller(true, true, false), controller(true, false, true), controller(true, true, true), controller(false, true, false)];
        read_unknown_types(&mut a);
        let t: Vec<String> = a.controllers.iter().map(|c| format!("{:?}", c.controller_type)).collect();
        assert_eq!(t, vec!["P", "PI", "PD", "PID", "Unknown"]);
    }
    #[test] fn another_parameter_keeps_a_controller_unknown_and_a_stated_type_is_never_changed() {
        let mut lead = controller(true, true, true); lead.parameters.zero_rad_s = Some(2.0);
        let mut stated = controller(true, true, true); stated.controller_type = ControllerType::LQR;
        let mut a = ControlAnalysisResult::default(); a.controllers = vec![lead, stated];
        read_unknown_types(&mut a);
        assert!(matches!(a.controllers[0].controller_type, ControllerType::Unknown) && matches!(a.controllers[1].controller_type, ControllerType::LQR));
    }
    #[test] fn a_plant_is_read_from_its_representation() {
        let (mut lti, mut nl, mut both) = (PlantModel::default(), PlantModel::default(), PlantModel::default());
        lti.state_space = Some(StateSpaceModel::default()); nl.nonlinear_description = Some("x' = sin(x)".into());
        both.state_space = Some(StateSpaceModel::default()); both.nonlinear_description = Some("x' = sin(x)".into());
        let mut a = ControlAnalysisResult::default(); a.plants = vec![lti, nl, both, PlantModel::default()];
        read_unknown_types(&mut a);
        let t: Vec<String> = a.plants.iter().map(|p| format!("{:?}", p.model_type)).collect();
        assert_eq!(t, vec!["LinearTimeInvariant", "Nonlinear", "Unknown", "Unknown"]);
    }
}
