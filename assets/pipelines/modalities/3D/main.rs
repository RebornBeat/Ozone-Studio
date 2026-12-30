//! ThreeDEngine — Pipeline #109
//!
//! AGI-first 3D scene analysis, manipulation, and simulation engine.
//! Replaces and surpasses Blender, Gazebo, Isaac Sim, Isaac Lab, Webots.
//!
//! DESIGN PRINCIPLE: AGI-first, humans second. The pipeline operates fully
//! headlessly. UI rendering via Electron/React is additive, not required.
//!
//! BLENDER COVERAGE: Full Blender data hierarchy — scenes, collections,
//! objects, meshes, armatures, animations, physics, materials, compositing,
//! VSE, motion tracking, geometry nodes, drivers, NLA.
//!
//! SIMULATION DOMAINS:
//!   Robotics (URDF/MJCF), Manipulation, Autonomous Vehicles, Drones,
//!   Industrial Automation, Medical/Surgical, Biomechanics, Aerospace,
//!   Maritime/Underwater, Construction, Automotive, Soft Robotics.
//!
//! CROSS-LINKS:
//!   100 (Text)    → scene/object descriptions
//!   101 (Code)    → control scripts, shader code
//!   102 (Image)   → textures, renders, reference images
//!   104 (Video)   → motion capture reference, render output
//!   113 (Haptic)  → contact geometry
//!   114 (Thermal) → thermal simulation
//!   115 (Depth)   → depth→point cloud fusion
//!   117 (Geo)     → scene placed on geospatial map
//!   120 (CAD)     → parametric mesh generation
//!   121 (Kine)    → kinematic chains
//!   122 (Control) → robot control
//!   124 (Radar)   → radar point cloud → 3D scene
//!   125 (Sonar)   → acoustic 3D reconstruction
//!
//! STORAGE: ZSEI containers under /Modalities/ThreeD/

