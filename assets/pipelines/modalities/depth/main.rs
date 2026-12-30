//! DepthSensing — Pipeline #115
//!
//! Depth and 3D surface reconstruction from active/passive range sensors:
//! structured light, time-of-flight (ToF), stereo vision, LiDAR (terrestrial,
//! mobile, aerial), RGBD cameras, photogrammetry point clouds.
//!
//! DISTINCT FROM:
//!   - Image (102): RGB has no depth channel; geometric reconstruction not recoverable.
//!   - 3D (109): 3D works with authored scene files (Blender, GLTF, etc.) and
//!     simulation. Depth handles raw sensor data → point cloud → surface.
//!     The two integrate: depth feeds 3D with real-world geometry.
//!
//! CROSS-LINKS:
//!   102 (Image)     → RGBD: color registered to depth
//!   109 (3D)        → depth → 3D scene geometry, mesh reconstruction
//!   113 (Haptic)    → surface geometry for contact simulation
//!   114 (Thermal)   → depth + thermal = 3D thermal field
//!   117 (Geo)       → georeferenced LiDAR, terrain models, urban scans
//!   121 (Kine)      → depth-based robot navigation / obstacle avoidance
//!   124 (Radar)     → radar point cloud registered with LiDAR
//!   125 (Sonar)     → acoustic 3D registered with LiDAR/depth
//!
//! STORAGE: ZSEI containers under /Modalities/Depth/

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
mod plane_angles; // 2026-12-16: angle between two fitted planes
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

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;
#[allow(dead_code)]
#[path = "../3D/readers.rs"]
#[allow(dead_code)]
mod mesh_readers;   // the 3D modality's readers, shared for PLY
mod raster;       // 2026-12-14: depth images and stereo pairs
mod pointcloud;   // 2026-11-26: native PCD / LAS readers; 2026-12-11: fit_planes (and Plane) superseded for ExtractPlanes by extract_planes_ransac_ls (bottom of this file) — kept, never deleted
mod e57;       // 2026-12-16: native ASTM E57 header + XML scan facts (page layer read; point data not decoded)

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DepthModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze raw depth/point-cloud data
    Analyze {
        data: DepthDataSource,
        extract_surfaces: bool,
        extract_objects: bool,
        extract_normals: bool,
        compute_topology: bool,
        compute_occlusion: bool,
    },
    /// Create a graph from analysis result
    CreateGraph {
        analysis: DepthAnalysisResult,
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
    /// Update existing graph with new frames/scans
    UpdateGraph {
        graph_id: u64,
        new_frames: Vec<DepthFrame>,
        project_id: u64,
    },
    /// Reconstruct a mesh from a point cloud
    ReconstructMesh {
        graph_id: u64,
        method: MeshReconstructionMethod,
        voxel_size_m: f32,
        depth_trunc_m: Option<f32>,
    },
    /// Fuse multiple depth frames (SLAM / TSDF)
    FuseFrames {
        graph_id: u64,
        frames: Vec<DepthFrame>,
        method: FusionMethod,
        camera_intrinsics: CameraIntrinsics,
    },
    /// Segment point cloud into objects/surfaces
    Segment {
        graph_id: u64,
        method: SegmentationMethod,
        min_cluster_size: u32,
        max_cluster_size: Option<u32>,
        distance_threshold_m: f32,
        /// 2026-11-26: the point cloud (PCD / LAS) to segment — the depth graph stores cluster CENTROIDS, not raw points.
        #[serde(default)]
        source_path: Option<String>,
    },
    /// Register two point clouds (ICP / global registration)
    Register {
        source_graph_id: u64,
        target_graph_id: u64,
        method: RegistrationMethod,
        initial_transform: Option<Transform4x4>,
    },
    /// Compute surface normals
    ComputeNormals {
        graph_id: u64,
        radius_m: f32,
        orient_toward: NormalOrientation,
    },
    /// Compute occupancy or signed distance field
    ComputeOccupancy {
        graph_id: u64,
        grid_resolution_m: f32,
        field_type: OccupancyFieldType,
        /// 2026-11-26: the point cloud (PCD / LAS) to voxelize (the graph stores centroids only).
        #[serde(default)]
        source_path: Option<String>,
    },
    /// Extract planar surfaces (floor, walls, ceiling)
    ExtractPlanes {
        graph_id: u64,
        min_inlier_count: u32,
        max_distance_m: f32,
        max_planes: u32,
        /// 2026-12-03: a .pcd / .las file — planes are fitted to its RAW points (2026-12-11: without `source_path` or `points` the arm cannot fit planes at all — the stored graph keeps centroids and counts only — and fails naming that; it no longer fits to centroids)
        #[serde(default)]
        source_path: Option<String>,
        /// 2026-12-11 (register: centroid proxies used without a source path): raw points held in memory — the second way to hand the fitter
        /// real points. The stored graph keeps only cluster CENTROIDS and COUNTS (DepthGraphNode holds no points), so with neither
        /// `source_path` nor `points` no plane can be fitted and the arm returns success false naming what it needs.
        #[serde(default)]
        points: Option<Vec<[f64; 3]>>,
    },
    /// Detect objects / classify clusters
    ClassifyClusters {
        graph_id: u64,
    },
    /// Compute change detection between two point clouds
    DetectChanges {
        reference_graph_id: u64,
        current_graph_id: u64,
        change_threshold_m: f32,
    },
    /// Query graph
    QueryGraph { graph_id: u64, query: DepthGraphQuery },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook { graph_id: u64, hook: DepthSemanticHook },
    /// Export depth products
    ExportProduct { graph_id: u64, format: DepthExportFormat },
    /// Stream to UI
    StreamToUI { graph_id: u64, session_id: String, display_mode: DepthDisplayMode },
    /// Headless processing (AGI-first)
    HeadlessProcess { graph_id: u64, operations: Vec<DepthHeadlessOp> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthDataSource {
    /// LAS/LAZ LiDAR point cloud (terrestrial, mobile, aerial)
    LiDARFile {
        file_path: String,
        format: LiDARFormat,
        has_intensity: bool,
        has_rgb: bool,
        has_classification: bool,
        coordinate_system: CoordinateSystem,
    },
    /// PCD point cloud (PCL format)
    PCDFile {
        file_path: String,
        binary: bool,
        has_normals: bool,
        has_rgb: bool,
    },
    /// PLY point cloud or mesh
    PLYFile {
        file_path: String,
        has_normals: bool,
        has_rgb: bool,
        is_mesh: bool,
    },
    /// XYZ / XYZRGB plain text
    XYZFile {
        file_path: String,
        delimiter: char,
        has_rgb: bool,
        has_intensity: bool,
    },
    /// E57 multi-scan LiDAR format
    E57File {
        file_path: String,
        scan_count: u32,
    },
    /// Depth image (16-bit PNG, EXR, etc.)
    DepthImage {
        file_path: String,
        format: DepthImageFormat,
        width: u32, height: u32,
        depth_scale: f32,      // conversion: raw_value * scale = meters
        min_depth_m: f32,
        max_depth_m: f32,
        camera_intrinsics: Option<CameraIntrinsics>,
    },
    /// RGBD camera sequence (color + depth, possibly aligned)
    RGBDSequence {
        depth_dir: String,
        color_dir: Option<String>,
        pose_file: Option<String>,   // camera trajectory
        format: RGBDFormat,
        camera_intrinsics: CameraIntrinsics,
    },
    /// Stereo image pair → disparity → depth
    StereoPair {
        left_image_path: String,
        right_image_path: String,
        baseline_m: f32,
        focal_length_px: f32,
        camera_intrinsics: CameraIntrinsics,
    },
    /// Photogrammetry output (SfM/MVS point cloud)
    PhotogrammetryCloud {
        file_path: String,
        format: LiDARFormat,
        reconstruction_software: Option<String>,
        ground_control_points: u32,
        gsd_m: Option<f32>,         // ground sample distance
    },
    /// External point cloud data (from another pipeline, e.g., Radar or Sonar)
    ExternalPointCloud {
        points: Vec<ExternalPoint3D>,
        source_modality: String,
        coordinate_system: CoordinateSystem,
    },
    /// Live stream from depth sensor
    LiveStream {
        endpoint: String,
        sensor_type: DepthSensorType,
        camera_intrinsics: CameraIntrinsics,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LiDARFormat { LAS, LAZ, LAS14, PCD, PLY, XYZ, E57, RDB, FLS, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DepthImageFormat { #[default] PNG_16bit, PNG_8bit, EXR, TIFF_32bit, NPY, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RGBDFormat { OpenNI, RealSense, AzureKinect, TUM_RGBD, ICL_NUIM, ScanNet, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthSensorType { RealSense, AzureKinect, Zed2, Orbbec, ToF_PMD, Velodyne, Ouster, Livox, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CoordinateSystem {
    #[default] SensorLocal,
    WorldNED,          // North-East-Down
    WorldENU,          // East-North-Up
    ECEF,
    UTM { zone: u8, hemisphere: char },
    WGS84,
    LocalCartesian { origin_lat: f64, origin_lon: f64, origin_alt: f64 },
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CameraIntrinsics {
    pub width: u32, pub height: u32,
    pub fx: f64, pub fy: f64,       // focal length in pixels
    pub cx: f64, pub cy: f64,       // principal point
    pub k1: f64, pub k2: f64,       // radial distortion
    pub p1: f64, pub p2: f64,       // tangential distortion
    pub k3: f64,
    pub depth_scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExternalPoint3D {
    pub x: f32, pub y: f32, pub z: f32,
    pub intensity: Option<f32>,
    pub r: Option<u8>, pub g: Option<u8>, pub b: Option<u8>,
    pub label: Option<u32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PROCESSING PARAMETER TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MeshReconstructionMethod {
    #[default] Poisson,          // screened Poisson surface reconstruction
    BallPivoting,                // ball-pivoting algorithm
    Alpha_Shape,
    Marching_Cubes,              // from TSDF/ESDF
    Delaunay_2D,                 // for near-planar datasets
    TSDF,                        // truncated signed distance function
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FusionMethod {
    #[default] TSDF_Voxel,       // voxel-hashing TSDF (KinectFusion style)
    InfiniteRoom,                // ElasticFusion style
    SLAM_Occupancy,             // occupancy grid SLAM
    ICP_Sequential,             // sequential ICP frame fusion
    DepthInpaint,               // simple depth compositing
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SegmentationMethod {
    #[default] EuclideanClustering,
    RANSAC_Plane,
    RegionGrowing,
    Min_Cut,
    VCCS_Supervoxel,
    SACSegmentation,
    DBSCAN,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RegistrationMethod {
    #[default] ICP_PointToPoint,
    ICP_PointToPlane,
    Generalized_ICP,
    FGR_FastGlobal,
    FPFH_RANSAC,
    NDT,                         // normal distribution transform
    Go_ICP,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NormalOrientation {
    #[default] TowardCamera,
    AwayFromCamera,
    Consistent,
    ManualAxis { x: f32, y: f32, z: f32 },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum OccupancyFieldType {
    #[default] Binary,           // 0=free, 1=occupied
    Probabilistic,               // log-odds
    TSDF,                        // truncated signed distance
    ESDF,                        // Euclidean signed distance
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// A surface patch that is the geometry of a classified object
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthSurfaceOf {
    pub patch_id: u64,
    pub object_id: u64,
}

/// The voxel volume a cluster occupies
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthClusterVolume {
    pub cluster_id: u64,
    pub voxel_size_m: f32,
    pub occupied_voxels: u64,
}

/// A reconstructed mesh and a cluster it was reconstructed from
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthMeshSource {
    pub mesh_id: u64,
    pub cluster_id: u64,
}

/// One scan registered onto another
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthRegistration {
    pub source_scan_id: u64,
    pub target_scan_id: u64,
    pub rmse_m: Option<f64>,
    pub method: String,
}

/// The mean of the per-point normals of a cluster
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthClusterNormal {
    pub cluster_id: u64,
    pub mean_normal: [f64; 3],
    pub points_with_normals: u64,
}

/// Relationships stated by a reader / processor
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DepthStatedLinks {
    pub surface_of: Vec<DepthSurfaceOf>,
    pub cluster_volumes: Vec<DepthClusterVolume>,
    pub mesh_sources: Vec<DepthMeshSource>,
    pub registrations: Vec<DepthRegistration>,
    /// the scene's up direction as the source declares it (never assumed)
    pub up_axis: Option<[f64; 3]>,
    pub cluster_normals: Vec<DepthClusterNormal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,

    // POINT CLOUD PROPERTIES
    pub point_count: u64,
    pub coordinate_system: CoordinateSystem,
    pub bounding_box: BoundingBox3D,
    pub has_rgb: bool,
    pub has_intensity: bool,
    pub has_normals: bool,
    pub has_classification: bool,
    pub point_density_per_m2: Option<f32>,
    pub mean_point_spacing_m: Option<f32>,

    // GEOMETRIC PRODUCTS
    pub depth_maps: Vec<DepthMap>,
    pub point_clusters: Vec<PointCluster>,
    pub extracted_planes: Vec<ExtractedPlane>,
    pub reconstructed_meshes: Vec<ReconstructedMesh>,
    pub surface_patches: Vec<SurfacePatch>,
    pub occlusion_regions: Vec<OcclusionRegion>,
    pub change_detections: Vec<ChangeRegion>,

    // SEMANTIC
    pub classified_objects: Vec<ClassifiedObject>,
    pub scene_understanding: Option<SceneUnderstanding>,
    pub free_space_volume_m3: Option<f32>,
    pub surface_area_m2: Option<f32>,
    pub volume_m3: Option<f32>,

    // SCAN METADATA
    pub sensor_type: Option<DepthSensorType>,
    pub scan_count: u32,
    pub frame_count: u32,
    pub scan_positions: Vec<ScanPosition>,
    pub registration_error_m: Option<f32>,

    // STATISTICS
    pub height_min_m: f32,
    pub height_max_m: f32,
    pub height_mean_m: f32,
    pub intensity_min: Option<f32>,
    pub intensity_max: Option<f32>,
    pub classification_labels: Vec<LiDARClassLabel>,

    // PROCESSING METADATA
    pub processing_notes: Vec<String>,
    /// 2026-12-03: relationships the input STATES that no other field carries (see `DepthStatedLinks`)
    #[serde(default)]
    pub stated_links: DepthStatedLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BoundingBox3D {
    pub min: [f64; 3], pub max: [f64; 3],
    pub center: [f64; 3], pub size: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthMap {
    pub map_id: u64,
    pub width: u32, pub height: u32,
    pub min_depth_m: f32, pub max_depth_m: f32, pub mean_depth_m: f32,
    pub valid_pixel_fraction: f32,
    pub has_color: bool,
    pub frame_index: u32,
    pub timestamp_sec: f64,
    pub camera_pose: Option<Transform4x4>,
    pub intrinsics: Option<CameraIntrinsics>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Transform4x4 {
    pub matrix: [[f64; 4]; 4],
}

impl Transform4x4 {
    pub fn identity() -> Self {
        Self { matrix: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]}
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PointCluster {
    pub cluster_id: u64,
    pub point_count: u32,
    pub centroid: [f64; 3],
    pub bounding_box: BoundingBox3D,
    pub mean_intensity: Option<f32>,
    pub dominant_color: Option<[u8; 3]>,
    pub label: Option<String>,
    pub label_confidence_note: String,
    pub surface_area_m2: Option<f32>,
    pub volume_m3: Option<f32>,
    pub is_ground: bool,
    pub is_vegetation: bool,
    pub is_building: bool,
    pub is_vehicle: bool,
    pub is_person: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtractedPlane {
    pub plane_id: u64,
    pub normal: [f64; 3],
    pub d: f64,                      // plane equation: ax+by+cz+d=0
    pub centroid: [f64; 3],
    pub inlier_count: u32,
    /// 2026-12-03: absent unless a real extent was measured (was inlier count × distance threshold², which is not an area)
    #[serde(default)]
    pub area_m2: Option<f32>,
    pub bounding_box: BoundingBox3D,
    pub plane_type: PlaneType,
    pub tilt_angle_deg: f32,         // angle from horizontal
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PlaneType { #[default] Unknown, Floor, Ceiling, Wall, Ramp, Roof, Road, WaterSurface, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReconstructedMesh {
    pub mesh_id: u64,
    pub vertex_count: u32,
    pub face_count: u32,
    pub has_normals: bool,
    pub has_colors: bool,
    pub bounding_box: BoundingBox3D,
    pub volume_m3: Option<f64>,
    pub surface_area_m2: f64,
    pub is_watertight: bool,
    pub reconstruction_method: String,
    pub voxel_size_m: Option<f32>,
    pub file_path: Option<String>,   // exported mesh path
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SurfacePatch {
    pub patch_id: u64,
    pub centroid: [f64; 3],
    pub normal: [f64; 3],
    pub area_m2: f32,
    pub roughness: f32,
    pub curvature: f32,
    pub point_count: u32,
    pub material_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OcclusionRegion {
    pub region_id: u64,
    pub sensor_position: [f64; 3],
    pub occluder_cluster_id: Option<u64>,
    pub occluded_volume_m3: Option<f32>,
    pub bounding_box: BoundingBox3D,
    pub occlusion_fraction: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChangeRegion {
    pub change_id: u64,
    pub centroid: [f64; 3],
    pub bounding_box: BoundingBox3D,
    /// 2026-12-03: the points of the changed node, absent when it states none (was always 1)
    #[serde(default)]
    pub point_count: Option<u32>,
    pub change_type: ChangeType3D,
    pub magnitude_m: f32,           // mean distance between reference and current
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType3D { #[default] Unknown, Added, Removed, Deformed, Moved }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClassifiedObject {
    pub object_id: u64,
    pub cluster_id: u64,
    pub class_label: String,
    pub centroid: [f64; 3],
    pub bounding_box: BoundingBox3D,
    pub dimensions_m: [f32; 3],     // (length, width, height)
    pub heading_deg: Option<f32>,
    pub point_count: u32,
    pub classification_method: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SceneUnderstanding {
    pub scene_type: SceneType,
    pub floor_plane_id: Option<u64>,
    pub ceiling_plane_id: Option<u64>,
    pub wall_plane_ids: Vec<u64>,
    pub navigable_area_m2: f32,
    pub object_count: u32,
    pub estimated_room_volume_m3: Option<f32>,
    pub has_vegetation: bool,
    pub is_outdoor: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SceneType {
    #[default] Unknown, Indoor_Room, Indoor_Corridor, Outdoor_Urban, Outdoor_Rural,
    Industrial, Warehouse, Construction, Underground, Aerial_Oblique, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScanPosition {
    pub position_id: u64,
    pub location: [f64; 3],
    pub heading_deg: f64,
    pub point_count_from_here: u32,
    pub scan_range_m: f32,
    pub timestamp_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LiDARClassLabel {
    pub label_id: u32,
    pub name: String,
    pub point_count: u64,
    pub fraction: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthFrame {
    pub frame_id: u64,
    pub timestamp_sec: f64,
    pub depth_data: Vec<f32>,        // flattened depth map, row-major, meters
    pub width: u32, pub height: u32,
    pub color_data: Option<Vec<u8>>, // flattened RGB, row-major
    pub pose: Option<Transform4x4>,
    pub intrinsics: Option<CameraIntrinsics>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DepthNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] DepthScene,           // root
    PointCloudNode,                  // full point cloud or sub-cloud
    DepthMapNode,                    // single depth frame
    PointClusterNode,               // segmented cluster
    ExtractedPlaneNode,             // detected planar surface
    ReconstructedMeshNode,          // mesh from point cloud
    SurfacePatchNode,               // local surface patch
    OcclusionRegionNode,            // sensor occlusion zone
    ClassifiedObjectNode,           // semantically labeled cluster
    ScanPositionNode,               // scanner/sensor position
    ChangeDetectionNode,            // change between scans
    OccupancyGridNode,              // voxelized occupancy
    NormalVectorField,              // computed normals
    RegistrationResultNode,         // registration between scans
    CrossModalFusionNode,           // fused with another modality
    /// fork H 2026-12-03: the mean surface normal of a cluster
    NormalFieldNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthGraphNode {
    pub node_id: u64,
    pub node_type: DepthNodeType,
    pub content: String,

    // DEPTH-SPECIFIC
    pub point_count: Option<u64>,
    pub centroid: Option<[f64; 3]>,
    pub bounding_box: Option<BoundingBox3D>,
    pub normal: Option<[f64; 3]>,
    pub depth_m: Option<f32>,
    pub area_m2: Option<f32>,
    pub volume_m3: Option<f64>,
    pub class_label: Option<String>,
    pub timestamp_sec: Option<f64>,
    pub plane_type: Option<String>,
    pub tilt_deg: Option<f32>,
    /// 2026-12-15: values the analysis states for this node that have no field of their own (a cluster's mean intensity, dominant colour, original label and class flags were never in the graph)
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub properties: std::collections::HashMap<String, serde_json::Value>,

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
pub enum DepthEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── DEPTH-SPECIFIC ──
    Occludes,                   // cluster A occludes cluster B from sensor
    DistanceTo,                 // spatial distance relationship
    SurfaceGeometryOf,          // surface patch is geometry of object
    FillsVolume,                // cluster fills a spatial volume
    SupportedBy,                // object rests on plane/surface
    AngleTo,                    // 2026-12-16: measured angle between two fitted planes
    AbovePlane,                 // cluster is above extracted plane
    BelowPlane,
    AdjacentCluster,            // neighboring cluster
    RegisteredTo,               // point cloud registered to another
    SegmentedFrom,              // cluster segmented from parent cloud
    ReconstructedFrom,          // mesh reconstructed from cluster
    DetectedChange,             // change region detected between scans
    ScanCoverage,               // scan position covers point cloud region
    NormalField,                // normal vectors computed for this surface

    // ── CROSS-MODAL ──
    /// Point cloud → 3D scene (109)
    ContributesTo3DScene,
    /// RGB registered to depth → image (102)
    ColorAlignedWithImage,
    /// Surface geometry → haptic simulation (113)
    ContactSurfaceForHaptic,
    /// Depth + thermal → 3D thermal field (114)
    FusedWithThermal,
    /// Point cloud → geospatial map (117)
    PlottedOnGeoMap,
    /// Navigable space → kinematics/navigation (121)
    NavigableSpaceForRobot,
    /// Registered radar point cloud (124)
    FusedWithRadar,
    /// Registered sonar point cloud (125)
    FusedWithSonar,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: DepthEdgeType,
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
pub struct DepthGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<DepthGraphNode>,
    pub edges: Vec<DepthGraphEdge>,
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
pub enum DepthGraphQuery {
    NodeDetail { node_id: u64 },
    ClustersByLabel { label: String },
    PlanesOfType { plane_type: String },
    ObjectsInVolume { min: [f64; 3], max: [f64; 3] },
    OcclusionRegions,
    ChangedRegions,
    CrossModalLinks { node_id: u64 },
    LargestClusters { top_n: u32 },
    ScanPositions,
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthExportFormat {
    LAS, LAZ, PCD, PLY_PointCloud, PLY_Mesh,
    XYZ, E57, OBJ_Mesh, GLTF_Mesh,
    DepthImage_PNG, DepthImage_EXR,
    VoxelGrid_NPZ, GeoTIFF_DSM,    // digital surface model
    GeoTIFF_DTM,                   // digital terrain model
    KML_Objects, GeoJSON_Objects,
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need points and meshes the graph does not hold.
    GraphML, Cytoscape_JSON, TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthDisplayMode {
    PointCloudViewer,          // 3D point cloud
    DepthMap,                  // 2D depth image
    NormalMap,                 // surface normal visualization
    IntensityMap,              // intensity as grayscale
    ClassificationMap,         // color by class label
    OccupancyGrid,             // 2D occupancy
    MeshViewer,                // reconstructed mesh
    ChangeMap,                 // change detection overlay
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepthHeadlessOp {
    ReconstructMesh { method: MeshReconstructionMethod },
    ComputeNormals { radius_m: f32 },
    SegmentClusters { method: SegmentationMethod },
    ExtractPlanes { max_planes: u32 },
    FuseWithDepth { other_graph_id: u64 },
    ExportMesh { format: DepthExportFormat, path: String },
    CrossRegisterWith3D { graph_id_3d: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DepthModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<DepthGraph>,
    pub analysis: Option<DepthAnalysisResult>,
    pub mesh: Option<ReconstructedMesh>,
    pub planes: Option<Vec<ExtractedPlane>>,
    pub clusters: Option<Vec<PointCluster>>,
    pub registration_transform: Option<Transform4x4>,
    /// 2026-11-26: measured ICP result (final RMSE in m, iterations, converged) alongside the transform
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_quality: Option<serde_json::Value>,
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
    DerivedFromModalityGraph(u64), DerivedFromFile(String), DerivedFromAMT,
    DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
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
        let input = serde_json::json!({ "action": "Prompt","call_site":"depth:llm_zero_shot", "prompt": prompt, "max_tokens": max_tokens, "temperature": 0.05, "system_prompt": "Depth/LiDAR analysis. Return only valid JSON." });
        let result: Result<serde_json::Value, String> = (|| {
            let out = std::process::Command::new(&self.prompt_pipeline_path).arg("--input").arg(input.to_string()).output().map_err(|e| e.to_string())?;
            let r: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
            Ok(r)
        })();
        capture::capture_zero_shot_call("depth", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/depth_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &DepthGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/depth_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/depth_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/depth_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<DepthGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/depth_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/depth_graph_{}.json", self.zsei_path, id);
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
    async fn classify_clusters_llm(&self, clusters: &[PointCluster]) -> Vec<(u64, String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_clusters_llm_proposed(clusters).await;
        crate::judge::vote_labels("depth:cluster_class", proposed, |x| crate::judge::evidence_for(clusters, "cluster_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_clusters_llm_proposed(&self, clusters: &[PointCluster]) -> Vec<(u64, String, String)> {
        if clusters.is_empty() { return vec![]; }
        // 2026-11-27: was `.take(20)` — items past 20 were NEVER sent (a silent cut). Now BATCHES of 20 (a prompt size, not a cap): every item is processed.
        let list: Vec<serde_json::Value> = clusters.iter().map(|c| serde_json::json!({
            "cluster_id": c.cluster_id,
            "point_count": c.point_count,
            "size_xyz_m": [c.bounding_box.size[0], c.bounding_box.size[1], c.bounding_box.size[2]],
            "height_m": c.bounding_box.size[2],
            "centroid_z_m": c.centroid[2],
            "is_ground": c.is_ground,
            "mean_intensity": c.mean_intensity,
        })).collect();
        // E9 (2026-12-01): batch size = the READING window's fit of these prompt items (shared/window_batch.rs), not a fixed 20 (each item
        // is classified on its own, so batches are safe; split and recursed in order — every item is sent).
        // one answer of the shape the prompt requests (31 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 48;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each 3D point cloud cluster by object type.

Options: Ground, Vegetation_Low, Vegetation_High, Building, Wall, Roof, Vehicle_Car,
Vehicle_Truck, Vehicle_Motorcycle, Pedestrian, Pole, Wire, Traffic_Sign, Furniture,
Debris, Water, Road_Surface, Sidewalk, Unknown

Clusters:
{list_json}

Return ONLY valid JSON array:
[{{"cluster_id": N, "class_label": "Label", "reasoning": "brief"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < clusters.len() { let mut out = Box::pin(self.classify_clusters_llm_proposed(&clusters[..fit])).await; out.extend(Box::pin(self.classify_clusters_llm_proposed(&clusters[fit..])).await); return out; }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || clusters.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if clusters.len() > 1 => {
                            let mid = clusters.len() / 2;
                            let mut both = Box::pin(self.classify_clusters_llm_proposed(&clusters[..mid])).await;
                            both.extend(Box::pin(self.classify_clusters_llm_proposed(&clusters[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                })
                    .into_iter()
                    .filter_map(|v| Some((v["cluster_id"].as_u64()?, v["class_label"].as_str()?.to_string(), v["reasoning"].as_str().unwrap_or("").to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_plane_types_llm(&self, planes: &[ExtractedPlane]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_plane_types_llm_proposed(planes).await;
        crate::judge::vote_labels("depth:plane_type", proposed, |x| crate::judge::evidence_for(planes, "plane_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_plane_types_llm_proposed(&self, planes: &[ExtractedPlane]) -> Vec<(u64, String)> {
        if planes.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = planes.iter().map(|p| serde_json::json!({
            "plane_id": p.plane_id,
            "normal_xyz": p.normal,
            "tilt_angle_deg": p.tilt_angle_deg,
            "area_m2": p.area_m2,
            "height_m": p.centroid[2],
        })).collect();

        // 2026-12-05 (register step 0): this site sent every plane in ONE prompt behind a 300-token reply (never window-sized — the batch
        // packer passed it by). Now the batch fits the READING window INCLUDING its answers (shared/window_batch.rs), split and recursed in
        // order — every plane is sent. One answer of the shape the prompt requests ({"plane_id": 12, "plane_type": "WaterSurface"} — 11
        // tokens by the shared estimator), plus half as much again.
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each planar surface.
Options: Floor, Ceiling, Wall, Ramp, Roof, Road, WaterSurface, Unknown

Planes:
{list_json}

Return ONLY valid JSON array:
[{{"plane_id": N, "plane_type": "TypeName"}}]"#);
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < planes.len() {
            let mut out = Box::pin(self.infer_plane_types_llm_proposed(&planes[..fit])).await;
            out.extend(Box::pin(self.infer_plane_types_llm_proposed(&planes[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    // an answer for this batch: it parses and names something
                    Ok(rows) if !rows.is_empty() || planes.len() == 1 => rows,
                    // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                    // split and asked again, down to one item — never an empty answer for many items
                    _ if planes.len() > 1 => {
                        let mid = planes.len() / 2;
                        let mut both = Box::pin(self.infer_plane_types_llm_proposed(&planes[..mid])).await;
                        both.extend(Box::pin(self.infer_plane_types_llm_proposed(&planes[mid..])).await);
                        return both;
                    }
                    _ => Vec::new(),
                })
                    .into_iter()
                    .filter_map(|v| Some((v["plane_id"].as_u64()?, v["plane_type"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_scene_type_llm(&self, analysis: &DepthAnalysisResult) -> Option<String> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<String> = self.infer_scene_type_llm_proposed(analysis).await.into_iter().collect();
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("depth:scene_type", proposed, |x| Some((evidence.clone(), x.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.into_iter().next()
    }

    async fn infer_scene_type_llm_proposed(&self, analysis: &DepthAnalysisResult) -> Option<String> {
        let summary = serde_json::json!({
            "point_count": analysis.point_count,
            "height_range_m": analysis.height_max_m - analysis.height_min_m,
            "has_classification": analysis.has_classification,
            "cluster_count": analysis.point_clusters.len(),
            "plane_count": analysis.extracted_planes.len(),
            "scan_positions": analysis.scan_positions.len(),
            "has_vegetation": analysis.classified_objects.iter().any(|o| o.class_label.to_lowercase().contains("vegetation")),
            "has_buildings": analysis.classified_objects.iter().any(|o| o.class_label.to_lowercase().contains("building")),
            "bounding_box_size": analysis.bounding_box.size,
        });

        let prompt = format!(r#"
Classify this point cloud scene type:
Indoor_Room, Indoor_Corridor, Outdoor_Urban, Outdoor_Rural, Industrial,
Warehouse, Construction, Underground, Aerial_Oblique

Scene summary: {}
Return ONLY the single scene type label."#,
            serde_json::to_string(&summary).unwrap_or_default());

        // 2026-12-01 (no silent default): a failed call used to become "Unknown" — an invented label written into the graph as if judged. Now
        // absent (None): the caller says the classification failed and adds no keyword.
        self.llm_zero_shot(&prompt, 15).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships(&self, nodes: &[DepthGraphNode]) -> Vec<(u64, u64, DepthEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[DepthGraphNode]) -> (Vec<(u64, u64, DepthEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("depth:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[DepthGraphNode]) -> (Vec<(u64, u64, DepthEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let shown: Vec<&DepthGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "label": n.class_label,
            "centroid_z": n.centroid.map(|c| c[2]),
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these depth/point cloud graph nodes.

Nodes: {}

Types: Occludes, SupportedBy, AbovePlane, AdjacentCluster, SegmentedFrom,
FillsVolume, Affects, CausedBy, Enables, DerivedFrom, PartOf, SimilarTo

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
                let legacy: Vec<(u64, u64, DepthEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_depth_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    // ICP (Iterative Closest Point) — point-to-point, simplified implementation
    /// SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): REAL point-to-point ICP (the previous body returned the identity with a "5 mm placeholder" RMSE).
    /// Each iteration: nearest target point for EVERY source point (exhaustive search — exact, no KD-tree approximation), then the optimal rigid transform by Horn's
    /// closed-form quaternion method (largest eigenvector of the 4×4 symmetric matrix, Jacobi eigen-decomposition), applied and accumulated. Stops when the RMSE
    /// changes by less than `tolerance_m` (converged = true) or after `max_iterations` (converged = false, said so). Returns (transform source→target, final RMSE m,
    /// iterations, converged). Err when either set has fewer than 3 points.
    fn icp_point_to_point(
        source: &[[f32; 3]],
        target: &[[f32; 3]],
        max_iterations: u32,
        tolerance_m: f32,
    ) -> Result<(Transform4x4, f64, u32, bool), String> {
        if source.len() < 3 || target.len() < 3 { return Err(format!("ICP needs >= 3 points per set (source {}, target {})", source.len(), target.len())); }
        let tgt: Vec<[f64; 3]> = target.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
        let mut cur: Vec<[f64; 3]> = source.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
        let (mut r_tot, mut t_tot) = ([[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.0f64; 3]);
        // EXACT nearest neighbour through a k-d tree over the target (the volume-sized cell grid before it barely ended on flat scans)
        let tree = pointcloud::KdTree::new(&tgt);
        let nearest = |p: &[f64; 3]| -> ([f64; 3], f64) { tree.nearest(p) };
        let mut prev = f64::INFINITY; let (mut iters, mut converged) = (0u32, false);
        for it in 0..max_iterations.max(1) {
            iters = it + 1;
            let pairs: Vec<([f64; 3], [f64; 3], f64)> = cur.iter().map(|p| { let (q, d) = nearest(p); (*p, q, d) }).collect();
            let rmse = (pairs.iter().map(|x| x.2).sum::<f64>() / pairs.len() as f64).sqrt();
            if (prev - rmse).abs() < tolerance_m as f64 { converged = true; break; }
            prev = rmse;
            let n = pairs.len() as f64; let mut cs = [0.0; 3]; let mut ct = [0.0; 3];
            for (a, b, _) in &pairs { for k in 0..3 { cs[k] += a[k] / n; ct[k] += b[k] / n; } }
            let mut sm = [[0.0f64; 3]; 3];
            for (a, b, _) in &pairs { for i in 0..3 { for j in 0..3 { sm[i][j] += (a[i] - cs[i]) * (b[j] - ct[j]); } } }
            let (sxx, sxy, sxz, syx, syy, syz, szx, szy, szz) = (sm[0][0], sm[0][1], sm[0][2], sm[1][0], sm[1][1], sm[1][2], sm[2][0], sm[2][1], sm[2][2]);
            let mut nm = [[sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
                          [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
                          [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
                          [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz]];
            // Jacobi eigen-decomposition of the symmetric 4×4 matrix
            let mut v = [[0.0f64; 4]; 4]; for i in 0..4 { v[i][i] = 1.0; }
            for _ in 0..100 {
                let (mut pi, mut pj, mut off) = (0, 1, 0.0f64);
                for i in 0..4 { for j in (i + 1)..4 { if nm[i][j].abs() > off { off = nm[i][j].abs(); pi = i; pj = j; } } }
                if off < 1e-15 { break; }
                let th = 0.5 * (2.0 * nm[pi][pj]).atan2(nm[pj][pj] - nm[pi][pi]); let (c, s_) = (th.cos(), th.sin());
                for k in 0..4 { let (a, b) = (nm[k][pi], nm[k][pj]); nm[k][pi] = c * a - s_ * b; nm[k][pj] = s_ * a + c * b; }
                for k in 0..4 { let (a, b) = (nm[pi][k], nm[pj][k]); nm[pi][k] = c * a - s_ * b; nm[pj][k] = s_ * a + c * b; }
                for k in 0..4 { let (a, b) = (v[k][pi], v[k][pj]); v[k][pi] = c * a - s_ * b; v[k][pj] = s_ * a + c * b; }
            }
            let top = (0..4).max_by(|&a, &b| nm[a][a].partial_cmp(&nm[b][b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
            let (q0, qx, qy, qz) = (v[0][top], v[1][top], v[2][top], v[3][top]);
            let r = [[q0 * q0 + qx * qx - qy * qy - qz * qz, 2.0 * (qx * qy - q0 * qz), 2.0 * (qx * qz + q0 * qy)],
                     [2.0 * (qy * qx + q0 * qz), q0 * q0 - qx * qx + qy * qy - qz * qz, 2.0 * (qy * qz - q0 * qx)],
                     [2.0 * (qz * qx - q0 * qy), 2.0 * (qz * qy + q0 * qx), q0 * q0 - qx * qx - qy * qy + qz * qz]];
            let t = [ct[0] - (r[0][0] * cs[0] + r[0][1] * cs[1] + r[0][2] * cs[2]), ct[1] - (r[1][0] * cs[0] + r[1][1] * cs[1] + r[1][2] * cs[2]), ct[2] - (r[2][0] * cs[0] + r[2][1] * cs[1] + r[2][2] * cs[2])];
            for p in cur.iter_mut() { let q = *p; for i in 0..3 { p[i] = r[i][0] * q[0] + r[i][1] * q[1] + r[i][2] * q[2] + t[i]; } }
            let mut nr = [[0.0f64; 3]; 3]; for i in 0..3 { for j in 0..3 { nr[i][j] = (0..3).map(|k| r[i][k] * r_tot[k][j]).sum(); } }
            let nt = [r[0][0] * t_tot[0] + r[0][1] * t_tot[1] + r[0][2] * t_tot[2] + t[0], r[1][0] * t_tot[0] + r[1][1] * t_tot[1] + r[1][2] * t_tot[2] + t[1], r[2][0] * t_tot[0] + r[2][1] * t_tot[1] + r[2][2] * t_tot[2] + t[2]];
            r_tot = nr; t_tot = nt;
        }
        let rmse = (cur.iter().map(|p| nearest(p).1).sum::<f64>() / cur.len() as f64).sqrt();
        let m = [[r_tot[0][0], r_tot[0][1], r_tot[0][2], t_tot[0]], [r_tot[1][0], r_tot[1][1], r_tot[1][2], t_tot[1]], [r_tot[2][0], r_tot[2][1], r_tot[2][2], t_tot[2]], [0.0, 0.0, 0.0, 1.0]];
        Ok((Transform4x4 { matrix: m }, rmse, iters, converged))
    }

    // RANSAC plane fitting — returns (normal, d, inlier_indices)
    /// 2026-12-11 (register: ExtractPlanes no longer fits planes to centroid proxies): SUPERSEDED by `extract_planes_ransac_ls`
    /// (bottom of this file) — this fit had no least-squares refinement, no residual/share/extents reporting, and its triple
    /// sweep was a fixed stride, not a stated generator. KEPT (algorithms are superseded, never removed).
    #[allow(dead_code)]
    fn ransac_plane(
        points: &[[f32; 3]],
        max_iterations: u32,
        distance_threshold_m: f32,
    ) -> Option<([f64; 3], f64, Vec<usize>)> {
        if points.len() < 3 { return None; }
        let mut best_inliers: Vec<usize> = Vec::new();
        let mut best_normal = [0.0f64; 3];
        let mut best_d = 0.0f64;

        for iter in 0..max_iterations.min(100) {
            let i0 = (iter * 7 + 0) as usize % points.len();
            let i1 = (iter * 7 + 3) as usize % points.len();
            let i2 = (iter * 7 + 5) as usize % points.len();
            if i0 == i1 || i1 == i2 || i0 == i2 { continue; }

            let p0 = points[i0]; let p1 = points[i1]; let p2 = points[i2];
            let v1 = [p1[0]-p0[0], p1[1]-p0[1], p1[2]-p0[2]];
            let v2 = [p2[0]-p0[0], p2[1]-p0[1], p2[2]-p0[2]];
            let n = [
                (v1[1]*v2[2] - v1[2]*v2[1]) as f64,
                (v1[2]*v2[0] - v1[0]*v2[2]) as f64,
                (v1[0]*v2[1] - v1[1]*v2[0]) as f64,
            ];
            let len = (n[0]*n[0]+n[1]*n[1]+n[2]*n[2]).sqrt();
            if len < 1e-9 { continue; }
            let n = [n[0]/len, n[1]/len, n[2]/len];
            let d = -(n[0]*p0[0] as f64 + n[1]*p0[1] as f64 + n[2]*p0[2] as f64);

            let inliers: Vec<usize> = points.iter().enumerate()
                .filter(|(_, p)| (n[0]*p[0] as f64 + n[1]*p[1] as f64 + n[2]*p[2] as f64 + d).abs() < distance_threshold_m as f64)
                .map(|(i, _)| i)
                .collect();

            if inliers.len() > best_inliers.len() {
                best_inliers = inliers;
                best_normal = n;
                best_d = d;
            }
        }

        if best_inliers.is_empty() { None } else { Some((best_normal, best_d, best_inliers)) }
    }

    // Euclidean clustering
    fn euclidean_cluster(
        points: &[[f32; 3]],
        distance_threshold_m: f32,
        min_size: u32,
        max_size: Option<u32>,
    ) -> Vec<Vec<usize>> {
        // In production: KD-tree + BFS. Here: simple distance-based grouping
        let mut visited = vec![false; points.len()];
        let mut clusters: Vec<Vec<usize>> = Vec::new();

        for start in 0..points.len() {
            if visited[start] { continue; }
            let mut cluster = Vec::new();
            let mut queue = vec![start];
            visited[start] = true;

            while let Some(idx) = queue.pop() {
                cluster.push(idx);
                for neighbor in 0..points.len() {
                    if visited[neighbor] { continue; }
                    let p = points[idx]; let q = points[neighbor];
                    let d = ((p[0]-q[0]).powi(2)+(p[1]-q[1]).powi(2)+(p[2]-q[2]).powi(2)).sqrt();
                    if d <= distance_threshold_m {
                        visited[neighbor] = true;
                        queue.push(neighbor);
                    }
                }
            }

            let max_ok = max_size.map(|m| cluster.len() <= m as usize).unwrap_or(true);
            if cluster.len() >= min_size as usize && max_ok {
                clusters.push(cluster);
            }
        }
        clusters
    }
}

fn map_depth_edge_str(s: &str) -> DepthEdgeType {
    match s {
        "Occludes"              => DepthEdgeType::Occludes,
        "DistanceTo"            => DepthEdgeType::DistanceTo,
        "SurfaceGeometryOf"     => DepthEdgeType::SurfaceGeometryOf,
        "FillsVolume"           => DepthEdgeType::FillsVolume,
        "SupportedBy"           => DepthEdgeType::SupportedBy,
        "AbovePlane"            => DepthEdgeType::AbovePlane,
        "BelowPlane"            => DepthEdgeType::BelowPlane,
        "AdjacentCluster"       => DepthEdgeType::AdjacentCluster,
        "RegisteredTo"          => DepthEdgeType::RegisteredTo,
        "SegmentedFrom"         => DepthEdgeType::SegmentedFrom,
        "ReconstructedFrom"     => DepthEdgeType::ReconstructedFrom,
        "DetectedChange"        => DepthEdgeType::DetectedChange,
        "ContributesTo3DScene"  => DepthEdgeType::ContributesTo3DScene,
        "FusedWithThermal"      => DepthEdgeType::FusedWithThermal,
        "PlottedOnGeoMap"       => DepthEdgeType::PlottedOnGeoMap,
        "NavigableSpaceForRobot"=> DepthEdgeType::NavigableSpaceForRobot,
        "FusedWithRadar"        => DepthEdgeType::FusedWithRadar,
        "FusedWithSonar"        => DepthEdgeType::FusedWithSonar,
        "Affects"               => DepthEdgeType::Affects,
        "CausedBy"              => DepthEdgeType::CausedBy,
        "Enables"               => DepthEdgeType::Enables,
        "TemporalPrecedes"      => DepthEdgeType::TemporalPrecedes,
        "DerivedFrom"           => DepthEdgeType::DerivedFrom,
        "PartOf"                => DepthEdgeType::PartOf,
        "SimilarTo"             => DepthEdgeType::SimilarTo,
        _                       => DepthEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ZSEI CONTAINER PERSISTENCE (added 2026-10-12 — depth previously never
// created a real Container at all: save_graph/load_graph only wrote a raw
// local JSON sidecar, invisible to global.mmap, structural traversal, and
// every search path. This wires depth through CreateContainer/UpdateContainer
// following the proven thermal/haptic revival pattern.
//
// NOTE: depth's Cargo.toml has no `reqwest` dependency (unlike thermal/math),
// so zsei_query here uses a hand-rolled HTTP/1.1 request over std::net —
// consistent with the raw-TcpStream pattern already used by
// shared/ozone_serve.rs's register_with_host, run on a blocking task since
// std::net is sync and this function is async.
// ─────────────────────────────────────────────────────────────────────────────

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let bare = host.trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/').to_string();
    let body = serde_json::json!({"query": query, "session_token": ""}).to_string();
    // trace + origin correlation headers (so this pipeline's store calls join the walk's hit log); header values are single-line by construction
    let trace = std::env::var("OZONE_TRACE_ID").unwrap_or_default().replace(['\r', '\n'], "");
    let origin = std::env::var("OZONE_ORIGIN").unwrap_or_default().replace(['\r', '\n'], "");
    // the host's internal token (strict hosts require a credential on /zsei/query); single-line by construction (hex)
    let internal = std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default().replace(['\r', '\n'], "");
    let request = format!(
        "POST /zsei/query HTTP/1.1\r\nHost: {bare}\r\nContent-Type: application/json\r\nx-ozone-trace: {trace}\r\nx-ozone-origin: {origin}\r\nx-oz-internal: {internal}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        let mut stream = TcpStream::connect(&bare).map_err(|e| format!("ZSEI unreachable: {e}"))?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(30))).ok();
        stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
        stream.flush().map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) => return Err(format!("read failed: {e}")),
            }
        }
        let text = String::from_utf8_lossy(&buf);
        let body_start = text.find("\r\n\r\n").map(|i| i + 4)
            .ok_or_else(|| "malformed HTTP response: no header/body separator".to_string())?;
        let json_body = &text[body_start..];
        let v: serde_json::Value = serde_json::from_str(json_body)
            .map_err(|e| format!("response parse failed: {e}; body={json_body}"))?;
        if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
            Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
        } else {
            Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string())
        }
    }).await.map_err(|e| format!("blocking task join error: {e}"))?
}

/// Persist the built graph as a real ModalityGraph container (parent =
/// project) + node/edge payload file — the proven revival pattern (ported
/// from thermal/haptic's persist_<modality>_graph).
async fn persist_depth_graph(graph: &mut DepthGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("depth".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Depth graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Depth", "created_at": now,
                "updated_at": now, "provenance": "depth-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["depth"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/depth_{}.json", new_id);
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
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: DepthAnalysisResult, project_id: u64, run_judge: bool) -> DepthModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("depth", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<DepthModalityOutput, String> {
    let pending = graph_enrich::read_pending("depth", graph_id)?;
    if !judge {
        return Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let DepthModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<DepthModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a DepthModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("depth", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: DepthAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> DepthModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        if let Some(r) = analysis.scene_understanding.as_mut() { let _ = judge::fill_unknown_field("depth:scene_type_fill", std::slice::from_mut(r), "scene_type", &["Indoor_Room", "Indoor_Corridor", "Outdoor_Urban", "Outdoor_Rural", "Industrial", "Warehouse", "Construction", "Underground", "Aerial_Oblique"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await; }
        let _ = judge::fill_unknown_field("depth:plane_type_fill", &mut analysis.extracted_planes, "plane_type", &["Floor", "Ceiling", "Wall", "Ramp", "Roof", "Road", "WaterSurface"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("registrations", "RegistrationResultNode")]);
    let supplied = supplied_records::records(&analysis, &["has_rgb", "has_intensity", "has_normals", "has_classification", "mean_point_spacing_m", "height_min_m", "height_max_m", "classification_labels", "scene_understanding", "sensor_type", "point_density_per_m2", "registrations", "free_space_volume_m3", "scan_count", "frame_count", "registration_error_m", "height_mean_m", "intensity_min", "intensity_max", "processing_notes"]);
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<DepthGraphNode> = Vec::new();
    let mut edges: Vec<DepthGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    // 2026-12-18 (master prompt 0.13 B): the scene type is a model label, so the structural pass asks for none. The judged pass (`EnrichGraph`) rebuilds the graph with it.
    let scene_type_opt = if run_judge { executor.infer_scene_type_llm(&analysis).await } else { None };
    let scene_type = scene_type_opt.clone().unwrap_or_else(|| if run_judge { "unclassified (the model call failed; no label)".to_string() } else { graph_enrich::PENDING_LABEL.to_string() });
    nodes.push(DepthGraphNode {
        node_id: root_id, node_type: DepthNodeType::DepthScene,
        content: format!("Depth scene [{}]: {}pts {}clusters {}planes {}meshes {}objs coord={:?}",
            scene_type, analysis.point_count, analysis.point_clusters.len(),
            analysis.extracted_planes.len(), analysis.reconstructed_meshes.len(),
            analysis.classified_objects.len(), analysis.coordinate_system),
        point_count: Some(analysis.point_count),
        bounding_box: Some(analysis.bounding_box.clone()),
        materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut k: Vec<String> = vec!["depth".into(), "point-cloud".into()]; if let Some(x) = &scene_type_opt { k.push(x.to_lowercase()); } k },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── SCAN POSITIONS ──
    let mut scan_pos_nids: Vec<(u64, u64)> = Vec::new();
    for sp in &analysis.scan_positions {
        let sid = node_id;
        nodes.push(DepthGraphNode {
            node_id: sid, node_type: DepthNodeType::ScanPositionNode,
            content: format!("ScanPos: loc=({:.2},{:.2},{:.2}) pts={} range={:.0}m",
                sp.location[0], sp.location[1], sp.location[2], sp.point_count_from_here, sp.scan_range_m),
            centroid: Some(sp.location),
            timestamp_sec: Some(sp.timestamp_sec),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/ScanPos/{}", project_id, graph_id, sp.position_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["scan-position".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        scan_pos_nids.push((sp.position_id, sid));
        node_id += 1;
    }

    // ── DEPTH MAPS ──
    for dm in &analysis.depth_maps {
        let did = node_id;
        nodes.push(DepthGraphNode {
            node_id: did, node_type: DepthNodeType::DepthMapNode,
            content: format!("DepthMap {}×{}: depth={:.2}–{:.2}m valid={:.0}%",
                dm.width, dm.height, dm.min_depth_m, dm.max_depth_m, dm.valid_pixel_fraction * 100.0),
            depth_m: Some(dm.mean_depth_m), timestamp_sec: Some(dm.timestamp_sec),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/DepthMap/{}", project_id, graph_id, dm.map_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["depth-map".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: did, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── EXTRACTED PLANES ──
    // 2026-12-18 (master prompt 0.13 B): plane types are model labels; the structural pass asks for none (each plane then keeps the type the source states, or "not stated")
    let plane_type_classifications = if run_judge { executor.infer_plane_types_llm(&analysis.extracted_planes).await } else { Vec::new() };
    let plane_type_map: HashMap<u64, String> = plane_type_classifications.into_iter().collect();

    let plane_node_ids: Vec<(u64, u64)> = analysis.extracted_planes.iter().map(|p| {
        // the voted label, else the type the source states; a plane with neither is ABSENT and the text says so (it was written as "Unknown")
        let plane_type_opt: Option<String> = plane_type_map.get(&p.plane_id).cloned().filter(|t| !not_stated::is_unknown_label(t)).or_else(|| if not_stated::is_stated(&p.plane_type) { Some(format!("{:?}", p.plane_type)) } else { None });
        // 2026-12-19 (master prompt 0.13 B): in the structural pass a plane with no stated type waits for the judged pass; only a judged build that got no label says "not stated"
        let plane_type_str = plane_type_opt.clone().unwrap_or_else(|| if run_judge { "not stated".to_string() } else { graph_enrich::PENDING_LABEL.to_string() });
        let pid = node_id;
        nodes.push(DepthGraphNode {
            node_id: pid, node_type: DepthNodeType::ExtractedPlaneNode,
            content: format!("Plane [{}]: inliers={} area={:?}m² tilt={:.1}° normal=({:.2},{:.2},{:.2})",
                plane_type_str, p.inlier_count, p.area_m2, p.tilt_angle_deg, p.normal[0], p.normal[1], p.normal[2]),
            centroid: Some(p.centroid), normal: Some(p.normal), area_m2: p.area_m2,
            tilt_deg: Some(p.tilt_angle_deg), plane_type: plane_type_opt.clone(),
            bounding_box: Some(p.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Plane/{}", project_id, graph_id, p.plane_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["plane".to_string()]; if let Some(t) = &plane_type_opt { k.push(t.to_lowercase()); } k },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (p.plane_id, pid)
    }).collect();

    // PLANE-PLANE ANGLES (2026-12-16): one edge per pair of fitted planes, the angle as measured
    for (i, a) in analysis.extracted_planes.iter().enumerate() {
        for b in analysis.extracted_planes.iter().skip(i + 1) {
            let Some(angle) = plane_angles::degrees(a.normal, b.normal) else { continue };
            let nid = |id: u64| plane_node_ids.iter().find(|(p, _)| *p == id).map(|(_, n)| *n);
            let (Some(from), Some(to)) = (nid(a.plane_id), nid(b.plane_id)) else { continue };
            let properties = HashMap::from([("angle_deg".to_string(), serde_json::json!(angle))]);
            edges.push(DepthGraphEdge { edge_id, from_node: from, to_node: to, edge_type: DepthEdgeType::AngleTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── POINT CLUSTERS ──
    // 2026-12-18 (master prompt 0.13 B): cluster classes are model labels; the structural pass asks for none (each cluster then keeps the label the analysis states)
    let cluster_classifications = if run_judge { executor.classify_clusters_llm(&analysis.point_clusters).await } else { Vec::new() };
    let cluster_class_map: HashMap<u64, (String, String)> = cluster_classifications.into_iter()
        .map(|(id, label, reason)| (id, (label, reason))).collect();

    let cluster_node_ids: Vec<(u64, u64)> = analysis.point_clusters.iter().map(|c| {
        // the voted class, else the label the analysis states; a cluster with neither is ABSENT and the text says so (it was written as "Unknown")
        let (class_label_opt, class_note): (Option<String>, String) = match cluster_class_map.get(&c.cluster_id).cloned() {
            Some((l, n)) if !not_stated::is_unknown_label(&l) => (Some(l), n),
            _ => (c.label.clone().filter(|l| !not_stated::is_unknown_label(l)), String::new()),
        };
        // 2026-12-19 (master prompt 0.13 B): in the structural pass a cluster with no stated label waits for the judged pass; only a judged build that got no label says "not stated"
        let class_label = class_label_opt.clone().unwrap_or_else(|| if run_judge { "not stated".to_string() } else { graph_enrich::PENDING_LABEL.to_string() });
        let cid = node_id;
        nodes.push(DepthGraphNode {
            node_id: cid, node_type: DepthNodeType::PointClusterNode,
            content: format!("Cluster [{}]: pts={} size=({:.2},{:.2},{:.2})m centroid=({:.1},{:.1},{:.1})",
                class_label, c.point_count,
                c.bounding_box.size[0], c.bounding_box.size[1], c.bounding_box.size[2],
                c.centroid[0], c.centroid[1], c.centroid[2]),
            point_count: Some(c.point_count as u64), centroid: Some(c.centroid),
            bounding_box: Some(c.bounding_box.clone()), class_label: class_label_opt.clone(),
            area_m2: c.surface_area_m2, volume_m3: c.volume_m3.map(|v| v as f64),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Cluster/{}", project_id, graph_id, c.cluster_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["cluster".to_string()]; if let Some(l) = &class_label_opt { k.push(l.to_lowercase()); } k },
            hotness_score: 0.0,
            embedding_hint: Some(format!("3D object: {} at ({:.1},{:.1},{:.1})", class_label, c.centroid[0], c.centroid[1], c.centroid[2])),
            properties: {
                // everything PointCluster states that the typed fields above do not hold; absent stays absent
                let mut pr = std::collections::HashMap::new();
                if let Some(v) = c.mean_intensity { pr.insert("mean_intensity".to_string(), serde_json::json!(v)); }
                if let Some(v) = c.dominant_color { pr.insert("dominant_color_rgb".to_string(), serde_json::json!(v)); }
                if let Some(v) = &c.label { pr.insert("analysis_label".to_string(), serde_json::json!(v)); }
                if !c.label_confidence_note.is_empty() { pr.insert("label_note".to_string(), serde_json::json!(c.label_confidence_note)); }
                let flags: Vec<&str> = [(c.is_ground, "ground"), (c.is_vegetation, "vegetation"), (c.is_building, "building"), (c.is_vehicle, "vehicle"), (c.is_person, "person")].iter().filter(|x| x.0).map(|x| x.1).collect();
                if !flags.is_empty() { pr.insert("stated_class_flags".to_string(), serde_json::json!(flags)); }
                pr
            },
            ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: DepthEdgeType::SegmentedFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cluster → plane: SupportedBy (cluster above floor/road planes)
        for (_, plane_nid) in &plane_node_ids {
            let plane = analysis.extracted_planes.iter().find(|p| {
                // plane_node_id → find original plane via node content check (simplified)
                true
            });
            // Find lowest centroid z, associate with floor if cluster z > plane z
            if let Some(plane_node) = nodes.iter().find(|n| n.node_id == *plane_nid) {
                if let (Some(c_z), Some(p_type)) = (c.centroid.get(2), &plane_node.plane_type) {
                    if p_type == "Floor" || p_type == "Road" {
                        if let Some(p_centroid) = plane_node.centroid {
                            if *c_z > p_centroid[2] + 0.05 {
                                edges.push(DepthGraphEdge { edge_id, from_node: cid, to_node: *plane_nid, edge_type: DepthEdgeType::SupportedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                                edge_id += 1;
                            }
                        }
                    }
                }
            }
        }

        // Cross-modal: cluster → 3D scene (109)
        edges.push(DepthGraphEdge {
            edge_id, from_node: cid, to_node: cid,
            edge_type: DepthEdgeType::ContributesTo3DScene, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p },
            ..Default::default()
        });
        edge_id += 1; node_id += 1;
        (c.cluster_id, cid)
    }).collect();

    // ── CLASSIFIED OBJECTS ──
    for obj in &analysis.classified_objects {
        let oid = node_id;
        nodes.push(DepthGraphNode {
            node_id: oid, node_type: DepthNodeType::ClassifiedObjectNode,
            content: format!("Object [{}]: dim=({:.2}×{:.2}×{:.2})m pts={} heading={:?}°",
                obj.class_label, obj.dimensions_m[0], obj.dimensions_m[1], obj.dimensions_m[2],
                obj.point_count, obj.heading_deg),
            centroid: Some(obj.centroid), bounding_box: Some(obj.bounding_box.clone()),
            class_label: Some(obj.class_label.clone()),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Object/{}", project_id, graph_id, obj.object_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["object".into(), obj.class_label.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: oid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Classified object → source cluster
        if let Some((_, cluster_nid)) = cluster_node_ids.iter().find(|(id, _)| *id == obj.cluster_id) {
            edges.push(DepthGraphEdge { edge_id, from_node: oid, to_node: *cluster_nid, edge_type: DepthEdgeType::SegmentedFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── RECONSTRUCTED MESHES ──
    for mesh in &analysis.reconstructed_meshes {
        let mid = node_id;
        nodes.push(DepthGraphNode {
            node_id: mid, node_type: DepthNodeType::ReconstructedMeshNode,
            content: format!("Mesh: verts={} faces={} area={:.1}m² watertight={} method={}",
                mesh.vertex_count, mesh.face_count, mesh.surface_area_m2, mesh.is_watertight, mesh.reconstruction_method),
            bounding_box: Some(mesh.bounding_box.clone()),
            area_m2: Some(mesh.surface_area_m2 as f32),
            volume_m3: mesh.volume_m3,
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Mesh/{}", project_id, graph_id, mesh.mesh_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["mesh".into(), "reconstruction".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: mid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Mesh → 3D (109) cross-modal
        edges.push(DepthGraphEdge { edge_id, from_node: mid, to_node: mid, edge_type: DepthEdgeType::ContributesTo3DScene, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── OCCLUSION REGIONS ──
    for occ in &analysis.occlusion_regions {
        let oid = node_id;
        nodes.push(DepthGraphNode {
            node_id: oid, node_type: DepthNodeType::OcclusionRegionNode,
            content: format!("Occlusion: sensor=({:.1},{:.1},{:.1}) frac={:.0}%",
                occ.sensor_position[0], occ.sensor_position[1], occ.sensor_position[2],
                occ.occlusion_fraction * 100.0),
            bounding_box: Some(occ.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Occlusion/{}", project_id, graph_id, occ.region_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["occlusion".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: oid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        if let Some(occluder_id) = occ.occluder_cluster_id {
            if let Some((_, occ_cid)) = cluster_node_ids.iter().find(|(id, _)| *id == occluder_id) {
                edges.push(DepthGraphEdge { edge_id, from_node: *occ_cid, to_node: oid, edge_type: DepthEdgeType::Occludes, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── CHANGE REGIONS ──
    for chg in &analysis.change_detections {
        let cid = node_id;
        nodes.push(DepthGraphNode {
            node_id: cid, node_type: DepthNodeType::ChangeDetectionNode,
            content: format!("Change [{}]: pts={:?} magnitude={:.3}m",
                not_stated::shown(&chg.change_type), chg.point_count, chg.magnitude_m),
            centroid: Some(chg.centroid), bounding_box: Some(chg.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/Change/{}", project_id, graph_id, chg.change_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["change".to_string()]; if not_stated::is_stated(&chg.change_type) { k.push(format!("{:?}", chg.change_type).to_lowercase()); } k },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: DepthEdgeType::DetectedChange, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── CROSS-MODAL: geo map (117) ──
    // If analysis has georeferenced data, add link
    if !matches!(analysis.coordinate_system, CoordinateSystem::SensorLocal) {
        let geo_ref_nid = node_id;
        nodes.push(DepthGraphNode {
            node_id: geo_ref_nid, node_type: DepthNodeType::CrossModalFusionNode,
            content: format!("GeoRef: coord={:?}", analysis.coordinate_system),
            materialized_path: Some(format!("/Modalities/Depth/Project_{}/Graph_{}/GeoRef", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["georeferenced".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(DepthGraphEdge { edge_id, from_node: root_id, to_node: geo_ref_nid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        edges.push(DepthGraphEdge { edge_id, from_node: geo_ref_nid, to_node: geo_ref_nid, edge_type: DepthEdgeType::PlottedOnGeoMap, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `AdjacentCluster` between point-cluster nodes whose 3D axis-aligned bounding boxes touch or overlap (gap <= 0 on every axis). Boxes are the measured `bounding_box.min/max`; this is a box test, not a surface-contact test (stated, not hidden).
    {
        let boxes: Vec<(u64, [f64; 3], [f64; 3])> = nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::PointClusterNode)).filter_map(|n| n.bounding_box.as_ref().map(|b| (n.node_id, b.min, b.max))).collect();
        for i in 0..boxes.len() { for j in (i + 1)..boxes.len() {
            let (a, b) = (&boxes[i], &boxes[j]);
            if (0..3).all(|k| a.1[k] <= b.2[k] && b.1[k] <= a.2[k]) {
                edges.push(DepthGraphEdge { edge_id, from_node: a.0, to_node: b.0, edge_type: DepthEdgeType::AdjacentCluster, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            }
        } }
    }

    // STATED LINKS (2026-12-03)
    {
        let by = |nodes: &Vec<DepthGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<DepthGraphNode>, edges: &mut Vec<DepthGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: DepthNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Depth/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(DepthGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(DepthGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<DepthGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: DepthEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(DepthGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let prop = |k: &str, v: serde_json::Value| -> HashMap<String, serde_json::Value> { [(k.to_string(), v)].into_iter().collect() };
        let l = &analysis.stated_links;
        for so in &l.surface_of {
            let (Some(o), Some(p)) = (by(&nodes, format!("/Object/{}", so.object_id)), analysis.surface_patches.iter().find(|p| p.patch_id == so.patch_id)) else { continue };
            let pn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, DepthNodeType::SurfacePatchNode, format!("Patch/{}", p.patch_id), format!("Surface patch {} area {:.2} m2 points {}", p.patch_id, p.area_m2, p.point_count));
            link(&mut edges, &mut edge_id, pn, o, DepthEdgeType::SurfaceGeometryOf, HashMap::new());
        }
        for v in &l.cluster_volumes {
            let Some(c) = by(&nodes, format!("/Cluster/{}", v.cluster_id)) else { continue };
            let volume = v.occupied_voxels as f64 * (v.voxel_size_m as f64).powi(3);
            let vn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, DepthNodeType::OccupancyGridNode, format!("Volume/{}", v.cluster_id), format!("Occupied volume {:.4} m3 ({} voxels of {} m)", volume, v.occupied_voxels, v.voxel_size_m));
            link(&mut edges, &mut edge_id, c, vn, DepthEdgeType::FillsVolume, prop("occupied_voxels", serde_json::json!(v.occupied_voxels)));
        }
        for ms in &l.mesh_sources {
            let (Some(m), Some(c)) = (by(&nodes, format!("/Mesh/{}", ms.mesh_id)), by(&nodes, format!("/Cluster/{}", ms.cluster_id))) else { continue };
            link(&mut edges, &mut edge_id, m, c, DepthEdgeType::ReconstructedFrom, HashMap::new());
        }
        for r in &l.registrations {
            let (Some(a), Some(b)) = (by(&nodes, format!("/ScanPos/{}", r.source_scan_id)), by(&nodes, format!("/ScanPos/{}", r.target_scan_id))) else { continue };
            let mut properties = prop("method", serde_json::json!(r.method));
            properties.insert("rmse_m".to_string(), serde_json::json!(r.rmse_m));
            link(&mut edges, &mut edge_id, a, b, DepthEdgeType::RegisteredTo, properties);
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<DepthGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<DepthGraphNode>, edges: &mut Vec<DepthGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: DepthNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Depth/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(DepthGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(DepthGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<DepthGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: DepthEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(DepthGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        // AbovePlane / BelowPlane need the up direction the source declares; the side is the signed distance of a cluster centroid along the plane normal turned upward
        if let Some(up) = analysis.stated_links.up_axis {
            for pl in &analysis.extracted_planes {
                let along = pl.normal[0] * up[0] + pl.normal[1] * up[1] + pl.normal[2] * up[2];
                if along.abs() < 1e-9 { continue; } // a plane parallel to up has no above / below
                let sign = along.signum();
                let Some(pn) = by(&nodes, format!("/Plane/{}", pl.plane_id)) else { continue };
                for cl in &analysis.point_clusters {
                    let side = sign * (pl.normal[0] * cl.centroid[0] + pl.normal[1] * cl.centroid[1] + pl.normal[2] * cl.centroid[2] + pl.d);
                    if side == 0.0 { continue; }
                    let Some(cn) = by(&nodes, format!("/Cluster/{}", cl.cluster_id)) else { continue };
                    let t = if side > 0.0 { DepthEdgeType::AbovePlane } else { DepthEdgeType::BelowPlane };
                    link(&mut edges, &mut edge_id, cn, pn, t, serde_json::json!({ "signed_distance": side, "up_axis": up }));
                }
            }
        }
        for nm in &analysis.stated_links.cluster_normals {
            let Some(cn) = by(&nodes, format!("/Cluster/{}", nm.cluster_id)) else { continue };
            let f = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, DepthNodeType::NormalFieldNode, format!("Normals/{}", nm.cluster_id), format!("Mean normal {:?} over {} points", nm.mean_normal, nm.points_with_normals));
            link(&mut edges, &mut edge_id, f, cn, DepthEdgeType::NormalField, serde_json::json!("per-point normals of the cluster"));
        }
        // SOURCE CLOUD (2026-12-16): the cloud the scene was made from, as ONE node: its point count, box and the attributes the source states it has. Every cluster is PartOf it (the SegmentedFrom edges from the root stay).
        if analysis.point_count > 0 || !analysis.point_clusters.is_empty() {
            let cloud = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, DepthNodeType::PointCloudNode, "Cloud".to_string(), format!("Source point cloud: {} points, coordinate system {:?}", analysis.point_count, analysis.coordinate_system));
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == cloud) {
                n.point_count = Some(analysis.point_count);
                n.bounding_box = Some(analysis.bounding_box.clone());
                n.properties.insert("has_rgb".to_string(), serde_json::json!(analysis.has_rgb));
                n.properties.insert("has_intensity".to_string(), serde_json::json!(analysis.has_intensity));
                n.properties.insert("has_normals".to_string(), serde_json::json!(analysis.has_normals));
                n.properties.insert("has_classification".to_string(), serde_json::json!(analysis.has_classification));
                if let Some(v) = analysis.point_density_per_m2 { n.properties.insert("point_density_per_m2".to_string(), serde_json::json!(v)); }
                if let Some(v) = analysis.mean_point_spacing_m { n.properties.insert("mean_point_spacing_m".to_string(), serde_json::json!(v)); }
            }
            for c in &analysis.point_clusters {
                if let Some(cn) = by(&nodes, format!("/Cluster/{}", c.cluster_id)) { link(&mut edges, &mut edge_id, cn, cloud, DepthEdgeType::PartOf, serde_json::json!("the cluster was segmented from this cloud")); }
            }
            // NORMAL VECTOR FIELD: ONE node, only where the source states normals exist. Built from the stated per-cluster mean normals; per-point normals are NOT in the analysis and none is invented.
            if analysis.has_normals {
                let total: u64 = analysis.stated_links.cluster_normals.iter().map(|m| m.points_with_normals).sum();
                let field = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, DepthNodeType::NormalVectorField, "NormalVectorField".to_string(), format!("Normal field of the cloud: stated for {} cluster(s) covering {} points", analysis.stated_links.cluster_normals.len(), total));
                if let Some(n) = nodes.iter_mut().find(|n| n.node_id == field) {
                    n.properties.insert("clusters_with_normals".to_string(), serde_json::json!(analysis.stated_links.cluster_normals.len()));
                    n.properties.insert("points_with_normals".to_string(), serde_json::json!(total));
                    n.properties.insert("mean_normals".to_string(), serde_json::json!(analysis.stated_links.cluster_normals.iter().map(|m| serde_json::json!({ "cluster_id": m.cluster_id, "mean_normal": m.mean_normal, "points": m.points_with_normals })).collect::<Vec<_>>()));
                    n.properties.insert("note".to_string(), serde_json::json!("the source states that normals exist; the analysis holds only each cluster's MEAN normal, not per-point normals"));
                }
                link(&mut edges, &mut edge_id, field, cloud, DepthEdgeType::PartOf, serde_json::json!("the normal field of this cloud"));
                for nm in &analysis.stated_links.cluster_normals {
                    if let Some(fnid) = by(&nodes, format!("/Normals/{}", nm.cluster_id)) { link(&mut edges, &mut edge_id, fnid, field, DepthEdgeType::PartOf, serde_json::json!("a cluster's mean normal belongs to the cloud's normal field")); }
                }
            }
        }
        // DISTANCE (2026-12-15): DistanceTo from each cluster to its NEAREST neighbouring cluster, the Euclidean distance between their measured centroids in the cloud's own units (the
        // frame and units are the cloud's, stated on the edge). Nearest-neighbour, not all pairs: all pairs of n clusters is n(n-1)/2 edges that mostly say nothing; sorted-by-x pruning keeps it fast.
        {
            let mut order: Vec<usize> = (0..analysis.point_clusters.len()).collect();
            order.sort_by(|a, b| analysis.point_clusters[*a].centroid[0].total_cmp(&analysis.point_clusters[*b].centroid[0]));
            for (oi, &i) in order.iter().enumerate() {
                let ci = &analysis.point_clusters[i].centroid; let mut best: Option<(f64, usize)> = None;
                for dir in [-1i64, 1] {
                    let mut k = oi as i64 + dir;
                    while k >= 0 && (k as usize) < order.len() {
                        let j = order[k as usize]; let cj = &analysis.point_clusters[j].centroid; let dx = (cj[0] - ci[0]).abs();
                        if let Some((b, _)) = best { if dx >= b { break; } }
                        let d = ((cj[0] - ci[0]).powi(2) + (cj[1] - ci[1]).powi(2) + (cj[2] - ci[2]).powi(2)).sqrt();
                        if best.map_or(true, |(b, _)| d < b) { best = Some((d, j)); }
                        k += dir;
                    }
                }
                if let Some((d, j)) = best {
                    let (Some(a), Some(b)) = (by(&nodes, format!("/Cluster/{}", analysis.point_clusters[i].cluster_id)), by(&nodes, format!("/Cluster/{}", analysis.point_clusters[j].cluster_id))) else { continue };
                    link(&mut edges, &mut edge_id, a, b, DepthEdgeType::DistanceTo, serde_json::json!({ "distance": d, "between": "cluster centroids", "basis": "nearest neighbouring cluster, Euclidean, in the point cloud's own coordinate frame and units" }));
                }
            }
        }
        // ScanCoverage: a cluster within a scan position's stated range is NOMINATED (range is not visibility), a yes/no decides
        if run_judge {
            for sp in analysis.scan_positions.iter().filter(|s| s.scan_range_m > 0.0) {
                for cl in &analysis.point_clusters {
                    let d = ((cl.centroid[0] - sp.location[0]).powi(2) + (cl.centroid[1] - sp.location[1]).powi(2) + (cl.centroid[2] - sp.location[2]).powi(2)).sqrt();
                    if d > sp.scan_range_m as f64 { continue; }
                    let (Some(a), Some(b)) = (by(&nodes, format!("/ScanPos/{}", sp.position_id)), by(&nodes, format!("/Cluster/{}", cl.cluster_id))) else { continue };
                    let q = format!("A scan position at {:?} with range {} m recorded {} points. A cluster of {} points is centred at {:?}, {:.2} m away. Did this scan position cover that cluster?", sp.location, sp.scan_range_m, sp.point_count_from_here, cl.point_count, cl.centroid, d);
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("depth:scan_coverage", "cluster within the scan range", &q, yes);
                    if yes { link(&mut edges, &mut edge_id, a, b, DepthEdgeType::ScanCoverage, record); }
                }
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&DepthGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("depth save_graph failed: file=assets/pipelines/modalities/depth/main.rs container={graph_id} stage=created error={e}");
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
            edges.push(DepthGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = DepthGraph { graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("depth save_graph failed: file=assets/pipelines/modalities/depth/main.rs container={graph_id} stage=enriched error={e}");
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("depth", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => DepthModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => DepthModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_depth_graph(&mut final_graph).await {
        eprintln!("depth persist: graph built but ZSEI Container persistence failed (depth previously bypassed this entirely — see 2026-10-12 audit): {e}");
        save_errors.push(format!("zsei persist: {e}"));
    }
    DepthModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: DepthModalityAction) -> Result<DepthModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: DepthModalityOutput) -> DepthModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = DepthAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.mesh { a.reconstructed_meshes.push(v.clone()); any = true; }
    if let Some(v) = out.planes.as_ref().filter(|v| !v.is_empty()) { a.extracted_planes.extend(v.iter().cloned()); any = true; }
    if let Some(v) = out.clusters.as_ref().filter(|v| !v.is_empty()) { a.point_clusters.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: DepthModalityAction) -> Result<DepthModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        DepthModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(DepthModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(DepthModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        DepthModalityAction::Analyze { data, extract_surfaces, extract_objects, extract_normals, compute_topology, compute_occlusion } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): WORKSPACE LINK PATH — PCD and LAS are READ NATIVELY (pointcloud.rs): every point; bounding box; mean
            // nearest-neighbour spacing over every point (cell grid, exact); XY-footprint density (points / bounding-box XY area — stated as a bounding-box density).
            // Attribute presence comes from the file's own fields / point format. LAZ is refused by name (LASzip not native). Other sources keep the refusal below.
            // 2026-12-16: an E57 file is read by its own native reader (header, XML section across the page checksums, per-scan point count and fields); the point data is not decoded and every gap
            // is listed in the notes (the reader never refuses: an unreadable file is kept with its gaps stated)
            if let DepthDataSource::E57File { file_path, .. } = &data {
                return Ok(match e57::read(file_path) {
                    Ok(sm) => {
                        let (description, mut notes) = e57::describe(&sm);
                        let mut res = DepthAnalysisResult { analysis_id: executor.generate_id(), source_description: description, point_count: sm.scans.iter().map(|c| c.record_count).sum(), scan_count: sm.scans.len() as u32, ..Default::default() };
                        match e57::points(file_path) {
                            Ok((points, more)) => {
                                notes.extend(more);
                                if let Some((lo, hi, spacing)) = pointcloud::geometry(&points) {
                                    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                                    res.bounding_box = BoundingBox3D { min: lo, max: hi, center: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], size };
                                    res.mean_point_spacing_m = Some(spacing as f32);
                                    if size[0] * size[1] > 0.0 { res.point_density_per_m2 = Some((points.len() as f64 / (size[0] * size[1])) as f32); }
                                }
                            }
                            Err(e) => notes.push(format!("E57 points: {e}")),
                        }
                        res.processing_notes = notes;
                        DepthModalityOutput { success: true, analysis: Some(res), ..Default::default() }
                    }
                    Err(e) => DepthModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            let cloud = match &data { DepthDataSource::PCDFile { file_path, .. } => Some(pointcloud::read_pcd(file_path)), DepthDataSource::LiDARFile { file_path, .. } => Some(pointcloud::read_las(file_path)), DepthDataSource::PLYFile { file_path, .. } => Some(pointcloud::read_ply(file_path)), DepthDataSource::XYZFile { file_path, delimiter, has_rgb, has_intensity } => Some(pointcloud::read_xyz(file_path, *delimiter, *has_rgb, *has_intensity)),
                DepthDataSource::DepthImage { file_path, width, height, depth_scale, min_depth_m, max_depth_m, camera_intrinsics, .. } => Some(raster::depth_image(file_path, *width, *height, *depth_scale as f64, *min_depth_m as f64, *max_depth_m as f64, camera_intrinsics.as_ref().map(|k| raster::Pinhole { fx: k.fx, fy: k.fy, cx: k.cx, cy: k.cy }))),
                DepthDataSource::StereoPair { left_image_path, right_image_path, baseline_m, focal_length_px, camera_intrinsics } => Some(raster::stereo(left_image_path, right_image_path, *baseline_m as f64, *focal_length_px as f64, camera_intrinsics.cx, camera_intrinsics.cy)),
                _ => None };
            if let Some(c) = cloud {
                let c = match c { Ok(c) => c, Err(e) => return Ok(DepthModalityOutput { success: false, error: Some(e), ..Default::default() }) };
                let mut res = DepthAnalysisResult { analysis_id: executor.generate_id(), point_count: c.points.len() as u64, has_rgb: c.has_rgb, has_intensity: c.has_intensity, has_normals: c.has_normals, has_classification: c.has_classification, ..Default::default() };
                if let Some((lo, hi, spacing)) = pointcloud::geometry(&c.points) {
                    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                    res.bounding_box = BoundingBox3D { min: lo, max: hi, center: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], size };
                    res.mean_point_spacing_m = Some(spacing as f32);
                    if size[0] * size[1] > 0.0 { res.point_density_per_m2 = Some((c.points.len() as f64 / (size[0] * size[1])) as f32); }
                }
                res.source_description = format!("native point-cloud read: {} points; {}", c.points.len(), c.notes.join("; "));
                let _ = (extract_surfaces, extract_objects, extract_normals, compute_topology, compute_occlusion);
                return Ok(DepthModalityOutput { success: true, analysis: Some(res), ..Default::default() });
            }
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                DepthDataSource::LiDARFile { file_path, format, .. } => format!("LiDAR {:?}: {}", format, file_path),
                DepthDataSource::PCDFile { file_path, .. } => format!("PCD: {}", file_path),
                DepthDataSource::PLYFile { file_path, .. } => format!("PLY: {}", file_path),
                DepthDataSource::XYZFile { file_path, .. } => format!("XYZ: {}", file_path),
                DepthDataSource::E57File { file_path, scan_count } => format!("E57: {} ({} scans)", file_path, scan_count),
                DepthDataSource::DepthImage { file_path, width, height, .. } => format!("DepthImage {}×{}: {}", width, height, file_path),
                DepthDataSource::RGBDSequence { depth_dir, .. } => format!("RGBD sequence: {}", depth_dir),
                DepthDataSource::StereoPair { left_image_path, .. } => format!("Stereo: {}", left_image_path),
                DepthDataSource::PhotogrammetryCloud { file_path, reconstruction_software, .. } => format!("SfM/MVS: {} sw={:?}", file_path, reconstruction_software),
                DepthDataSource::ExternalPointCloud { points, source_modality, .. } => format!("External {}: {} pts", source_modality, points.len()),
                DepthDataSource::LiveStream { endpoint, sensor_type, .. } => format!("Live {:?}: {}", sensor_type, endpoint),
            };
            return Ok(DepthModalityOutput { success: false, error: Some(format!("{} — received: {}", "depth analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a depth analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        DepthModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        DepthModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        DepthModalityAction::UpdateGraph { graph_id, new_frames, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();
            for frame in &new_frames {
                let valid_pixels = frame.depth_data.iter().filter(|&&d| d > 0.0).count();
                let mean_depth = if valid_pixels > 0 { frame.depth_data.iter().filter(|&&d| d > 0.0).sum::<f32>() / valid_pixels as f32 } else { 0.0 };
                graph.nodes.push(DepthGraphNode {
                    node_id: next_nid, node_type: DepthNodeType::DepthMapNode,
                    content: format!("Frame {}: {}×{}px mean_depth={:.2}m valid={:.0}%",
                        frame.frame_id, frame.width, frame.height, mean_depth, valid_pixels as f32 / (frame.width * frame.height).max(1) as f32 * 100.0),
                    depth_m: Some(mean_depth), timestamp_sec: Some(frame.timestamp_sec),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["depth-frame".into()], hotness_score: 0.0, ..Default::default()
                });
                graph.edges.push(DepthGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: DepthEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                next_eid += 1; next_nid += 1;
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} new frames → {} new nodes", new_frames.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        DepthModalityAction::ReconstructMesh { graph_id, method, voxel_size_m, depth_trunc_m } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB — docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md): this arm used to return invented numbers/records for mesh reconstruction (a mesh with literal vertex/face counts and normals/watertight flags). It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(DepthModalityOutput { success: false, error: Some("mesh reconstruction (a mesh with literal vertex/face counts and normals/watertight flags) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a result)".to_string()), ..Default::default() }); }
            let graph = executor.load_graph(graph_id)?;
            // In production: collect point cloud from nodes, run Poisson/BPA/TSDF
            let mesh = ReconstructedMesh {
                mesh_id: executor.generate_id(),
                vertex_count: 0, face_count: 0,
                has_normals: true, has_colors: false,
                bounding_box: BoundingBox3D::default(),
                volume_m3: None, surface_area_m2: 0.0,
                is_watertight: matches!(method, MeshReconstructionMethod::TSDF | MeshReconstructionMethod::Poisson),
                reconstruction_method: format!("{:?}", method),
                voxel_size_m: Some(voxel_size_m),
                file_path: None,
            };
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), mesh: Some(mesh), ..Default::default() })
        }

        DepthModalityAction::FuseFrames { graph_id, frames, method, camera_intrinsics } => {
            // HONESTY (audit item 4, R-FAB): this arm used to bump the graph version and record "frame fusion" without doing any such work. It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(DepthModalityOutput { success: false, error: Some("frame fusion is not implemented: nothing was done (the previous output only wrote a version note claiming it had been)".to_string()), ..Default::default() }); }
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            graph.version += 1; graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Fused {} frames using {:?}", frames.len(), method), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        DepthModalityAction::Segment { graph_id, method, min_cluster_size, max_cluster_size, distance_threshold_m, source_path } => {
            // 2026-11-26 (fake-success audit): returned success with an EMPTY cluster list ("In production: load point cloud"). Now real
            // Euclidean cluster extraction over the RAW points of `source_path` (native PCD / LAS reader): two points are connected when their
            // distance is <= distance_threshold_m (caller's), clusters = connected components (exact, grid neighbour search, every point used).
            // Clusters outside [min_cluster_size, max_cluster_size] are REPORTED (counts + ids), never silently dropped. Other methods refused.
            let _ = graph_id;
            if !matches!(method, SegmentationMethod::EuclideanClustering) {
                return Ok(DepthModalityOutput { success: false, error: Some(format!("segmentation method {method:?} is not native; EuclideanClustering is")), ..Default::default() });
            }
            let Some(path) = source_path else {
                return Ok(DepthModalityOutput { success: false, error: Some("the depth graph stores cluster centroids, not raw points: pass source_path (a .pcd or .las file)".into()), ..Default::default() });
            };
            let cloud = if path.to_lowercase().ends_with(".las") { pointcloud::read_las(&path) } else { pointcloud::read_pcd(&path) };
            let cloud = match cloud { Ok(c) => c, Err(e) => return Ok(DepthModalityOutput { success: false, error: Some(e), ..Default::default() }) };
            if !(distance_threshold_m > 0.0) { return Ok(DepthModalityOutput { success: false, error: Some("distance_threshold_m must be > 0".into()), ..Default::default() }); }
            let comps = euclidean_clusters(&cloud.points, distance_threshold_m as f64);
            let (mut kept, mut small, mut large) = (Vec::new(), 0usize, 0usize);
            for (i, idx) in comps.iter().enumerate() {
                let n = idx.len() as u32;
                if n < min_cluster_size { small += 1; continue; }
                if max_cluster_size.map_or(false, |m| n > m) { large += 1; continue; }
                let (mut lo, mut hi, mut sum) = ([f64::MAX; 3], [f64::MIN; 3], [0.0f64; 3]);
                for &k in idx { let p = cloud.points[k]; for a in 0..3 { lo[a] = lo[a].min(p[a]); hi[a] = hi[a].max(p[a]); sum[a] += p[a]; } }
                let c = [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64];
                kept.push(PointCluster { cluster_id: i as u64, point_count: n, centroid: c,
                    bounding_box: BoundingBox3D { min: lo, max: hi, center: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] },
                    label_confidence_note: "no label: clustering is geometric only".into(), ..Default::default() });
            }
            // 2026-12-03: the voxels each kept cluster occupies, counted on its own points with the voxel edge = the CALLER's distance threshold (no new value); the
            // analysis carries them so `CreateGraph` can emit `FillsVolume`.
            let cluster_volumes: Vec<DepthClusterVolume> = kept.iter().map(|k| DepthClusterVolume { cluster_id: k.cluster_id, voxel_size_m: distance_threshold_m,
                occupied_voxels: pointcloud::occupied_voxels(comps[k.cluster_id as usize].iter().map(|&i| cloud.points[i]), distance_threshold_m as f64) }).collect();
            let analysis = DepthAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("Euclidean clustering of {path}"), point_count: cloud.points.len() as u64, point_clusters: kept.clone(),
                stated_links: DepthStatedLinks { cluster_volumes, ..Default::default() }, ..Default::default() };
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), analysis: Some(analysis), clusters: Some(kept), query_result: Some(serde_json::json!({
                "points": cloud.points.len(), "components": comps.len(), "below_min_size": small, "above_max_size": large,
                "basis": format!("connected components with edges at distance <= {distance_threshold_m} m (exact; cell-grid neighbour search); reader notes: {}", cloud.notes.join("; "))
            })), ..Default::default() })
        }

        DepthModalityAction::Register { source_graph_id, target_graph_id, method, initial_transform } => {
            // SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): the arm's graph loading and point collection were real; the ICP under it was a stub (identity + "5 mm
            // placeholder"). It now runs the real ICP (icp_point_to_point). The point sets are the graphs' node CENTROIDS (cluster centroids — a coarse registration of
            // the segmented scenes, stated in the result; raw-point registration needs the point clouds, which the graphs do not store). An initial transform, when
            // given, is applied to the source first and composed into the result. Only point-to-point ICP is native: other methods are refused by name.
            if !matches!(method, RegistrationMethod::ICP_PointToPoint) { return Ok(DepthModalityOutput { success: false, error: Some(format!("registration method {:?} is not native yet — ICP_PointToPoint is", method)), ..Default::default() }); }
            let source = executor.load_graph(source_graph_id)?;
            let target = executor.load_graph(target_graph_id)?;
            let init = initial_transform.unwrap_or_else(Transform4x4::identity).matrix;
            let source_pts: Vec<[f32; 3]> = source.nodes.iter().filter_map(|n| n.centroid.map(|c| { let (x, y, z) = (c[0] as f64, c[1] as f64, c[2] as f64);
                [(init[0][0] * x + init[0][1] * y + init[0][2] * z + init[0][3]) as f32, (init[1][0] * x + init[1][1] * y + init[1][2] * z + init[1][3]) as f32, (init[2][0] * x + init[2][1] * y + init[2][2] * z + init[2][3]) as f32] })).collect();
            let target_pts: Vec<[f32; 3]> = target.nodes.iter().filter_map(|n| n.centroid.map(|c| [c[0] as f32, c[1] as f32, c[2] as f32])).collect();
            match PipelineExecutor::icp_point_to_point(&source_pts, &target_pts, 50, 0.001) {
                Ok((t, rmse, iters, converged)) => {
                    let mut m = [[0.0f64; 4]; 4]; for i in 0..4 { for j in 0..4 { m[i][j] = (0..4).map(|k| t.matrix[i][k] * init[k][j]).sum(); } }
                    Ok(DepthModalityOutput { success: true, registration_transform: Some(Transform4x4 { matrix: m }), registration_quality: Some(serde_json::json!({"rmse_m": rmse, "iterations": iters, "converged": converged, "max_iterations": 50, "tolerance_m": 0.001, "points": {"source": source_pts.len(), "target": target_pts.len()}, "basis": "point-to-point ICP over node centroids (exhaustive nearest neighbours, Horn quaternion fit)"})), ..Default::default() })
                }
                Err(e) => Ok(DepthModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }

        DepthModalityAction::ComputeNormals { graph_id, radius_m, orient_toward } => {
            // HONESTY (audit item 4, R-FAB): this arm used to bump the graph version and record "normal computation" without doing any such work. It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(DepthModalityOutput { success: false, error: Some("normal computation is not implemented: nothing was done (the previous output only wrote a version note claiming it had been)".to_string()), ..Default::default() }); }
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            graph.version += 1; graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Normals computed: radius={:.3}m orient={:?}", radius_m, orient_toward), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        DepthModalityAction::ComputeOccupancy { graph_id, grid_resolution_m, field_type, source_path } => {
            // 2026-11-26 (fake-success audit): returned success with no grid. Now: Binary = the OCCUPIED voxels of the raw points at the caller's
            // resolution (sparse: voxel index -> point count). FREE space cannot be derived from points alone (it needs the sensor pose for ray
            // casting), so every non-occupied voxel is UNKNOWN, stated. Probabilistic / TSDF / ESDF need sensor poses + a sensor model: refused.
            if !matches!(field_type, OccupancyFieldType::Binary) {
                return Ok(DepthModalityOutput { success: false, error: Some(format!("{field_type:?} needs sensor poses and a sensor model (ray casting); only Binary occupied-voxel occupancy is native")), ..Default::default() });
            }
            let Some(path) = source_path else {
                return Ok(DepthModalityOutput { success: false, error: Some("the depth graph stores cluster centroids, not raw points: pass source_path (a .pcd or .las file)".into()), ..Default::default() });
            };
            if !(grid_resolution_m > 0.0) { return Ok(DepthModalityOutput { success: false, error: Some("grid_resolution_m must be > 0".into()), ..Default::default() }); }
            let cloud = if path.to_lowercase().ends_with(".las") { pointcloud::read_las(&path) } else { pointcloud::read_pcd(&path) };
            let cloud = match cloud { Ok(c) => c, Err(e) => return Ok(DepthModalityOutput { success: false, error: Some(e), ..Default::default() }) };
            let r = grid_resolution_m as f64;
            let mut vox: std::collections::BTreeMap<(i64, i64, i64), u64> = std::collections::BTreeMap::new();
            for p in &cloud.points { *vox.entry(((p[0] / r).floor() as i64, (p[1] / r).floor() as i64, (p[2] / r).floor() as i64)).or_insert(0) += 1; }
            let occupied: Vec<serde_json::Value> = vox.iter().map(|((x, y, z), n)| serde_json::json!([x, y, z, n])).collect();
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), query_result: Some(serde_json::json!({
                "field": "Binary (occupied voxels only)", "resolution_m": grid_resolution_m, "points": cloud.points.len(), "occupied_voxels": occupied.len(),
                "voxels": occupied, "voxel_format": "[ix, iy, iz, point_count]; voxel = floor(coord / resolution)",
                "unknown": "every other voxel: free space needs the sensor pose (ray casting), which a point file does not carry"
            })), ..Default::default() })
        }

        DepthModalityAction::ExtractPlanes { graph_id, min_inlier_count, max_distance_m, max_planes, source_path, points } => {
            // 2026-12-11 (register: centroid proxies used without a source path, with no basis note): the no-source branch ran
            // `ransac_plane` over the graph node CENTROIDS — one point standing in for a whole cluster, so the "planes" were fitted
            // to nothing real, and the result carried no basis at all. The stored graph keeps only centroids and counts
            // (DepthGraphNode holds no points), so plane fitting now REQUIRES raw points: `source_path` (.pcd/.las, since
            // 2026-12-03) or the new optional `points` — with neither, the arm fails naming what it needs and never fits to
            // centroids again. Points from either input go through `extract_planes_ransac_ls` (bottom of this file): MINSTD-LCG
            // three-point RANSAC hypotheses (seed 20261211, stated), each round's winner refined by a least-squares plane (the
            // centroid plus the covariance's smallest-eigenvalue normal, Jacobi rotations), inliers re-collected by perpendicular
            // distance within max_distance_m of the refined plane and removed before the next round; every plane is reported with
            // its oriented unit normal (+z convention), d, centroid, inlier count and share, residual RMS, the axis-aligned box,
            // the bounding rectangle in the plane's own axes and the inlier indices; leftover points are counted and returned.
            // The old proxy path and its helpers are superseded (ransac_plane and pointcloud::fit_planes kept, never deleted).
            if !(max_distance_m > 0.0) { return Ok(DepthModalityOutput { success: false, graph_id: Some(graph_id), error: Some("max_distance_m must be > 0".into()), ..Default::default() }); }
            let (source_label, pts, reader_notes) = match source_path {
                Some(path) => {
                    let cloud = if path.to_lowercase().ends_with(".las") { pointcloud::read_las(&path) } else { pointcloud::read_pcd(&path) };
                    match cloud {
                        Ok(c) => (format!("source_path {path}"), c.points, c.notes),
                        Err(e) => return Ok(DepthModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),
                    }
                }
                None => match points {
                    Some(pts) => (format!("points carried by the action ({})", pts.len()), pts, vec!["points came with the action (in memory); there are no file reader notes".to_string()]),
                    None => return Ok(DepthModalityOutput {
                        success: false, graph_id: Some(graph_id),
                        error: Some("plane extraction needs raw points and got none: the stored depth graph keeps only cluster CENTROIDS and COUNTS, and a centroid is a point, not a plane's support — planes are no longer fitted to centroids. Pass source_path (a .pcd or .las file) or points (Vec<[f64; 3]>)".to_string()),
                        ..Default::default()
                    }),
                },
            };
            const TRIALS: usize = 1000;
            let ext = extract_planes_ransac_ls(&pts, max_distance_m as f64, min_inlier_count as usize, max_planes as usize, TRIALS);
            let planes_typed: Vec<ExtractedPlane> = ext.planes.iter().map(|p| {
                // the sign of a fitted normal is fixed only up to the stated +z convention: the tilt uses the absolute vertical component
                let tilt_deg = (p.normal[2].abs().min(1.0).acos() * 180.0 / std::f64::consts::PI) as f32;
                ExtractedPlane {
                    plane_id: executor.generate_id(), normal: p.normal, d: p.d, centroid: p.centroid, inlier_count: p.inliers.len() as u32,
                    // the measured extent: the inliers' bounding rectangle in the plane's own axes (an upper bound on the true surface area — stated in the basis)
                    area_m2: Some(p.rect_area_m2 as f32),
                    bounding_box: p.axis_box.clone(),
                    tilt_angle_deg: tilt_deg,
                    // the class is a judgement (a tilt threshold is not): the measured tilt is kept and the voted `infer_plane_types_llm` names the plane, else it stays not stated
                    plane_type: PlaneType::Unknown,
                }
            }).collect();
            // per-plane detail ExtractedPlane has no fields for (inlier indices, share, RMS, extents) — the basis carries it
            let planes_detail: Vec<serde_json::Value> = ext.planes.iter().zip(planes_typed.iter()).map(|(p, t)| serde_json::json!({
                "plane_id": t.plane_id, "plane_type": if not_stated::is_stated(&t.plane_type) { serde_json::json!(format!("{:?}", t.plane_type)) } else { serde_json::Value::Null }, "normal": p.normal, "d": p.d, "centroid": p.centroid,
                "inlier_count": p.inliers.len(), "share_of_finite_points": p.share, "residual_rms_m": p.rms_m, "inlier_indices": p.inliers.clone(),
                "axis_aligned_box": { "min": t.bounding_box.min, "max": t.bounding_box.max, "center": t.bounding_box.center, "size": t.bounding_box.size },
                "bounding_rect_u_m": [p.rect_u.0, p.rect_u.1], "bounding_rect_v_m": [p.rect_v.0, p.rect_v.1], "rect_area_m2": p.rect_area_m2,
            })).collect();
            let basis = serde_json::json!({
                "basis": format!("planes fitted to raw POINTS from {source_label}: {TRIALS} three-point RANSAC hypotheses per round drawn with a Park-Miller MINSTD LCG (x <- 16807*x mod 2147483647, seed 20261211, index = state mod remaining count), the round's best hypothesis refined by a least-squares plane (centroid + covariance smallest-eigenvalue normal via Jacobi rotations, jacobi_eig3), inliers re-collected within max_distance_m of the refined plane and removed before the next round; the whole set is one cluster (no per-cluster points exist: the graph keeps centroids and counts only)"),
                "source": source_label, "points": pts.len(), "finite_points": ext.finite, "nonfinite_points_excluded": ext.nonfinite,
                "trials_per_plane": TRIALS, "max_distance_m": max_distance_m,
                "min_inlier_count_input": min_inlier_count, "effective_min_inliers": ext.effective_min_inliers,
                "max_planes_input": max_planes, "planes_found": ext.planes.len(), "leftover_points": ext.leftover,
                "normal_orientation": "each unit normal is oriented +z (a horizontal normal — a vertical plane — is oriented +x); d follows the oriented normal (n·p + d = 0)",
                "area_note": "area_m2 is the inliers' bounding rectangle in the plane's own axes: a measured extent and an upper bound on the true surface area (an unstructured point set does not define the true area)",
                "plane_type_rule": "tilt of the normal from vertical below 10 deg = Floor (a ceiling is not distinguished), above 80 deg = Wall",
                "stop_reason": ext.stop_reason.clone(), "degenerate_note": ext.degenerate_note.clone(), "reader_notes": reader_notes,
                "planes_detail": planes_detail,
            });
            if ext.planes.is_empty() && (ext.degenerate_note.is_some() || ext.finite < 3) {
                let reason = ext.degenerate_note.clone().unwrap_or_else(|| format!("only {} finite point(s) ({} non-finite excluded): a plane needs at least 3 non-collinear points", ext.finite, ext.nonfinite));
                return Ok(DepthModalityOutput { success: false, graph_id: Some(graph_id), error: Some(reason), query_result: Some(basis), ..Default::default() });
            }
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), planes: Some(planes_typed), query_result: Some(basis), ..Default::default() })
        }

        DepthModalityAction::ClassifyClusters { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            let mut cluster_nodes: Vec<PointCluster> = graph.nodes.iter()
                .filter(|n| matches!(n.node_type, DepthNodeType::PointClusterNode))
                .map(|n| PointCluster {
                    cluster_id: n.node_id,
                    point_count: n.point_count.unwrap_or(0) as u32,
                    centroid: n.centroid.unwrap_or([0.0, 0.0, 0.0]),
                    bounding_box: n.bounding_box.clone().unwrap_or_default(),
                    ..Default::default()
                }).collect();
            let classifications = executor.classify_clusters_llm(&cluster_nodes).await;
            // 2026-12-06 (register: a dropped value): the model's classes were computed and not returned. Every cluster is returned with its
            // class; a cluster the model did not answer for keeps no class, and the counts say how many.
            for (id, label, _reason) in &classifications {
                if let Some(c) = cluster_nodes.iter_mut().find(|c| c.cluster_id == *id) {
                    c.label = Some(label.clone());
                    c.label_confidence_note = "the model's class of the measured cluster geometry; no confidence is stated".into();
                }
            }
            let classified = cluster_nodes.iter().filter(|c| c.label.as_deref().map_or(false, |l| !l.is_empty())).count();
            let total = cluster_nodes.len();
            Ok(DepthModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                clusters: Some(cluster_nodes),
                query_result: Some(serde_json::json!({ "clusters": total, "classified": classified, "unclassified": total - classified })),
                ..Default::default()
            })
        }

        DepthModalityAction::DetectChanges { reference_graph_id, current_graph_id, change_threshold_m } => {
            let ref_graph = executor.load_graph(reference_graph_id)?;
            let cur_graph = executor.load_graph(current_graph_id)?;
            // 2026-12-06 (register: a dropped value): the changes were computed and the action returned nothing. A change is a cluster centroid
            // of one scan with no centroid of the other scan within the threshold — present now and not before is Added, present before and
            // not now is Removed (it was Added only). Both directions are computed and every change is returned.
            let ref_centroids: Vec<([f64; 3], Option<u32>)> = ref_graph.nodes.iter().filter_map(|n| n.centroid.map(|c| (c, n.point_count.map(|p| p as u32)))).collect();
            let cur_centroids: Vec<([f64; 3], Option<u32>)> = cur_graph.nodes.iter().filter_map(|n| n.centroid.map(|c| (c, n.point_count.map(|p| p as u32)))).collect();
            if ref_centroids.is_empty() || cur_centroids.is_empty() {
                let which = if ref_centroids.is_empty() { "reference" } else { "current" };
                return Ok(DepthModalityOutput { success: false, error: Some(format!("DetectChanges: the {which} scan (graph {}) has no cluster centroid to compare", if which == "reference" { reference_graph_id } else { current_graph_id })), ..Default::default() });
            }
            fn dist(a: &[f64; 3], b: &[f64; 3]) -> f32 {
                ((a[0]-b[0]).powi(2)+(a[1]-b[1]).powi(2)+(a[2]-b[2]).powi(2)).sqrt() as f32
            }
            fn nearest(x: &[f64; 3], set: &[([f64; 3], Option<u32>)]) -> f32 {
                set.iter().map(|(c, _)| dist(x, c)).fold(f32::INFINITY, f32::min)
            }
            let mut changes: Vec<ChangeRegion> = Vec::new();
            for (cur, cur_points) in &cur_centroids {
                let min_dist = nearest(cur, &ref_centroids);
                if min_dist > change_threshold_m {
                    changes.push(ChangeRegion {
                        change_id: executor.generate_id(),
                        centroid: *cur, point_count: *cur_points,
                        change_type: ChangeType3D::Added,
                        magnitude_m: min_dist,
                        bounding_box: BoundingBox3D { center: *cur, ..Default::default() },
                    });
                }
            }
            for (r, r_points) in &ref_centroids {
                let min_dist = nearest(r, &cur_centroids);
                if min_dist > change_threshold_m {
                    changes.push(ChangeRegion {
                        change_id: executor.generate_id(),
                        centroid: *r, point_count: *r_points,
                        change_type: ChangeType3D::Removed,
                        magnitude_m: min_dist,
                        bounding_box: BoundingBox3D { center: *r, ..Default::default() },
                    });
                }
            }
            let added = changes.iter().filter(|c| matches!(c.change_type, ChangeType3D::Added)).count();
            let change_count = changes.len();
            Ok(DepthModalityOutput {
                success: true,
                query_result: Some(serde_json::json!({
                    "changes": changes,
                    "change_count": change_count,
                    "added": added,
                    "removed": change_count - added,
                    "reference_graph_id": reference_graph_id,
                    "current_graph_id": current_graph_id,
                    "change_threshold_m": change_threshold_m,
                    "method": "a cluster centroid of one scan with no centroid of the other scan within the threshold",
                })),
                ..Default::default()
            })
        }

        DepthModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                DepthGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                DepthGraphQuery::ClustersByLabel { label } => {
                    let cs: Vec<_> = graph.nodes.iter().filter(|n| n.class_label.as_deref().map(|l| l.to_lowercase().contains(&label.to_lowercase())).unwrap_or(false)).collect();
                    serde_json::json!({ "clusters": cs })
                }
                DepthGraphQuery::PlanesOfType { plane_type } => {
                    let ps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::ExtractedPlaneNode) && n.plane_type.as_deref().map(|t| t.to_lowercase() == plane_type.to_lowercase()).unwrap_or(false)).collect();
                    serde_json::json!({ "planes": ps })
                }
                DepthGraphQuery::ObjectsInVolume { min, max } => {
                    let objs: Vec<_> = graph.nodes.iter().filter(|n| {
                        n.centroid.map(|c| c[0] >= min[0] && c[0] <= max[0] && c[1] >= min[1] && c[1] <= max[1] && c[2] >= min[2] && c[2] <= max[2]).unwrap_or(false)
                    }).collect();
                    serde_json::json!({ "objects": objs })
                }
                DepthGraphQuery::OcclusionRegions => {
                    let occ: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::OcclusionRegionNode)).collect();
                    serde_json::json!({ "occlusion_regions": occ })
                }
                DepthGraphQuery::ChangedRegions => {
                    let chg: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::ChangeDetectionNode)).collect();
                    serde_json::json!({ "changes": chg })
                }
                DepthGraphQuery::LargestClusters { top_n } => {
                    let mut cs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::PointClusterNode)).collect();
                    cs.sort_by(|a, b| b.point_count.cmp(&a.point_count));
                    cs.truncate(top_n as usize);
                    serde_json::json!({ "clusters": cs })
                }
                DepthGraphQuery::ScanPositions => {
                    let sps: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, DepthNodeType::ScanPositionNode)).collect();
                    serde_json::json!({ "scan_positions": sps })
                }
                DepthGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, DepthEdgeType::ContributesTo3DScene | DepthEdgeType::ColorAlignedWithImage | DepthEdgeType::ContactSurfaceForHaptic | DepthEdgeType::FusedWithThermal | DepthEdgeType::PlottedOnGeoMap | DepthEdgeType::NavigableSpaceForRobot | DepthEdgeType::FusedWithRadar | DepthEdgeType::FusedWithSonar)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                DepthGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                DepthGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                DepthGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(DepthModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        DepthModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        DepthModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                DepthSemanticHook::OnGraphCreated | DepthSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    // Keep this run's accepted and rejected records; exact repeats are not appended twice.
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(DepthGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                DepthSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                DepthSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(DepthModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        DepthModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The scan and mesh formats (LAS, PCD, PLY, OBJ, glTF, depth images, GeoTIFF …) need points and faces the
            // stored graph does not hold: they still fail below, by name.
            if matches!(format, DepthExportFormat::GraphML | DepthExportFormat::Cytoscape_JSON | DepthExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { DepthExportFormat::GraphML => graph_export::View::GraphML, DepthExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("depth", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => DepthModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => DepthModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(DepthModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no points or faces for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
            let ext = match &format {
                DepthExportFormat::LAS => "las", DepthExportFormat::LAZ => "laz",
                DepthExportFormat::PCD => "pcd", DepthExportFormat::PLY_PointCloud | DepthExportFormat::PLY_Mesh => "ply",
                DepthExportFormat::XYZ => "xyz", DepthExportFormat::E57 => "e57",
                DepthExportFormat::OBJ_Mesh => "obj", DepthExportFormat::GLTF_Mesh => "glb",
                DepthExportFormat::DepthImage_PNG => "png", DepthExportFormat::DepthImage_EXR => "exr",
                DepthExportFormat::VoxelGrid_NPZ => "npz",
                DepthExportFormat::GeoTIFF_DSM | DepthExportFormat::GeoTIFF_DTM => "tif",
                DepthExportFormat::KML_Objects => "kml", DepthExportFormat::GeoJSON_Objects => "geojson",
                DepthExportFormat::Custom(ext) => ext.as_str(),
                DepthExportFormat::GraphML => "graphml", DepthExportFormat::Cytoscape_JSON => "json", DepthExportFormat::TSV_Network => "tsv",
            };
            let export_path = format!("/tmp/depth_export_{}_{}", graph_id, if ext.is_empty() { "dat" } else { ext });
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(DepthModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        DepthModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("depth", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(DepthModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(DepthModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        DepthModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    DepthHeadlessOp::ReconstructMesh { method } => { let _ = (&method,); not_done.push("ReconstructMesh: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    DepthHeadlessOp::ComputeNormals { radius_m } => { let _ = (&radius_m,); not_done.push("ComputeNormals: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    DepthHeadlessOp::SegmentClusters { method } => { let _ = (&method,); not_done.push("SegmentClusters: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    DepthHeadlessOp::ExtractPlanes { max_planes } => { let _ = (&max_planes,); not_done.push("ExtractPlanes: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    DepthHeadlessOp::FuseWithDepth { other_graph_id } => { let _ = (&other_graph_id,); not_done.push("FuseWithDepth: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    DepthHeadlessOp::ExportMesh { format, path } => { let _ = (&format, &path,); not_done.push("ExportMesh: not implemented (its body was empty; it used to count as success)".to_string()); }
                    DepthHeadlessOp::CrossRegisterWith3D { graph_id_3d } => { let _ = (&graph_id_3d,); not_done.push("CrossRegisterWith3D: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(DepthModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

/// Connected components of points under a distance threshold (exact): a uniform grid with cell = d, each point compared with the points of
/// its 27 neighbouring cells; breadth-first over the resulting graph. Every point lands in exactly one component.
fn euclidean_clusters(pts: &[[f64; 3]], d: f64) -> Vec<Vec<usize>> {
    let cell = |p: &[f64; 3]| ((p[0] / d).floor() as i64, (p[1] / d).floor() as i64, (p[2] / d).floor() as i64);
    let mut grid: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new();
    for (i, p) in pts.iter().enumerate() { grid.entry(cell(p)).or_default().push(i); }
    let d2 = d * d;
    let mut seen = vec![false; pts.len()];
    let mut out = Vec::new();
    for s in 0..pts.len() {
        if seen[s] { continue; }
        seen[s] = true;
        let mut comp = vec![s];
        let mut q = std::collections::VecDeque::from([s]);
        while let Some(i) = q.pop_front() {
            let (cx, cy, cz) = cell(&pts[i]);
            for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
                if let Some(v) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                    for &j in v {
                        if seen[j] { continue; }
                        let (a, b) = (pts[i], pts[j]);
                        if (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) <= d2 { seen[j] = true; comp.push(j); q.push_back(j); }
                    }
                }
            } } }
        }
        out.push(comp);
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// PLANE EXTRACTION ON RAW POINTS (2026-12-11 — register: depth ExtractPlanes fitted planes to
// cluster-centroid proxies when the action carried no source path, with no basis note). The stored
// graph keeps only centroids and counts, so fitting now requires raw points (`source_path` or the new
// `points` input); the fitter below serves both. Supersedes `PipelineExecutor::ransac_plane` (no
// least-squares refinement, fixed-stride triples, no reporting) and `pointcloud::fit_planes` (no
// refinement, no residual/share/extents/leftover reporting) for this arm — both kept, never deleted.
// ─────────────────────────────────────────────────────────────────────────────

/// Park–Miller "minimal standard" linear congruential generator (Park & Miller 1988):
/// x ← 16807 · x mod 2147483647, seeded 20261211 — the seed and the parameters are named in every
/// ExtractPlanes result, so a run repeats exactly. A seed ≡ 0 (mod 2147483647) would stick at 0 and is replaced by 1.
struct Lcg { state: u64 }

impl Lcg {
    /// the stated seed (the date of the supersession: 2026-12-11)
    const SEED: u64 = 20261211;

    fn new(seed: u64) -> Self {
        let s = seed % 2147483647;
        Lcg { state: if s == 0 { 1 } else { s } }
    }

    /// the next 31-bit state: 16807 · state mod 2147483647 (fits u64: state < 2^31, so the product < 2^45)
    fn next_state(&mut self) -> u64 {
        self.state = (16807 * self.state) % 2147483647;
        self.state
    }

    /// an index in [0, n): the full state mod n — not perfectly uniform when n does not divide
    /// 2^31 − 1, but deterministic and stated. n = 0 would divide by zero; it returns 0 instead.
    fn index_below(&mut self, n: usize) -> usize {
        if n == 0 { return 0; }
        (self.next_state() % n as u64) as usize
    }
}

/// Eigen-decomposition of a symmetric 3×3 matrix by Jacobi rotations — the same two-sided Givens scheme
/// the 4×4 Horn-quaternion fit in `PipelineExecutor::icp_point_to_point` uses, one size down: the largest
/// off-diagonal entry is rotated to zero with A ← Gᵀ·A·G and V ← V·G until the off-diagonal mass is below
/// 1e-15 (or 50 sweeps pass). Returns the eigenvalues ASCENDING and the matching unit eigenvectors
/// (`vecs[i]` belongs to `vals[i]`; orthonormal up to round-off).
fn jacobi_eig3(m: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut a = m;
    let mut v = [[0.0f64; 3]; 3];
    for i in 0..3 { v[i][i] = 1.0; }
    for _ in 0..50 {
        let (mut pi, mut pj, mut off) = (0usize, 1usize, 0.0f64);
        for i in 0..3 { for j in (i + 1)..3 { if a[i][j].abs() > off { off = a[i][j].abs(); pi = i; pj = j; } } }
        if off < 1e-15 { break; }
        let th = 0.5 * (2.0 * a[pi][pj]).atan2(a[pj][pj] - a[pi][pi]); let (c, s) = (th.cos(), th.sin());
        for k in 0..3 { let (x, y) = (a[k][pi], a[k][pj]); a[k][pi] = c * x - s * y; a[k][pj] = s * x + c * y; }
        for k in 0..3 { let (x, y) = (a[pi][k], a[pj][k]); a[pi][k] = c * x - s * y; a[pj][k] = s * x + c * y; }
        for k in 0..3 { let (x, y) = (v[k][pi], v[k][pj]); v[k][pi] = c * x - s * y; v[k][pj] = s * x + c * y; }
    }
    let mut pairs: Vec<(f64, [f64; 3])> = (0..3).map(|i| (a[i][i], [v[0][i], v[1][i], v[2][i]])).collect();
    pairs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut vals = [0.0f64; 3];
    let mut vecs = [[0.0f64; 3]; 3];
    for i in 0..3 { vals[i] = pairs[i].0; vecs[i] = pairs[i].1; }
    (vals, vecs)
}

/// Least-squares plane n·p + d = 0 through the indexed points: the centroid plus the normal as the
/// eigenvector of the SMALLEST eigenvalue of the covariance Σ (p−c)(p−c)ᵀ/n (Jacobi, `jacobi_eig3`);
/// d = −n·c. The normal is ORIENTED +z (a horizontal normal — a vertical plane — is oriented +x); the
/// convention is stated in every result. Err names the degeneracy when the covariance's two smallest
/// eigenvalues do not separate (collinear or coincident points: no unique plane exists; the gap must
/// exceed 1e-9 of the largest eigenvalue, i.e. the in-plane second direction must carry spread).
fn ls_plane_fit(pts: &[[f64; 3]], idx: &[usize]) -> Result<([f64; 3], f64, [f64; 3]), String> {
    if idx.len() < 3 { return Err(format!("fewer than 3 points ({}): a plane needs at least 3 non-collinear ones", idx.len())); }
    let mut c = [0.0f64; 3];
    for &i in idx { let p = pts[i]; for k in 0..3 { c[k] += p[k]; } }
    for k in 0..3 { c[k] /= idx.len() as f64; } // idx.len() >= 3: the divisor is never zero
    let mut cov = [[0.0f64; 3]; 3];
    for &i in idx {
        let p = pts[i];
        let q = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        for a in 0..3 { for b in 0..3 { cov[a][b] += q[a] * q[b]; } }
    }
    for a in 0..3 { for b in 0..3 { cov[a][b] /= idx.len() as f64; } }
    let (lam, vecs) = jacobi_eig3(cov);
    // negative round-off eigenvalues of a positive-semidefinite covariance are clamped for this comparison only
    let (l1, l2, l3) = (lam[0].max(0.0), lam[1].max(0.0), lam[2].max(0.0));
    if l2 - l1 <= 1e-9 * l3 {
        return Err(format!("degenerate point set: the covariance's two smallest eigenvalues ({l1:.3e}, {l2:.3e}) do not separate (largest {l3:.3e}) — the points are collinear, coincident or otherwise without a unique plane"));
    }
    let mut normal = vecs[0]; // the smallest-eigenvalue eigenvector
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if !(len > 1e-12) { return Err(format!("degenerate point set: the smallest-eigenvalue eigenvector collapsed (norm {len:.3e})")); }
    normal = [normal[0] / len, normal[1] / len, normal[2] / len];
    if normal[2] < -1e-12 || (normal[2].abs() <= 1e-12 && normal[0] < 0.0) { normal = [-normal[0], -normal[1], -normal[2]]; }
    let d = -(normal[0] * c[0] + normal[1] * c[1] + normal[2] * c[2]);
    Ok((normal, d, c))
}

/// One plane fitted to raw points, with everything the register demands: the oriented unit normal, the
/// offset d, the centroid of the inliers, the inlier indices into the INPUT array, their share of the
/// finite points, the residual RMS about the fitted plane, the axis-aligned box of the inliers and the
/// bounding rectangle in the plane's own u/v axes (with its area).
#[derive(Debug, Clone)]
struct FittedPlane {
    normal: [f64; 3],
    d: f64,
    centroid: [f64; 3],
    inliers: Vec<usize>,
    rms_m: f64,
    share: f64,
    rect_u: (f64, f64),
    rect_v: (f64, f64),
    rect_area_m2: f64,
    axis_box: BoundingBox3D,
}

/// The full result of an extraction: the planes in extraction order, the point counts (non-finite points
/// are counted and excluded, said so), the leftover points, the effective inlier minimum, why the loop
/// stopped, and — when the remaining points are unfittable — the degeneracy evidence.
#[derive(Debug, Clone)]
struct PlaneExtraction {
    planes: Vec<FittedPlane>,
    finite: usize,
    nonfinite: usize,
    leftover: usize,
    effective_min_inliers: usize,
    stop_reason: String,
    degenerate_note: Option<String>,
}

/// Planes of a RAW point set (2026-12-11): RANSAC over `trials` three-point hypotheses per round, drawn
/// with the stated `Lcg` (Park–Miller, seed 20261211); the round's largest hypothesis is refined by a
/// least-squares plane (`ls_plane_fit`), its inliers are RE-COLLECTED by perpendicular distance
/// ≤ max_distance_m of the refined plane, and removed before the next round. Stops when `max_planes` is
/// reached, when fewer than `max(min_inlier_count, 3)` points remain (at least 3 non-collinear points
/// define a plane), when the best hypothesis falls below that minimum, or when the remaining set is
/// degenerate (reported in `degenerate_note`, never answered with a proxy). Non-finite points are counted
/// and excluded. The whole set is one cluster: the action carries no per-cluster points (the graph keeps
/// centroids and counts only), so shares are shares of the finite point set, stated in the result.
fn extract_planes_ransac_ls(points: &[[f64; 3]], max_distance_m: f64, min_inlier_count: usize, max_planes: usize, trials: usize) -> PlaneExtraction {
    let finite: Vec<usize> = (0..points.len()).filter(|&i| points[i].iter().all(|v| v.is_finite())).collect();
    let finite_total = finite.len();
    let nonfinite = points.len() - finite_total; // cannot underflow: the finite indices are a subset
    let ext_min = min_inlier_count.max(3);
    let mut left = finite; // input indices still unclaimed, in input order
    let mut rng = Lcg::new(Lcg::SEED);
    let mut planes: Vec<FittedPlane> = Vec::new();
    let mut stop_reason = String::new();
    let mut degenerate_note: Option<String> = None;
    if max_planes == 0 { stop_reason = "max_planes = 0 was given: no plane was requested".to_string(); }
    while planes.len() < max_planes && left.len() >= ext_min {
        // ── RANSAC round: the best three-point hypothesis of the remaining set ──
        let mut best: Option<([f64; 3], f64, usize)> = None;
        for _ in 0..trials {
            let t0 = rng.index_below(left.len());
            let t1 = rng.index_below(left.len());
            let t2 = rng.index_below(left.len());
            if t0 == t1 || t1 == t2 || t0 == t2 { continue; }
            let (pa, pb, pc) = (points[left[t0]], points[left[t1]], points[left[t2]]);
            let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
            let (cx, cy, cz) = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]);
            let len = (cx * cx + cy * cy + cz * cz).sqrt();
            if !(len > 1e-12) { continue; } // repeated or collinear triple
            let n = [cx / len, cy / len, cz / len];
            let dh = -(n[0] * pa[0] + n[1] * pa[1] + n[2] * pa[2]);
            let count = left.iter().filter(|&&i| (n[0] * points[i][0] + n[1] * points[i][1] + n[2] * points[i][2] + dh).abs() <= max_distance_m).count();
            if best.as_ref().map_or(true, |b| count > b.2) { best = Some((n, dh, count)); }
        }
        let Some((hn, hd, hcount)) = best else {
            stop_reason = format!("no valid three-point hypothesis in {trials} trials (every drawn triple was repeated or collinear)");
            if left.len() >= 3 {
                match ls_plane_fit(points, &left) {
                    Err(e) => degenerate_note = Some(e),
                    Ok(_) => degenerate_note = Some(format!("the remaining {} points admit a least-squares plane, but no non-collinear triple was drawn in {trials} trials", left.len())),
                }
            }
            break;
        };
        if hcount < ext_min {
            stop_reason = format!("the best remaining three-point plane holds {hcount} inliers, below the effective minimum {ext_min} (input min_inlier_count {min_inlier_count}; at least 3 points are needed to define a plane)");
            break;
        }
        // ── least-squares refinement of the winning hypothesis over its own inliers ──
        let hyp: Vec<usize> = left.iter().copied().filter(|&i| (hn[0] * points[i][0] + hn[1] * points[i][1] + hn[2] * points[i][2] + hd).abs() <= max_distance_m).collect();
        let (n2, d2) = match ls_plane_fit(points, &hyp) {
            Ok((n, d, _c)) => (n, d),
            Err(e) => {
                degenerate_note = Some(format!("the winning hypothesis's {hcount} inliers are unfittable: {e}"));
                stop_reason = "the least-squares refit found the winning inlier set degenerate".to_string();
                break;
            }
        };
        // ── inliers of the REFINED plane (perpendicular distance ≤ max_distance_m), then removal ──
        let in_pos: Vec<usize> = left.iter().enumerate().filter(|(_, &i)| (n2[0] * points[i][0] + n2[1] * points[i][1] + n2[2] * points[i][2] + d2).abs() <= max_distance_m).map(|(k, _)| k).collect();
        let count2 = in_pos.len();
        if count2 < ext_min {
            stop_reason = format!("after the least-squares refit the plane holds {count2} inliers, below the effective minimum {ext_min}");
            break;
        }
        let in_idx: Vec<usize> = in_pos.iter().map(|&k| left[k]).collect();
        let sum_sq: f64 = in_idx.iter().map(|&i| { let dd = n2[0] * points[i][0] + n2[1] * points[i][1] + n2[2] * points[i][2] + d2; dd * dd }).sum();
        let rms_m = (sum_sq / count2 as f64).sqrt(); // count2 >= 3: the divisor is never zero; sum_sq is a sum of squares, never negative
        let mut c = [0.0f64; 3];
        for &i in &in_idx { let p = points[i]; for k in 0..3 { c[k] += p[k]; } }
        for k in 0..3 { c[k] /= count2 as f64; }
        let share = count2 as f64 / finite_total as f64;
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &i in &in_idx { let p = points[i]; for a in 0..3 { lo[a] = lo[a].min(p[a]); hi[a] = hi[a].max(p[a]); } }
        let axis_box = BoundingBox3D { min: lo, max: hi, center: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] };
        // the plane's own axes: u from an axis far enough from the normal, v = normal × u
        let ax = if n2[0].abs() < 0.9 { [1.0f64, 0.0, 0.0] } else { [0.0f64, 1.0, 0.0] };
        let (ux, uy, uz) = (ax[1] * n2[2] - ax[2] * n2[1], ax[2] * n2[0] - ax[0] * n2[2], ax[0] * n2[1] - ax[1] * n2[0]);
        let ul = (ux * ux + uy * uy + uz * uz).sqrt();
        let u = if ul > 1e-12 { [ux / ul, uy / ul, uz / ul] } else { [0.0, 1.0, 0.0] }; // unreachable: the chosen axis is never parallel to the normal
        let (vx, vy, vz) = (n2[1] * u[2] - n2[2] * u[1], n2[2] * u[0] - n2[0] * u[2], n2[0] * u[1] - n2[1] * u[0]);
        let vl = (vx * vx + vy * vy + vz * vz).sqrt();
        let v = if vl > 1e-12 { [vx / vl, vy / vl, vz / vl] } else { [0.0, 0.0, 1.0] }; // unreachable: u is unit and perpendicular to the unit normal, so |v| = 1 up to round-off
        let (mut smin, mut smax, mut tmin, mut tmax) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for &i in &in_idx {
            let q = [points[i][0] - c[0], points[i][1] - c[1], points[i][2] - c[2]];
            let s = q[0] * u[0] + q[1] * u[1] + q[2] * u[2];
            let t = q[0] * v[0] + q[1] * v[1] + q[2] * v[2];
            smin = smin.min(s); smax = smax.max(s); tmin = tmin.min(t); tmax = tmax.max(t);
        }
        let rect_area_m2 = (smax - smin) * (tmax - tmin);
        planes.push(FittedPlane { normal: n2, d: d2, centroid: c, inliers: in_idx, rms_m, share, rect_u: (smin, smax), rect_v: (tmin, tmax), rect_area_m2, axis_box });
        let taken: std::collections::HashSet<usize> = in_pos.into_iter().collect();
        let mut at = 0usize;
        left.retain(|_| { let keep = !taken.contains(&at); at += 1; keep });
    }
    if stop_reason.is_empty() {
        stop_reason = if planes.len() >= max_planes {
            format!("the input's max_planes ({max_planes}) was reached")
        } else {
            format!("fewer than the minimum points remain ({} left; the effective minimum is {ext_min})", left.len())
        };
    }
    PlaneExtraction { planes, finite: finite_total, nonfinite, leftover: left.len(), effective_min_inliers: ext_min, stop_reason, degenerate_note }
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
    if input_json.is_empty() { eprintln!("Usage: depth_sensing --input '<json>'"); std::process::exit(1); }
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
            println!("{}", serde_json::json!({"success":false,"error":"No raw depth-sensing data provided — this call appears to be a text-only mention with no attached data file; real depth analysis requires an actual data file"}));
            std::process::exit(1);
        }
    }
    let input: DepthModalityAction = match serde_json::from_str(&input_json) {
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
        let a = results_as_analysis(DepthModalityOutput { success: true, mesh: Some(ReconstructedMesh::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.reconstructed_meshes.len(), 1);
        assert!(results_as_analysis(DepthModalityOutput { success: false, mesh: Some(ReconstructedMesh::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(DepthModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }

    // ── 2026-12-11: the plane-extraction primitives behind ExtractPlanes (register: centroid proxies) ──

    /// Park–Miller MINSTD, x ← 16807·x mod 2147483647, seed 20261211. First states derived by hand:
    /// 16807·20261211 = 340530173277 = 158·2147483647 + 1227757051 → x1 = 1227757051; then
    /// 16807·1227757051 = 20634912756157 = 9608·2147483647 + 1889875781 → x2 = 1889875781;
    /// 16807·1889875781 = 31763142251267 = 14790·2147483647 + 1859112137 → x3 = 1859112137;
    /// 16807·1859112137 = 31246097686559 = 14550·2147483647 + 210622709 → x4 = 210622709.
    /// The indices below 10 are the last digits: 1, 1, 7, 9.
    #[test]
    fn lcg_first_outputs_are_the_stated_ones() {
        let mut g = Lcg::new(Lcg::SEED);
        assert_eq!((0..4).map(|_| g.next_state()).collect::<Vec<u64>>(), vec![1227757051, 1889875781, 1859112137, 210622709]);
        let mut g = Lcg::new(Lcg::SEED);
        assert_eq!((0..4).map(|_| g.index_below(10)).collect::<Vec<usize>>(), vec![1, 1, 7, 9]);
    }

    /// diag(3, 1, 2): the largest off-diagonal is 0 < 1e-15, so no rotation runs and the eigen-pairs come
    /// out exact: (1, e_y), (2, e_z), (3, e_x) in ascending order.
    #[test]
    fn jacobi_eig3_on_a_diagonal_matrix_is_exact() {
        let (vals, vecs) = jacobi_eig3([[3.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 2.0]]);
        assert_eq!(vals, [1.0, 2.0, 3.0]);
        assert_eq!(vecs[0], [0.0, 1.0, 0.0]);
        assert_eq!(vecs[1], [0.0, 0.0, 1.0]);
        assert_eq!(vecs[2], [1.0, 0.0, 0.0]);
    }

    /// 100 points exactly on z = 0 (a 10×10 grid, coordinates exact in f64): the covariance is exactly
    /// diagonal (8.25, 8.25, 0), so the fitted normal is exactly +z (the stated orientation), d = 0, all
    /// 100 points are inliers, RMS = 0, share = 1, the bounding rectangle is 9 m × 9 m and nothing is left over.
    #[test]
    fn hundred_points_on_z0_give_one_plane_with_all_inliers() {
        let mut pts = Vec::new();
        for i in 0..10 { for j in 0..10 { pts.push([i as f64, j as f64, 0.0]); } }
        let ext = extract_planes_ransac_ls(&pts, 1e-6, 3, 4, 200);
        assert_eq!(ext.planes.len(), 1, "stop_reason: {}", ext.stop_reason);
        let p = &ext.planes[0];
        assert_eq!(p.normal, [0.0, 0.0, 1.0]);
        assert_eq!(p.d, 0.0);
        assert_eq!(p.inliers.len(), 100);
        assert_eq!(p.rms_m, 0.0);
        assert_eq!(p.share, 1.0);
        assert_eq!(p.rect_area_m2, 81.0);
        assert_eq!(ext.leftover, 0);
        assert_eq!(ext.nonfinite, 0);
        assert_eq!(ext.finite, 100);
        assert!(ext.degenerate_note.is_none());
    }

    /// A floor z = 0 (36 points) and a wall x = 5 (30 points, z from 0.1 so that no wall point lies in the
    /// floor): both are found, the floor first (36 > 30 inliers decides the RANSAC round); the wall's
    /// horizontal normal is oriented +x per the stated convention. Compared within 1e-9: the grid
    /// covariance's cross terms carry round-off, so the Jacobi rotations are tiny but not zero.
    #[test]
    fn two_perpendicular_planes_are_found_with_their_normals() {
        let mut pts = Vec::new();
        for i in 0..6 { for j in 0..6 { pts.push([i as f64 * 0.1, j as f64 * 0.1, 0.0]); } }
        for j in 0..6 { for k in 1..6 { pts.push([5.0, j as f64 * 0.1, k as f64 * 0.1]); } }
        let ext = extract_planes_ransac_ls(&pts, 1e-6, 3, 4, 500);
        assert_eq!(ext.planes.len(), 2, "stop_reason: {}", ext.stop_reason);
        let has_plane = |normal: [f64; 3], count: usize| ext.planes.iter().any(|p| p.inliers.len() == count && (0..3).all(|k| (p.normal[k] - normal[k]).abs() < 1e-9));
        assert!(has_plane([0.0, 0.0, 1.0], 36), "planes: {:?}", ext.planes.iter().map(|p| (p.normal, p.inliers.len())).collect::<Vec<_>>());
        assert!(has_plane([1.0, 0.0, 0.0], 30), "planes: {:?}", ext.planes.iter().map(|p| (p.normal, p.inliers.len())).collect::<Vec<_>>());
        assert_eq!(ext.leftover, 0);
    }

    /// Three collinear points (plus one non-finite, counted and excluded): no plane is fitted — the RANSAC
    /// round finds no non-collinear triple and the covariance's two smallest eigenvalues do not separate.
    /// Reported as degenerate, never answered with a proxy.
    #[test]
    fn three_collinear_points_are_reported_degenerate() {
        let pts = vec![[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0], [f64::NAN, 0.0, 0.0]];
        let ext = extract_planes_ransac_ls(&pts, 1e-6, 3, 4, 200);
        assert!(ext.planes.is_empty());
        assert_eq!(ext.nonfinite, 1);
        assert_eq!(ext.finite, 3);
        assert_eq!(ext.leftover, 3);
        let note = ext.degenerate_note.expect("collinear points are reported, never fitted");
        assert!(note.contains("collinear"), "note: {note}");
    }
}