/// Byte-bounded prefix that never splits a UTF-8 character. A raw byte slice
/// panics when the cut lands inside a multi-byte character.
fn prefix_chars_safe(s: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
mod box_containment; // 2026-12-16: world-box containment between objects
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;
#[path = "../../shared/window_batch.rs"]
mod window_batch; // 2026-12-05: batches sized to the reading model's window, reply included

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

// Real readers + geometric relations (modality fork B, 2026-10-31; compiles since 2026-12-14 (built locally; was marked pending the build gate))
#[path = "../kinematics/bvh.rs"]
mod bvh;   // the kinematics modality's BVH reader, shared
mod glue;
mod readers;
mod mesh_study;
mod spatial;

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ThreeDModalityAction {
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): the NATIVE readers' geometry as arrays (every mesh of the file; glTF meshes placed by their first instancing node's world
    /// matrix, as StudyMesh does) — replaces trimesh loading in graph-mcp extractors/mesh.py. No face cap.
    ReadMesh { file_path: String },
    // ── ANALYSIS ──
    AnalyzeScene      { data: SceneDataSource,     extract_hierarchy: bool, extract_physics: bool, extract_animation: bool, extract_materials: bool },
    AnalyzeMesh       { data: MeshDataSource,       compute_normals: bool, compute_uv: bool, compute_topology: bool },
    /// what modeling guides teach a person to check, measured from the mesh: face-type shares, poles, edge-length uniformity, element quality, symmetry, proportions (mesh_study.rs)
    StudyMesh         { data: MeshDataSource },
    AnalyzeRig        { data: ArmatureDataSource,   extract_constraints: bool, extract_weights: bool },
    AnalyzeAnimation  { data: AnimationDataSource,  extract_fcurves: bool, extract_drivers: bool, extract_nla: bool },
    AnalyzePhysics    { data: PhysicsDataSource,    extract_rigid: bool, extract_soft: bool, extract_fluid: bool, extract_particles: bool },
    AnalyzeMaterials  { data: MaterialDataSource,   extract_node_tree: bool, extract_textures: bool },
    // ── GRAPH ──
    CreateGraph       { analysis: ThreeDAnalysisResult, project_id: u64, // 2026-12-03: judge nominated relationships; the host sets it
        #[serde(default)] judge: bool },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the same id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph       { graph_id: u64, #[serde(default)] judge: bool },
    UpdateGraph       { graph_id: u64, updates: Vec<SceneUpdate>, project_id: u64 },
    QueryGraph        { graph_id: u64, query: ThreeDGraphQuery },
    GetGraph          { graph_id: u64 },
    // ── SPATIAL ──
    ComputeSpatialRelationships { graph_id: u64, method: SpatialMethod },
    BuildSpatialIndex           { graph_id: u64, index_type: SpatialIndexType },
    // ── SIMULATION ──
    RunSimulation     { graph_id: u64, domain: SimulationDomain, frames: u32, headless: bool, cache_results: bool },
    BakePhysics       { graph_id: u64, simulation_type: PhysicsSimType, frame_start: u32, frame_end: u32 },
    StepSimulation    { graph_id: u64, delta_time_secs: f32 },
    // ── EXPORT ──
    ExportScene       { graph_id: u64, format: ThreeDExportFormat, options: ExportOptions },
    // ── GEOMETRY OPS ──
    ApplyModifier     { graph_id: u64, object_node_id: u64, modifier: ModifierType },
    BooleanOperation  { graph_id: u64, target_node_id: u64, tool_node_id: u64, operation: BooleanOp },
    ComputeLOD        { graph_id: u64, object_node_id: u64, lod_levels: u32 },
    // ── CROSS-MODAL ──
    LinkToModality    { graph_id: u64, target_modality: String, target_graph_id: u64, link_type: CrossModalLinkType },
    FusePointCloud    { graph_id: u64, source_modality: String, point_cloud_data: Vec<ExternalPoint3D> },
    // ── HOOKS / STREAMING ──
    TriggerSemanticHook { graph_id: u64, hook: ThreeDSemanticHook },
    StreamToUI          { graph_id: u64, session_id: String, render_mode: ViewportMode },
    HeadlessProcess     { graph_id: u64, operations: Vec<ThreeDHeadlessOp> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SceneDataSource {
    GLTF        { file_path: String, load_animations: bool, load_materials: bool },
    GLB         { file_path: String },
    OBJ         { file_path: String, mtl_path: Option<String> },
    FBX         { file_path: String },
    USD         { file_path: String, variant_set: Option<String> },
    USDA        { file_path: String },
    USDC        { file_path: String },
    USDZ        { file_path: String },
    Blend       { file_path: String, scene_name: Option<String> },
    DAE         { file_path: String },
    STL         { file_path: String, unit: LengthUnit },
    PLY         { file_path: String },
    URDF        { file_path: String, mesh_dir: Option<String> },
    MJCF        { file_path: String },
    SDF         { file_path: String },
    World       { file_path: String },    // Gazebo .world
    IsaacSimUSD { file_path: String, physics_scene: Option<String> },
    /// JSON manifest: describes a scene composed of multiple files
    ManifestJSON { manifest_path: String },
    /// Raw procedural: build scene from graph node data
    Procedural  { nodes: Vec<ProceduralNode> },
    /// Live streaming from a running simulator
    LiveStream  { endpoint: String, protocol: StreamProtocol },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProceduralNode {
    pub node_type: String,          // "mesh", "light", "camera", "empty", etc.
    pub name: String,
    pub transform: Transform4x4,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transform4x4 {
    pub matrix: [[f64; 4]; 4],
}

impl Default for Transform4x4 {
    fn default() -> Self {
        Self { matrix: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]}
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LengthUnit { #[default] Meters, Centimeters, Millimeters, Inches, Feet }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamProtocol { WebSocket, gRPC, SharedMemory, ZeroMQ, ROS2Topic }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MeshDataSource {
    FromFile      { file_path: String, object_name: Option<String> },
    FromGraph     { graph_id: u64, mesh_node_id: u64 },
    RawArrays     { vertices: Vec<[f32; 3]>, faces: Vec<[u32; 3]>, normals: Option<Vec<[f32; 3]>>, uvs: Option<Vec<[f32; 2]>> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ArmatureDataSource {
    FromFile  { file_path: String, armature_name: Option<String> },
    FromGraph { graph_id: u64, armature_node_id: u64 },
    URDF      { file_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AnimationDataSource {
    FromFile     { file_path: String, action_name: Option<String> },
    FromGraph    { graph_id: u64, action_node_id: u64 },
    BVH          { file_path: String },
    FBX          { file_path: String },
    AlembicCache { file_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PhysicsDataSource {
    FromGraph     { graph_id: u64 },
    URDFPhysics   { file_path: String },
    MJCFPhysics   { file_path: String },
    BlendPhysics  { file_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MaterialDataSource {
    FromGraph     { graph_id: u64, material_node_id: u64 },
    GLTF_PBR      { base_color: [f32; 4], metallic: f32, roughness: f32, emissive: [f32; 3] },
    TextureSet    { albedo: Option<String>, normal: Option<String>, roughness: Option<String>, metallic: Option<String>, ao: Option<String>, emissive: Option<String> },
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// How a vertex group weights a mesh
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct VertexWeights {
    pub vg_id: u64,
    pub mesh_id: u64,
    pub weighted_vertices: u64,
    pub mean_weight: Option<f32>,
}

/// A shader node that uses a texture
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ShaderTexture {
    pub shader_node_id: u64,
    pub texture_id: u64,
}

/// Two NLA tracks the source blends
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NlaBlend {
    pub track_a: u64,
    pub track_b: u64,
    pub blend_mode: String,
}

/// Ties a 3D source states that no other field carries
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThreeDStatedLinks {
    pub vertex_weights: Vec<VertexWeights>,
    pub shader_textures: Vec<ShaderTexture>,
    pub nla_blends: Vec<NlaBlend>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThreeDAnalysisResult {
    pub analysis_id: u64,
    pub source_format: String,
    pub source_path: Option<String>,

    // SCENE HIERARCHY
    pub scenes: Vec<SceneInfo>,
    pub collections: Vec<CollectionInfo>,
    pub objects: Vec<ObjectInfo>,

    // GEOMETRY
    pub meshes: Vec<MeshInfo>,
    pub curves: Vec<CurveInfo>,
    pub surfaces: Vec<SurfaceInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub metaballs: Vec<MetaballInfo>,
    pub grease_pencil_layers: Vec<GreasePencilLayerInfo>,

    // RIGGING
    pub armatures: Vec<ArmatureInfo>,
    pub bones: Vec<BoneInfo>,
    pub constraints: Vec<ConstraintInfo>,
    pub shape_keys: Vec<ShapeKeyInfo>,
    pub vertex_groups: Vec<VertexGroupInfo>,

    // ANIMATION
    pub actions: Vec<ActionInfo>,
    /// 2026-12-02: glTF animation channels `{name, channels: [{object_id, path}]}` and skin bindings `{object_id, skin, joint_object_ids}` as the file states them
    #[serde(default)]
    pub gltf_animations: Vec<serde_json::Value>,
    #[serde(default)]
    pub gltf_skins: Vec<serde_json::Value>,
    /// a BVH capture as read: joints, channels and every frame's values (units are the file's)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bvh_motion: Option<serde_json::Value>,
    pub fcurves: Vec<FCurveInfo>,
    pub drivers: Vec<DriverInfo>,
    pub nla_tracks: Vec<NLATrackInfo>,

    // MODIFIERS + GEOMETRY NODES
    pub modifiers: Vec<ModifierInfo>,
    pub geometry_node_trees: Vec<GeometryNodeTree>,

    // PHYSICS
    pub rigid_bodies: Vec<RigidBodyInfo>,
    pub soft_bodies: Vec<SoftBodyInfo>,
    pub cloth_sims: Vec<ClothSimInfo>,
    pub fluid_domains: Vec<FluidDomainInfo>,
    pub smoke_domains: Vec<SmokeDomainInfo>,
    pub particle_systems: Vec<ParticleSystemInfo>,
    pub hair_systems: Vec<HairSystemInfo>,
    pub force_fields: Vec<ForceFieldInfo>,
    pub dynamic_paint_surfaces: Vec<DynamicPaintInfo>,
    pub physics_caches: Vec<PhysicsCacheInfo>,

    // MATERIALS + SHADERS
    pub materials: Vec<MaterialInfo>,
    pub shader_nodes: Vec<ShaderNodeInfo>,
    pub textures: Vec<TextureInfo>,
    pub uv_maps: Vec<UVMapInfo>,

    // SCENE OBJECTS
    pub lights: Vec<LightInfo>,
    pub cameras: Vec<CameraInfo>,
    pub world: Option<WorldInfo>,
    pub speakers: Vec<SpeakerInfo>,

    // RENDER
    pub render_settings: Option<RenderSettingsInfo>,
    pub render_layers: Vec<RenderLayerInfo>,
    pub compositor_trees: Vec<CompositorNodeTree>,

    // VSE / MOTION TRACKING
    pub vse_strips: Vec<VSEStripInfo>,
    pub motion_tracks: Vec<MotionTrackInfo>,
    pub tracking_markers: Vec<TrackingMarkerInfo>,
    pub solved_cameras: Vec<SolvedCameraInfo>,

    // SPATIAL
    pub spatial_relationships: Vec<SpatialRelationship3D>,
    pub bounding_boxes: HashMap<String, BoundingBox3D>,  // object_name → AABB

    // CUSTOM PROPERTIES
    pub id_properties: Vec<IDPropertyInfo>,
    pub custom_attributes: Vec<CustomAttributeInfo>,
    pub libraries: Vec<LibraryInfo>,

    // METADATA
    pub unit_system: LengthUnit,
    pub frame_start: u32,
    pub frame_end: u32,
    pub fps: f32,
    pub up_axis: Axis,
    pub processing_notes: Vec<String>,
    /// fork H 2026-12-03
    #[serde(default)]
    pub stated_links: ThreeDStatedLinks,
}

// ── SCENE / COLLECTION / OBJECT ──────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SceneInfo {
    pub scene_id: u64, pub name: String,
    pub collection_ids: Vec<u64>,
    pub world_id: Option<u64>,
    pub frame_start: u32, pub frame_end: u32, pub fps: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CollectionInfo {
    pub collection_id: u64, pub name: String,
    pub parent_collection_id: Option<u64>,
    pub child_collection_ids: Vec<u64>,
    pub object_ids: Vec<u64>,
    pub hide_viewport: bool, pub hide_render: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ObjectInfo {
    pub object_id: u64, pub name: String,
    pub object_type: ObjectType,
    pub parent_id: Option<u64>,
    pub children_ids: Vec<u64>,
    pub data_id: Option<u64>,              // mesh/armature/etc. id
    pub transform: Transform4x4,
    pub location: [f64; 3],
    pub rotation_euler: [f64; 3],         // radians
    pub scale: [f64; 3],
    pub dimensions: [f64; 3],             // world-space bounding box size
    pub modifier_ids: Vec<u64>,
    pub material_ids: Vec<u64>,
    pub armature_id: Option<u64>,
    pub vertex_group_ids: Vec<u64>,
    pub shape_key_ids: Vec<u64>,
    pub rigid_body_id: Option<u64>,
    pub soft_body_id: Option<u64>,
    pub cloth_id: Option<u64>,
    pub fluid_id: Option<u64>,
    pub particle_system_ids: Vec<u64>,
    /// World-space axis-aligned box (computed from the mesh bounds and the cumulative node
    /// transform); None when the extent is unknown (never guessed).
    #[serde(default)]
    pub world_bbox: Option<BoundingBox3D>,
    pub visible: bool,
    pub custom_properties: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ObjectType {
    #[default] Empty, Mesh, Curve, Surface, Meta, Text, Volume, GreasePencil,
    Armature, Lattice, Empty_Object, Light, Camera, Speaker, LightProbe,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum Axis { X, Y, #[default] Z }

// ── MESH ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MeshInfo {
    pub mesh_id: u64, pub name: String,
    pub vertex_count: u32, pub edge_count: u32, pub face_count: u32, pub loop_count: u32,
    pub has_uvs: bool, pub uv_layer_count: u32,
    pub has_vertex_colors: bool, pub vertex_color_layer_count: u32,
    pub has_normals: bool, pub has_custom_normals: bool,
    pub shape_key_count: u32,
    pub vertex_group_count: u32,
    pub is_manifold: bool,
    pub has_non_manifold_edges: bool,
    pub polygon_type: PolygonType,
    pub bounding_box: BoundingBox3D,
    pub surface_area: f64,
    pub volume: Option<f64>,              // only valid for closed manifold meshes
    pub uv_maps: Vec<String>,
    pub custom_attributes: Vec<CustomAttributeInfo>,
    pub shapekey_names: Vec<String>,
    pub vertex_group_names: Vec<String>,
    /// Why a metric is absent (honesty rule: absent with a reason, not defaulted).
    #[serde(default)]
    pub metrics_absent: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PolygonType { #[default] Triangles, Quads, Mixed, NGons }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BoundingBox3D {
    pub min: [f64; 3], pub max: [f64; 3],
    pub center: [f64; 3], pub size: [f64; 3],
}

// ── CURVE / SURFACE / META / VOLUME ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CurveInfo {
    pub curve_id: u64, pub name: String,
    pub spline_type: SplineType, pub spline_count: u32,
    pub is_3d: bool, pub fill_mode: CurveFillMode,
    pub bevel_depth: f64, pub extrude_depth: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SplineType { #[default] Bezier, NURBS, Poly }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CurveFillMode { #[default] None, Front, Back, Both }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SurfaceInfo {
    pub surface_id: u64, pub name: String,
    pub degree_u: u32, pub degree_v: u32,
    pub control_point_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VolumeInfo {
    pub volume_id: u64, pub name: String,
    pub grid_names: Vec<String>,
    pub voxel_size: f64,
    pub file_path: Option<String>,     // OpenVDB file
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetaballInfo {
    pub meta_id: u64, pub name: String,
    pub element_count: u32,
    pub resolution: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GreasePencilLayerInfo {
    pub layer_id: u64, pub name: String,
    pub frame_count: u32, pub stroke_count: u32,
    pub opacity: f32, pub blend_mode: String,
}

// ── RIGGING ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArmatureInfo {
    pub armature_id: u64, pub name: String,
    pub bone_count: u32,
    pub bone_ids: Vec<u64>,
    pub pose_bone_ids: Vec<u64>,
    pub edit_mode_matrix: Transform4x4,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BoneInfo {
    pub bone_id: u64, pub name: String,
    pub parent_bone_id: Option<u64>,
    pub children_ids: Vec<u64>,
    pub head: [f64; 3],
    /// absent when the source states no tail (a joint is a point)
    pub tail: Option<[f64; 3]>,
    pub roll_rad: Option<f64>, pub length: Option<f64>,
    pub is_deform: bool, pub use_connect: bool,
    pub bone_matrix: Transform4x4,         // bone-space matrix
    pub pose_matrix: Option<Transform4x4>, // current pose
    pub constraint_ids: Vec<u64>,
    pub custom_shape_id: Option<u64>,
    pub envelope_distance: f64,
    pub envelope_weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConstraintInfo {
    pub constraint_id: u64, pub name: String,
    pub constraint_type: ConstraintType,
    pub owner_bone_id: Option<u64>,
    pub owner_object_id: Option<u64>,
    pub target_object_id: Option<u64>,
    pub target_bone_name: Option<String>,
    pub influence: f32,
    pub mute: bool,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ConstraintType {
    #[default] CopyLocation, CopyRotation, CopyScale, CopyTransforms,
    LimitLocation, LimitRotation, LimitScale, LimitDistance,
    IK, SplineIK, PoleTarget, StretchTo, TrackTo, DampedTrack, LockedTrack,
    ClampTo, ChildOf, Floor, FollowPath, FollowTrack, ObjectSolver,
    RotateLike, ShrinkWrap, ActionConstraint, Pivot, RigidBodyJoint, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShapeKeyInfo {
    pub shapekey_id: u64, pub name: String,
    pub reference_key: bool,
    pub relative_to_id: Option<u64>,
    pub value: f32, pub min_value: f32, pub max_value: f32,
    pub driver_id: Option<u64>,
    pub vertex_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VertexGroupInfo {
    pub vg_id: u64, pub name: String,
    pub vertex_count: u32,
    pub bone_deform: bool,
    pub associated_bone_name: Option<String>,
}

// ── ANIMATION ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActionInfo {
    pub action_id: u64, pub name: String,
    pub fcurve_count: u32,
    pub frame_range: (f32, f32),
    pub fcurve_ids: Vec<u64>,
    pub id_root: String,                   // "OBJECT", "ARMATURE", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FCurveInfo {
    pub fcurve_id: u64,
    pub data_path: String,                 // "location[0]", "pose.bones[\"Hip\"].rotation_euler[2]"
    pub array_index: u32,
    pub keyframe_count: u32,
    pub frame_range: (f32, f32),
    pub interpolation_type: InterpolationType,
    pub extrapolation: ExtrapolationType,
    pub keyframe_ids: Vec<u64>,
    pub modifier_types: Vec<String>,       // "CYCLES", "NOISE", "LIMITS", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum InterpolationType { #[default] Bezier, Linear, Constant, Back, Bounce, Elastic, Expo, Quad, Quart, Quint, Sine }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ExtrapolationType { #[default] Constant, Linear, Cyclic, CyclicWithOffset, OscillatingCyclic }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DriverInfo {
    pub driver_id: u64,
    pub data_path: String,
    pub driver_type: DriverType,
    pub expression: Option<String>,        // Python expression (if type=SCRIPTED)
    pub variables: Vec<DriverVariable>,
    pub use_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DriverType { #[default] Averaged, Sum, Min, Max, Scripted }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DriverVariable {
    pub name: String,
    pub variable_type: String,             // "SINGLE_PROP", "TRANSFORMS", "LOC_DIFF", "ROTATION_DIFF"
    pub target_object: Option<String>,
    pub target_bone: Option<String>,
    pub target_property: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NLATrackInfo {
    pub track_id: u64, pub name: String,
    pub object_id: u64,
    pub mute: bool, pub solo: bool,
    pub strip_count: u32,
    pub strips: Vec<NLAStripInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NLAStripInfo {
    pub strip_id: u64, pub name: String,
    pub action_id: u64,
    pub frame_start: f32, pub frame_end: f32,
    pub action_frame_start: f32, pub action_frame_end: f32,
    pub scale: f32, pub repeat: f32,
    pub blend_type: String,               // "REPLACE", "ADD", "MULTIPLY", etc.
    pub influence: f32,
}

// ── MODIFIERS + GEOMETRY NODES ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModifierInfo {
    pub modifier_id: u64, pub name: String,
    pub modifier_type: ModifierType,
    pub show_viewport: bool, pub show_render: bool, pub apply_on_spline: bool,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ModifierType {
    #[default] Armature, Array, Bevel, Boolean, Build, Cast, Cloth,
    Collision, Curve, DataTransfer, Decimate, Displace, DynamicPaint,
    EdgeSplit, ExplodeModifier, Fluid, Hook, Laplacian_Deform, Laplacian_Smooth,
    Lattice, MeshDeform, Mirror, Multires, NormalEdit, Particles, Remesh,
    Screw, Shrinkwrap, SimpleDeform, Smooth, Solidify, Subdivision,
    Surface_Deform, Triangulate, UV_Project, UV_Warp, Vertex_WeightEdit,
    Warp, Wave, Weighted_Normal, Weld, Wireframe, GeometryNodes,
    GreasePencil_Armature, GreasePencil_Dash, GreasePencil_Lattice,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeometryNodeTree {
    pub tree_id: u64, pub name: String,
    pub input_count: u32, pub output_count: u32,
    pub node_count: u32,
    pub group_nodes: Vec<String>,
    pub uses_fields: bool,
    pub summary: String,
}

// ── PHYSICS ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RigidBodyInfo {
    pub rb_id: u64, pub object_id: u64,
    pub body_type: RigidBodyType,
    pub mass: f64, pub friction: f64, pub restitution: f64,
    pub collision_shape: CollisionShape,
    pub collision_margin: f64,
    pub kinematic: bool, pub ghost: bool,
    pub linear_damping: f64, pub angular_damping: f64,
    pub linear_velocity: [f64; 3], pub angular_velocity: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RigidBodyType { #[default] Active, Passive }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CollisionShape {
    #[default] Box, Sphere, Capsule, Cylinder, Cone, Convex_Hull, Mesh,
    Compound, Concave_Mesh,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoftBodyInfo {
    pub sb_id: u64, pub object_id: u64,
    pub total_mass: f64, pub mass_stiffness: f64,
    pub friction: f64,
    pub edge_stiffness: f64, pub pull_stiffness: f64, pub push_stiffness: f64,
    pub bend_stiffness: f64,
    pub use_goal: bool, pub goal_stiffness: f64,
    pub aerodynamics: f64,
    pub self_collision: bool, pub self_repulsion_stiffness: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClothSimInfo {
    pub cloth_id: u64, pub object_id: u64,
    pub vertex_mass: f64,
    pub tension_stiffness: f64, pub compression_stiffness: f64,
    pub shear_stiffness: f64, pub bending_stiffness: f64,
    pub air_damping: f64, pub internal_friction: f64,
    pub use_pressure: bool, pub target_volume: f64,
    pub self_collision_enabled: bool, pub collision_distance: f64,
    pub vertex_group_mass: Option<String>,
    pub vertex_group_structural: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FluidDomainInfo {
    pub fluid_id: u64, pub object_id: u64,
    pub fluid_type: FluidType,
    pub resolution: u32,
    pub cache_path: Option<String>,
    pub gravity: [f64; 3],
    pub viscosity: f64, pub vorticity: f64,
    pub timestep_min: f64, pub timestep_max: f64,
    pub surface_subdivisions: u32,
    pub particle_radius: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FluidType { #[default] Domain, Flow, Effector }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SmokeDomainInfo {
    pub smoke_id: u64, pub object_id: u64,
    pub resolution: u32, pub amplification: u32,
    pub density: f64, pub temperature: f64, pub heat: f64,
    pub use_high_resolution: bool,
    pub noise_type: String,
    pub cache_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParticleSystemInfo {
    pub ps_id: u64, pub object_id: u64, pub name: String,
    pub particle_type: ParticleType,
    pub count: u32,
    pub seed: u32,
    pub lifetime: f32, pub lifetime_random: f32,
    pub frame_start: f32, pub frame_end: f32,
    pub emit_from: String,                 // "FACE", "VOLUME", "EDGE", "VERT"
    pub use_advanced_hair: bool,
    pub physics_type: ParticlePhysics,
    pub render_type: ParticleRenderType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ParticleType { #[default] Emitter, Hair, Reactor }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ParticlePhysics { #[default] Newton, Keyed, Boids, Fluid }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ParticleRenderType { #[default] Path, Object, Collection, Billboard }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HairSystemInfo {
    pub hair_id: u64, pub object_id: u64, pub name: String,
    pub strand_count: u32, pub strand_steps: u32,
    pub length: f64, pub radius_scale: f64,
    pub use_close_tip: bool,
    pub material_slot: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ForceFieldInfo {
    pub ff_id: u64, pub object_id: u64,
    pub field_type: ForceFieldType,
    pub strength: f64, pub flow: f64,
    pub noise: f64, pub seed: u32,
    pub falloff_type: String,
    pub min_distance: f64, pub max_distance: f64,
    pub use_2d: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ForceFieldType {
    #[default] None, Force, Wind, Vortex, Magnetic, Harmonic, Charge,
    Lennard_Jones, Texture, Curve, Boid, Turbulence, Drag, Smoke,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DynamicPaintInfo {
    pub dp_id: u64, pub object_id: u64,
    pub canvas: bool, pub brush: bool,
    pub output_type: String,
    pub bake_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PhysicsCacheInfo {
    pub cache_id: u64, pub name: String,
    pub physics_type: PhysicsSimType,
    pub frame_start: u32, pub frame_end: u32,
    pub is_baked: bool, pub cache_path: Option<String>,
    pub compression_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhysicsSimType { #[default] RigidBody, SoftBody, Cloth, Fluid, Smoke, Particles, Hair }

// ── MATERIALS ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaterialInfo {
    pub material_id: u64, pub name: String,
    pub use_nodes: bool,
    pub base_color: [f32; 4],
    pub metallic: f32, pub roughness: f32, pub specular: f32,
    pub alpha: f32, pub blend_mode: String,
    pub shadow_mode: String,
    pub emission: [f32; 3], pub emission_strength: f32,
    pub ior: f32, pub transmission: f32, pub subsurface: f32,
    pub node_tree_id: Option<u64>,
    pub texture_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShaderNodeInfo {
    pub node_id: u64, pub name: String,
    pub node_type: String,                 // "ShaderNodeBsdfPrincipled", "ShaderNodeTexImage", etc.
    pub location: [f32; 2],
    pub inputs: Vec<NodeSocket>,
    pub outputs: Vec<NodeSocket>,
    pub links_from: Vec<u64>,             // node_ids this connects from
    pub links_to: Vec<u64>,              // node_ids this connects to
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NodeSocket {
    pub name: String,
    pub socket_type: String,
    pub default_value: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TextureInfo {
    pub texture_id: u64, pub name: String,
    pub texture_type: TextureType,
    pub image_path: Option<String>,
    pub width: u32, pub height: u32,
    pub color_space: String,
    pub interpolation: String,
    pub extension: String,               // "REPEAT", "CLIP", "CLIP_CUBE", "EXTEND"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TextureType { #[default] Image, Noise, Musgrave, Wave, Voronoi, Magic, Checker, Gradient }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UVMapInfo {
    pub uv_id: u64, pub name: String,
    pub mesh_id: u64,
    pub layer_index: u32,
    pub is_active_render: bool,
    pub is_active: bool,
}

// ── LIGHTS / CAMERAS / WORLD ──────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LightInfo {
    pub light_id: u64, pub name: String, pub object_id: u64,
    pub light_type: LightType,
    pub energy: f64, pub color: [f32; 3],
    pub radius: f64,
    pub spot_angle: f64, pub spot_blend: f64,
    pub cast_shadow: bool, pub shadow_soft_size: f64,
    pub use_custom_distance: bool, pub cutoff_distance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LightType { #[default] Point, Sun, Spot, Area }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CameraInfo {
    pub camera_id: u64, pub name: String, pub object_id: u64,
    pub camera_type: CameraType,
    pub focal_length: f64, pub sensor_width: f64, pub sensor_height: f64,
    pub fov_horizontal: f64, pub fov_vertical: f64,
    pub clip_start: f64, pub clip_end: f64,
    pub dof_object: Option<u64>,
    pub dof_distance: f64, pub dof_aperture: f64,
    pub shift_x: f64, pub shift_y: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CameraType { #[default] Perspective, Orthographic, Panoramic }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WorldInfo {
    pub world_id: u64, pub name: String,
    pub background_type: String,          // "SKY_TEXTURE", "ENVIRONMENT_TEXTURE", "COLOR"
    pub background_color: [f32; 3],
    pub background_strength: f32,
    pub use_nodes: bool,
    pub mist_start: f64, pub mist_depth: f64,
    pub ambient_color: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpeakerInfo {
    pub speaker_id: u64, pub name: String, pub object_id: u64,
    pub sound_path: Option<String>,
    pub volume: f32, pub pitch: f32,
    pub min_distance: f64, pub max_distance: f64,
    pub attenuation: f64,
}

// ── RENDER / COMPOSITOR / VSE / MOTION TRACK ─────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RenderSettingsInfo {
    pub engine: String,                    // "CYCLES", "BLENDER_EEVEE", "BLENDER_WORKBENCH"
    pub resolution_x: u32, pub resolution_y: u32, pub resolution_percentage: u32,
    pub samples: u32, pub preview_samples: u32,
    pub frame_start: u32, pub frame_end: u32, pub fps: f32,
    pub output_path: Option<String>,
    pub output_format: String,
    pub color_mode: String,
    pub film_transparent: bool,
    pub use_motion_blur: bool,
    pub use_denoising: bool,
    pub tile_x: u32, pub tile_y: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RenderLayerInfo {
    pub layer_id: u64, pub name: String,
    pub scene_name: String,
    pub use_solid: bool, pub use_strand: bool,
    pub samples: u32,
    pub passes: Vec<String>,              // "COMBINED", "Z", "NORMAL", "DIFFUSE_COLOR", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CompositorNodeTree {
    pub tree_id: u64,
    pub node_count: u32,
    pub input_nodes: Vec<String>,
    pub output_nodes: Vec<String>,
    pub render_layers: Vec<String>,
    pub file_outputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VSEStripInfo {
    pub strip_id: u64, pub name: String,
    pub strip_type: VSEStripType,
    pub channel: u32,
    pub frame_start: u32, pub frame_end: u32,
    pub source_path: Option<String>,
    pub mute: bool, pub lock: bool,
    pub blend_type: String,
    pub transform: VSETransform,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VSEStripType { #[default] Movie, Image, Sound, Scene, Text, Color, Mask, Meta, Multicam }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VSETransform { pub offset_x: f32, pub offset_y: f32, pub scale_x: f32, pub scale_y: f32, pub rotation: f32 }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MotionTrackInfo {
    pub track_id: u64, pub name: String,
    pub clip_name: String,
    pub marker_count: u32,
    pub error: f64,                        // reprojection error in pixels
    pub is_enabled: bool,
    pub pattern_size: [u32; 2],
    pub search_size: [u32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrackingMarkerInfo {
    pub marker_id: u64, pub track_id: u64,
    pub frame: u32,
    pub position: [f32; 2],               // normalized image space
    pub is_enabled: bool, pub is_tracked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SolvedCameraInfo {
    pub camera_id: u64, pub name: String,
    pub frame_count: u32,
    pub reprojection_error: f64,
    pub focal_length: f64,
    pub k1: f64, pub k2: f64, pub k3: f64, // lens distortion
}

// ── SPATIAL / CUSTOM ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpatialRelationship3D {
    pub object_a: String, pub object_b: String,
    pub relationship_type: SpatialRelType,
    pub distance: Option<f64>,
    pub contact_area: Option<f64>,
    pub overlap_volume: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SpatialRelType {
    #[default] Adjacent, Contains, Above, Below, LeftOf, RightOf, InFrontOf, Behind,
    Intersects, Overlaps, Touches, Far, Near, Supports, SymmetricalTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IDPropertyInfo {
    pub prop_id: u64, pub owner_type: String, pub owner_name: String,
    pub name: String, pub value: serde_json::Value, pub prop_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomAttributeInfo {
    pub attr_id: u64, pub name: String, pub domain: String, pub data_type: String,
    pub mesh_name: Option<String>, pub element_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryInfo {
    pub lib_id: u64, pub name: String, pub filepath: String,
    pub packed: bool, pub version: u32,
}

// ── SIMULATION DOMAIN / EXPORT ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SimulationDomain {
    #[default] Robotics, Manipulation, AutonomousVehicles, Drones,
    IndustrialAutomation, MedicalSurgical, Biomechanics, Aerospace,
    Maritime, Construction, Automotive, SoftRobotics,
    FluidDynamics, ClothSimulation, ParticleEffect, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThreeDExportFormat {
    GLTF { separate_textures: bool }, GLB,
    OBJ { include_materials: bool, triangulate: bool },
    FBX { use_armature_deform_only: bool },
    USD { export_textures: bool }, USDA, USDC, USDZ,
    STL { ascii: bool, use_scene_unit: bool },
    PLY { use_normals: bool, use_colors: bool },
    URDF { mesh_format: String, generate_joint_limits: bool },
    MJCF { include_textures: bool },
    AlembicCache { use_global_frame: bool, export_hair: bool, export_particles: bool },
    IsaacSimUSD { include_physics: bool, include_sensors: bool },
    BlenderManifest,
    NumpyArrays { include_normals: bool, include_uvs: bool },
    PointCloud { format: PointCloudFormat },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PointCloudFormat { XYZ, PCD, PLY, LAS }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExportOptions {
    pub apply_modifiers: bool,
    pub triangulate: bool,
    pub apply_transform: bool,
    pub export_selected_only: bool,
    pub include_custom_properties: bool,
    pub use_scene_unit: bool,
    pub up_axis: Axis,
    pub forward_axis: Axis,
    pub scale_factor: f64,
}

// ── MODIFIERS ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ModifierType2 { // distinguished from enum ModifierType above
    Subdivision { levels: u32, render_levels: u32, use_catmull_clark: bool },
    Armature { object: String, use_deform_preserve_volume: bool, use_vertex_groups: bool },
    Boolean { operand_type: String, solver: String },
    Array { count: u32, fit_type: String },
    Mirror { use_x: bool, use_y: bool, use_z: bool, merge_threshold: f64 },
    Decimate { ratio: f32, decimate_type: String },
    Bevel { width: f64, segments: u32, limit_method: String },
    Solidify { thickness: f64, offset: f64 },
    Remesh { mode: String, octree_depth: u32, scale: f32 },
    Weld { merge_threshold: f64 },
    GeometryNodes { node_group_name: String },
    Custom { type_name: String, params: HashMap<String, serde_json::Value> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BooleanOp { Union, Difference, Intersect }

// ── SPATIAL INDEX / METHOD ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpatialMethod { BoundingBox, ConvexHull, MeshDistance, CenterOfMass }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpatialIndexType { Octree, BVH, KDTree }

// ── CROSS-MODAL ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CrossModalLinkType {
    DescribedByText,         // text describes this scene/object
    ImplementedInCode,       // code controls this object
    VisualizedAsImage,       // image texture applied to object
    ParametricGeneratesMesh, // CAD (120) generated this mesh
    KinematicChainOf,        // kinematics (121) chain maps to rig
    ControlledBy,            // control system (122) commands this object
    FusedFromRadar,          // radar (124) point cloud became this geometry
    FusedFromSonar,          // sonar (125) acoustic 3D → geometry
    ThermalSurface,          // thermal (114) data mapped to surface
    HapticContact,           // haptic (113) contact geometry
    GeoReferenced,           // placed in geospatial (117) context
    DepthFused,              // depth (115) scan → geometry
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExternalPoint3D { pub x: f32, pub y: f32, pub z: f32, pub intensity: Option<f32> }

// ── SCENE UPDATE / HEADLESS ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SceneUpdate {
    MoveObject   { object_node_id: u64, new_transform: Transform4x4 },
    AddObject    { object: ObjectInfo },
    RemoveObject { object_node_id: u64 },
    UpdateMaterial { object_node_id: u64, material_info: MaterialInfo },
    UpdatePhysicsState { object_node_id: u64, velocity: [f64; 3], angular_velocity: [f64; 3] },
    SetBonePose  { armature_node_id: u64, bone_name: String, transform: Transform4x4 },
    SetShapeKey  { object_node_id: u64, shapekey_name: String, value: f32 },
    AddConstraint { bone_node_id: u64, constraint: ConstraintInfo },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThreeDHeadlessOp {
    RecomputeNormals { mesh_node_id: u64 },
    ApplyModifiers   { object_node_id: u64 },
    BakePhysics      { start_frame: u32, end_frame: u32 },
    ExportToFormat   { format: ThreeDExportFormat, path: String },
    ComputeSpatial,
    CrossFuseDepth   { depth_data: Vec<ExternalPoint3D> },
    CrossFuseRadar   { radar_graph_id: u64 },
    SolveIK          { armature_node_id: u64, target_positions: HashMap<String, [f64; 3]> },
}

// ── QUERY / HOOKS / DISPLAY ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThreeDGraphQuery {
    NodeDetail           { node_id: u64 },
    ObjectsByType        { object_type: String },
    SpatialNeighbors     { object_node_id: u64, radius_m: f64 },
    PhysicsObjects,
    AnimatedObjects,
    MaterialsUsed,
    CrossModalLinks      { node_id: u64 },
    BoneHierarchy        { armature_node_id: u64 },
    ConstraintChain      { bone_node_id: u64 },
    PhysicsCaches,
    AGIActivity,
    AllNodes, AllEdges,
    ObjectTransform      { object_node_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThreeDSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ViewportMode { Solid, Wireframe, Material, Rendered, Graph, Spatial }

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum ThreeDNodeType {
    /// One supplied analysis item with no typed node of its own (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] Scene, Collection, Object, Mesh, Vertex, Edge, Face, Loop,
    Curve, Spline, Surface, Metaball, Volume, GreasePencilLayer,
    Armature, Bone, Constraint, ShapeKey, VertexGroup, Lattice,
    Action, FCurve, Keyframe, Driver, NLATrack, NLAStrip,
    Modifier, GeometryNodes,
    RigidBody, SoftBody, Cloth, FluidDomain, SmokeDomain,
    ParticleSystem, Hair, ForceField, DynamicPaint, PhysicsCache,
    Material, ShaderNode, Texture, Image, UVMap,
    Light, Camera, World, FreestyleLineStyle,
    CompositorNodeTree, CompositorNode, RenderLayer, RenderPass,
    VSEStrip, MotionTrack, TrackingMarker, SolvedCamera,
    Sound, Speaker,
    IDProperty, Library, CustomAttribute,
    SpatialRelationshipNode, BoundingBoxNode,
    CrossModalRef,              // placeholder node for cross-modal links
    /// fork H 2026-12-03: an F-curve modifier
    AnimationModifier,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThreeDGraphNode {
    pub node_id: u64,
    pub node_type: ThreeDNodeType,
    pub content: String,

    // 3D-SPECIFIC PAYLOAD
    pub transform: Option<Transform4x4>,
    pub location: Option<[f64; 3]>,
    pub dimensions: Option<[f64; 3]>,
    pub bounding_box: Option<BoundingBox3D>,
    /// Geometry in the shared layer (docs/SPATIAL_GEOMETRY_LAYER.md): {frame,kind,min,max}.
    #[serde(default)]
    pub geom: Option<serde_json::Value>,
    pub frame_range: Option<(f32, f32)>,
    pub physics_type: Option<String>,
    pub mass: Option<f64>,
    pub is_deform_bone: Option<bool>,
    pub influence: Option<f32>,
    pub material_name: Option<String>,
    pub source_id: Option<u64>,             // ID in the analysis result
    // Set by `UpdateGraph` since 2026-12-06 — the node had no place for any of them, so they were counted and not stored: a shape
    // key's value, a bone's applied pose, an object's velocities. None when never set.
    #[serde(default)]
    pub value: Option<f32>,
    #[serde(default)]
    pub pose_transform: Option<Transform4x4>,
    #[serde(default)]
    pub velocity: Option<[f64; 3]>,
    #[serde(default)]
    pub angular_velocity: Option<[f64; 3]>,
    // The points of a fused point-cloud node since 2026-12-06 (they were dropped and only their count kept in a text). Empty on
    // every other node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<ExternalPoint3D>,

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
pub enum ThreeDEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, ParentOf, ChildOf, InCollection, BelongsToScene,

    // ── RIGGING ──
    Deforms,                // armature/bone deforms mesh
    BoundTo,                // vertex group bound to bone
    Constrains,             // constraint applied between bones/objects
    ShapeKeyAffects,        // shape key deforms mesh
    VertexGroupWeights,     // vertex group determines deformation weight
    DrivenBy,              // property is driven by driver

    // ── ANIMATION ──
    Animates,               // action animates object/bone
    Drives,                 // driver drives fcurve
    KeyframeAt,             // keyframe at frame N
    NLABlends,              // NLA strip blends action
    ModifiesAnimation,      // noise/cycles modifier on fcurve

    // ── PHYSICS ──
    HasRigidBody, HasSoftBody, HasCloth, HasFluid,
    CollidesWith,           // collision between rigid bodies
    InfluencedByForce,      // object influenced by force field
    Simulates,              // simulation cache covers this object
    CachedAs,               // physics cached to file

    // ── MATERIALS / SHADERS ──
    HasMaterial,            // object has material in slot
    HasModifier,            // object has modifier applied
    TextureUses,            // shader node uses texture
    ShaderConnectsTo,       // shader output → shader input
    UVLayerOf,              // UV map belongs to mesh

    // ── SPATIAL ──
    Above, Below, InFrontOf, Behind, LeftOf, RightOf,
    NearTo, Intersects, Supports, SymmetricalTo,
    ContainedIn3D, SpatiallyAdjacentTo,

    // ── CROSS-MODAL ──
    DescribedByText,         // text (100) describes this object
    ImplementedInCode,       // code (101) controls this
    VisualizedAsImage,       // image (102) is applied as texture
    ParametricGeneratesMesh, // CAD (120) generated this geometry
    ExportsToURDF,           // this scene exported to URDF for robotics
    ExportsToMJCF,           // exported to MJCF
    SoundDescribes,          // speaker/sound associated with object
    KinematicChainOf,        // kinematics (121) chain
    ControlledBy,            // control system (122) commands this
    FusedFromDepth,          // depth sensor (115) data
    FusedFromRadar,          // radar (124) 3D
    FusedFromSonar,          // sonar (125) 3D
    FusedFromSensor,         // a point cloud from any other sensor; the sensor is stated in the edge's properties (2026-12-06)
    ThermalSurface,          // thermal (114) data
    HapticContact,           // haptic (113) contact
    GeoReferenced,           // geospatial (117) placement
    MaterialFrom126,         // hyperspectral (126) material identification

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    PartOf, FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom,
    SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThreeDGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: ThreeDEdgeType,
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
pub struct ThreeDGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<ThreeDGraphNode>,
    pub edges: Vec<ThreeDGraphEdge>,
    pub root_node_id: u64,
    /// Up axis the graph's world frame uses ("X"|"Y"|"Z"); None when unknown.
    #[serde(default)]
    pub up_axis: Option<String>,
    pub state: GraphStateType,
    pub state_history: Vec<GraphStateTransition>,
    pub created_at: String, pub updated_at: String,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    #[serde(default)]
    pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>,
    #[serde(default)]
    pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThreeDModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<ThreeDGraph>,
    pub analysis: Option<ThreeDAnalysisResult>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
    pub simulation_frames: Option<u32>,
    pub spatial_index_built: Option<bool>,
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
    /// Computed by geometry (world-space boxes), not inferred by a model.
    ComputedFromGeometry,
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


    /// ZSEI CONTAINER PERSISTENCE (revival, 2026-09-28 — the image/text/math
    /// pattern): the 3D graph becomes a real ModalityGraph container under
    /// the project, content at graphs/3d_graph_<id>.json (B0 path
    /// convention). The internal nanoid file store stays for
    /// load_graph/save_graph round-trips; the container is the graph-facing
    /// truth.
    async fn persist_zsei(&self, g: &ThreeDGraph, project_id: u64) -> Result<u64, String> {
        let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
        let keywords: Vec<String> = {
            let mut k: Vec<String> = g.nodes.iter()
                .filter(|n| n.node_type == ThreeDNodeType::Object)
                .filter_map(|n| n.keywords.first().cloned())
                .collect();
            k.sort(); k.dedup();
            if k.is_empty() { k.push("3d".into()); }
            // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
            k
        };
        let obj_count = g.nodes.iter().filter(|n| n.node_type == ThreeDNodeType::Object).count();
        let container = serde_json::json!({
            "global_state": {"container_id": 0, "parent_id": project_id, "child_ids": [], "child_count": 0, "version": 1},
            "local_state": {
                "metadata": {
                    "container_type": "ModalityGraph", "modality": "ThreeD",
                    "created_at": 0, "updated_at": 0,
                    "provenance": "3d-pipeline", "permissions": 0, "owner_id": 0,
                    "name": format!("3D graph ({} nodes, {} objects, {} edges)", g.nodes.len(), obj_count, g.edges.len()),
                    "materialized_path": null
                },
                "context": {"categories": [], "methodologies": [], "keywords": keywords,
                    "topics": ["3d"], "relationships": [], "learned_associations": [], "embedding": null},
                "storage": {"db_shard_id": null, "vector_index_ref": null,
                    "object_store_path": format!("graphs/3d_graph_{}.json", g.graph_id),
                    "compression_type": "None"},
                "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
                "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0], "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
                "file_context": null, "code_context": null, "text_context": null, "external_ref": null
            }
        });
        let client = reqwest::Client::new();
        let resp = client.post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
            .json(&serde_json::json!({"query": {"CreateContainer": {"parent_id": project_id, "container": container}}, "session_token": ""}))
            .timeout(std::time::Duration::from_secs(30))
            .send().await.map_err(|e| e.to_string())?;
        let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
            return Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("zsei create failed").to_string());
        }
        let cid = v.pointer("/result/ContainerID").and_then(|c| c.as_u64()).ok_or("no ContainerID")?;
        // Content at the B0-convention path (relative joins the host's data dir)
        let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".into());
        let abs = std::path::Path::new(&dir).join(format!("graphs/3d_graph_{}.json", g.graph_id));
        if let Some(p) = abs.parent() { let _ = std::fs::create_dir_all(p); }
        // 2026-11-27 (G-EDIT fix): the FULL graph (so it loads back whole) plus the container id; later saves rewrite this same file
        let mut full = serde_json::to_value(g).map_err(|e| e.to_string())?;
        full["zsei_container_id"] = serde_json::json!(cid); full["registered_project_id"] = serde_json::json!(project_id);
        std::fs::write(&abs, serde_json::to_string_pretty(&full).map_err(|e| e.to_string())?).map_err(|e| format!("content write failed: {e}"))?;
        Ok(cid)
    }

    /// Real, bidirectional ZSEI relationship between this graph's container
    /// and another modality's container — the container-level counterpart to
    /// LinkToModality's existing in-graph CrossModalRef node (which stays:
    /// real and useful at the domain-graph level, this adds the missing
    /// context.relationships layer on top). Mirrors math's add_relationship
    /// (math/main.rs:3277) exactly, using 3D's own direct-reqwest zsei
    /// convention (persist_zsei, above) since 3D has no shared zsei_query
    /// helper. An honest error on a nonexistent container is correct
    /// behavior, not a regression.
    async fn add_cross_modal_relationship(&self, container_id: u64, target_id: u64) -> Result<(), String> {
        let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
        let client = reqwest::Client::new();
        let resp = client.post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
            .json(&serde_json::json!({"query": {"GetContainer": {"container_id": container_id}}, "session_token": ""}))
            .timeout(std::time::Duration::from_secs(30))
            .send().await.map_err(|e| e.to_string())?;
        let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !body.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
            return Err(body.get("error").and_then(|e| e.as_str()).unwrap_or("zsei get failed").to_string());
        }
        let mut context = body
            .get("result")
            .and_then(|r| r.get("Container"))
            .and_then(|c| c.get("local_state"))
            .and_then(|l| l.get("context"))
            .cloned()
            .ok_or_else(|| format!("Container {} has no local_state.context", container_id))?;

        let relationships = context
            .get_mut("relationships")
            .and_then(|r| r.as_array_mut())
            .ok_or_else(|| format!("Container {} context.relationships is not an array", container_id))?;

        // Idempotency guard: a repeated walk must not keep appending the same
        // edge (same triple math's version checks).
        let already_present = relationships.iter().any(|r| {
            r.get("target_id").and_then(|v| v.as_u64()) == Some(target_id)
                && r.get("relation_type").and_then(|v| v.as_str()) == Some("RelatedTo")
                && r.get("discovered_via").and_then(|v| v.as_str()) == Some("Manual")
        });
        if already_present {
            return Ok(());
        }

        relationships.push(serde_json::json!({
            "target_id": target_id,
            "relation_type": "RelatedTo",
            "discovered_via": "Manual"
        }));

        let update_resp = client.post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
            .json(&serde_json::json!({"query": {"UpdateContainer": {"container_id": container_id, "updates": {"context": context}}}, "session_token": ""}))
            .timeout(std::time::Duration::from_secs(30))
            .send().await.map_err(|e| e.to_string())?;
        let update_body: serde_json::Value = update_resp.json().await.map_err(|e| e.to_string())?;
        if !update_body.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
            return Err(update_body.get("error").and_then(|e| e.as_str()).unwrap_or("zsei update failed").to_string());
        }
        Ok(())
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({"action":"Prompt","call_site":"3d:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"3D scene analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("3d", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    /// The file the judged pass of graph `id` saves its build to (2026-12-19): never the stored graph, which is named by the same id.
    fn judged_pass_file(&self, id: u64) -> std::path::PathBuf {
        std::path::PathBuf::from(format!("{}/local/3d_graph_{id}_judged_pass.json", self.zsei_path))
    }

    // 2026-11-27 (G-EDIT fix): once registered (graphs/3d_graph_<id>.json exists) every save rewrites THAT file — the one the host indexes —
    // keeping its zsei_container_id; before registration, local/ as before. Durable replace.
    fn save_graph(&self, g: &ThreeDGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/3d_graph_{}.json", g.graph_id));
        let mut v = serde_json::to_value(g).map_err(|e| e.to_string())?;
        let path = if graph_enrich::replaying() {
            // 2026-12-19 (master prompt 0.13 B): the JUDGED pass builds under the creation's own id, which is this stored file's id. Its saves go to a file of their
            // own, never over the stored graph (the merge reads that as it is); the file goes once the pass is written.
            self.judged_pass_file(g.graph_id)
        } else if registered.exists() {
            if let Ok(old) = std::fs::read_to_string(&registered).map(|t| serde_json::from_str::<serde_json::Value>(&t).unwrap_or_default()) {
                for k in ["zsei_container_id", "registered_project_id"] { if let Some(x) = old.get(k) { v[k] = x.clone(); } }
            }
            registered
        } else { std::path::PathBuf::from(format!("{}/local/3d_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the registered graph first (extra keys like zsei_container_id are ignored by the struct), legacy local/ otherwise.
    fn load_graph(&self, id: u64) -> Result<ThreeDGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/3d_graph_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            if let Ok(g) = serde_json::from_str::<ThreeDGraph>(&t) { return Ok(g); }
            // a registered file written before 2026-11-27 holds only part of the graph: the local copy is the full one (reported if it is missing too)
        }
        let path = format!("{}/local/3d_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no full graph {id} (registered {} partial or absent; {path}): {e}", registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
    }
    fn now_iso8601(&self) -> String { chrono::Utc::now().to_rfc3339() }

    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships(&self, nodes: &[ThreeDGraphNode]) -> Vec<(u64, u64, ThreeDEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("3d:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }

        let shown: Vec<&ThreeDGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "physics": n.physics_type, "mass": n.mass,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these 3D scene graph nodes not already captured structurally.

Nodes:
{}

Available relationship types: CollidesWith, InfluencedByForce, Supports, SymmetricalTo, SimilarTo,
Above, Below, InFrontOf, Performs, Affects, CausedBy, Enables, FunctionalRole, PartOf,
DescribedByText, ImplementedInCode, DerivedFrom, TemporalPrecedes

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
                let legacy: Vec<(u64, u64, ThreeDEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_3d_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    async fn infer_spatial_relationships(&self, objects: &[&ThreeDGraphNode]) -> Vec<(u64, u64, ThreeDEdgeType)> {
        self.infer_spatial_relationships_validated(objects).await.0
    }

    /// E9 (2026-12-01): was "the first 20 objects" (objects past 20 were never related — a silent cut). A RELATIONSHIP call needs pairs, so
    /// it uses the established relation windows (semantic_relations::windows_for: token-aware, ~half overlap so neighbouring windows share
    /// objects and cross-window pairs are seen), sized to the reading model; accepted/rejected sets merged, duplicate (from,to) pairs removed.
    async fn infer_spatial_relationships_validated(&self, objects: &[&ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType)>, semantic_relations::Validated) {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let (proposed, mut validated) = self.infer_spatial_relationships_validated_proposed(objects).await;
        let proposed: Vec<(u64, u64, ThreeDEdgeType, String)> = proposed.into_iter().map(|(a, b, k)| (a, b, k, String::new())).collect();
        let describe = |id: &u64| objects.iter().find(|n| n.node_id == *id).map(|n| format!("{} | box {:?}", n.content, n.bounding_box));
        let (kept, refused) = crate::judge::vote_relations("3d:proposed_spatial_relation", proposed, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated.accepted.retain(|a| kept.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (kept.into_iter().map(|(a, b, k, _)| (a, b, k)).collect(), validated)
    }

    async fn infer_spatial_relationships_validated_proposed(&self, objects: &[&ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType)>, semantic_relations::Validated) {
        if objects.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let mut legacy_all: Vec<(u64, u64, ThreeDEdgeType)> = Vec::new();
        let mut validated_all = semantic_relations::Validated::default();
        // per-object prompt size: the 40-char name + location / dimensions / bounding box numbers
        let sizes: Vec<usize> = objects.iter().map(|n| n.content.len() + 200).collect();
        for (a, b) in semantic_relations::windows_for(&sizes) {
            let (legacy, validated) = self.infer_spatial_relationships_window(&objects[a..b]).await;
            for e in legacy {
                if !legacy_all.iter().any(|x| x.0 == e.0 && x.1 == e.1) { legacy_all.push(e); }
            }
            validated_all.accepted.extend(validated.accepted);
            validated_all.rejected.extend(validated.rejected);
        }
        (legacy_all, validated_all)
    }

    async fn infer_spatial_relationships_window(&self, objects: &[&ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType)>, semantic_relations::Validated) {
        if objects.len() < 2 { return (vec![], semantic_relations::Validated::default()); }

        let shown: Vec<&ThreeDGraphNode> = objects.to_vec();
        let obj_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id,
            "name": n.content, // E9 2026-12-01: full content (the relation windows are sized by it; was cut at 40 chars)
            "location": n.location,
            "dimensions": n.dimensions,
            "bounding_box": n.bounding_box,
        })).collect();

        let prompt = format!(r#"
Given these 3D objects with their locations and bounding boxes, infer spatial relationships.

Objects:
{}

Determine: Above/Below, InFrontOf/Behind, LeftOf/RightOf, NearTo, Supports, Intersects, SymmetricalTo.
Use location and bounding box data to reason about spatial arrangement.

Also give each item "relation" (one of: {}) and "evidence" (a short reason from the location and bounding box data).

Return ONLY valid JSON array:
[{{"from_id": N, "to_id": M, "spatial_type": "Above|Below|InFrontOf|Behind|LeftOf|RightOf|NearTo|Supports|Intersects|SymmetricalTo", "relation": "RelationName", "evidence": "short reason"}}]"#,
            serde_json::to_string_pretty(&obj_list).unwrap_or_default(),
            semantic_relations::ZSEI_RELATIONS.join(", "));

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "to": v["to_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "relation": v["relation"].as_str().unwrap_or(""),
                    "evidence": v["evidence"].as_str().unwrap_or(""),
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = shown.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Same rule as the semantic path: edges only from the accepted set.
                let accepted = Self::accepted_edge_keys(&validated);
                let legacy: Vec<(u64, u64, ThreeDEdgeType)> = items.iter().filter_map(|v| {
                    let from = v["from_id"].as_u64()?;
                    let to = v["to_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_3d_edge_str(v["spatial_type"].as_str().unwrap_or("NearTo"));
                    Some((from, to, etype))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    /// 2026-12-05 (register step 0): the object names were the first 5 (`object_names_sample` — a cut). Now EVERY name is sent, in
    /// batches sized to the reading window (shared/window_batch.rs) with the derived relation reserve kept free for the answer; each
    /// batch gives one label, and when there is more than one batch one more call picks the label for the whole scene.
    async fn classify_scene_function(&self, analysis: &ThreeDAnalysisResult) -> Option<String> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<String> = self.classify_scene_function_proposed(analysis).await.into_iter().collect();
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("3d:scene_function", proposed, |x| Some((evidence.clone(), x.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.into_iter().next()
    }

    async fn classify_scene_function_proposed(&self, analysis: &ThreeDAnalysisResult) -> Option<String> {
        let summary_for = |names: &serde_json::Value| serde_json::json!({
            "object_count": analysis.objects.len(),
            "has_armatures": !analysis.armatures.is_empty(),
            "has_rigid_bodies": !analysis.rigid_bodies.is_empty(),
            "has_fluid": !analysis.fluid_domains.is_empty(),
            "has_cloth": !analysis.cloth_sims.is_empty(),
            "has_particles": !analysis.particle_systems.is_empty(),
            "has_cameras": !analysis.cameras.is_empty(),
            "object_names": names,
            "source_format": &analysis.source_format,
        });
        let render = |names_json: &str| format!(
            r#"Classify the function/domain of this 3D scene:
{names_json}
Choose: Character/Creature, Architectural, Industrial, Robotics, Vehicle, Environment/Landscape,
Prop/Asset, VFX/Simulation, Mechanical/CAD, Medical, Game_Asset, Scientific, Generic.
Return ONLY the single classification label."#);
        let names: Vec<&str> = analysis.objects.iter().map(|o| o.name.as_str()).collect();
        let scaffold = render(&summary_for(&serde_json::json!([])).to_string());
        let mut labels: Vec<String> = Vec::new();
        for r in window_batch::batches(&names, &scaffold, semantic_relations::call_reserve_tokens(), |n| n.to_string()) {
            let prompt = render(&summary_for(&serde_json::json!(&names[r.clone()])).to_string());
            // a failed or empty call is absent (2026-12-01, no silent default: it used to become "Generic", an invented label)
            if let Some(label) = self.scene_label(&prompt).await { labels.push(label); }
        }
        match labels.len() {
            0 => None,
            1 => Some(labels.remove(0)),
            _ => {
                let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
                for l in &labels { *counts.entry(l.as_str()).or_default() += 1; }
                let prompt = format!(
                    "These labels were each given to one batch of the object names of ONE 3D scene (label: batches that gave it):\n{}\nChoose the ONE label that best names the whole scene.\nReturn ONLY the single label.",
                    counts.iter().map(|(l, n)| format!("{l}: {n}")).collect::<Vec<_>>().join("\n"));
                self.scene_label(&prompt).await.or_else(|| Some(labels.remove(0)))
            }
        }
    }

    /// One label for one prompt (a single classification label: 20 tokens).
    async fn scene_label(&self, prompt: &str) -> Option<String> {
        self.llm_zero_shot(prompt, 20).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

fn map_3d_edge_str(s: &str) -> ThreeDEdgeType {
    match s {
        "Contains"              => ThreeDEdgeType::Contains,
        "ParentOf"              => ThreeDEdgeType::ParentOf,
        "ChildOf"               => ThreeDEdgeType::ChildOf,
        "InCollection"          => ThreeDEdgeType::InCollection,
        "Deforms"               => ThreeDEdgeType::Deforms,
        "BoundTo"               => ThreeDEdgeType::BoundTo,
        "Constrains"            => ThreeDEdgeType::Constrains,
        "ShapeKeyAffects"       => ThreeDEdgeType::ShapeKeyAffects,
        "DrivenBy"              => ThreeDEdgeType::DrivenBy,
        "Animates"              => ThreeDEdgeType::Animates,
        "Drives"                => ThreeDEdgeType::Drives,
        "KeyframeAt"            => ThreeDEdgeType::KeyframeAt,
        "NLABlends"             => ThreeDEdgeType::NLABlends,
        "HasRigidBody"          => ThreeDEdgeType::HasRigidBody,
        "HasSoftBody"           => ThreeDEdgeType::HasSoftBody,
        "HasCloth"              => ThreeDEdgeType::HasCloth,
        "HasFluid"              => ThreeDEdgeType::HasFluid,
        "CollidesWith"          => ThreeDEdgeType::CollidesWith,
        "InfluencedByForce"     => ThreeDEdgeType::InfluencedByForce,
        "Simulates"             => ThreeDEdgeType::Simulates,
        "CachedAs"              => ThreeDEdgeType::CachedAs,
        "HasMaterial"           => ThreeDEdgeType::HasMaterial,
        "HasModifier"           => ThreeDEdgeType::HasModifier,
        "TextureUses"           => ThreeDEdgeType::TextureUses,
        "ShaderConnectsTo"      => ThreeDEdgeType::ShaderConnectsTo,
        "Above"                 => ThreeDEdgeType::Above,
        "Below"                 => ThreeDEdgeType::Below,
        "InFrontOf"             => ThreeDEdgeType::InFrontOf,
        "Behind"                => ThreeDEdgeType::Behind,
        "LeftOf"                => ThreeDEdgeType::LeftOf,
        "RightOf"               => ThreeDEdgeType::RightOf,
        "NearTo"                => ThreeDEdgeType::NearTo,
        "Intersects"            => ThreeDEdgeType::Intersects,
        "Supports"              => ThreeDEdgeType::Supports,
        "SymmetricalTo"         => ThreeDEdgeType::SymmetricalTo,
        "ContainedIn3D"         => ThreeDEdgeType::ContainedIn3D,
        "DescribedByText"       => ThreeDEdgeType::DescribedByText,
        "ImplementedInCode"     => ThreeDEdgeType::ImplementedInCode,
        "ParametricGeneratesMesh"=>ThreeDEdgeType::ParametricGeneratesMesh,
        "KinematicChainOf"      => ThreeDEdgeType::KinematicChainOf,
        "ControlledBy"          => ThreeDEdgeType::ControlledBy,
        "FusedFromDepth"        => ThreeDEdgeType::FusedFromDepth,
        "FusedFromRadar"        => ThreeDEdgeType::FusedFromRadar,
        "FusedFromSonar"        => ThreeDEdgeType::FusedFromSonar,
        "FusedFromSensor"       => ThreeDEdgeType::FusedFromSensor,
        "GeoReferenced"         => ThreeDEdgeType::GeoReferenced,
        "Affects"               => ThreeDEdgeType::Affects,
        "Performs"              => ThreeDEdgeType::Performs,
        "CausedBy"              => ThreeDEdgeType::CausedBy,
        "Enables"               => ThreeDEdgeType::Enables,
        "Prevents"              => ThreeDEdgeType::Prevents,
        "TemporalPrecedes"      => ThreeDEdgeType::TemporalPrecedes,
        "PartOf"                => ThreeDEdgeType::PartOf,
        "FunctionalRole"        => ThreeDEdgeType::FunctionalRole,
        "InstanceOf"            => ThreeDEdgeType::InstanceOf,
        "DerivedFrom"           => ThreeDEdgeType::DerivedFrom,
        "SimilarTo"             => ThreeDEdgeType::SimilarTo,
        _                       => ThreeDEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION — FULL BLENDER HIERARCHY
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-18: the store query of the judged pass of a stored graph, written the way this crate's other store calls are (the answer's `result`).
/// The container's keywords by this crate's own rule (`persist_zsei`): the first keyword of each Object node, each once, in order; `3d` when there is none.
fn container_keywords(graph: &serde_json::Value) -> Vec<String> {
    let object = serde_json::to_value(ThreeDNodeType::Object).ok();
    let mut k: Vec<String> = graph.get("nodes").and_then(|n| n.as_array()).map(|ns| {
        ns.iter().filter(|n| Some(&n["node_type"]) == object.as_ref()).filter_map(|n| n.get("keywords").and_then(|kw| kw.as_array()).and_then(|kw| kw.first()).and_then(|x| x.as_str()).map(String::from)).collect()
    }).unwrap_or_default();
    k.sort(); k.dedup();
    if k.is_empty() { k.push("3d".to_string()); }
    // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
    k
}

async fn enrich_zsei(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
    let resp = reqwest::Client::new().post(format!("{host}/zsei/query"))
        .header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
        .header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default())
        .header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({ "query": query, "session_token": "" }))
        .timeout(std::time::Duration::from_secs(30))
        .send().await.map_err(|e| e.to_string())?;
    let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !body.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        return Err(body.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string());
    }
    Ok(body.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(
    executor: &PipelineExecutor,
    analysis: ThreeDAnalysisResult,
    project_id: u64,
    run_judge: bool,
) -> ThreeDModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("3d_graph", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<ThreeDModalityOutput, String> {
    let pending = graph_enrich::read_pending("3d_graph", graph_id)?;
    // 2026-12-19 (master prompt 0.13 B): this crate stores the graph file under the id its build ran with, and that is the id the host knows the graph by (there is no
    // separate id the creation built under). The judged pass builds under it too, so every node path is the creation's own; while it runs, this crate's `save_graph`
    // keeps off the stored file (it writes a file of its own, removed once the pass is written).
    graph_enrich::set_build_id(Some(graph_id));
    if !judge {
        return Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let ThreeDModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<ThreeDModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a ThreeDModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("3d_graph", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(
    executor: &PipelineExecutor,
    analysis: ThreeDAnalysisResult,
    project_id: u64,
    run_judge: bool,
    into_graph_id: Option<u64>,
) -> ThreeDModalityOutput {
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    // 2026-12-17: fourteen more lists that were drawn as untyped records have a declared node type of their own
    supplied_records::typed(&[("curves", "Curve"), ("spatial_relationships", "SpatialRelationshipNode"), ("compositor_trees", "CompositorNodeTree"), ("id_properties", "IDProperty"),
        ("surfaces", "Surface"), ("volumes", "Volume"), ("metaballs", "Metaball"), ("grease_pencil_layers", "GreasePencilLayer"), ("geometry_node_trees", "GeometryNodes"), ("hair_systems", "Hair"), ("dynamic_paint_surfaces", "DynamicPaint"),
        ("render_layers", "RenderLayer"), ("motion_tracks", "MotionTrack"), ("tracking_markers", "TrackingMarker"), ("solved_cameras", "SolvedCamera"), ("libraries", "Library"), ("custom_attributes", "CustomAttribute"), ("bounding_boxes", "BoundingBoxNode")]);
    let supplied = supplied_records::records(&analysis, &["processing_notes", "compositor_trees", "curves", "custom_attributes", "dynamic_paint_surfaces", "geometry_node_trees", "grease_pencil_layers", "hair_systems", "id_properties", "libraries", "metaballs", "motion_tracks", "physics_caches", "render_layers", "render_settings", "scenes", "solved_cameras", "spatial_relationships", "surfaces", "tracking_markers", "volumes", "unit_system", "bvh_motion", "bounding_boxes", "fps"]);
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<ThreeDGraphNode> = Vec::new();
    let mut edges: Vec<ThreeDGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT: SCENE ──
    let root_id = node_id;
    // 2026-12-18 (master prompt 0.13 B): the scene's function is a model label, so the structural pass asks for none. The judged pass (`EnrichGraph`) rebuilds the graph with it.
    let scene_function_opt = if run_judge { executor.classify_scene_function(&analysis).await } else { None };
    let scene_function = scene_function_opt.clone().unwrap_or_else(|| if run_judge { "unclassified (the model call failed; no label)".to_string() } else { graph_enrich::PENDING_LABEL.to_string() });
    nodes.push(ThreeDGraphNode {
        node_id: root_id, node_type: ThreeDNodeType::Scene,
        content: format!("3D Scene [{}]: {}objs {}meshes {}arms {}phys {}mats format={}",
            scene_function, analysis.objects.len(), analysis.meshes.len(),
            analysis.armatures.len(), analysis.rigid_bodies.len() + analysis.soft_bodies.len() + analysis.cloth_sims.len(),
            analysis.materials.len(), analysis.source_format),
        materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut k: Vec<String> = vec!["scene".into(), "3d".into()]; if let Some(x) = &scene_function_opt { k.push(x.to_lowercase()); } k },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // Build lookup: data_id → node_id for mesh/armature/etc.
    let mut mesh_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut obj_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut arm_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut bone_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut mat_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut action_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut rb_id_to_nid: HashMap<u64, u64> = HashMap::new();
    let mut ps_id_to_nid: HashMap<u64, u64> = HashMap::new();

    // ── COLLECTIONS ──
    let mut coll_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for coll in &analysis.collections {
        let cid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: cid, node_type: ThreeDNodeType::Collection,
            content: format!("Collection: {} ({} objects {} sub-collections)", coll.name, coll.object_ids.len(), coll.child_collection_ids.len()),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Collection/{}", project_id, graph_id, coll.collection_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["collection".into(), coll.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        coll_id_to_nid.insert(coll.collection_id, cid);
        node_id += 1;
    }
    // Collection hierarchy
    for coll in &analysis.collections {
        if let (Some(&child_nid), Some(parent_id)) = (coll_id_to_nid.get(&coll.collection_id), coll.parent_collection_id) {
            if let Some(&parent_nid) = coll_id_to_nid.get(&parent_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: parent_nid, to_node: child_nid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // ── MESHES ──
    for mesh in &analysis.meshes {
        let mid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: mid, node_type: ThreeDNodeType::Mesh,
            content: format!("Mesh: {} verts={} faces={} manifold={} uvs={} shapekeys={}",
                mesh.name, mesh.vertex_count, mesh.face_count, mesh.is_manifold, mesh.uv_layer_count, mesh.shape_key_count),
            bounding_box: Some(mesh.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Mesh/{}", project_id, graph_id, mesh.mesh_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["mesh".into(), mesh.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        mesh_id_to_nid.insert(mesh.mesh_id, mid);
        node_id += 1;
    }

    // ── ARMATURES ──
    for arm in &analysis.armatures {
        let aid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: aid, node_type: ThreeDNodeType::Armature,
            content: format!("Armature: {} bones={}", arm.name, arm.bone_count),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Armature/{}", project_id, graph_id, arm.armature_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["armature".into(), "rig".into(), arm.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        arm_id_to_nid.insert(arm.armature_id, aid);
        node_id += 1;
    }

    // ── BONES ──
    for bone in &analysis.bones {
        let bid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: bid, node_type: ThreeDNodeType::Bone,
            content: format!("Bone: {}{} deform={} connect={}", bone.name, bone.length.map(|l| format!(" len={l:.3}")).unwrap_or_default(), bone.is_deform, bone.use_connect),
            is_deform_bone: Some(bone.is_deform),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Bone/{}", project_id, graph_id, bone.bone_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["bone".into(), bone.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        bone_id_to_nid.insert(bone.bone_id, bid);
        node_id += 1;
    }
    // Bone hierarchy (parent → child)
    for bone in &analysis.bones {
        if let Some(&bid) = bone_id_to_nid.get(&bone.bone_id) {
            if let Some(parent_id) = bone.parent_bone_id {
                if let Some(&parent_nid) = bone_id_to_nid.get(&parent_id) {
                    edges.push(ThreeDGraphEdge { edge_id, from_node: parent_nid, to_node: bid, edge_type: ThreeDEdgeType::ParentOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
            // Armature contains bone
            for arm in &analysis.armatures {
                if arm.bone_ids.contains(&bone.bone_id) {
                    if let Some(&arm_nid) = arm_id_to_nid.get(&arm.armature_id) {
                        edges.push(ThreeDGraphEdge { edge_id, from_node: arm_nid, to_node: bid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
        }
    }

    // ── CONSTRAINTS ──
    for constr in &analysis.constraints {
        let cid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: cid, node_type: ThreeDNodeType::Constraint,
            content: format!("Constraint {:?}: {} inf={:.2}", constr.constraint_type, constr.name, constr.influence),
            influence: Some(constr.influence),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Constraint/{}", project_id, graph_id, constr.constraint_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["constraint".into(), format!("{:?}", constr.constraint_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        // Owner bone → constraint
        if let Some(owner_bone_id) = constr.owner_bone_id {
            if let Some(&owner_nid) = bone_id_to_nid.get(&owner_bone_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: owner_nid, to_node: cid, edge_type: ThreeDEdgeType::Constrains, weight: constr.influence, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── MATERIALS ──
    for mat in &analysis.materials {
        let mid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: mid, node_type: ThreeDNodeType::Material,
            content: format!("Material: {} metal={:.2} rough={:.2} alpha={:.2} nodes={}", mat.name, mat.metallic, mat.roughness, mat.alpha, mat.use_nodes),
            material_name: Some(mat.name.clone()),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Material/{}", project_id, graph_id, mat.material_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["material".into(), mat.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        mat_id_to_nid.insert(mat.material_id, mid);
        node_id += 1;
    }

    // ── ACTIONS ──
    for action in &analysis.actions {
        let aid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: aid, node_type: ThreeDNodeType::Action,
            content: format!("Action: {} fcurves={} frames={:.0}–{:.0}", action.name, action.fcurve_count, action.frame_range.0, action.frame_range.1),
            frame_range: Some(action.frame_range),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Action/{}", project_id, graph_id, action.action_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["action".into(), "animation".into(), action.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        action_id_to_nid.insert(action.action_id, aid);
        node_id += 1;
    }

    // ── OBJECTS (main hierarchy) ──
    let mut world_boxes: Vec<(u64, [f64; 3], [f64; 3])> = Vec::new();   // 2026-12-16: for box containment, after the loop
    for obj in &analysis.objects {
        let oid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: oid, node_type: ThreeDNodeType::Object,
            content: format!("Object: {} [{:?}] loc=({:.2},{:.2},{:.2}) vis={}", obj.name, obj.object_type, obj.location[0], obj.location[1], obj.location[2], obj.visible),
            transform: Some(obj.transform.clone()),
            location: Some(obj.location),
            dimensions: Some(obj.dimensions),
            bounding_box: obj.world_bbox.clone(),
            geom: obj.world_bbox.as_ref().map(|b| serde_json::json!({"frame": "world", "kind": "box3", "min": b.min, "max": b.max})),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Object/{}", project_id, graph_id, obj.object_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: { let mut kw = vec!["object".into(), format!("{:?}", obj.object_type).to_lowercase(), obj.name.to_lowercase()]; kw },
            hotness_score: 0.0, ..Default::default()
        });
        obj_id_to_nid.insert(obj.object_id, oid);
        if let Some(b) = obj.world_bbox.as_ref() { world_boxes.push((oid, b.min, b.max)); }

        // Object → scene root
        edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: oid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Object → collection
        for coll in &analysis.collections {
            if coll.object_ids.contains(&obj.object_id) {
                if let Some(&coll_nid) = coll_id_to_nid.get(&coll.collection_id) {
                    edges.push(ThreeDGraphEdge { edge_id, from_node: coll_nid, to_node: oid, edge_type: ThreeDEdgeType::InCollection, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
        }

        // Object → mesh (HasMesh is via Contains)
        if let Some(data_id) = obj.data_id {
            if let Some(&mesh_nid) = mesh_id_to_nid.get(&data_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: oid, to_node: mesh_nid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // Object → armature (Deforms)
        if let Some(arm_id) = obj.armature_id {
            if let Some(&arm_nid) = arm_id_to_nid.get(&arm_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: arm_nid, to_node: oid, edge_type: ThreeDEdgeType::Deforms, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // Object → materials (HasMaterial)
        for mat_id in &obj.material_ids {
            if let Some(&mat_nid) = mat_id_to_nid.get(mat_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: oid, to_node: mat_nid, edge_type: ThreeDEdgeType::HasMaterial, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        node_id += 1;
    }

    // glTF SKINS AND ANIMATIONS (2026-12-02): a skinned mesh node is BoundTo each joint node of its skin; each animation is an Action node that Animates each node its channels target
    // (the channel paths — translation / rotation / scale / weights — on the edge). Exactly the file's statements; ids that name no object give no edge.
    for sk in &analysis.gltf_skins {
        let Some(&mesh_nid) = sk["object_id"].as_u64().and_then(|o| obj_id_to_nid.get(&o)) else { continue };
        for j in sk["joint_object_ids"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_u64()) {
            let Some(&jn) = obj_id_to_nid.get(&j) else { continue };
            let mut properties = HashMap::new();
            properties.insert("skin".to_string(), sk["skin"].clone());
            edges.push(ThreeDGraphEdge { edge_id, from_node: mesh_nid, to_node: jn, edge_type: ThreeDEdgeType::BoundTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }
    for an in &analysis.gltf_animations {
        let name = an["name"].as_str().unwrap_or("animation").to_string();
        let aid = node_id;
        node_id += 1;
        nodes.push(ThreeDGraphNode {
            node_id: aid, node_type: ThreeDNodeType::Action,
            content: format!("Action: {name} (glTF animation)"),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Animation/{}", project_id, graph_id, aid)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["action".into(), "animation".into(), name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        // KeyframeAt (2026-12-03): the animation → one Keyframe node per distinct key TIME the file states (seconds), with the channels keyed there
        let mut keys: std::collections::BTreeMap<u64, Vec<serde_json::Value>> = std::collections::BTreeMap::new();
        for ch in an["channels"].as_array().cloned().unwrap_or_default() {
            for t in ch["key_times_s"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_f64()) {
                if t >= 0.0 { keys.entry(t.to_bits()).or_default().push(serde_json::json!({ "object_id": ch["object_id"], "path": ch["path"] })); }
            }
        }
        for (bits, channels) in keys {
            let time = f64::from_bits(bits); // non-negative floats order the same as their bit patterns
            let kid = node_id;
            node_id += 1;
            nodes.push(ThreeDGraphNode { node_id: kid, node_type: ThreeDNodeType::Keyframe, content: format!("Keyframe t={time}s of {name}"), materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Animation/{}/Key/{}", project_id, graph_id, aid, kid)), provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1, keywords: vec!["keyframe".into()], hotness_score: 0.0, ..Default::default() });
            let mut properties = HashMap::new();
            properties.insert("time_s".to_string(), serde_json::json!(time));
            properties.insert("channels".to_string(), serde_json::json!(channels));
            edges.push(ThreeDGraphEdge { edge_id, from_node: aid, to_node: kid, edge_type: ThreeDEdgeType::KeyframeAt, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
        let mut by_target: Vec<(u64, Vec<String>)> = Vec::new();
        for ch in an["channels"].as_array().cloned().unwrap_or_default() {
            let (Some(o), Some(path)) = (ch["object_id"].as_u64(), ch["path"].as_str()) else { continue };
            match by_target.iter_mut().find(|x| x.0 == o) { Some(x) => x.1.push(path.to_string()), None => by_target.push((o, vec![path.to_string()])) }
        }
        for (o, paths) in by_target {
            let Some(&target) = obj_id_to_nid.get(&o) else { continue };
            let mut properties = HashMap::new();
            properties.insert("paths".to_string(), serde_json::json!(paths));
            edges.push(ThreeDGraphEdge { edge_id, from_node: aid, to_node: target, edge_type: ThreeDEdgeType::Animates, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // Object parent-child hierarchy
    // BOX CONTAINMENT (2026-12-16): from the stated world boxes, once every object has its node
    for (inner, outer) in box_containment::pairs(&world_boxes) {
        let properties = HashMap::from([("basis".to_string(), serde_json::json!("the first object's world axis-aligned box lies inside the second's"))]);
        edges.push(ThreeDGraphEdge { edge_id, from_node: inner, to_node: outer, edge_type: ThreeDEdgeType::ContainedIn3D, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
        edge_id += 1;
    }
    for obj in &analysis.objects {
        if let (Some(&obj_nid), Some(parent_id)) = (obj_id_to_nid.get(&obj.object_id), obj.parent_id) {
            if let Some(&parent_nid) = obj_id_to_nid.get(&parent_id) {
                edges.push(ThreeDGraphEdge { edge_id, from_node: parent_nid, to_node: obj_nid, edge_type: ThreeDEdgeType::ParentOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // 2026-12-02: shader node links and simulation cache paths were in the analysis and never graphed
    {
        let new_node = |nodes: &mut Vec<ThreeDGraphNode>, node_id: &mut u64, node_type: ThreeDNodeType, content: String, path: String| -> u64 {
            let id = *node_id;
            *node_id += 1;
            nodes.push(ThreeDGraphNode { node_id: id, node_type, content, materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/{}", project_id, graph_id, path)), provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1, ..Default::default() });
            id
        };
        let link = |edges: &mut Vec<ThreeDGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ThreeDEdgeType| {
            edges.push(ThreeDGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
        };
        let mut shader_nid: HashMap<u64, u64> = HashMap::new();
        for sn in &analysis.shader_nodes {
            let n = new_node(&mut nodes, &mut node_id, ThreeDNodeType::ShaderNode, format!("Shader node {} [{}]", sn.name, sn.node_type), format!("ShaderNode/{}", sn.node_id));
            link(&mut edges, &mut edge_id, root_id, n, ThreeDEdgeType::Contains);
            shader_nid.insert(sn.node_id, n);
        }
        let mut pairs: std::collections::BTreeSet<(u64, u64)> = std::collections::BTreeSet::new();
        for sn in &analysis.shader_nodes {
            for to in &sn.links_to { pairs.insert((sn.node_id, *to)); }
            for from in &sn.links_from { pairs.insert((*from, sn.node_id)); }
        }
        for (from, to) in pairs { if let (Some(&a), Some(&b)) = (shader_nid.get(&from), shader_nid.get(&to)) { link(&mut edges, &mut edge_id, a, b, ThreeDEdgeType::ShaderConnectsTo); } }
        let caches = analysis.fluid_domains.iter().map(|f| (f.object_id, f.cache_path.as_ref())).chain(analysis.smoke_domains.iter().map(|s| (s.object_id, s.cache_path.as_ref())));
        for (object_id, path) in caches {
            let (Some(path), Some(&obj)) = (path.filter(|p| !p.is_empty()), obj_id_to_nid.get(&object_id)) else { continue };
            let n = new_node(&mut nodes, &mut node_id, ThreeDNodeType::PhysicsCache, format!("Physics cache {path}"), format!("Cache/{object_id}"));
            link(&mut edges, &mut edge_id, obj, n, ThreeDEdgeType::CachedAs);
        }
    }

    // ── RIGID BODIES ──
    for rb in &analysis.rigid_bodies {
        let rid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: rid, node_type: ThreeDNodeType::RigidBody,
            content: format!("RigidBody {:?}: mass={:.2}kg friction={:.2} shape={:?}", rb.body_type, rb.mass, rb.friction, rb.collision_shape),
            physics_type: Some(format!("{:?}", rb.body_type)),
            mass: Some(rb.mass),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/RigidBody/{}", project_id, graph_id, rb.rb_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["rigid-body".into(), "physics".into()],
            hotness_score: 0.0, ..Default::default()
        });
        rb_id_to_nid.insert(rb.rb_id, rid);
        if let Some(&obj_nid) = obj_id_to_nid.get(&rb.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: rid, edge_type: ThreeDEdgeType::HasRigidBody, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── SOFT BODIES ──
    for sb in &analysis.soft_bodies {
        let sid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: sid, node_type: ThreeDNodeType::SoftBody,
            content: format!("SoftBody: mass={:.2}kg edge_stiffness={:.2} bend={:.2}", sb.total_mass, sb.edge_stiffness, sb.bend_stiffness),
            physics_type: Some("SoftBody".into()), mass: Some(sb.total_mass),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/SoftBody/{}", project_id, graph_id, sb.sb_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["soft-body".into(), "physics".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&sb.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: sid, edge_type: ThreeDEdgeType::HasSoftBody, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── CLOTH ──
    for cloth in &analysis.cloth_sims {
        let cid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: cid, node_type: ThreeDNodeType::Cloth,
            content: format!("Cloth: vertex_mass={:.3}kg tension={:.2} bend={:.2}", cloth.vertex_mass, cloth.tension_stiffness, cloth.bending_stiffness),
            physics_type: Some("Cloth".into()),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Cloth/{}", project_id, graph_id, cloth.cloth_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["cloth".into(), "physics".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&cloth.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: cid, edge_type: ThreeDEdgeType::HasCloth, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── FLUID DOMAINS ──
    for fluid in &analysis.fluid_domains {
        let fid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: fid, node_type: ThreeDNodeType::FluidDomain,
            content: format!("FluidDomain {:?}: res={} viscosity={:.4}", fluid.fluid_type, fluid.resolution, fluid.viscosity),
            physics_type: Some(format!("{:?}", fluid.fluid_type)),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Fluid/{}", project_id, graph_id, fluid.fluid_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["fluid".into(), "physics".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&fluid.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: fid, edge_type: ThreeDEdgeType::HasFluid, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── PARTICLE SYSTEMS ──
    for ps in &analysis.particle_systems {
        let pid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: pid, node_type: ThreeDNodeType::ParticleSystem,
            content: format!("Particles: {} {:?} count={}", ps.name, ps.particle_type, ps.count),
            physics_type: Some("Particles".into()),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Particles/{}", project_id, graph_id, ps.ps_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["particles".into(), format!("{:?}", ps.particle_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        ps_id_to_nid.insert(ps.ps_id, pid);
        if let Some(&obj_nid) = obj_id_to_nid.get(&ps.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: pid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── FORCE FIELDS ──
    for ff in &analysis.force_fields {
        let fid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: fid, node_type: ThreeDNodeType::ForceField,
            content: format!("ForceField {:?}: strength={:.2}", ff.field_type, ff.strength),
            physics_type: Some(format!("{:?}", ff.field_type)),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/ForceField/{}", project_id, graph_id, ff.ff_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["force-field".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&ff.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: fid, edge_type: ThreeDEdgeType::InfluencedByForce, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // ForceField → all rigid bodies
        for (_, &rb_nid) in &rb_id_to_nid {
            edges.push(ThreeDGraphEdge { edge_id, from_node: fid, to_node: rb_nid, edge_type: ThreeDEdgeType::InfluencedByForce, weight: ff.strength.abs() as f32 / 100.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── CAMERAS ──
    for cam in &analysis.cameras {
        let cid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: cid, node_type: ThreeDNodeType::Camera,
            content: format!("Camera {:?}: focal={:.1}mm fov={:.1}° active={}", cam.camera_type, cam.focal_length, cam.fov_horizontal.to_degrees(), cam.is_active),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Camera/{}", project_id, graph_id, cam.camera_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["camera".into(), format!("{:?}", cam.camera_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&cam.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: cid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── LIGHTS ──
    for light in &analysis.lights {
        let lid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: lid, node_type: ThreeDNodeType::Light,
            content: format!("Light {:?}: energy={:.1}W shadow={}", light.light_type, light.energy, light.cast_shadow),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Light/{}", project_id, graph_id, light.light_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["light".into(), format!("{:?}", light.light_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&obj_nid) = obj_id_to_nid.get(&light.object_id) {
            edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: lid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── SPEAKERS and their SOUNDS (2026-12-15): a speaker was only a supplied record; now a Speaker node on its object, and a Sound node ONLY where the file states a sound path ──
    for sp in &analysis.speakers {
        let sid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: sid, node_type: ThreeDNodeType::Speaker,
            content: format!("Speaker {}: volume {:.2} pitch {:.2} distance {:.1}..{:.1} attenuation {:.2}", sp.name, sp.volume, sp.pitch, sp.min_distance, sp.max_distance, sp.attenuation),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Speaker/{}", project_id, graph_id, sp.speaker_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["speaker".into(), "audio".into()], hotness_score: 0.0, ..Default::default()
        });
        match obj_id_to_nid.get(&sp.object_id) {
            Some(&obj_nid) => { edges.push(ThreeDGraphEdge { edge_id, from_node: obj_nid, to_node: sid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            None => { edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
        }
        node_id += 1;
        if let Some(path) = sp.sound_path.as_ref().filter(|p| !p.trim().is_empty()) {
            let snd = node_id;
            nodes.push(ThreeDGraphNode {
                node_id: snd, node_type: ThreeDNodeType::Sound,
                content: format!("Sound {} played by speaker {}", path, sp.name),
                materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/Sound/{}", project_id, graph_id, sp.speaker_id)),
                provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["sound".into(), "audio".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(ThreeDGraphEdge { edge_id, from_node: sid, to_node: snd, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }
    }

    // ── WORLD ──
    if let Some(ref world) = analysis.world {
        let wid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: wid, node_type: ThreeDNodeType::World,
            content: format!("World: {} bg={}", world.name, world.background_type),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/World", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["world".into(), "environment".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: wid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── VSE STRIPS ──
    for strip in analysis.vse_strips.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let sid = node_id;
        nodes.push(ThreeDGraphNode {
            node_id: sid, node_type: ThreeDNodeType::VSEStrip,
            content: format!("VSEStrip {:?}: {} ch={} frames={}-{}", strip.strip_type, strip.name, strip.channel, strip.frame_start, strip.frame_end),
            frame_range: Some((strip.frame_start as f32, strip.frame_end as f32)),
            materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/VSE/{}", project_id, graph_id, strip.strip_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: vec!["vse".into(), format!("{:?}", strip.strip_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(ThreeDGraphEdge { edge_id, from_node: root_id, to_node: sid, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): PRODUCT STEP — modifiers, shape keys and textures are in the analysis but were never graphed. Modifier nodes + `HasModifier` object → modifier (ObjectInfo.modifier_ids); ShapeKey nodes + `ShapeKeyAffects` shape key → the object's mesh data node (ObjectInfo.data_id → mesh node; the object itself when its data is not a graphed mesh); Texture nodes (Contains from the root). `TextureUses` means a SHADER NODE uses a texture and needs shader-node → texture ids (not carried) — reserved; it is not faked from material.texture_ids.
    {
        let mut mod_nid: HashMap<u64, u64> = HashMap::new(); let mut sk_nid: HashMap<u64, u64> = HashMap::new();
        macro_rules! tnode { ($ty:expr, $content:expr, $path:expr, $kw:expr) => {{ let id = node_id; nodes.push(ThreeDGraphNode { node_id: id, node_type: $ty, content: $content, materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/{}", project_id, graph_id, $path)), provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1, keywords: vec![$kw.into()], hotness_score: 0.0, ..Default::default() }); node_id += 1; id }}; }
        macro_rules! tlink { ($a:expr, $b:expr, $t:expr) => {{ edges.push(ThreeDGraphEdge { edge_id, from_node: $a, to_node: $b, edge_type: $t, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }}; }
        for m in &analysis.modifiers { let id = tnode!(ThreeDNodeType::Modifier, format!("Modifier {} {:?}", m.name, m.modifier_type), format!("Modifier/{}", m.modifier_id), "modifier"); mod_nid.insert(m.modifier_id, id); }
        for k in &analysis.shape_keys { let id = tnode!(ThreeDNodeType::ShapeKey, format!("ShapeKey {} value={:.3} ref={}", k.name, k.value, k.reference_key), format!("ShapeKey/{}", k.shapekey_id), "shape-key"); sk_nid.insert(k.shapekey_id, id); if let Some(n) = nodes.iter_mut().find(|n| n.node_id == id) { n.value = Some(k.value); } }
        // 2026-12-02: drivers were never graphed. A shape key that names its driver is `DrivenBy` it, and the driver `Drives` the key (the one driven object the analysis states).
        let mut drv_nid: HashMap<u64, u64> = HashMap::new();
        for d in &analysis.drivers { let id = tnode!(ThreeDNodeType::Driver, format!("Driver {} {:?} {}", d.driver_id, d.driver_type, d.data_path), format!("Driver/{}", d.driver_id), "driver"); tlink!(root_id, id, ThreeDEdgeType::Contains); drv_nid.insert(d.driver_id, id); }
        for k in &analysis.shape_keys {
            if let (Some(&kn), Some(&dn)) = (sk_nid.get(&k.shapekey_id), k.driver_id.as_ref().and_then(|d| drv_nid.get(d))) { tlink!(kn, dn, ThreeDEdgeType::DrivenBy); tlink!(dn, kn, ThreeDEdgeType::Drives); }
        }
        // UVLayerOf (2026-12-03): each UV set the analysis lists → the mesh it names (the sets were never graphed)
        for uv in &analysis.uv_maps {
            let Some(&mesh) = mesh_id_to_nid.get(&uv.mesh_id) else { continue };
            let id = tnode!(ThreeDNodeType::UVMap, format!("UV map {} layer={}", uv.name, uv.layer_index), format!("UVMap/{}", uv.uv_id), "uv");
            tlink!(id, mesh, ThreeDEdgeType::UVLayerOf);
        }
        for t in &analysis.textures { let id = tnode!(ThreeDNodeType::Texture, format!("Texture {} {:?} {}x{}", t.name, t.texture_type, t.width, t.height), format!("Texture/{}", t.texture_id), "texture"); tlink!(root_id, id, ThreeDEdgeType::Contains); }
        for o in &analysis.objects { let Some(&on) = obj_id_to_nid.get(&o.object_id) else { continue };
            for mid in &o.modifier_ids { if let Some(&mn) = mod_nid.get(mid) { tlink!(on, mn, ThreeDEdgeType::HasModifier); } }
            let target = o.data_id.and_then(|d| mesh_id_to_nid.get(&d).copied()).unwrap_or(on);
            for kid in &o.shape_key_ids { if let Some(&kn) = sk_nid.get(kid) { tlink!(kn, target, ThreeDEdgeType::ShapeKeyAffects); } }
        }
    }

    // CollidesWith (2026-12-03, JUDGED): two rigid-body objects whose axis-aligned boxes (location ± dimensions/2; rotation ignored) overlap are NOMINATED
    if run_judge {
        let bodies: Vec<&ObjectInfo> = analysis.objects.iter().filter(|o| o.rigid_body_id.is_some()).collect();
        for (i, a) in bodies.iter().enumerate() {
            for b in bodies.iter().skip(i + 1) {
                let overlap: Vec<f64> = (0..3).map(|k| (a.location[k] + a.dimensions[k] / 2.0).min(b.location[k] + b.dimensions[k] / 2.0) - (a.location[k] - a.dimensions[k] / 2.0).max(b.location[k] - b.dimensions[k] / 2.0)).collect();
                if overlap.iter().any(|&v| v <= 0.0) { continue; }
                let (Some(&an), Some(&bn)) = (obj_id_to_nid.get(&a.object_id), obj_id_to_nid.get(&b.object_id)) else { continue };
                let q = format!(
                    "Two rigid bodies in a 3D scene. \"{}\" ({:?}) at {:?} with dimensions {:?}. \"{}\" ({:?}) at {:?} with dimensions {:?}. Their axis-aligned boxes \
                     (rotation ignored) overlap by {:?} along x, y, z. Do these two bodies collide with each other (as opposed to one containing, supporting or merely sharing a box with the other)?",
                    a.name, a.object_type, a.location, a.dimensions, b.name, b.object_type, b.location, b.dimensions, overlap);
                let ex = executor;
                let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                let record = judge::verdict_record("3d:collides_with", "bounding boxes of two rigid bodies overlap", &q, yes);
                if yes {
                    let mut properties = HashMap::new();
                    properties.insert("judgement".to_string(), record);
                    edges.push(ThreeDGraphEdge { edge_id, from_node: an, to_node: bn, edge_type: ThreeDEdgeType::CollidesWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<ThreeDGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<ThreeDGraphNode>, edges: &mut Vec<ThreeDGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: ThreeDNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/ThreeD/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(ThreeDGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, ..Default::default() });
            edges.push(ThreeDGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: ThreeDEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<ThreeDGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: ThreeDEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(ThreeDGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        for w in &analysis.stated_links.vertex_weights {
            let (Some(vg), Some(mesh)) = (analysis.vertex_groups.iter().find(|g| g.vg_id == w.vg_id), by(&nodes, format!("/Mesh/{}", w.mesh_id))) else { continue };
            let gn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThreeDNodeType::VertexGroup, format!("VertexGroup/{}", vg.vg_id), format!("Vertex group {} ({} vertices)", vg.name, vg.vertex_count));
            link(&mut edges, &mut edge_id, gn, mesh, ThreeDEdgeType::VertexGroupWeights, serde_json::json!({ "weighted_vertices": w.weighted_vertices, "mean_weight": w.mean_weight }));
        }
        for st in &analysis.stated_links.shader_textures {
            let (Some(sn), Some(t)) = (by(&nodes, format!("/ShaderNode/{}", st.shader_node_id)), by(&nodes, format!("/Texture/{}", st.texture_id))) else { continue };
            link(&mut edges, &mut edge_id, sn, t, ThreeDEdgeType::TextureUses, serde_json::json!("stated shader node texture"));
        }
        for b in &analysis.stated_links.nla_blends {
            let track = |id: u64| analysis.nla_tracks.iter().find(|t| t.track_id == id);
            let (Some(a), Some(z)) = (track(b.track_a), track(b.track_b)) else { continue };
            let x = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThreeDNodeType::NLATrack, format!("NLATrack/{}", a.track_id), format!("NLA track {} ({} strips)", a.name, a.strip_count));
            let y = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThreeDNodeType::NLATrack, format!("NLATrack/{}", z.track_id), format!("NLA track {} ({} strips)", z.name, z.strip_count));
            link(&mut edges, &mut edge_id, x, y, ThreeDEdgeType::NLABlends, serde_json::json!(b.blend_mode));
        }
        // ModifiesAnimation: an F-curve lists its own modifiers
        for fc in analysis.fcurves.iter().filter(|f| !f.modifier_types.is_empty()) {
            let curve = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThreeDNodeType::FCurve, format!("FCurve/{}", fc.fcurve_id), format!("F-curve {}[{}]", fc.data_path, fc.array_index));
            for (i, m) in fc.modifier_types.iter().enumerate() {
                let mn = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, ThreeDNodeType::AnimationModifier, format!("FCurve/{}/Modifier/{i}", fc.fcurve_id), format!("F-curve modifier {m}"));
                link(&mut edges, &mut edge_id, mn, curve, ThreeDEdgeType::ModifiesAnimation, serde_json::json!("listed on the F-curve"));
            }
        }
        // SimilarTo: each mesh's closest other mesh by vertex and face counts is NOMINATED, a yes/no decides
        if run_judge {
            let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
            let gap = |a: &MeshInfo, b: &MeshInfo| {
                let rel = |x: u32, y: u32| (x as f64 - y as f64).abs() / (x.max(y).max(1)) as f64;
                rel(a.vertex_count, b.vertex_count) + rel(a.face_count, b.face_count)
            };
            for a in &analysis.meshes {
                let Some(b) = analysis.meshes.iter().filter(|b| b.mesh_id != a.mesh_id).min_by(|x, y| gap(a, x).total_cmp(&gap(a, y))) else { continue };
                if !asked.insert((a.mesh_id.min(b.mesh_id), a.mesh_id.max(b.mesh_id))) { continue; }
                let (Some(x), Some(y)) = (by(&nodes, format!("/Mesh/{}", a.mesh_id)), by(&nodes, format!("/Mesh/{}", b.mesh_id))) else { continue };
                let q = format!("Two meshes. \"{}\": {} vertices, {} edges, {} faces, manifold {}. \"{}\": {} vertices, {} edges, {} faces, manifold {}. Are these two meshes similar shapes?", a.name, a.vertex_count, a.edge_count, a.face_count, a.is_manifold, b.name, b.vertex_count, b.edge_count, b.face_count, b.is_manifold);
                let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("3d:similar_mesh", "closest mesh by vertex and face counts", &q, yes);
                if yes { link(&mut edges, &mut edge_id, x, y, ThreeDEdgeType::SimilarTo, record); }
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let graph_up = analysis.up_axis.clone();
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&ThreeDGraph {
        graph_id, project_id, source_description: format!("{} {}", analysis.source_format, analysis.source_path.as_deref().unwrap_or("")),
        nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
        up_axis: Some(glue::up_name(&graph_up).to_string()),
        state: GraphStateType::Created,
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        zero_shot_relations: vec![], zero_shot_rejected: vec![],
    }) {
        eprintln!("3D save_graph failed: file=assets/pipelines/modalities/3D/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs_sem) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
    let mut zs_accepted = zs_sem.accepted;
    let mut zs_rejected = zs_sem.rejected;
    let valid_ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid_ids.contains(&from) && valid_ids.contains(&to) && from != to {
            edges.push(ThreeDGraphEdge {
                edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── SPATIAL RELATIONSHIPS (GEOMETRIC; replaces the LLM inference) ──
    // From world-space bounding boxes + the scene's up axis. Objects without a box are
    // skipped and noted (never guessed). Confidence "derived".
    {
        let mut spatial_notes: Vec<String> = Vec::new();
        // The relations fn reads the whole graph — build the temp view from
        // the nodes/edges this action assembled (the graph_id assignment
        // happens later at save_graph).
        let spatial_graph = ThreeDGraph {
            graph_id, project_id, source_description: String::new(),
            nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
            up_axis: Some(glue::up_name(&graph_up).to_string()),
            state: GraphStateType::Created,
            state_history: vec![],
            created_at: now.clone(), updated_at: now.clone(), version: 1,
            version_notes: vec![], zero_shot_relations: vec![], zero_shot_rejected: vec![],
        };
        match glue::relations_for_graph(&spatial_graph, &graph_up, &SpatialMethod::BoundingBox) {
            Ok((rels, notes)) => {
                spatial_notes = notes;
                for (from, to, etype, props) in rels {
                    if valid_ids.contains(&from) && valid_ids.contains(&to) && from != to {
                        let mut properties: HashMap<String, serde_json::Value> = HashMap::new();
                        if let Some(o) = props.as_object() {
                            for (k, v) in o {
                                properties.insert(k.clone(), v.clone());
                            }
                        }
                        edges.push(ThreeDGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::ComputedFromGeometry, version: 1, properties, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
            Err(e) => spatial_notes.push(e),
        }
        for n in &spatial_notes {
            eprintln!("3D create_graph spatial: {n}");
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes {
        if let Some(&d) = deg.get(&n.node_id) {
            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }

    let mut final_graph = ThreeDGraph {
        graph_id, project_id,
        source_description: format!("{} {}", analysis.source_format, analysis.source_path.unwrap_or_default()),
        nodes, edges, root_node_id: root_id, up_axis: Some(glue::up_name(&graph_up).to_string()), state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
        zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-17: what is nested inside a list item and has a declared node type is drawn under that item's node: NLA strips under their track, a compositor tree's named nodes under
    // the tree, a layer's passes under the layer, a texture's image under the texture. The parent is the i-th node of the parent's type; if the counts differ, the root.
    {
        supplied_records::typed(&[("nla_strip", "NLAStrip"), ("compositor_node", "CompositorNode"), ("render_pass", "RenderPass"), ("texture_image", "Image")]);
        let root = final_graph.root_node_id;
        let parents = |nodes: &[ThreeDGraphNode], kind: fn(&ThreeDNodeType) -> bool, items: usize| -> Vec<u64> {
            let ids: Vec<u64> = nodes.iter().filter(|n| kind(&n.node_type)).map(|n| n.node_id).collect();
            if ids.len() == items { ids } else { vec![root; items] }
        };
        let mut children: Vec<(u64, Vec<(String, serde_json::Value)>)> = Vec::new();
        let tracks = parents(&final_graph.nodes, |k| matches!(k, ThreeDNodeType::NLATrack), analysis.nla_tracks.len());
        for (track, parent) in analysis.nla_tracks.iter().zip(tracks) {
            children.push((parent, track.strips.iter().filter_map(|s| Some(("nla_strip".to_string(), serde_json::to_value(s).ok()?))).collect()));
        }
        let trees = parents(&final_graph.nodes, |k| matches!(k, ThreeDNodeType::CompositorNodeTree), analysis.compositor_trees.len());
        for (tree, parent) in analysis.compositor_trees.iter().zip(trees) {
            let mut items: Vec<(String, serde_json::Value)> = Vec::new();
            for (role, names) in [("input", &tree.input_nodes), ("output", &tree.output_nodes), ("file_output", &tree.file_outputs)] {
                items.extend(names.iter().map(|n| ("compositor_node".to_string(), serde_json::json!({ "name": n, "role": role }))));
            }
            children.push((parent, items));
        }
        let layers = parents(&final_graph.nodes, |k| matches!(k, ThreeDNodeType::RenderLayer), analysis.render_layers.len());
        for (layer, parent) in analysis.render_layers.iter().zip(layers) {
            children.push((parent, layer.passes.iter().map(|p| ("render_pass".to_string(), serde_json::json!({ "pass": p, "layer": layer.name }))).collect()));
        }
        let textures = parents(&final_graph.nodes, |k| matches!(k, ThreeDNodeType::Texture), analysis.textures.len());
        for (texture, parent) in analysis.textures.iter().zip(textures) {
            if let Some(path) = texture.image_path.as_ref().filter(|p| !p.trim().is_empty()) {
                children.push((parent, vec![("texture_image".to_string(), serde_json::json!({ "path": path, "width": texture.width, "height": texture.height, "color_space": texture.color_space }))]));
            }
        }
        for (parent, items) in children {
            if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(parent), &items) {
                eprintln!("3d create_graph: nested nodes under {parent} not drawn: {e}");
            }
        }
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("3D save_graph failed: file=assets/pipelines/modalities/3D/main.rs container={graph_id} stage=enriched error={e}");
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under a provisional id, so nothing above touched the stored graph; the rebuilt
    // graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            // 2026-12-19 (master prompt 0.13 B): the stored file keeps its own container id (`zsei_container_id`, which is not the id the host knows this graph by) and
            // its own keyword rule (`container_keywords`); the file this pass saved its build to goes once the pass is written
            Ok(rebuilt) => graph_enrich::finish_stored(&graph_enrich::graph_path("3d_graph", existing), existing, Some(executor.judged_pass_file(existing)), &rebuilt, Some(container_keywords), |q| async move { enrich_zsei(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => ThreeDModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => ThreeDModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = executor.persist_zsei(&final_graph, project_id).await {
        eprintln!("3D CreateGraph: ZSEI container persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

pub async fn execute(input: ThreeDModalityAction) -> Result<ThreeDModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        ThreeDModalityAction::AnalyzeScene { data, extract_hierarchy, extract_physics, extract_animation, extract_materials } => {
            // REAL readers (readers.rs/glue.rs): values come from the file; unsupported sources are an
            // honest error, never a canned analysis (the old fps 24 / frame_end 250 / up Z defaults are gone).
            let analysis_id = executor.generate_id();
            let mut analysis = glue::analyze_scene(analysis_id, &data, extract_materials, extract_animation)?;
            if extract_physics {
                analysis.processing_notes.push("physics extraction requested: no physics reader exists for this source; none was fabricated".to_string());
            }
            let _ = extract_hierarchy; // the node hierarchy is always part of the result when the format has one
            Ok(ThreeDModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        ThreeDModalityAction::AnalyzeMesh { data, compute_normals, compute_uv, compute_topology } => {
            let mut analysis = glue::analyze_mesh(executor.generate_id(), &data)?;
            if compute_normals {
                analysis.processing_notes.push("compute_normals requested: normals are reported only if present in the file; none were synthesized".to_string());
            }
            if compute_uv {
                analysis.processing_notes.push("compute_uv requested: UV coordinates are reported only if present in the file; none were generated".to_string());
            }
            let _ = compute_topology; // edge/manifold topology is always computed from the faces
            Ok(ThreeDModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        ThreeDModalityAction::ReadMesh { file_path } => {
            let bytes = std::fs::read(&file_path).map_err(|e| format!("cannot read '{}': {}", file_path, e))?;
            let lower = file_path.to_lowercase();
            let meshes: Vec<readers::Mesh> = if lower.ends_with(".obj") { readers::parse_obj(&String::from_utf8_lossy(&bytes))? }
                else if lower.ends_with(".stl") { vec![readers::parse_stl(&bytes)?] }
                else if lower.ends_with(".ply") { vec![readers::parse_ply(&bytes)?] }
                else if lower.ends_with(".gltf") || lower.ends_with(".glb") {
                    let dir = std::path::Path::new(&file_path).parent().map(|p| p.to_path_buf());
                    let scene = readers::parse_gltf(&bytes, dir.as_deref())?;
                    scene.meshes.iter().enumerate().map(|(mi, m)| match scene.nodes.iter().find(|n| n.mesh == Some(mi)) { Some(n) => mesh_study::to_world(m, &n.world), None => m.clone() }).collect()
                } else { return Err(format!("no mesh reader for '{}' (supported: .obj .stl .ply .gltf .glb)", file_path)); };
            let v = serde_json::json!(meshes.iter().map(|m| serde_json::json!({"name": m.name, "positions": m.positions, "faces": m.faces})).collect::<Vec<_>>());
            Ok(ThreeDModalityOutput { success: true, query_result: Some(serde_json::json!({"meshes": v, "engine": "native 3D readers"})), ..Default::default() })
        }

        ThreeDModalityAction::StudyMesh { data } => {
            let mut gltf_flags: Option<Vec<(bool, usize)>> = None;
            let meshes: Vec<readers::Mesh> = match &data {
                MeshDataSource::FromFile { file_path, object_name } => {
                    let bytes = std::fs::read(file_path).map_err(|e| format!("cannot read '{}': {}", file_path, e))?;
                    let lower = file_path.to_lowercase();
                    let mut ms: Vec<readers::Mesh> = if lower.ends_with(".obj") {
                        readers::parse_obj(&String::from_utf8_lossy(&bytes))?
                    } else if lower.ends_with(".stl") {
                        vec![readers::parse_stl(&bytes)?]
                    } else if lower.ends_with(".ply") {
                        vec![readers::parse_ply(&bytes)?]
                    } else if lower.ends_with(".gltf") || lower.ends_with(".glb") {
                        // glTF: study each mesh in WORLD space (its first instancing node's world matrix), so dimensions are scene units — before this the real Khronos Duck read
                        // 165.5 wide (local units) instead of 1.655. A mesh no node instances is studied in local space (world_space stays false).
                        let dir = std::path::Path::new(file_path).parent().map(|p| p.to_path_buf());
                        let scene = readers::parse_gltf(&bytes, dir.as_deref())?;
                        let mut placed: Vec<readers::Mesh> = Vec::new();
                        let mut flags: Vec<(bool, usize)> = Vec::new();
                        for (mi, m) in scene.meshes.iter().enumerate() {
                            let nodes: Vec<&readers::GNode> = scene.nodes.iter().filter(|n| n.mesh == Some(mi)).collect();
                            match nodes.first() {
                                Some(n) => { placed.push(mesh_study::to_world(m, &n.world)); flags.push((true, nodes.len())); }
                                None => { placed.push(m.clone()); flags.push((false, 0)); }
                            }
                        }
                        gltf_flags = Some(flags);
                        placed
                    } else {
                        return Err(format!("no mesh reader for '{}' (supported: .obj .stl .ply .gltf .glb)", file_path));
                    };
                    if let Some(name) = object_name { ms.retain(|m| &m.name == name); }
                    ms
                }
                MeshDataSource::RawArrays { vertices, faces, .. } => vec![readers::Mesh {
                    name: "raw_mesh".to_string(),
                    positions: vertices.iter().map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]).collect(),
                    faces: faces.iter().map(|f| vec![f[0], f[1], f[2]]).collect(),
                    ..Default::default()
                }],
                MeshDataSource::FromGraph { .. } => return Err("StudyMesh reads a file or raw arrays (graph meshes carry metrics already: use GetGraph)".to_string()),
            };
            if meshes.is_empty() { return Err("no mesh found to study".to_string()); }
            let mut studies: Vec<mesh_study::MeshStudyResult> = meshes.iter().map(mesh_study::study).collect();
            if let Some(flags) = &gltf_flags {
                if flags.len() == studies.len() {
                    for (st, (ws, n)) in studies.iter_mut().zip(flags.iter()) { st.world_space = *ws; st.instances = *n; }
                }
            }
            Ok(ThreeDModalityOutput { success: true, query_result: Some(serde_json::to_value(&studies).map_err(|e| e.to_string())?), ..Default::default() })
        }

        ThreeDModalityAction::AnalyzeRig { data, .. } => {
            let analysis_id = executor.generate_id();
            let analysis = match &data {
                ArmatureDataSource::FromFile { file_path, armature_name } => glue::analyze_rig(analysis_id, file_path, armature_name.as_deref())?,
                ArmatureDataSource::URDF { .. } => return Err("URDF robots are owned by the kinematics modality (121): use its ImportURDF action".to_string()),
                ArmatureDataSource::FromGraph { .. } => return Err("reading an armature back from a graph is not built: use GetGraph".to_string()),
            };
            Ok(ThreeDModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        ThreeDModalityAction::AnalyzeAnimation { data, .. } => {
            let analysis_id = executor.generate_id();
            let analysis = match &data {
                AnimationDataSource::BVH { file_path } => glue::analyze_rig(analysis_id, file_path, None)?,
                AnimationDataSource::FromFile { file_path, action_name } => glue::analyze_animation(analysis_id, file_path, action_name.as_deref())?,
                AnimationDataSource::FBX { .. } | AnimationDataSource::AlembicCache { .. } => return Err("FBX / Alembic animation is not read (binary formats without a native reader yet); nothing was fabricated".to_string()),
                AnimationDataSource::FromGraph { .. } => return Err("reading an action back from a graph is not built: use GetGraph".to_string()),
            };
            Ok(ThreeDModalityOutput { success: true, analysis: Some(analysis), ..Default::default() })
        }

        ThreeDModalityAction::AnalyzePhysics { .. } => {
            Err("AnalyzePhysics not implemented: no physics-description reader exists (an empty analysis was NOT returned as success)".to_string())
        }

        ThreeDModalityAction::AnalyzeMaterials { data, .. } => {
            // 2026-12-06 (register: an echo). Only one of the three sources was answered, by copying its parameters; a graph
            // material and a texture set were refused. Now each source is analysed for what it states. The analysis of a
            // metallic-roughness parameter set is the model's own arithmetic — the reflectance at normal incidence, the diffuse
            // albedo, the GGX alpha, the surface class — and a range check on every parameter; a graph material is read from its
            // node's text; a texture set is read from its maps (decoded with the image crate, every statistic over all of its
            // texels): the mean albedo, the mean roughness and metallicity by the glTF channel
            // convention, the mean occlusion, the mean normal and how flat the map is, the mean emission. A value the source does
            // not state is absent; a map that cannot be read is named with its reason.
            // The metallic-roughness model's arithmetic on the parameters as stated. A parameter the source does not state is None,
            // and every value that needs it is absent.
            fn pbr_analysis(base_color: Option<[f32; 4]>, metallic: Option<f32>, roughness: Option<f32>, alpha: Option<f32>, emissive: Option<[f32; 3]>) -> serde_json::Value {
                let mut out_of_range: Vec<String> = Vec::new();
                let mut range = |name: String, v: f32| {
                    if !v.is_finite() {
                        out_of_range.push(format!("{name} {v} is not a finite number"));
                    } else if !(0.0..=1.0).contains(&v) {
                        out_of_range.push(format!("{name} {v} is outside [0, 1]"));
                    }
                };
                if let Some(m) = metallic {
                    range("metallic".to_string(), m);
                }
                if let Some(r) = roughness {
                    range("roughness".to_string(), r);
                }
                if let Some(a) = alpha {
                    range("alpha".to_string(), a);
                }
                if let Some(c) = base_color {
                    for (i, v) in c.iter().enumerate() {
                        range(format!("base color component {i}"), *v);
                    }
                }
                // a value that is not a finite number takes no part in what follows: every figure derived from it would be
                // absent or wrong (a NaN metallicity is not "a dielectric")
                let base_color = base_color.filter(|c| c.iter().all(|v| v.is_finite()));
                let metallic = metallic.filter(|m| m.is_finite());
                let roughness = roughness.filter(|r| r.is_finite());
                let alpha = alpha.filter(|a| a.is_finite());
                let emissive = emissive.filter(|e| e.iter().all(|v| v.is_finite()));
                // a dielectric reflects 0.04 at normal incidence, a metal its base colour, a blend the mix; with no base
                // colour stated a metal's reflectance is not known, and is absent
                let f0 = match (base_color, metallic) {
                    (Some(c), Some(m)) => Some([0.04 * (1.0 - m) + c[0] * m, 0.04 * (1.0 - m) + c[1] * m, 0.04 * (1.0 - m) + c[2] * m]),
                    _ => None,
                };
                // the diffuse albedo is the base colour a metal keeps none of
                let diffuse = base_color.zip(metallic).map(|(c, m)| [c[0] * (1.0 - m), c[1] * (1.0 - m), c[2] * (1.0 - m)]);
                let class = metallic.map(|m| {
                    if m >= 1.0 { "a metal" } else if m > 0.0 { "a metal-dielectric blend (a coated or worn surface)" } else { "a dielectric" }
                });
                serde_json::json!({
                    "class": class,
                    "reflectance_at_normal_incidence_rgb": f0,
                    "diffuse_albedo_rgb": diffuse,
                    "ggx_alpha": roughness.map(|r| r * r),
                    "surface": alpha.map(|a| if a < 1.0 { "transparent (alpha below one)" } else { "opaque" }),
                    "emits_light": emissive.map(|e| e.iter().any(|v| *v > 0.0)),
                    "in_range": out_of_range.is_empty(),
                    "out_of_range": out_of_range,
                })
            }
            // Every statistic a map can carry, summed over ALL of its texels — never over a subsample (the crate's thumbnail
            // keeps one source pixel per target pixel): the sum of each 8-bit channel as stored and in linear light, and for a
            // normal map the mean of its unit normals and the share of texels within 15° of flat (the +Z axis).
            struct MapStats {
                width: u32,
                height: u32,
                texels: usize,
                channel_sum: [f64; 4],
                linear_sum: [f64; 4],
                normal_texels: usize,
                mean_normal: [f64; 3],
                flat: usize,
            }
            // sRGB (IEC 61966-2-1) to linear light
            fn to_linear(c: f64) -> f64 {
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            }
            // One texture map read from disk as 8-bit RGBA; the decoded image is not kept beyond its sums.
            fn read_map(path: &str) -> Result<MapStats, String> {
                let buf = image::open(path).map_err(|e| format!("{path}: {e}"))?.into_rgba8();
                let (w, h) = (buf.width(), buf.height());
                let mut s = MapStats {
                    width: w, height: h, texels: w as usize * h as usize,
                    channel_sum: [0.0; 4], linear_sum: [0.0; 4], normal_texels: 0, mean_normal: [0.0; 3], flat: 0,
                };
                let mut normal_sum = [0f64; 3];
                let flat_z = 15f64.to_radians().cos(); // a normal within 15 degrees of +Z counts as flat (2026-12-12: was the non-existent f64::to_cos)
                for p in buf.pixels() {
                    for a in 0..4 {
                        s.channel_sum[a] += p.0[a] as f64 / 255.0;
                    }
                    // alpha is linear as stored; the three colour channels of a glTF colour texture are stored sRGB-encoded
                    s.linear_sum[0] += to_linear(p.0[0] as f64 / 255.0);
                    s.linear_sum[1] += to_linear(p.0[1] as f64 / 255.0);
                    s.linear_sum[2] += to_linear(p.0[2] as f64 / 255.0);
                    s.linear_sum[3] += p.0[3] as f64 / 255.0;
                    let v = [p.0[0] as f64 / 127.5 - 1.0, p.0[1] as f64 / 127.5 - 1.0, p.0[2] as f64 / 127.5 - 1.0];
                    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    // a texel that encodes a normal decodes to about unit length; one that decodes to less than half of that
                    // encodes no direction (a grey or a colour where a normal map was expected): counted, not interpreted
                    if len < 0.5 {
                        continue;
                    }
                    let u = [v[0] / len, v[1] / len, v[2] / len];
                    for a in 0..3 {
                        normal_sum[a] += u[a];
                    }
                    if u[2] >= flat_z {
                        s.flat += 1;
                    }
                    s.normal_texels += 1;
                }
                let d = (s.normal_texels.max(1)) as f64;
                for a in 0..3 {
                    s.mean_normal[a] = normal_sum[a] / d;
                }
                Ok(s)
            }
            // the mean of one channel over every texel of the map, as stored
            fn mean(s: &MapStats, channel: usize) -> f64 {
                s.channel_sum[channel] / (s.texels.max(1)) as f64
            }
            // the mean of one channel over every texel of the map, in linear light
            fn mean_linear(s: &MapStats, channel: usize) -> f64 {
                s.linear_sum[channel] / (s.texels.max(1)) as f64
            }

            match data {
                MaterialDataSource::GLTF_PBR { base_color, metallic, roughness, emissive } => {
                    // the parameters as given, with the alpha of the base colour as the material's alpha
                    let mat = MaterialInfo {
                        material_id: executor.generate_id(), name: "gltf_pbr".into(), base_color, metallic, roughness,
                        emission: emissive, alpha: base_color[3], ..Default::default()
                    };
                    let analysis = pbr_analysis(Some(base_color), Some(metallic), Some(roughness), Some(base_color[3]), Some(emissive));
                    Ok(ThreeDModalityOutput {
                        success: true,
                        analysis: Some(ThreeDAnalysisResult {
                            materials: vec![mat],
                            processing_notes: vec![
                                "the supplied metallic-roughness parameters, and the model's arithmetic on them in query_result".to_string(),
                                "MaterialInfo fields the source does not state are 0, not measured; the analysis states what is absent".to_string(),
                            ],
                            ..Default::default()
                        }),
                        query_result: Some(serde_json::json!({
                            "source": "GLTF_PBR",
                            "material": analysis,
                            "basis": "the metallic-roughness model's own arithmetic: a dielectric reflects 0.04 at normal incidence, a metal its base colour, a blend the mix; the diffuse albedo is the base colour a metal keeps none of; the GGX alpha is the roughness squared",
                        })),
                        ..Default::default()
                    })
                }
                MaterialDataSource::FromGraph { graph_id, material_node_id } => {
                    let graph = executor.load_graph(graph_id)?;
                    let node = graph.nodes.iter().find(|n| n.node_id == material_node_id)
                        .ok_or_else(|| format!("AnalyzeMaterials: material node {material_node_id} is not in graph {graph_id}"))?;
                    if node.node_type != ThreeDNodeType::Material {
                        return Err(format!("AnalyzeMaterials: node {material_node_id} is {:?}, not a material", node.node_type));
                    }
                    // a material node states its metallicity, roughness and alpha in its text (`metal=0.20 rough=0.50 alpha=1.00`)
                    let number_after = |key: &str| -> Option<f32> {
                        node.content.find(key)
                            .and_then(|at| node.content[at + key.len()..].split_whitespace().next())
                            .and_then(|v| v.parse::<f32>().ok())
                    };
                    let (metallic, roughness, alpha) = (number_after("metal="), number_after("rough="), number_after("alpha="));
                    let name = node.material_name.clone().unwrap_or_default();
                    if metallic.is_none() && roughness.is_none() && alpha.is_none() {
                        return Ok(ThreeDModalityOutput {
                            success: false,
                            error: Some(format!(
                                "AnalyzeMaterials: material node {material_node_id} ('{name}') states no parameter to analyse — no metallicity, roughness or alpha in its text"
                            )),
                            graph_id: Some(graph_id),
                            ..Default::default()
                        });
                    }
                    let analysis = pbr_analysis(None, metallic, roughness, alpha, None);
                    Ok(ThreeDModalityOutput {
                        success: true,
                        graph_id: Some(graph_id),
                        query_result: Some(serde_json::json!({
                            "source": "FromGraph",
                            "graph": graph_id,
                            "node": material_node_id,
                            "name": name,
                            "material": analysis,
                            "basis": "read from the material node's own text, at the precision the text carries; the node states no base colour, so the reflectance and the diffuse albedo are absent",
                        })),
                        ..Default::default()
                    })
                }
                MaterialDataSource::TextureSet { albedo, normal, roughness, metallic, ao, emissive } => {
                    let given = [&albedo, &normal, &roughness, &metallic, &ao, &emissive].iter().filter(|p| p.is_some()).count();
                    if given == 0 {
                        return Ok(ThreeDModalityOutput {
                            success: false,
                            error: Some("AnalyzeMaterials: a texture set with no map".to_string()),
                            ..Default::default()
                        });
                    }
                    let mut maps: Vec<serde_json::Value> = Vec::new();
                    let mut unreadable: Vec<serde_json::Value> = Vec::new();
                    // a map by its role; one that cannot be read is named and left out; each is decoded alone and dropped after its sums
                    let mut load = |role: &str, path: &Option<String>| -> Option<MapStats> {
                        let path = path.as_ref()?;
                        match read_map(path) {
                            Ok(stats) => {
                                maps.push(serde_json::json!({ "map": role, "path": path, "width": stats.width, "height": stats.height, "texels": stats.texels }));
                                Some(stats)
                            }
                            Err(e) => {
                                unreadable.push(serde_json::json!({ "map": role, "path": path, "reason": e }));
                                None
                            }
                        }
                    };
                    let albedo_img = load("albedo", &albedo);
                    let normal_img = load("normal", &normal);
                    let roughness_img = load("roughness", &roughness);
                    let metallic_img = load("metallic", &metallic);
                    let ao_img = load("ao", &ao);
                    let emissive_img = load("emissive", &emissive);
                    if maps.is_empty() {
                        return Ok(ThreeDModalityOutput {
                            success: false,
                            error: Some(format!("AnalyzeMaterials: none of the {given} texture map(s) could be read")),
                            query_result: Some(serde_json::json!({ "source": "TextureSet", "unreadable": unreadable })),
                            ..Default::default()
                        });
                    }
                    // the albedo: the mean colour in linear light and the mean alpha over every texel
                    let base_color = albedo_img.as_ref().map(|s| [mean_linear(s, 0), mean_linear(s, 1), mean_linear(s, 2), mean_linear(s, 3)]);
                    // glTF's channel convention: the roughness is the green channel and the metallicity the blue of the
                    // metallic-roughness map, whichever map states it (a grey metallic map carries the same value in every channel)
                    let packed = match (&roughness, &metallic) {
                        (Some(a), Some(b)) => a == b,
                        _ => false,
                    };
                    let roughness_mean = roughness_img.as_ref().map(|s| mean(s, 1));
                    let metallic_from = if packed || (roughness_img.is_some() && metallic.is_none()) { roughness_img.as_ref() } else { metallic_img.as_ref() };
                    let metallic_mean = metallic_from.map(|s| mean(s, 2));
                    let ao_mean = ao_img.as_ref().map(|s| mean(s, 0));
                    let emissive_mean = emissive_img.as_ref().map(|s| [mean_linear(s, 0), mean_linear(s, 1), mean_linear(s, 2)]);
                    let normal = normal_img.as_ref().map(|s| serde_json::json!({
                        "mean_normal": s.mean_normal,
                        "texels": s.texels,
                        "texels_without_a_direction": s.texels - s.normal_texels,
                        "texels_within_15_deg_of_flat": s.flat,
                        "flat_share": s.flat as f64 / (s.normal_texels.max(1)) as f64,
                    }));
                    let to_f32 = |v: Option<f64>| v.map(|x| x as f32);
                    let analysis = pbr_analysis(
                        base_color.map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32]),
                        to_f32(metallic_mean), to_f32(roughness_mean),
                        base_color.map(|c| c[3] as f32),
                        emissive_mean.map(|e| [e[0] as f32, e[1] as f32, e[2] as f32]),
                    );
                    let name = albedo.as_ref().and_then(|p| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_string()))
                        .unwrap_or_else(|| "texture_set".to_string());
                    // where no map states a value, the glTF 2.0 default stands (base colour [1,1,1,1], metallic 1, roughness 1,
                    // emission [0,0,0]) — a specification's default, named in the note, never a measurement
                    let mat = MaterialInfo {
                        material_id: executor.generate_id(), name,
                        base_color: base_color.map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32]).unwrap_or([1.0; 4]),
                        metallic: metallic_mean.unwrap_or(1.0) as f32,
                        roughness: roughness_mean.unwrap_or(1.0) as f32,
                        alpha: base_color.map(|c| c[3] as f32).unwrap_or(1.0),
                        emission: emissive_mean.map(|e| [e[0] as f32, e[1] as f32, e[2] as f32]).unwrap_or([0.0; 3]),
                        ..Default::default()
                    };
                    Ok(ThreeDModalityOutput {
                        success: true,
                        analysis: Some(ThreeDAnalysisResult {
                            materials: vec![mat],
                            processing_notes: vec![
                                format!("{given} map(s) given, {} read, {} not", maps.len(), unreadable.len()),
                                "means over every texel of each map, in linear light for the albedo and the emission; where no map states a value MaterialInfo takes the glTF 2.0 default (base colour [1,1,1,1], metallic 1, roughness 1, emission [0,0,0]) and query_result states which are absent".to_string(),
                            ],
                            ..Default::default()
                        }),
                        query_result: Some(serde_json::json!({
                            "source": "TextureSet",
                            "maps": maps,
                            "unreadable": unreadable,
                            "statistics": {
                                "albedo_mean_rgba_linear": base_color,
                                "roughness_mean": roughness_mean,
                                "metallic_mean": metallic_mean,
                                "occlusion_mean": ao_mean,
                                "emissive_mean_rgb_linear": emissive_mean,
                                "normal": normal,
                            },
                            "material": analysis,
                            "basis": "each map decoded in full as 8-bit RGBA, every statistic over all of its texels; the albedo and the emission are means in linear light (each texel decoded from sRGB, IEC 61966-2-1, before it is averaged) and the other maps are linear as stored; glTF's channel convention: the roughness is the green channel and the metallicity the blue, of the metallic-roughness map or of whichever map states it; a normal map's texels are counted flat within 15 degrees of the +Z axis, and a texel that decodes to less than half a unit of length encodes no direction",
                        })),
                        ..Default::default()
                    })
                }
            }
        },

        ThreeDModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        ThreeDModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        ThreeDModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            // 2026-12-06 (register: an echo). The batch was counted, not applied. Of the eight kinds of update four fell to a
            // catch-all that counted them with nothing done (`UpdateMaterial`, `UpdatePhysicsState`, `SetShapeKey`,
            // `AddConstraint`); `SetBonePose` wrote a note and stored no pose; `MoveObject` left the object's location and world box
            // where they were; an update to a node that is not in the graph was skipped in silence and `RemoveObject` counted an
            // object that was not there. Now every update is checked against the stored graph first and a batch is applied whole or
            // not at all: an update that cannot be applied is an error in the output naming its index and the reason, the graph is
            // not saved, and nothing is counted. A shape key's value, a bone's pose and an object's velocities are stored on their
            // nodes (four fields the node gained). `project_id` gives a path to an added node when the root of the graph has none.
            fn kind(u: &SceneUpdate) -> &'static str {
                match u {
                    SceneUpdate::MoveObject { .. } => "MoveObject",
                    SceneUpdate::AddObject { .. } => "AddObject",
                    SceneUpdate::RemoveObject { .. } => "RemoveObject",
                    SceneUpdate::UpdateMaterial { .. } => "UpdateMaterial",
                    SceneUpdate::UpdatePhysicsState { .. } => "UpdatePhysicsState",
                    SceneUpdate::SetBonePose { .. } => "SetBonePose",
                    SceneUpdate::SetShapeKey { .. } => "SetShapeKey",
                    SceneUpdate::AddConstraint { .. } => "AddConstraint",
                }
            }
            fn record(applied: &mut Vec<serde_json::Value>, i: usize, update: &str, node_id: u64, detail: String) {
                applied.push(serde_json::json!({ "index": i, "update": update, "node_id": node_id, "detail": detail }));
            }
            // a node's version moves up by one and the note says what changed
            fn bumped(n: &mut ThreeDGraphNode, text: String, now: &str) {
                n.version += 1;
                n.version_notes.push(VersionNote {
                    version: n.version, note: text, step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                });
            }
            // the node an id names, of one of the wanted types; the error says what was wrong
            fn node_of_type<'a>(nodes: &'a [ThreeDGraphNode], node_id: u64, want: &[ThreeDNodeType]) -> Result<&'a ThreeDGraphNode, String> {
                match nodes.iter().find(|n| n.node_id == node_id) {
                    None => Err(format!("node {node_id} is not in the graph")),
                    Some(n) if want.contains(&n.node_type) => Ok(n),
                    Some(n) => Err(format!("node {node_id} is {:?}, not the kind of node this update changes", n.node_type)),
                }
            }
            // The bone of `name` that an armature node holds: a Bone node of that name the armature has a `Contains` edge to.
            fn bone_of<'a>(nodes: &'a [ThreeDGraphNode], edges: &[ThreeDGraphEdge], armature_node_id: u64, name: &str) -> Option<&'a ThreeDGraphNode> {
                let head = format!("Bone: {name} ");
                nodes.iter().find(|n| {
                    n.node_type == ThreeDNodeType::Bone
                        && n.content.starts_with(&head)
                        && edges.iter().any(|e| e.from_node == armature_node_id && e.to_node == n.node_id && matches!(e.edge_type, ThreeDEdgeType::Contains))
                })
            }
            // Whether `target` is the object itself or a node the object points at (its mesh data).
            fn on_object(edges: &[ThreeDGraphEdge], object_node_id: u64, target: u64) -> bool {
                target == object_node_id || edges.iter().any(|e| e.from_node == object_node_id && e.to_node == target)
            }
            // The shape key of `name` on an object: a ShapeKey node of that name whose `ShapeKeyAffects` edge goes to the object or
            // to a node the object points at.
            fn shape_key_of<'a>(nodes: &'a [ThreeDGraphNode], edges: &[ThreeDGraphEdge], object_node_id: u64, name: &str) -> Option<&'a ThreeDGraphNode> {
                let head = format!("ShapeKey {name} ");
                nodes.iter().find(|n| {
                    n.node_type == ThreeDNodeType::ShapeKey
                        && n.content.starts_with(&head)
                        && edges.iter().any(|e| {
                            e.from_node == n.node_id && matches!(e.edge_type, ThreeDEdgeType::ShapeKeyAffects) && on_object(edges, object_node_id, e.to_node)
                        })
                })
            }
            // The names of the shape keys on an object (from the text a built graph gives them), for an error that lists them.
            fn shape_key_names(nodes: &[ThreeDGraphNode], edges: &[ThreeDGraphEdge], object_node_id: u64) -> Vec<String> {
                nodes.iter()
                    .filter(|n| n.node_type == ThreeDNodeType::ShapeKey && edges.iter().any(|e| e.from_node == n.node_id && matches!(e.edge_type, ThreeDEdgeType::ShapeKeyAffects) && on_object(edges, object_node_id, e.to_node)))
                    .filter_map(|n| n.content.strip_prefix("ShapeKey ").and_then(|rest| rest.split(" value=").next()).map(|s| s.to_string()))
                    .collect()
            }
            // Replaces the first number in `text` at or after `from` with `value` written to four decimals. None when no number
            // stands there: the text is left as it was.
            fn replace_number_at(text: &str, from: usize, value: f64) -> Option<String> {
                let bytes = text.as_bytes();
                let mut i = from;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let start = i;
                while i < bytes.len() && matches!(bytes[i], b'0'..=b'9' | b'.' | b'-' | b'+') {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                Some(format!("{}{value:.4}{}", &text[..start], &text[i..]))
            }

            if updates.is_empty() {
                return Ok(ThreeDModalityOutput {
                    success: true,
                    graph_id: Some(graph_id),
                    query_result: Some(serde_json::json!({
                        "updates": 0, "applied": 0, "not_applied": 0, "saved": false,
                        "reason": "no update was sent; the graph is unchanged",
                    })),
                    ..Default::default()
                });
            }

            let stored = executor.load_graph(graph_id)?;
            let mut errors: Vec<serde_json::Value> = Vec::new();
            for (i, update) in updates.iter().enumerate() {
                let (nodes, edges) = (&stored.nodes, &stored.edges);
                let checked: Result<(), String> = (|| match update {
                    SceneUpdate::MoveObject { object_node_id, .. }
                    | SceneUpdate::RemoveObject { object_node_id }
                    | SceneUpdate::UpdateMaterial { object_node_id, .. }
                    | SceneUpdate::UpdatePhysicsState { object_node_id, .. }
                    | SceneUpdate::SetShapeKey { object_node_id, .. } => {
                        node_of_type(nodes, *object_node_id, &[ThreeDNodeType::Object]).map(|_| ())
                    }
                    SceneUpdate::SetBonePose { armature_node_id, bone_name, .. } => {
                        node_of_type(nodes, *armature_node_id, &[ThreeDNodeType::Armature]).and_then(|_| {
                            if bone_of(nodes, edges, *armature_node_id, bone_name).is_some() {
                                Ok(())
                            } else {
                                let mut names: Vec<String> = nodes.iter()
                                    .filter(|n| n.node_type == ThreeDNodeType::Bone && edges.iter().any(|e| e.from_node == *armature_node_id && e.to_node == n.node_id))
                                    .filter_map(|n| n.content.strip_prefix("Bone: ").and_then(|rest| rest.split(" len=").next()).map(|s| s.to_string()))
                                    .collect();
                                names.sort_unstable();
                                Err(format!(
                                    "armature node {armature_node_id} holds no bone named '{bone_name}' (it holds: {})",
                                    if names.is_empty() { "none".to_string() } else { names.join(", ") }
                                ))
                            }
                        })
                    }
                    SceneUpdate::AddConstraint { bone_node_id, .. } => {
                        node_of_type(nodes, *bone_node_id, &[ThreeDNodeType::Bone]).map(|_| ())
                    }
                    SceneUpdate::AddObject { .. } => Ok(()),
                })();
                if let Err(reason) = checked {
                    errors.push(serde_json::json!({ "index": i, "update": kind(update), "reason": reason }));
                }
            }
            // the shape key itself is checked apart: the object must hold one of that name
            for (i, update) in updates.iter().enumerate() {
                if let SceneUpdate::SetShapeKey { object_node_id, shapekey_name, .. } = update {
                    if shape_key_of(&stored.nodes, &stored.edges, *object_node_id, shapekey_name).is_none() {
                        let mut names = shape_key_names(&stored.nodes, &stored.edges, *object_node_id);
                        names.sort_unstable();
                        errors.push(serde_json::json!({ "index": i, "update": "SetShapeKey", "reason": format!(
                            "object node {object_node_id} holds no shape key named '{shapekey_name}' (it holds: {})",
                            if names.is_empty() { "none".to_string() } else { names.join(", ") }
                        ) }));
                    }
                }
            }
            if !errors.is_empty() {
                return Ok(ThreeDModalityOutput {
                    success: false,
                    error: Some(format!(
                        "UpdateGraph (graph {graph_id}): {} of {} updates cannot be applied; a batch is applied whole or not at all, so the graph is unchanged",
                        errors.len(), updates.len()
                    )),
                    graph_id: Some(graph_id),
                    query_result: Some(serde_json::json!({
                        "updates": updates.len(), "applied": 0, "not_applied": updates.len(), "saved": false, "errors": errors,
                    })),
                    ..Default::default()
                });
            }

            let mut graph = stored;
            let now = executor.now_iso8601();
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let mut next_node = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            // the path a built graph gives a node: the root's path, else the path the project and graph ids make
            let prefix = graph.nodes.iter().find(|n| n.node_id == graph.root_node_id).and_then(|n| n.materialized_path.clone())
                .unwrap_or_else(|| format!("/Modalities/ThreeD/Project_{project_id}/Graph_{graph_id}"));
            let mut applied: Vec<serde_json::Value> = Vec::new();

            for (i, update) in updates.iter().enumerate() {
                match update {
                    SceneUpdate::MoveObject { object_node_id, new_transform } => {
                        let m = &new_transform.matrix;
                        // the location is the transform's translation
                        let loc = [m[0][3], m[1][3], m[2][3]];
                        let mut text = "its text states no location".to_string();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *object_node_id) {
                            n.transform = Some(new_transform.clone());
                            n.location = Some(loc);
                            // the world box is the object's dimensions about its new location — rotation not taken into account,
                            // the model this pipeline uses for its own collision nomination
                            if let Some(d) = n.dimensions {
                                let min = [loc[0] - d[0] / 2.0, loc[1] - d[1] / 2.0, loc[2] - d[2] / 2.0];
                                let max = [loc[0] + d[0] / 2.0, loc[1] + d[1] / 2.0, loc[2] + d[2] / 2.0];
                                n.bounding_box = Some(BoundingBox3D {
                                    min, max,
                                    center: [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0],
                                    size: [max[0] - min[0], max[1] - min[1], max[2] - min[2]],
                                });
                                n.geom = Some(serde_json::json!({ "frame": "world", "kind": "box3", "min": min, "max": max }));
                            }
                            if let Some(at) = n.content.find(" loc=(") {
                                if let Some(end) = n.content[at..].find(')') {
                                    n.content = format!("{} loc=({:.2},{:.2},{:.2}){}", &n.content[..at], loc[0], loc[1], loc[2], &n.content[at + end + 1..]);
                                    text = "the `loc=(…)` in its text was rewritten".to_string();
                                }
                            }
                            bumped(n, format!("Transform updated: location → ({:.3}, {:.3}, {:.3})", loc[0], loc[1], loc[2]), &now);
                        }
                        record(&mut applied, i, kind(update), *object_node_id, format!(
                            "transform stored; location = ({:.3}, {:.3}, {:.3}); world box = its dimensions about that location; {text}",
                            loc[0], loc[1], loc[2]
                        ));
                    }
                    SceneUpdate::AddObject { object } => {
                        let nid = next_node;
                        next_node += 1;
                        graph.nodes.push(ThreeDGraphNode {
                            node_id: nid, node_type: ThreeDNodeType::Object,
                            content: format!("Object: {} [{:?}] loc=({:.2},{:.2},{:.2}) vis={}",
                                object.name, object.object_type, object.location[0], object.location[1], object.location[2], object.visible),
                            transform: Some(object.transform.clone()),
                            location: Some(object.location),
                            dimensions: Some(object.dimensions),
                            bounding_box: object.world_bbox.clone(),
                            geom: object.world_bbox.as_ref().map(|b| serde_json::json!({"frame": "world", "kind": "box3", "min": b.min, "max": b.max})),
                            materialized_path: Some(format!("{prefix}/Object/{}", object.object_id)),
                            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                            keywords: vec!["object".into(), format!("{:?}", object.object_type).to_lowercase(), object.name.to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ThreeDGraphEdge {
                            edge_id: next_eid, from_node: graph.root_node_id, to_node: nid,
                            edge_type: ThreeDEdgeType::Contains, weight: 1.0,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                        });
                        next_eid += 1;
                        record(&mut applied, i, kind(update), nid, format!(
                            "object '{}' ({:?}) added under the scene root {} at ({:.2},{:.2},{:.2})",
                            object.name, object.object_type, graph.root_node_id, object.location[0], object.location[1], object.location[2]
                        ));
                    }
                    SceneUpdate::RemoveObject { object_node_id } => {
                        graph.nodes.retain(|n| n.node_id != *object_node_id);
                        let edges_before = graph.edges.len();
                        graph.edges.retain(|e| e.from_node != *object_node_id && e.to_node != *object_node_id);
                        record(&mut applied, i, kind(update), *object_node_id,
                            format!("object removed with {} edge(s)", edges_before - graph.edges.len()));
                    }
                    SceneUpdate::UpdateMaterial { object_node_id, material_info } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *object_node_id) {
                            n.material_name = Some(material_info.name.clone());
                            bumped(n, format!("Material → {}", material_info.name), &now);
                        }
                        // the material's node: the one whose own id stands in its path, else the one of that name; added when the
                        // graph holds neither
                        let mut how = String::new();
                        let mid = {
                            let by_id = graph.nodes.iter()
                                .find(|m| m.node_type == ThreeDNodeType::Material && m.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Material/{}", material_info.material_id))))
                                .map(|m| m.node_id);
                            let by_name = || graph.nodes.iter()
                                .find(|m| m.node_type == ThreeDNodeType::Material && m.material_name.as_deref() == Some(material_info.name.as_str()))
                                .map(|m| m.node_id);
                            match by_id.or_else(by_name) {
                                Some(mid) => mid,
                                None => {
                                    let mid = next_node;
                                    next_node += 1;
                                    graph.nodes.push(ThreeDGraphNode {
                                        node_id: mid, node_type: ThreeDNodeType::Material,
                                        content: format!("Material: {} metal={:.2} rough={:.2} alpha={:.2} nodes={}",
                                            material_info.name, material_info.metallic, material_info.roughness, material_info.alpha, material_info.use_nodes),
                                        material_name: Some(material_info.name.clone()),
                                        materialized_path: Some(format!("{prefix}/Material/{}", material_info.material_id)),
                                        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                                        keywords: vec!["material".into(), material_info.name.to_lowercase()],
                                        hotness_score: 0.0, ..Default::default()
                                    });
                                    how = "the graph held no node for it, so one was added and".to_string();
                                    mid
                                }
                            }
                        };
                        if graph.edges.iter().any(|e| e.from_node == *object_node_id && e.to_node == mid && matches!(e.edge_type, ThreeDEdgeType::HasMaterial)) {
                            how.push_str(if how.is_empty() { "the object was already linked to it" } else { " the object is linked to it" });
                        } else {
                            graph.edges.push(ThreeDGraphEdge {
                                edge_id: next_eid, from_node: *object_node_id, to_node: mid,
                                edge_type: ThreeDEdgeType::HasMaterial, weight: 1.0,
                                provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                            });
                            next_eid += 1;
                            how.push_str(if how.is_empty() { "the object is linked to it" } else { " the object is linked to it" });
                        }
                        record(&mut applied, i, kind(update), *object_node_id, format!("material_name = '{}'; {} (material node {mid})", material_info.name, how));
                    }
                    SceneUpdate::UpdatePhysicsState { object_node_id, velocity, angular_velocity } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *object_node_id) {
                            n.velocity = Some(*velocity);
                            n.angular_velocity = Some(*angular_velocity);
                            bumped(n, format!(
                                "Physics state: velocity ({:.3}, {:.3}, {:.3}), angular velocity ({:.3}, {:.3}, {:.3})",
                                velocity[0], velocity[1], velocity[2], angular_velocity[0], angular_velocity[1], angular_velocity[2]
                            ), &now);
                        }
                        record(&mut applied, i, kind(update), *object_node_id, format!(
                            "velocity = ({:.3}, {:.3}, {:.3}); angular_velocity = ({:.3}, {:.3}, {:.3})",
                            velocity[0], velocity[1], velocity[2], angular_velocity[0], angular_velocity[1], angular_velocity[2]
                        ));
                    }
                    SceneUpdate::SetBonePose { armature_node_id, bone_name, transform } => {
                        let bone = bone_of(&graph.nodes, &graph.edges, *armature_node_id, bone_name).map(|b| b.node_id);
                        if let Some(bid) = bone {
                            if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == bid) {
                                n.pose_transform = Some(transform.clone());
                                bumped(n, "Pose set: the pose transform is stored on the bone".to_string(), &now);
                            }
                        }
                        record(&mut applied, i, kind(update), bone.unwrap_or(0), format!(
                            "pose transform stored on bone '{}' (node {}) of armature node {armature_node_id}",
                            bone_name, bone.unwrap_or(0)
                        ));
                    }
                    SceneUpdate::SetShapeKey { object_node_id, shapekey_name, value } => {
                        let key = shape_key_of(&graph.nodes, &graph.edges, *object_node_id, shapekey_name).map(|k| k.node_id);
                        let mut text = "the `value=` in its text states none".to_string();
                        if let Some(kid) = key {
                            if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == kid) {
                                n.value = Some(*value);
                                if let Some(at) = n.content.find(" value=") {
                                    if let Some(step) = replace_number_at(&n.content, at + 7, *value as f64) {
                                        n.content = step;
                                        text = "the `value=` in its text was rewritten".to_string();
                                    }
                                }
                                bumped(n, format!("Shape key {shapekey_name} → {value}"), &now);
                            }
                        }
                        record(&mut applied, i, kind(update), key.unwrap_or(0), format!("value = {value} on shape key '{shapekey_name}'; {text}"));
                    }
                    SceneUpdate::AddConstraint { bone_node_id, constraint } => {
                        let cid = next_node;
                        next_node += 1;
                        graph.nodes.push(ThreeDGraphNode {
                            node_id: cid, node_type: ThreeDNodeType::Constraint,
                            content: format!("Constraint {:?}: {} inf={:.2}", constraint.constraint_type, constraint.name, constraint.influence),
                            influence: Some(constraint.influence),
                            materialized_path: Some(format!("{prefix}/Constraint/{}", constraint.constraint_id)),
                            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                            keywords: vec!["constraint".into(), format!("{:?}", constraint.constraint_type).to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(ThreeDGraphEdge {
                            edge_id: next_eid, from_node: *bone_node_id, to_node: cid,
                            edge_type: ThreeDEdgeType::Constrains, weight: constraint.influence,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                        });
                        next_eid += 1;
                        record(&mut applied, i, kind(update), cid, format!(
                            "constraint '{}' ({:?}) added as node {cid} on bone node {bone_node_id} (a Constrains edge of weight {:.2})",
                            constraint.name, constraint.constraint_type, constraint.influence
                        ));
                    }
                }
            }

            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("{} scene updates applied", updates.len()),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({
                    "updates": updates.len(), "applied": updates.len(), "not_applied": 0, "saved": true, "each": applied,
                })),
                ..Default::default()
            })
        }

        ThreeDModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                ThreeDGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                ThreeDGraphQuery::ObjectsByType { object_type } => {
                    let objs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::Object) && n.content.to_lowercase().contains(&object_type.to_lowercase())).collect();
                    serde_json::json!({ "objects": objs })
                }
                ThreeDGraphQuery::SpatialNeighbors { object_node_id, radius_m } => {
                    // Find objects within radius (using bounding box center distance)
                    let source = graph.nodes.iter().find(|n| n.node_id == object_node_id);
                    let source_loc = source.and_then(|n| n.location).unwrap_or([0.0, 0.0, 0.0]);
                    let neighbors: Vec<_> = graph.nodes.iter().filter(|n| {
                        if n.node_id == object_node_id { return false; }
                        if let Some(loc) = n.location {
                            let d = ((loc[0]-source_loc[0]).powi(2)+(loc[1]-source_loc[1]).powi(2)+(loc[2]-source_loc[2]).powi(2)).sqrt();
                            d <= radius_m
                        } else { false }
                    }).collect();
                    serde_json::json!({ "neighbors": neighbors, "count": neighbors.len() })
                }
                ThreeDGraphQuery::PhysicsObjects => {
                    let phys: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::RigidBody | ThreeDNodeType::SoftBody | ThreeDNodeType::Cloth | ThreeDNodeType::FluidDomain | ThreeDNodeType::SmokeDomain | ThreeDNodeType::ParticleSystem)).collect();
                    serde_json::json!({ "physics_objects": phys })
                }
                ThreeDGraphQuery::AnimatedObjects => {
                    let anim: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::Action | ThreeDNodeType::FCurve | ThreeDNodeType::NLATrack)).collect();
                    serde_json::json!({ "animated": anim })
                }
                ThreeDGraphQuery::MaterialsUsed => {
                    let mats: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::Material)).collect();
                    serde_json::json!({ "materials": mats })
                }
                ThreeDGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, ThreeDEdgeType::DescribedByText | ThreeDEdgeType::ImplementedInCode | ThreeDEdgeType::VisualizedAsImage | ThreeDEdgeType::ParametricGeneratesMesh | ThreeDEdgeType::ExportsToURDF | ThreeDEdgeType::KinematicChainOf | ThreeDEdgeType::ControlledBy | ThreeDEdgeType::FusedFromDepth | ThreeDEdgeType::FusedFromRadar | ThreeDEdgeType::FusedFromSonar | ThreeDEdgeType::GeoReferenced)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                ThreeDGraphQuery::BoneHierarchy { armature_node_id } => {
                    let bones: Vec<_> = graph.edges.iter().filter(|e| e.from_node == armature_node_id && matches!(e.edge_type, ThreeDEdgeType::Contains | ThreeDEdgeType::ParentOf)).collect();
                    serde_json::json!({ "bone_edges": bones })
                }
                ThreeDGraphQuery::ConstraintChain { bone_node_id } => {
                    let constrs: Vec<_> = graph.edges.iter().filter(|e| e.from_node == bone_node_id && matches!(e.edge_type, ThreeDEdgeType::Constrains)).collect();
                    serde_json::json!({ "constraints": constrs })
                }
                ThreeDGraphQuery::PhysicsCaches => {
                    let caches: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::PhysicsCache)).collect();
                    serde_json::json!({ "caches": caches })
                }
                ThreeDGraphQuery::ObjectTransform { object_node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == object_node_id);
                    serde_json::json!({ "transform": node.and_then(|n| n.transform.as_ref()), "location": node.and_then(|n| n.location) })
                }
                ThreeDGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                ThreeDGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                ThreeDGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(ThreeDModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        ThreeDModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThreeDModalityAction::ComputeSpatialRelationships { graph_id, method } => {
            // GEOMETRIC (world-space boxes / centres); ConvexHull/MeshDistance are refused, not approximated.
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let (up, up_note) = match graph.up_axis.as_deref() {
                Some("X") => (Axis::X, None),
                Some("Y") => (Axis::Y, None),
                Some("Z") => (Axis::Z, None),
                _ => (Axis::Z, Some("graph stores no up axis: Z assumed".to_string())),
            };
            let (rels, mut notes) = glue::relations_for_graph(&graph, &up, &method)?;
            if let Some(n) = up_note {
                notes.push(n);
            }
            // idempotent: replace the previously computed geometric edges
            graph.edges.retain(|e| !matches!(e.provenance, EdgeProvenance::ComputedFromGeometry));
            let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let mut added = 0usize;
            for (from, to, etype, props) in rels {
                if valid.contains(&from) && valid.contains(&to) && from != to {
                    let mut properties: HashMap<String, serde_json::Value> = HashMap::new();
                    if let Some(o) = props.as_object() {
                        for (k, v) in o {
                            properties.insert(k.clone(), v.clone());
                        }
                    }
                    graph.edges.push(ThreeDGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::ComputedFromGeometry, version: 1, properties, ..Default::default() });
                    next_eid += 1;
                    added += 1;
                }
            }
            graph.version += 1;
            graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Spatial (geometric, method={:?}): {} edges; {}", method, added, notes.join(" | ")), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({ "edges_added": added, "notes": notes })),
                ..Default::default()
            })
        }

        ThreeDModalityAction::BuildSpatialIndex { graph_id, index_type } => {
            // A REAL BVH over object boxes, persisted beside the graph. Octree/KDTree: honest refusal.
            let graph = executor.load_graph(graph_id)?;
            let (index, notes) = glue::build_index(&graph, &index_type)?;
            let path = format!("{}/local/3d_index_{}.json", executor.zsei_path, graph_id);
            std::fs::write(&path, serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?)
                .map_err(|e| format!("index write failed: {e}"))?;
            let mut summary = index.clone();
            if let Some(o) = summary.as_object_mut() {
                o.remove("nodes");
                o.remove("order");
            }
            Ok(ThreeDModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                spatial_index_built: Some(true),
                query_result: Some(serde_json::json!({ "index": summary, "path": path, "notes": notes })),
                ..Default::default()
            })
        }

        ThreeDModalityAction::RunSimulation { graph_id, domain, frames, headless, cache_results } => {
            // HONESTY (audit item 4/9, R-FAB): this arm used to record "physics simulation (no physics backend is wired; a PhysicsCache node was fabricated)" (a version note / a fabricated node) while it did none of that work. It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(ThreeDModalityOutput { success: false, error: Some("physics simulation (no physics backend is wired; a PhysicsCache node was fabricated) is not implemented: nothing was done (the previous output fabricated a record claiming it had been)".to_string()), ..Default::default() }); }
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            // In production: dispatch to physics backend (Bullet, MuJoCo, PhysX, Havok)
            // based on domain — here we update graph state and return frame count
            let phys_cache_id = executor.generate_id();
            let phys_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            graph.nodes.push(ThreeDGraphNode {
                node_id: phys_nid, node_type: ThreeDNodeType::PhysicsCache,
                content: format!("PhysicsCache [{:?}]: {} frames headless={}", domain, frames, headless),
                physics_type: Some(format!("{:?}", domain)),
                materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/PhysicsCache/{}", graph.project_id, graph_id, phys_cache_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["physics".into(), "cache".into(), format!("{:?}", domain).to_lowercase()], hotness_score: 0.0, ..Default::default()
            });
            let root_id = graph.root_node_id;
            let next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            graph.edges.push(ThreeDGraphEdge { edge_id: next_eid, from_node: root_id, to_node: phys_nid, edge_type: ThreeDEdgeType::Simulates, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Simulation ran: {:?} {} frames", domain, frames), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), simulation_frames: Some(frames), ..Default::default() })
        }

        ThreeDModalityAction::BakePhysics { graph_id, simulation_type, frame_start, frame_end } => {
            // HONESTY (audit item 4/9, R-FAB): this arm used to record "physics baking (no physics backend is wired)" (a version note / a fabricated node) while it did none of that work. It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(ThreeDModalityOutput { success: false, error: Some("physics baking (no physics backend is wired) is not implemented: nothing was done (the previous output fabricated a record claiming it had been)".to_string()), ..Default::default() }); }
            let graph = executor.load_graph(graph_id)?;
            // In production: drive physics engine to bake frames to disk cache
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), simulation_frames: Some(frame_end - frame_start), ..Default::default() })
        }

        ThreeDModalityAction::StepSimulation { graph_id, delta_time_secs } => {
            // 2026-11-26 (fake-success audit): returned success without stepping anything. There is no native physics engine: the graph stores
            // rigid-body METADATA (physics_type, mass, transform), not a simulation state (velocities, contacts, constraints). Honest failure.
            let _ = delta_time_secs;
            Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some("StepSimulation is not built: no native physics engine, and the graph holds rigid-body metadata, not a simulation state (velocities, contacts, constraints)".into()), ..Default::default() })
        }

        ThreeDModalityAction::ExportScene { graph_id, format, options } => {
            let ext = match &format {
                ThreeDExportFormat::GLTF { separate_textures: false } => "glb",
                ThreeDExportFormat::GLTF { .. } => "gltf",
                ThreeDExportFormat::GLB => "glb",
                ThreeDExportFormat::OBJ { .. } => "obj",
                ThreeDExportFormat::FBX { .. } => "fbx",
                ThreeDExportFormat::USD { .. } | ThreeDExportFormat::USDA | ThreeDExportFormat::USDC => "usd",
                ThreeDExportFormat::USDZ => "usdz",
                ThreeDExportFormat::STL { .. } => "stl",
                ThreeDExportFormat::PLY { .. } => "ply",
                ThreeDExportFormat::URDF { .. } => "urdf",
                ThreeDExportFormat::MJCF { .. } => "xml",
                ThreeDExportFormat::AlembicCache { .. } => "abc",
                ThreeDExportFormat::IsaacSimUSD { .. } => "usd",
                ThreeDExportFormat::BlenderManifest => "json",
                ThreeDExportFormat::NumpyArrays { .. } => "npz",
                ThreeDExportFormat::PointCloud { format: PointCloudFormat::PCD } => "pcd",
                ThreeDExportFormat::PointCloud { .. } => "ply",
            };
            // 2026-11-26 (fake-success audit): this returned an invented /tmp path and wrote NOTHING. Now REAL writers where the graph holds
            // what the format needs, written under `<zsei>/exports/`:
            //   OBJ / STL (ASCII) / PLY (ASCII) from every node's `geom` {positions [[x,y,z]...], faces [[i,j,k,...]...]} (polygons fanned to
            //   triangles for STL); BlenderManifest (JSON): every node's id, type, content, transform, location, dimensions, bbox, material.
            // Refused by name (stated): glTF / GLB / FBX / USD* / Alembic / URDF / MJCF / npz / point-cloud have no native writer yet.
            let _ = &options;
            let graph = executor.load_graph(graph_id)?;
            let meshes: Vec<(String, Vec<[f64; 3]>, Vec<Vec<usize>>)> = graph.nodes.iter().filter_map(|n| {
                let g = n.geom.as_ref()?;
                let pos: Vec<[f64; 3]> = g.get("positions")?.as_array()?.iter().filter_map(|p| { let a = p.as_array()?; Some([a.get(0)?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?]) }).collect();
                let faces: Vec<Vec<usize>> = g.get("faces")?.as_array()?.iter().filter_map(|f| f.as_array().map(|ix| ix.iter().filter_map(|x| x.as_u64().map(|v| v as usize)).collect())).collect();
                if pos.is_empty() { None } else { Some((format!("node_{}", n.node_id), pos, faces)) }
            }).collect();
            let no_mesh = meshes.is_empty();
            let body: Result<String, String> = match &format {
                ThreeDExportFormat::BlenderManifest => serde_json::to_string_pretty(&serde_json::json!({"graph_id": graph_id, "nodes": graph.nodes.iter().map(|n| serde_json::json!({
                    "node_id": n.node_id, "type": format!("{:?}", n.node_type), "content": n.content, "transform": n.transform, "location": n.location,
                    "dimensions": n.dimensions, "bounding_box": n.bounding_box, "material": n.material_name})).collect::<Vec<_>>()})).map_err(|e| e.to_string()),
                ThreeDExportFormat::OBJ { .. } | ThreeDExportFormat::STL { .. } | ThreeDExportFormat::PLY { .. } if no_mesh =>
                    Err(format!("graph {graph_id} holds no mesh geometry (no node carries geom positions/faces): read the source mesh with ReadMesh, or export the BlenderManifest")),
                ThreeDExportFormat::OBJ { .. } => { let mut t = String::new(); let mut base = 1usize;
                    for (name, pos, faces) in &meshes { t.push_str(&format!("o {name}\n")); for p in pos { t.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2])); }
                        for f in faces { t.push('f'); for i in f { t.push_str(&format!(" {}", i + base)); } t.push('\n'); } base += pos.len(); } Ok(t) }
                ThreeDExportFormat::STL { .. } => { let mut t = String::from("solid ozone\n");
                    for (_, pos, faces) in &meshes { for f in faces { for k in 1..f.len().saturating_sub(1) {
                        if let (Some(a), Some(b), Some(c)) = (pos.get(f[0]), pos.get(f[k]), pos.get(f[k + 1])) {
                            let (u, v) = ([b[0]-a[0], b[1]-a[1], b[2]-a[2]], [c[0]-a[0], c[1]-a[1], c[2]-a[2]]);
                            let nrm = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]]; let l = (nrm[0]*nrm[0]+nrm[1]*nrm[1]+nrm[2]*nrm[2]).sqrt();
                            let nn = if l > 0.0 { [nrm[0]/l, nrm[1]/l, nrm[2]/l] } else { [0.0, 0.0, 0.0] };
                            t.push_str(&format!(" facet normal {} {} {}\n  outer loop\n   vertex {} {} {}\n   vertex {} {} {}\n   vertex {} {} {}\n  endloop\n endfacet\n", nn[0], nn[1], nn[2], a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]));
                        } } } }
                    t.push_str("endsolid ozone\n"); Ok(t) }
                ThreeDExportFormat::PLY { .. } => { let nv: usize = meshes.iter().map(|m| m.1.len()).sum(); let nf: usize = meshes.iter().map(|m| m.2.len()).sum();
                    let mut t = format!("ply\nformat ascii 1.0\nelement vertex {nv}\nproperty float x\nproperty float y\nproperty float z\nelement face {nf}\nproperty list uchar int vertex_indices\nend_header\n");
                    for (_, pos, _) in &meshes { for p in pos { t.push_str(&format!("{} {} {}\n", p[0], p[1], p[2])); } }
                    let mut base = 0usize; for (_, pos, faces) in &meshes { for f in faces { t.push_str(&f.len().to_string()); for i in f { t.push_str(&format!(" {}", i + base)); } t.push('\n'); } base += pos.len(); }
                    Ok(t) }
                other => Err(format!("{other:?} has no native writer yet: OBJ, STL (ASCII), PLY (ASCII) and BlenderManifest are written")),
            };
            let body = match body { Ok(b) => b, Err(e) => return Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }) };
            let dir = format!("{}/exports", executor.zsei_path);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{dir}: {e}"))?;
            let export_path = format!("{dir}/3d_{graph_id}.{ext}");
            std::fs::write(&export_path, body).map_err(|e| format!("{export_path}: {e}"))?;
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(export_path), ..Default::default() })
        }

        // 2026-11-26 (fake-success audit): the three arms below returned success without touching any geometry. They need a native MESH
        // KERNEL (modifier evaluation; robust boolean CSG; decimation with an error metric), which does not exist here: honest failures
        // naming what is missing (capability work recorded in docs/ALL_REMAINING_WORK_2026-11-26.md).
        ThreeDModalityAction::ApplyModifier { graph_id, object_node_id, modifier } => {
            let _ = object_node_id;
            Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("ApplyModifier ({modifier:?}) is not built: modifier evaluation needs a native mesh kernel; nothing was changed")), ..Default::default() })
        }

        ThreeDModalityAction::BooleanOperation { graph_id, target_node_id, tool_node_id, operation } => {
            let _ = (target_node_id, tool_node_id);
            Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("BooleanOperation ({operation:?}) is not built: robust mesh CSG needs a native kernel; nothing was changed")), ..Default::default() })
        }

        ThreeDModalityAction::ComputeLOD { graph_id, object_node_id, lod_levels } => {
            let _ = (object_node_id, &lod_levels);
            Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some("ComputeLOD is not built: mesh decimation with an error metric needs a native kernel; nothing was changed".into()), ..Default::default() })
        }

        ThreeDModalityAction::LinkToModality { graph_id, target_modality, target_graph_id, link_type } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            // Add cross-modal reference node
            let ref_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            graph.nodes.push(ThreeDGraphNode {
                node_id: ref_nid, node_type: ThreeDNodeType::CrossModalRef,
                content: format!("CrossModal→{} graph={} link={:?}", target_modality, target_graph_id, link_type),
                materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/CrossModal/{}", graph.project_id, graph_id, target_graph_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["cross-modal".into(), target_modality.clone()], hotness_score: 0.0, ..Default::default()
            });
            let etype = match link_type {
                CrossModalLinkType::DescribedByText        => ThreeDEdgeType::DescribedByText,
                CrossModalLinkType::ImplementedInCode      => ThreeDEdgeType::ImplementedInCode,
                CrossModalLinkType::ParametricGeneratesMesh=> ThreeDEdgeType::ParametricGeneratesMesh,
                CrossModalLinkType::KinematicChainOf       => ThreeDEdgeType::KinematicChainOf,
                CrossModalLinkType::ControlledBy           => ThreeDEdgeType::ControlledBy,
                CrossModalLinkType::FusedFromRadar         => ThreeDEdgeType::FusedFromRadar,
                CrossModalLinkType::FusedFromSonar         => ThreeDEdgeType::FusedFromSonar,
                CrossModalLinkType::GeoReferenced          => ThreeDEdgeType::GeoReferenced,
                CrossModalLinkType::DepthFused             => ThreeDEdgeType::FusedFromDepth,
                CrossModalLinkType::ThermalSurface         => ThreeDEdgeType::ThermalSurface,
                CrossModalLinkType::HapticContact          => ThreeDEdgeType::HapticContact,
                CrossModalLinkType::VisualizedAsImage      => ThreeDEdgeType::VisualizedAsImage,
            };
            graph.edges.push(ThreeDGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: ref_nid, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_graph_id".into(), serde_json::json!(target_graph_id)); p }, ..Default::default() });
            graph.state = GraphStateType::CrossLinked;
            graph.version += 1; graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now, change_type: ChangeType::CrossLinked });
            executor.save_graph(&graph)?;
            // Container-level bidirectional write, in addition to the
            // in-graph CrossModalRef node above — matches the pattern
            // applied to text/image/audio/video/dna/eeg/chemistry/math this
            // session. graph_id/target_graph_id are used directly as
            // container ids here, matching math's established convention
            // for LinkToModality (math/main.rs:3325-3346).
            executor.add_cross_modal_relationship(graph_id, target_graph_id).await?;
            executor.add_cross_modal_relationship(target_graph_id, graph_id).await?;
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThreeDModalityAction::FusePointCloud { graph_id, source_modality, point_cloud_data } => {
            // 2026-12-06 (register: an echo). The points were dropped: the node held their count in a text, and a source the graph
            // has no edge type for was given the depth edge. Now the points are kept on the node (a field it gained); the node's
            // box, dimensions and location come from them; every object of the scene whose world box holds any of them is joined to
            // the cloud by an `Intersects` edge carrying the count; and the source is stated by its own edge type, or by the generic
            // one with the source in the edge's properties.
            if point_cloud_data.is_empty() {
                return Ok(ThreeDModalityOutput {
                    success: false,
                    error: Some(format!("FusePointCloud (graph {graph_id}): no point is given")),
                    graph_id: Some(graph_id),
                    ..Default::default()
                });
            }
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let pc_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;

            // the points that are numbers decide the box and the centroid; the others are counted
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            let mut sum = [0f64; 3];
            let mut kept = 0usize;
            let mut not_numbers = 0usize;
            let mut with_intensity = 0usize;
            let mut intensity_sum = 0f64;
            for p in &point_cloud_data {
                let v = [p.x, p.y, p.z];
                if !v.iter().all(|x| x.is_finite()) {
                    not_numbers += 1;
                    continue;
                }
                kept += 1;
                for a in 0..3 {
                    min[a] = min[a].min(v[a]);
                    max[a] = max[a].max(v[a]);
                    sum[a] += v[a] as f64;
                }
                if let Some(i) = p.intensity {
                    if i.is_finite() {
                        with_intensity += 1;
                        intensity_sum += i as f64;
                    }
                }
            }
            if kept == 0 {
                return Ok(ThreeDModalityOutput {
                    success: false,
                    error: Some(format!("FusePointCloud (graph {graph_id}): none of the {} point(s) is a finite number", point_cloud_data.len())),
                    graph_id: Some(graph_id),
                    ..Default::default()
                });
            }
            let centroid = [sum[0] / kept as f64, sum[1] / kept as f64, sum[2] / kept as f64];
            // in f64: two finite f32 extents can differ by more than f32 holds, and the difference would overflow to infinity
            let box3d = BoundingBox3D {
                min: [min[0] as f64, min[1] as f64, min[2] as f64],
                max: [max[0] as f64, max[1] as f64, max[2] as f64],
                center: [(min[0] as f64 + max[0] as f64) / 2.0, (min[1] as f64 + max[1] as f64) / 2.0, (min[2] as f64 + max[2] as f64) / 2.0],
                size: [max[0] as f64 - min[0] as f64, max[1] as f64 - min[1] as f64, max[2] as f64 - min[2] as f64],
            };
            graph.nodes.push(ThreeDGraphNode {
                node_id: pc_nid, node_type: ThreeDNodeType::Mesh,
                content: format!(
                    "PointCloud from {}: {} point(s) ({} with intensity); box min=({:.2},{:.2},{:.2}) max=({:.2},{:.2},{:.2}); centroid=({:.2},{:.2},{:.2})",
                    source_modality, point_cloud_data.len(), with_intensity,
                    min[0], min[1], min[2], max[0], max[1], max[2], centroid[0], centroid[1], centroid[2]
                ),
                location: Some(centroid),
                dimensions: Some(box3d.size),
                bounding_box: Some(box3d.clone()),
                geom: Some(serde_json::json!({"frame": "world", "kind": "box3", "min": box3d.min, "max": box3d.max})),
                points: point_cloud_data.clone(),
                materialized_path: Some(format!("/Modalities/ThreeD/Project_{}/Graph_{}/FusedPCL/{}", graph.project_id, graph_id, pc_nid)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["point-cloud".into(), source_modality.to_lowercase()], hotness_score: 0.0, ..Default::default()
            });
            // the source: its own edge type where the graph has one, else the generic one with the source stated
            let source = source_modality.to_lowercase();
            let etype = match source.as_str() {
                "radar" => ThreeDEdgeType::FusedFromRadar,
                "sonar" => ThreeDEdgeType::FusedFromSonar,
                "depth" => ThreeDEdgeType::FusedFromDepth,
                _ => ThreeDEdgeType::FusedFromSensor,
            };
            // the type's name is taken before the type itself is moved into the edge
            let source_edge = format!("{etype:?}");
            let mut source_properties = HashMap::new();
            if matches!(etype, ThreeDEdgeType::FusedFromSensor) {
                source_properties.insert("source".to_string(), serde_json::json!(source));
            }
            graph.edges.push(ThreeDGraphEdge {
                edge_id: next_eid, from_node: graph.root_node_id, to_node: pc_nid, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: source_properties, ..Default::default()
            });
            next_eid += 1;
            // the objects whose world box holds any of the points
            let mut hit: Vec<serde_json::Value> = Vec::new();
            for obj in graph.nodes.iter().filter(|n| n.node_type == ThreeDNodeType::Object) {
                let Some(ref b) = obj.bounding_box else { continue };
                let lo = [b.min[0] as f32, b.min[1] as f32, b.min[2] as f32];
                let hi = [b.max[0] as f32, b.max[1] as f32, b.max[2] as f32];
                let inside = point_cloud_data.iter()
                    .filter(|p| [p.x, p.y, p.z].iter().enumerate().all(|(a, x)| x.is_finite() && lo[a] <= *x && *x <= hi[a]))
                    .count();
                if inside > 0 {
                    graph.edges.push(ThreeDGraphEdge {
                        edge_id: next_eid, from_node: pc_nid, to_node: obj.node_id, edge_type: ThreeDEdgeType::Intersects,
                        weight: inside as f32 / point_cloud_data.len() as f32,
                        provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                        properties: HashMap::from([
                            ("points_inside".to_string(), serde_json::json!(inside)),
                            ("points_total".to_string(), serde_json::json!(point_cloud_data.len())),
                            ("basis".to_string(), serde_json::json!("a point inside the object's world box (the weight is the share of the cloud inside)")),
                        ]),
                        ..Default::default()
                    });
                    next_eid += 1;
                    hit.push(serde_json::json!({ "object": obj.node_id, "points_inside": inside }));
                }
            }
            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::CrossLinked;
            graph.version_notes.push(VersionNote {
                version: graph.version, note: format!("Point cloud from {} fused: {} point(s), {} object(s) intersected", source_modality, point_cloud_data.len(), hit.len()),
                step_index: None, timestamp: now, change_type: ChangeType::CrossLinked,
            });
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({
                    "node": pc_nid,
                    "source": source_modality,
                    "source_edge": source_edge,
                    "points": point_cloud_data.len(),
                    "points_kept": kept,
                    "points_not_a_finite_number": not_numbers,
                    "points_with_intensity": with_intensity,
                    "intensity_mean": if with_intensity > 0 { serde_json::json!(intensity_sum / with_intensity as f64) } else { serde_json::Value::Null },
                    "box": {"min": box3d.min, "max": box3d.max, "size": box3d.size},
                    "centroid": centroid,
                    "objects_intersected": hit.len(),
                    "each_object": hit,
                    "basis": "the box and the centroid come from the finite points; an object is intersected when any finite point lies inside its world box",
                })),
                ..Default::default()
            })
        }

        ThreeDModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                ThreeDSemanticHook::OnGraphCreated | ThreeDSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    // Keep this run's accepted and rejected records; exact repeats are not appended twice.
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(ThreeDGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                ThreeDSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                ThreeDSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = match executor.add_cross_modal_relationship(graph_id, target_graph_id).await { Ok(()) => executor.add_cross_modal_relationship(target_graph_id, graph_id).await, e => e };
                    if let Err(e) = linked {
                        return Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ThreeDModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("3d", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(ThreeDModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(ThreeDModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        ThreeDModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    ThreeDHeadlessOp::ComputeSpatial => {
                        let obj_nodes: Vec<&ThreeDGraphNode> = graph.nodes.iter().filter(|n| matches!(n.node_type, ThreeDNodeType::Object)).collect();
                        let (spatial, zs) = executor.infer_spatial_relationships_validated(&obj_nodes).await;
                        for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                        for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                        let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                        let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                        for (from, to, etype) in spatial {
                            if valid.contains(&from) && valid.contains(&to) && from != to {
                                graph.edges.push(ThreeDGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype.clone(), weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                                next_eid += 1;
                                // LIVE NODE EVENT (2026-10-18, additive, first real
                                // producer — see orchestration_events::OrchestrationNodeEvent's
                                // doc comment): best-effort, fire-and-forget report of this
                                // real spatial edge as it's added, so a connected live view
                                // can show graph construction as it happens instead of only
                                // after the whole HeadlessProcess call returns. Detached
                                // tokio::spawn — never awaited inline, so a slow/unreachable
                                // host can never slow down or fail real graph construction.
                                let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
                                let project_id = graph.project_id;
                                let node_type_name = format!("{:?}", etype);
                                tokio::spawn(async move {
                                    let client = reqwest::Client::new();
                                    if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                                        .json(&serde_json::json!({
                                            "project_id": project_id,
                                            "modality": "3d",
                                            "graph_id": graph_id,
                                            "node_id": to,
                                            "related_node_id": from,
                                            "node_type": node_type_name,
                                            "operation": "edge_added",
                                        }))
                                        .timeout(std::time::Duration::from_secs(2))
                                        .send().await;
                                });
                            }
                        }
                    }
                    ThreeDHeadlessOp::ExportToFormat { format, path } => { let _ = (&format, &path,); not_done.push("ExportToFormat: not implemented (its body was empty; it used to count as success)".to_string()); }
                    ThreeDHeadlessOp::CrossFuseRadar { radar_graph_id } => { let _ = (&radar_graph_id,); not_done.push("CrossFuseRadar: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    ThreeDHeadlessOp::SolveIK { armature_node_id, target_positions } => { let _ = (&armature_node_id, &target_positions,); not_done.push("SolveIK: not implemented (its body was empty; it used to count as success)".to_string()); }
                    other => { not_done.push(format!("{other:?}: not implemented (it was silently ignored by a catch-all arm)")); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ThreeDModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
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
    if input_json.is_empty() { eprintln!("Usage: 3d_engine --input '<json>'"); std::process::exit(1); }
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
                "error": format!("No raw 3D data provided for action '{}' — this call appears to be a text-only mention with no attached data file; real 3D analysis requires an actual data file", action_type)
            }));
            std::process::exit(1);
        }
    }
    let input: ThreeDModalityAction = match serde_json::from_str(&input_json) {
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
