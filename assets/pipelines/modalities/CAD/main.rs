//! ParametricCAD — Pipeline #120
//!
//! B-rep solid geometry, feature-based parametric modeling, assembly
//! constraints, tolerance chains, drawing views, and BOM management.
//!
//! DESIGN PRINCIPLE: AGI-first. The pipeline processes CAD geometry fully
//! headlessly. All B-rep operations, feature extraction, constraint solving,
//! and tolerance analysis are performed without requiring a CAD GUI.
//!
//! DISTINCT FROM:
//!   - 3D (109): 3D is scene/render-centric (meshes, materials, animation).
//!     Parametric CAD is engineering-centric: exact B-rep geometry, feature
//!     history trees, dimensional tolerances, assembly constraints, GD&T.
//!     ParametricGeneratesMesh is the bridge: CAD → tessellated mesh → 3D.
//!
//! CROSS-LINKS:
//!   109 (3D)       → ParametricGeneratesMesh: CAD B-rep → render mesh
//!   121 (Kine)     → kinematic joint geometry from CAD assembly
//!   122 (Control)  → actuator specs from CAD → control model
//!   106 (Chem)     → material composition of CAD parts
//!   126 (Hyper)    → surface material identification feeds CAD material props
//!
//! STORAGE: ZSEI containers under /Modalities/ParametricCAD/

#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // E10: the one vote primitive (judgement sites)
#[path = "../../shared/judge.rs"]
mod judge; // E10: yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

#[path = "../../shared/nan_null.rs"]
mod nan_null;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
mod face_axes; // 2026-12-16: parallel / perpendicular / concentric faces from normals and axes
mod joints; // 2026-12-17: joint geometry the assembly mates state, for kinematics
mod step;   // C1 (EDITED 2026-11-25): native STEP Part-21 reader
mod freeform; // 2026-12-13: spline / swept surfaces and curves for the volume
mod solid; // 2026-12-13: native STEP solid volume (planes, cylinders, cones, spheres, tori)
mod brep;   // C2b (EDITED 2026-11-25): native OpenCASCADE .brp text reader
mod iges_skin; // 2026-12-13: volume of a closed set of trimmed surfaces
mod iges;   // C3 (EDITED 2026-11-25): native IGES reader
mod kicad;  // 2026-11-27: native KiCad .kicad_pcb reader (replaces the ee-mcp s-expression reading for the graph tool)
mod fcstd;  // C2 (EDITED 2026-11-25): native FreeCAD .FCStd reader (zip + Document.xml)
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
pub enum CADModalityAction {
    // ── ANALYSIS ──
    AnalyzeFile       { data: CADDataSource, extract_features: bool, extract_assembly: bool, extract_tolerances: bool,
                        /// E10 §A 43 (2026-12-01): judge each OPEN shell "intended open surface or modelling error?" (default false)
                        #[serde(default)] judge: bool },
    AnalyzePart       { data: CADDataSource, compute_mass_properties: bool, check_validity: bool },
    AnalyzeAssembly   { data: CADDataSource, resolve_constraints: bool, check_interference: bool },
    AnalyzeDrawing    { data: CADDataSource, extract_dimensions: bool, extract_notes: bool },
    // ── GRAPH ──
    CreateGraph       { analysis: CADAnalysisResult, project_id: u64, // judge nominated relationships (the host sets it)
        #[serde(default)] judge: bool },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the same id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph       { graph_id: u64, #[serde(default)] judge: bool },
    UpdateGraph       { graph_id: u64, updates: Vec<CADUpdate>, project_id: u64 },
    QueryGraph        { graph_id: u64, query: CADGraphQuery },
    /// 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): read a KiCad .kicad_pcb natively (kicad.rs: KiCad 5 `module` + 6–9 `footprint`, arcs with true
    /// arc length, unparseable numbers absent + counted, decoupling candidates by the stated rule). Read-only: no graph is stored.
    /// E10 §A 57 (2026-12-01): `judge` = run the decoupling JUDGEMENT SITE (strength-N yes/no per nominated capacitor → IC pair, evidence in
    /// the question). Default false: the graph-tool route (no model access) gets the NOMINATIONS, labelled as such.
    ReadKicadPcb { path: String, #[serde(default)] judge: bool },
    GetGraph          { graph_id: u64 },
    // ── GEOMETRY OPERATIONS ──
    EvaluateFeature   { graph_id: u64, feature_node_id: u64 },
    SolveConstraints  { graph_id: u64, assembly_node_id: u64 },
    ComputeMassProps  { graph_id: u64, part_node_id: u64, material_density_kg_m3: f64 },
    CheckInterference { graph_id: u64, part_ids: Vec<u64> },
    AnalyzeToleranceChain { graph_id: u64, dimension_ids: Vec<u64> },
    GenerateBOM       { graph_id: u64, include_sub_assemblies: bool },
    // ── TESSELLATION / CROSS-MODAL ──
    TessellateToMesh  { graph_id: u64, part_node_id: u64, chord_tolerance_mm: f64, angle_tolerance_deg: f64 },
    ExportForKinematics { graph_id: u64, joint_ids: Vec<u64> },
    LinkToModality    { graph_id: u64, target_modality: String, target_graph_id: u64, link_type: CADCrossModalLink },
    // ── EXPORT ──
    ExportPart        { graph_id: u64, part_node_id: u64, format: CADExportFormat },
    ExportAssembly    { graph_id: u64, assembly_node_id: u64, format: CADExportFormat },
    ExportDrawing     { graph_id: u64, drawing_node_id: u64, format: DrawingExportFormat },
    // ── HOOKS / STREAMING ──
    TriggerSemanticHook { graph_id: u64, hook: CADSemanticHook },
    StreamToUI          { graph_id: u64, session_id: String, view_mode: CADViewMode },
    HeadlessProcess     { graph_id: u64, operations: Vec<CADHeadlessOp> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADDataSource {
    STEP    { file_path: String },                          // ISO 10303 AP203/AP214/AP242
    IGES    { file_path: String },                          // Initial Graphics Exchange Specification
    BREP    { file_path: String },                          // OpenCASCADE native B-rep
    OCC     { file_path: String },                          // OpenCASCADE .brep
    F3D     { file_path: String },                          // Fusion 360 archive
    FCStd   { file_path: String },                          // FreeCAD native
    SLDPRT  { file_path: String },                          // SolidWorks part
    SLDASM  { file_path: String },                          // SolidWorks assembly
    IPT     { file_path: String },                          // Inventor part
    IAM     { file_path: String },                          // Inventor assembly
    CATPART { file_path: String },                          // CATIA V5 part
    CATPRODUCT { file_path: String },                       // CATIA V5 product
    X_T     { file_path: String },                          // Parasolid text
    X_B     { file_path: String },                          // Parasolid binary
    SAT     { file_path: String },                          // ACIS
    JT      { file_path: String },                          // JT open format
    /// Part defined entirely through parametric feature description
    Parametric { name: String, features: Vec<FeatureSpec>, material: Option<String> },
    /// Assembly defined by component file paths and constraints
    AssemblyManifest { manifest_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADExportFormat {
    STEP, IGES, OBJ, STL { binary: bool }, GLTF, GLB,
    BREP, X_T, X_B, SAT, JT, USDZ,
    DXF, SVG,                        // flat 2D projections
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DrawingExportFormat { PDF, SVG, DXF, DWG, PNG { dpi: u32 }, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADViewMode {
    Wireframe, Shaded, ShadedWithEdges, HiddenLineRemoved, Transparent,
    Exploded { factor: f32 }, XSection { plane: CutPlane }, FeatureTree,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CutPlane { XY, XZ, YZ, Custom { point: [f64; 3], normal: [f64; 3] } }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADCrossModalLink {
    GeneratesMeshIn3D,       // this part's tessellation appears in 3D graph
    ProvidesJointGeometry,   // joint geometry feeds kinematics (121)
    ProvidesActuatorSpec,    // actuator dimensions feed control system (122)
    MaterialFrom106,         // material composition from chemistry (106)
    MaterialIdentifiedBy126, // surface material identified by hyperspectral (126)
}

// ─────────────────────────────────────────────────────────────────────────────
// FEATURE SPECIFICATION (for procedural CAD creation)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureSpec {
    pub feature_type: FeatureType,
    pub name: String,
    pub parameters: HashMap<String, f64>,
    pub sketch_plane: Option<SketchPlane>,
    pub referenced_feature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SketchPlane {
    XY, XZ, YZ,
    Face { part_name: String, face_index: u32 },
    Offset { base_plane: Box<SketchPlane>, offset_mm: f64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADAnalysisResult {
    pub analysis_id: u64,
    pub source_format: String,
    pub source_path: Option<String>,
    pub is_assembly: bool,

    // PARTS & ASSEMBLIES
    pub parts: Vec<PartInfo>,
    pub assemblies: Vec<AssemblyInfo>,
    pub components: Vec<ComponentInstance>,   // instances of parts in assemblies

    // GEOMETRY
    pub features: Vec<FeatureInfo>,
    pub sketches: Vec<SketchInfo>,
    pub bodies: Vec<SolidBodyInfo>,
    pub faces: Vec<FaceInfo>,
    pub edges: Vec<CADEdgeInfo>,
    pub vertices: Vec<VertexInfo>,

    // CONSTRAINTS
    pub assembly_constraints: Vec<AssemblyConstraint>,
    pub sketch_constraints: Vec<SketchConstraint>,
    pub parametric_relations: Vec<ParametricRelation>,

    // DIMENSIONS & TOLERANCES
    pub dimensions: Vec<DimensionInfo>,
    pub tolerances: Vec<ToleranceInfo>,
    /// 2026-12-03: tolerance stacks the source states, in order
    #[serde(default)]
    pub tolerance_chains: Vec<StatedToleranceChain>,
    pub gdt_frames: Vec<GDTFrame>,

    // DRAWINGS
    pub drawing_views: Vec<DrawingView>,
    pub drawing_annotations: Vec<DrawingAnnotation>,

    // MATERIALS
    pub materials: Vec<CADMaterial>,

    // MASS PROPERTIES (if computed)
    pub mass_properties: Vec<MassProperties>,

    // BOM
    pub bom_entries: Vec<BOMEntry>,

    // METADATA
    pub cad_system: Option<String>,
    pub creation_date: Option<String>,
    pub revision: Option<String>,
    pub author: Option<String>,
    pub processing_notes: Vec<String>,
    /// fork H 2026-12-03
    #[serde(default)]
    pub deformations: Vec<StatedDeformation>,
}

// ── PART / ASSEMBLY ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PartInfo {
    pub part_id: u64,
    pub name: String,
    pub description: Option<String>,
    pub part_number: Option<String>,
    pub revision: Option<String>,
    pub body_count: u32,
    pub feature_count: u32,
    pub face_count: u32, pub edge_count: u32, pub vertex_count: u32,
    pub bounding_box: CADBoundingBox,
    pub is_sheet_metal: bool,
    pub is_weldment: bool,
    pub material_name: Option<String>,
    pub mass_kg: Option<f64>,
    pub volume_mm3: Option<f64>,
    pub surface_area_mm2: Option<f64>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub cog: Option<[f64; 3]>,           // center of gravity
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AssemblyInfo {
    pub assembly_id: u64,
    pub name: String,
    pub description: Option<String>,
    pub part_number: Option<String>,
    pub component_count: u32,
    pub unique_part_count: u32,
    pub constraint_count: u32,
    pub degree_of_freedom: u32,          // unconstrained DOF
    pub fully_constrained: bool,
    pub bounding_box: CADBoundingBox,
    pub has_interference: Option<bool>,
    pub total_mass_kg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ComponentInstance {
    pub instance_id: u64,
    pub part_or_assembly_id: u64,        // references PartInfo.part_id or AssemblyInfo.assembly_id
    pub instance_name: String,
    pub is_part: bool,
    pub parent_assembly_id: u64,
    pub transform: CADTransform,
    pub suppressed: bool,
    pub quantity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADTransform {
    pub matrix: [[f64; 4]; 4],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub translation_mm: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub rotation_euler_deg: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub scale: f64,
}

impl CADTransform {
    pub fn identity() -> Self {
        Self {
            matrix: [[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0],[0.0,0.0,1.0,0.0],[0.0,0.0,0.0,1.0]],
            translation_mm: [0.0; 3], rotation_euler_deg: [0.0; 3], scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADBoundingBox {
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub min_mm: [f64; 3], pub max_mm: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub center_mm: [f64; 3], pub size_mm: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub diagonal_mm: f64,
}

// ── FEATURES ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FeatureInfo {
    pub feature_id: u64,
    pub name: String,
    /// 2026-12-03: a material this feature itself requires, where the source states one
    #[serde(default)]
    pub required_material: Option<String>,
    pub feature_type: FeatureType,
    pub part_id: u64,
    pub is_suppressed: bool,
    pub is_parametric: bool,
    pub parent_feature_ids: Vec<u64>,     // features this depends on
    pub child_feature_ids: Vec<u64>,
    pub sketch_id: Option<u64>,           // driving sketch if any
    pub parameters: HashMap<String, f64>, // e.g. depth_mm, angle_deg, radius_mm
    pub faces_created: Vec<u64>,          // face IDs created by this feature
    pub faces_consumed: Vec<u64>,         // face IDs removed by this feature
    pub bounding_box: Option<CADBoundingBox>,
    pub error_message: Option<String>,    // if feature failed to build
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FeatureType {
    #[default] Unknown,
    // Sketch-based
    Extrude, Revolve, Sweep, Loft,
    ExtrudeCut, RevolveCut, SweepCut, LoftCut,
    // Applied
    Fillet { constant: bool },
    Chamfer,
    Shell,
    Draft,
    Rib,
    Hole { hole_type: HoleType },
    Thread { thread_type: ThreadType },
    // Transform
    Mirror, LinearPattern, CircularPattern, CurvePattern,
    Scale,
    // Sheet metal
    Flange, Bend, Unfold, HemFlanged,
    // Weldment
    StructuralMember, TrimExtend, GussetWeld,
    // Boolean
    BooleanAdd, BooleanSubtract, BooleanIntersect, Combine,
    // Reference
    WorkPlane, WorkAxis, WorkPoint,
    // Surfacing
    SewSurface, ThickenSurface, Boundary,
    // Import
    ImportedBody,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HoleType { #[default] Simple, Tapped, TapDrill, Countersink, Counterbore, Spotface, CBore_CSink }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ThreadType { #[default] Metric_ISO, UNC, UNF, BSP, NPT, Custom(String) }

// ── SKETCHES ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SketchInfo {
    pub sketch_id: u64,
    pub name: String,
    pub part_id: u64,
    pub plane: SketchPlaneInfo,
    pub entity_count: u32,
    pub constraint_count: u32,
    pub dimension_count: u32,
    pub fully_constrained: bool,
    pub is_closed: bool,
    pub entities: Vec<SketchEntity>,
    pub constraints: Vec<SketchConstraint>,
    pub dimensions: Vec<SketchDimension>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SketchPlaneInfo {
    pub plane_type: String,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub origin_mm: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub normal: [f64; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub x_axis: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SketchEntity {
    pub entity_id: u64,
    pub entity_type: SketchEntityType,
    pub is_construction: bool,
    pub parameters: HashMap<String, f64>,  // center_x_mm, radius_mm, length_mm, etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SketchEntityType {
    #[default] Line, Circle, Arc, Ellipse, Spline, Rectangle, Slot, Point, Polygon
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SketchDimension {
    pub dim_id: u64,
    pub dim_type: SketchDimType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub value_mm_or_deg: f64,
    pub entity_ids: Vec<u64>,
    pub is_driven: bool,              // driven = display only, not constraining
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SketchDimType { #[default] Linear, Angular, Radial, Diameter, Arc_Length }

// ── SOLID BODIES / B-REP ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SolidBodyInfo {
    pub body_id: u64,
    pub name: String,
    pub part_id: u64,
    pub is_solid: bool, pub is_surface: bool,
    pub face_count: u32, pub edge_count: u32, pub vertex_count: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub volume_mm3: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub surface_area_mm2: f64,
    pub is_closed: bool,
    pub bounding_box: CADBoundingBox,
    /// C7 (EDITED 2026-11-26): centroid of the enclosed volume (uniform density), when a closed shell was integrated; absent otherwise
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::nan_null::maybe")]
    pub centroid_mm: Option<[f64; 3]>,
    /// E10 §A 43: for an OPEN shell, the judgement "an intended open surface (YES) or a modelling error (NO)?" (absent = not judged)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_surface_judgement: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FaceInfo {
    pub face_id: u64,
    pub body_id: u64,
    pub surface_type: SurfaceType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub area_mm2: f64,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub normal: Option<[f64; 3]>,         // for planar faces
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub center_mm: [f64; 3],
    pub curvature: Option<f64>,            // for curved faces
    /// 2026-12-16: the axis of a cylindrical / conical / toroidal face, where the reader extracts it (STEP): a point in mm and a unit direction
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_origin_mm: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_direction: Option<[f64; 3]>,
    pub adjacent_face_ids: Vec<u64>,
    pub bounding_edge_ids: Vec<u64>,
    pub is_outer: bool,
    pub gdt_frame_id: Option<u64>,
    pub tolerance_id: Option<u64>,
    pub finish: Option<SurfaceFinish>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SurfaceType { #[default] Plane, Cylinder, Cone, Sphere, Torus, BSplineSurface, Offset, Revolution, Extrusion, /// C1: a surface entity the native reader does not map (its STEP name is kept in the analysis notes)
    Unrecognised }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SurfaceFinish {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub ra_um: f64,                        // average roughness in micrometers
    pub rz_um: Option<f64>,               // mean roughness depth
    pub method: Option<String>,           // "machined", "ground", "lapped", "polished"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADEdgeInfo {
    pub edge_id: u64,
    pub body_id: u64,
    pub curve_type: CurveType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub length_mm: f64,
    pub start_vertex_id: u64, pub end_vertex_id: u64,
    pub adjacent_face_ids: Vec<u64>,
    pub is_seam: bool, pub is_degenerate: bool,
    pub convexity: EdgeConvexity,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CurveType { #[default] Line, Circle, Ellipse, BSpline, Parabola, Hyperbola, Other }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeConvexity { #[default] Convex, Concave, Mixed, Smooth }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VertexInfo {
    pub vertex_id: u64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub position_mm: [f64; 3],
    pub adjacent_edge_ids: Vec<u64>,
}

// ── ASSEMBLY CONSTRAINTS ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AssemblyConstraint {
    pub constraint_id: u64,
    pub constraint_type: AssemblyConstraintType,
    pub component_a_id: u64,
    pub component_b_id: u64,
    pub geometry_a: ConstraintGeometry,
    pub geometry_b: ConstraintGeometry,
    pub offset_mm: Option<f64>,
    pub angle_deg: Option<f64>,
    pub is_suppressed: bool,
    pub is_locked: bool,
    pub dof_removed: u32,            // degrees of freedom this constraint removes
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AssemblyConstraintType {
    #[default] Mate, Align, Flush, Insert,
    Coincident, Concentric, Parallel, Perpendicular,
    Tangent, Fixed, FixedAngle, FixedDistance,
    Symmetric, MidPoint, RigidGroup,
    GearMate { ratio: f64 }, RackPinion { pitch_mm: f64 },
    ScrewMate { pitch_mm_per_rev: f64 },
    /// 2026-12-03: a width mate (one component centred in a width of another); the width where the source states it
    Width { width_mm: Option<f64> },
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConstraintGeometry {
    pub geometry_type: ConstraintGeomType,
    pub face_id: Option<u64>,
    pub edge_id: Option<u64>,
    pub vertex_id: Option<u64>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub axis: Option<[f64; 3]>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub point_mm: Option<[f64; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ConstraintGeomType { #[default] Face, Edge, Vertex, Axis, Point, Plane, Cylinder }

// ── SKETCH CONSTRAINTS ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SketchConstraint {
    pub constraint_id: u64,
    pub constraint_type: SketchConstraintType,
    pub entity_ids: Vec<u64>,
    pub is_driving: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SketchConstraintType {
    #[default] Fixed, Coincident, Concentric, Collinear, Parallel, Perpendicular,
    Horizontal, Vertical, Tangent, SmoothContinuity, Symmetric, Equal,
    MidPoint, Pierce,
}

// ── PARAMETRIC RELATIONS ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParametricRelation {
    pub relation_id: u64,
    pub name: String,
    pub expression: String,            // e.g. "depth_mm = width_mm * 0.5"
    pub lhs_variable: String,
    pub rhs_expression: String,
    pub lhs_feature_id: Option<u64>,
    pub referenced_variables: Vec<String>,
    pub is_global: bool,               // global variable vs local to part
}

// ── DIMENSIONS & TOLERANCES ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DimensionInfo {
    pub dimension_id: u64,
    pub name: Option<String>,
    pub dim_type: DimensionType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub nominal_value: f64,
    pub unit: DimensionUnit,
    pub tolerance_id: Option<u64>,
    pub feature_id: Option<u64>,        // which feature drives this dimension
    pub face_ids: Vec<u64>,             // faces this dimension references
    pub is_reference: bool,
    pub is_driven: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DimensionType {
    #[default] Linear, Angular, Radial, Diameter, Arc_Length,
    Distance_Between_Axes, Thread_Pitch, Surface_Texture,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DimensionUnit { #[default] Millimeter, Inch, Degree, Radian }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToleranceInfo {
    pub tolerance_id: u64,
    pub tolerance_type: ToleranceType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub upper_deviation: f64,          // positive = above nominal
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub lower_deviation: f64,          // negative = below nominal
    pub tolerance_class: Option<String>, // ISO fit: H7, h6, etc.
    pub referenced_dimension_ids: Vec<u64>,
    pub referenced_face_ids: Vec<u64>,
    pub is_bilateral: bool,            // symmetric ±
    pub is_unilateral: bool,
    pub accumulated_worst_case: Option<f64>,  // tolerance chain result
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ToleranceType {
    #[default] Linear, Angular, Flatness, Straightness, Circularity, Cylindricity,
    ProfileOfLine, ProfileOfSurface, Parallelism, Perpendicularity, Angularity,
    Position, Concentricity, Symmetry, RunoutCircular, RunoutTotal,
    SurfaceFinish, ThreadForm,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GDTFrame {
    pub frame_id: u64,
    pub characteristic: GDTCharacteristic,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub tolerance_value_mm: f64,
    pub datum_references: Vec<DatumReference>,
    pub applies_to_face_ids: Vec<u64>,
    pub material_condition: MaterialCondition,
    pub projected_tolerance_zone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GDTCharacteristic {
    #[default] Straightness, Flatness, Circularity, Cylindricity,
    ProfileOfLine, ProfileOfSurface, Parallelism, Perpendicularity, Angularity,
    Position, Concentricity, Symmetry, CircularRunout, TotalRunout,
}

/// A deformation the source reports where a constraint acts
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StatedDeformation {
    pub constraint_id: u64,
    pub description: String,
    pub stated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StatedToleranceChain { pub chain_id: u64, pub name: String, pub tolerance_ids: Vec<u64> }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatumReference {
    pub datum_label: String,           // "A", "B", "C"
    pub material_condition: MaterialCondition,
    pub is_primary: bool,
    /// 2026-12-03: the faces that make up this datum, where the source states them (STEP datum features)
    #[serde(default)]
    pub face_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MaterialCondition { #[default] RFS, MMC, LMC }

// ── DRAWINGS ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DrawingView {
    pub view_id: u64,
    pub name: String,
    pub view_type: DrawingViewType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub scale: f64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub origin_mm: [f64; 2],
    pub referenced_part_id: Option<u64>,
    pub referenced_assembly_id: Option<u64>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub projection_direction: Option<[f64; 3]>,
    pub cut_plane: Option<CutPlane>,
    pub visible_edges: u32,
    pub hidden_edges: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DrawingViewType {
    #[default] Front, Top, Right, Left, Back, Bottom, Isometric,
    Section, Detail { scale_factor: f64 }, Auxiliary, Broken, Exploded,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DrawingAnnotation {
    pub annotation_id: u64,
    pub annotation_type: AnnotationType,
    pub content: String,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub position_mm: [f64; 2],
    pub referenced_view_id: Option<u64>,
    pub referenced_dimension_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AnnotationType {
    #[default] Text, LinearDimension, AngularDimension, RadiusDimension, DiameterDimension,
    Leader, SurfaceFinish, WeldSymbol, GDTFrame, BalloonCallout, RevisionNote,
    CenterMark, CenterLine,
}

// ── MATERIALS & MASS PROPERTIES ───────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADMaterial {
    pub material_id: u64,
    pub name: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub density_kg_m3: f64,
    pub youngs_modulus_gpa: Option<f64>,
    pub poissons_ratio: Option<f64>,
    pub yield_strength_mpa: Option<f64>,
    pub ultimate_strength_mpa: Option<f64>,
    pub thermal_expansion_per_k: Option<f64>,
    pub thermal_conductivity_w_mk: Option<f64>,
    pub specific_heat_j_kgk: Option<f64>,
    pub material_class: MaterialClass,
    pub standard: Option<String>,      // e.g. "ASTM A36", "ISO 898-1 Grade 8.8"
    pub part_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MaterialClass {
    #[default] Unknown, Steel, Aluminum, Titanium, CopperAlloy, Plastic, Composite,
    Ceramic, Rubber, Glass, Wood, Foam, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MassProperties {
    pub part_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mass_kg: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub volume_mm3: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub surface_area_mm2: f64,
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub cog_mm: [f64; 3],
    pub inertia_tensor_kg_mm2: [[f64; 3]; 3],
    #[serde(deserialize_with = "crate::nan_null::many", default)]
    pub principal_moments_kg_mm2: [f64; 3],
    pub principal_axes: [[f64; 3]; 3],
    pub material_name: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub density_kg_m3: f64,
}

// ── BOM ───────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BOMEntry {
    pub entry_id: u64,
    pub part_number: String,
    pub description: String,
    pub revision: String,
    pub quantity: u32,
    pub unit_mass_kg: Option<f64>,
    pub total_mass_kg: Option<f64>,
    pub material: Option<String>,
    pub supplier: Option<String>,
    pub cost_per_unit: Option<f64>,
    pub is_purchased: Option<bool>,
    pub is_make: Option<bool>,
    pub level: u32,                    // BOM indentation level
    pub parent_part_number: Option<String>,
    pub part_id: Option<u64>,
}

// ── CAD UPDATES ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADUpdate {
    ModifyFeatureParameter { feature_node_id: u64, parameter: String, new_value: f64 },
    SuppressFeature        { feature_node_id: u64 },
    UnsuppressFeature      { feature_node_id: u64 },
    UpdateMaterial         { part_node_id: u64, material_name: String },
    UpdateTolerance        { tolerance_node_id: u64, upper: f64, lower: f64 },
    AddConstraint          { constraint: AssemblyConstraint },
    RemoveConstraint       { constraint_id: u64 },
    UpdateDimension        { dimension_id: u64, new_value: f64 },
}

// ── MASS PROPERTIES OUTPUT ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MassPropertiesResult {
    pub part_node_id: u64,
    pub mass_kg: Option<f64>,
    /// solid volume; only from a stated mass and density
    pub volume_mm3: Option<f64>,
    /// an upper bound on the volume, not the volume
    pub bounding_box_volume_mm3: Option<f64>,
    pub surface_area_mm2: Option<f64>,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub cog_mm: Option<[f64; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterferenceResult {
    pub interfering_pairs: Vec<(u64, u64)>,
    pub clearance_pairs: Vec<(u64, u64, f64)>,  // (id_a, id_b, min_clearance_mm)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToleranceChainResult {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_worst_case_mm: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub total_rss_mm: f64,              // root sum of squares
    pub contributing_dimensions: Vec<(u64, f64)>,  // (dim_id, contribution_mm)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TessellationResult {
    pub part_node_id: u64,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub mesh_file_path: Option<String>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub chord_tolerance_mm: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub angle_tolerance_deg: f64,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CADNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] CADDocument,             // root: the file / document
    PartNode,                           // a single part
    AssemblyNode,                       // an assembly
    ComponentInstanceNode,              // component instance in assembly
    FeatureNode,                        // parametric feature
    SketchNode,                         // 2D sketch
    SolidBodyNode,                      // solid body in part
    FaceNode,                           // B-rep face
    DirectionNode,                      // 2026-12-16: a direction shared by face normals / axes of one body
    AxisNode,                           // 2026-12-16: a line shared by the axes of two or more faces of one body
    EdgeNode,                           // B-rep edge
    VertexNode,                         // B-rep vertex
    AssemblyConstraintNode,             // mate/align/etc.
    SketchConstraintNode,               // sketch geometric constraint
    DimensionNode,                      // linear/angular/radial dimension
    ToleranceNode,                      // dimensional tolerance
    GDTFrameNode,                       // GD&T frame control block
    MaterialNode,                       // engineering material
    MassPropertiesNode,                 // mass/inertia result
    DrawingViewNode,                    // engineering drawing view
    DrawingAnnotationNode,              // dimension/note on drawing
    BOMEntryNode,                       // bill of materials line item
    ParametricRelationNode,             // equation/formula
    JointGeometryNode,                  // abstracted joint for kinematics
    CrossModalRef,                      // cross-modal link placeholder
    /// fork H 2026-12-03: a reported deformation
    DeformationNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADGraphNode {
    pub node_id: u64,
    pub node_type: CADNodeType,
    pub content: String,

    // CAD-SPECIFIC
    pub part_number: Option<String>,
    pub revision: Option<String>,
    pub nominal_value: Option<f64>,
    pub upper_deviation: Option<f64>,
    pub lower_deviation: Option<f64>,
    pub unit: Option<String>,
    pub feature_type: Option<String>,
    pub dof: Option<u32>,
    pub is_suppressed: Option<bool>,
    pub mass_kg: Option<f64>,
    pub material_name: Option<String>,
    pub bounding_box: Option<CADBoundingBox>,
    // DATA since 2026-12-06 (both were only words in the node's text): a feature's parameters by name, and the assembly constraint a
    // constraint node holds. `UpdateGraph` changes the first and adds and removes the second.
    #[serde(default)]
    pub parameters: HashMap<String, f64>,
    #[serde(default)]
    pub constraint: Option<AssemblyConstraint>,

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
pub enum CADEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, PartOf, References,

    // ── FEATURE HIERARCHY ──
    ParentFeature,              // feature depends on parent feature
    ChildFeature,               // child feature in tree
    DrivenBySketch,             // feature uses this sketch
    ParametricDrivesFeature,    // parametric equation drives feature param
    FeatureCreatesBody,         // feature produces solid body
    FeatureCreatesFace,         // feature creates B-rep face
    FeatureConsumesBody,        // boolean feature removes body

    // ── B-REP TOPOLOGY ──
    BoundsFace,                 // edge bounds this face
    AdjacentFace,               // face adjacent to another
    AlignedWith,                // 2026-12-16: face -> direction its normal or axis has (two faces on one direction are parallel)
    PerpendicularTo,            // 2026-12-16: direction <-> direction at 90 degrees
    OnAxis,                     // 2026-12-16: face -> axis it turns about (two faces on one axis are concentric)
    ConnectsVertex,             // edge connects vertex

    // ── ASSEMBLY ──
    ConstrainedBy,              // component constrained by this constraint
    ConstrainsComponent,        // constraint applies to this component
    InstanceOf,                 // component is instance of part/assembly
    ChildOf,                    // sub-assembly is child of assembly
    MatesWith,                  // surface mates with another

    // ── DIMENSIONS / TOLERANCES ──
    DimensionsFeature,          // dimension applies to feature
    ToleratesFeature,           // tolerance applies to feature
    ToleranceChain,             // sequential dimension chain for stack-up
    GDTAppliesTo,               // GD&T frame applies to face
    DatumOf,                    // face is datum for GD&T

    // ── MATERIALS ──
    MadeOf,                     // part is made of this material
    RequiresMaterial,           // feature requires specific material property

    // ── CROSS-MODAL ──
    ParametricGeneratesMesh,    // B-rep tessellates → 3D mesh (109)
    ProvidesJointGeometry,      // joint axes/limits → kinematics (121)
    ProvidesActuatorSpec,       // actuator dimensions → control (122)
    MaterialComposedOf,         // material → chemistry (106)
    MaterialIdentifiedBy,       // material ← hyperspectral (126)

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOfType,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
    ConstraintLimitsDeformation,
    ToleranceAffectsAssemblyFit,
    MatesWidth,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: CADEdgeType,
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
pub struct CADGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<CADGraphNode>,
    pub edges: Vec<CADGraphEdge>,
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
pub enum CADGraphQuery {
    NodeDetail         { node_id: u64 },
    FeatureTree        { part_node_id: u64 },
    ToleranceChain     { dimension_ids: Vec<u64> },
    AssemblyConstraints { assembly_node_id: u64 },
    MaterialsUsed,
    GDTFrames,
    BOMTree,
    CrossModalLinks    { node_id: u64 },
    InterfacingFaces   { part_a_id: u64, part_b_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CADHeadlessOp {
    RebuildAllFeatures,
    ExportAllParts     { format: CADExportFormat, output_dir: String },
    GenerateBOM        { output_path: String },
    SolveAllConstraints,
    ValidateTolerances,
    TessellateAll      { chord_tol_mm: f64 },
    CrossLinkTo3D      { graph_id_3d: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CADModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<CADGraph>,
    pub analysis: Option<CADAnalysisResult>,
    pub mass_properties: Option<MassPropertiesResult>,
    pub interference: Option<InterferenceResult>,
    pub tolerance_chain: Option<ToleranceChainResult>,
    pub bom: Option<Vec<BOMEntry>>,
    pub tessellation: Option<TessellationResult>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"cad:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"CAD engineering analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string()).output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("cad", "llm_zero_shot", prompt, &result);
        result.and_then(|r| r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string()))
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/cad_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &CADGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/cad_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/cad_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/cad_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<CADGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/cad_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/cad_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    async fn infer_feature_relationships(&self, features: &[FeatureInfo]) -> Vec<(u64, u64, CADEdgeType, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_feature_relationships_proposed(features).await;
        let describe = |id: &u64| crate::judge::evidence_for(features, "feature_id", *id);
        crate::judge::vote_relations("cad:feature_relation", proposed, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.0
    }

    async fn infer_feature_relationships_proposed(&self, features: &[FeatureInfo]) -> Vec<(u64, u64, CADEdgeType, String)> {
        if features.len() < 2 { return vec![]; }
        // 2026-11-27: was `.take(30)` (a silent cut) → every PAIR of 15-feature batches. E9 (2026-12-01): batch size from the READING window
        // (shared/window_batch.rs all_pairs_plan) and NON-recursive (each prompt goes to the single-call `_one`). Every pair still covered.
        let sizes: Vec<usize> = features.iter().map(|f| f.name.len() + f.parameters.len() * 28 + 120).collect();
        // 2026-12-05 (register step 0): each prompt now fits the reading window INCLUDING its reply — the plan keeps the reserve every
        // relation call derives from the window (a quarter of it, never under 2,500) free for the answer, and charges the real scaffold
        // (both were a fixed 800 + 1024 before, whatever the model's window).
        let plan = window_batch::all_pairs_plan(&sizes, &Self::feature_relationship_prompt(""), semantic_relations::call_reserve_tokens());
        if plan.len() <= 1 { return self.infer_feature_relationships_one(features).await; }
        let mut out: Vec<(u64, u64, CADEdgeType, String)> = Vec::new();
        for prompt_ranges in plan {
            let combined: Vec<FeatureInfo> = prompt_ranges.into_iter().flat_map(|r| features[r].iter().cloned()).collect();
            for r in self.infer_feature_relationships_one(&combined).await { if !out.iter().any(|o| o.0 == r.0 && o.1 == r.1 && std::mem::discriminant(&o.2) == std::mem::discriminant(&r.2)) { out.push(r); } }
        }
        out
    }

    /// The relationship prompt over a feature list. `""` gives the prompt with no features — its scaffold, which the batch plan charges.
    fn feature_relationship_prompt(list_json: &str) -> String {
        format!(r#"
Analyze these CAD features and identify functional/semantic relationships beyond the parent-child tree.

Features:
{list_json}

Available edge types: FunctionalRole, Affects, Enables, Prevents, DerivedFrom, SimilarTo,
ConstraintLimitsDeformation, ToleranceAffectsAssemblyFit, Performs, CausedBy

Return ONLY valid JSON array:
[{{"from_feature_id": N, "to_feature_id": M, "edge_type": "TypeName", "reason": "brief"}}]"#)
    }

    async fn infer_feature_relationships_one(&self, features: &[FeatureInfo]) -> Vec<(u64, u64, CADEdgeType, String)> {
        if features.len() < 2 { return vec![]; }
        let list: Vec<serde_json::Value> = features.iter().map(|f| serde_json::json!({
            "feature_id": f.feature_id, "name": &f.name,
            "type": if not_stated::is_stated(&f.feature_type) { serde_json::json!(format!("{:?}", f.feature_type)) } else { serde_json::Value::Null },   // a feature that states no type is null here, not the word Unknown
            "params": f.parameters,
            "children": f.child_feature_ids.len(),
        })).collect();

        let prompt = Self::feature_relationship_prompt(&serde_json::to_string_pretty(&list).unwrap_or_default());
        // the reply budget every relation call derives from the reading window (shared/semantic_relations.rs) — the plan kept this much free.
        // A reply that does not parse, or a call that fails, is asked once more; if it is still not an answer the prompt was NOT judged —
        // said here, with every attempt captured under this site's name — and never becomes "no relations".
        let mut last_error = String::new();
        for _ in 0..2 {
            match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
                Ok(raw) => {
                    let json_str = Self::extract_json_array(&raw);
                    match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        Ok(items) => return items.into_iter()
                            .filter_map(|v| {
                                let from = v["from_feature_id"].as_u64()?;
                                let to = v["to_feature_id"].as_u64()?;
                                let etype = map_cad_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                                let reason = v["reason"].as_str().unwrap_or("").to_string();
                                Some((from, to, etype, reason))
                            }).collect(),
                        Err(e) => last_error = format!("the reply does not parse: {e}"),
                    }
                }
                Err(e) => last_error = format!("the call failed: {e}"),
            }
        }
        eprintln!("infer_feature_relationships: the {} features of one prompt were NOT judged (asked twice): {}", features.len(), last_error);
        Vec::new()
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships(&self, nodes: &[CADGraphNode]) -> Vec<(u64, u64, CADEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[CADGraphNode]) -> (Vec<(u64, u64, CADEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("cad:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[CADGraphNode]) -> (Vec<(u64, u64, CADEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let shown: Vec<&CADGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "nominal": n.nominal_value, "dof": n.dof,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these CAD graph nodes not already captured structurally.

Nodes:
{}

Edge types: ConstraintLimitsDeformation, ToleranceAffectsAssemblyFit, MatesWidth,
Affects, Enables, Prevents, FunctionalRole, DerivedFrom, SimilarTo, Performs, CausedBy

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
                let legacy: Vec<(u64, u64, CADEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_cad_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    async fn classify_assembly_function(&self, analysis: &CADAnalysisResult) -> Option<String> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<String> = self.classify_assembly_function_proposed(analysis).await.into_iter().collect();
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("cad:assembly_function", proposed, |x| Some((evidence.clone(), x.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await.into_iter().next()
    }

    async fn classify_assembly_function_proposed(&self, analysis: &CADAnalysisResult) -> Option<String> {
        let summary = serde_json::json!({
            "part_count": analysis.parts.len(),
            "assembly_count": analysis.assemblies.len(),
            "constraint_count": analysis.assembly_constraints.len(),
            "has_threads": analysis.features.iter().any(|f| matches!(f.feature_type, FeatureType::Thread { .. })),
            "has_holes": analysis.features.iter().any(|f| matches!(f.feature_type, FeatureType::Hole { .. })),
            "has_gears": analysis.assembly_constraints.iter().any(|c| matches!(c.constraint_type, AssemblyConstraintType::GearMate { .. })),
            "dof_total": analysis.assemblies.iter().map(|a| a.degree_of_freedom).sum::<u32>(),
            // 2026-11-27: was the first 5 part names (a judgement from a slice); EVERY part name is sent — the prompt pipeline chunks to the reading model's window
            "part_names": analysis.parts.iter().map(|p| &p.name).collect::<Vec<_>>(),
        });
        let prompt = format!(r#"
Classify the mechanical function of this CAD assembly:
{}

Choose: Mechanism, Structural_Frame, Enclosure_Housing, Robotic_Arm, Transmission_Gearbox,
Fluid_System, Fastener_Assembly, Electrical_Enclosure, Fixture_Jig, General_Purpose.
Return ONLY the single classification label."#,
            serde_json::to_string(&summary).unwrap_or_default());
        // 2026-12-01 (no silent default): a failed call used to become "General_Purpose" — an invented label written into the graph as if judged. Now
        // absent (None): the caller says the classification failed and adds no keyword.
        self.llm_zero_shot(&prompt, 20).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    /// Compute worst-case tolerance stack-up for a chain of dimensions
    fn compute_tolerance_stack(&self, tols: &[&ToleranceInfo]) -> ToleranceChainResult {
        let worst_case: f64 = tols.iter().map(|t| (t.upper_deviation - t.lower_deviation).abs()).sum();
        let rss: f64 = tols.iter().map(|t| {
            let half = (t.upper_deviation - t.lower_deviation) / 2.0;
            half * half
        }).sum::<f64>().sqrt() * 2.0;
        let contributions: Vec<(u64, f64)> = tols.iter().map(|t| {
            (t.tolerance_id, (t.upper_deviation - t.lower_deviation).abs())
        }).collect();
        ToleranceChainResult {
            total_worst_case_mm: worst_case,
            total_rss_mm: rss,
            contributing_dimensions: contributions,
        }
    }
}

/// The parameters a feature node holds (2026-12-06): its own data; for a node built before the data was kept, the list in its text
/// `[k=v,k=v]`, at the two decimals the text kept.
fn feature_parameters(n: &CADGraphNode) -> HashMap<String, f64> {
    if !n.parameters.is_empty() {
        return n.parameters.clone();
    }
    let mut out = HashMap::new();
    if let Some(open) = n.content.find('[') {
        if let Some(len) = n.content[open + 1..].find(']') {
            for pair in n.content[open + 1..open + 1 + len].split(',') {
                if let Some((k, v)) = pair.split_once('=') {
                    if let Ok(v) = v.trim().parse::<f64>() {
                        out.insert(k.trim().to_string(), v);
                    }
                }
            }
        }
    }
    out
}

fn map_cad_edge_str(s: &str) -> CADEdgeType {
    match s {
        "ParentFeature"               => CADEdgeType::ParentFeature,
        "ChildFeature"                => CADEdgeType::ChildFeature,
        "DrivenBySketch"              => CADEdgeType::DrivenBySketch,
        "ParametricDrivesFeature"     => CADEdgeType::ParametricDrivesFeature,
        "FeatureCreatesBody"          => CADEdgeType::FeatureCreatesBody,
        "FeatureCreatesFace"          => CADEdgeType::FeatureCreatesFace,
        "FeatureConsumesBody"         => CADEdgeType::FeatureConsumesBody,
        "BoundsFace"                  => CADEdgeType::BoundsFace,
        "AdjacentFace"                => CADEdgeType::AdjacentFace,
        "ConstrainedBy"               => CADEdgeType::ConstrainedBy,
        "MatesWith"                   => CADEdgeType::MatesWith,
        "DimensionsFeature"           => CADEdgeType::DimensionsFeature,
        "ToleratesFeature"            => CADEdgeType::ToleratesFeature,
        "ToleranceChain"              => CADEdgeType::ToleranceChain,
        "GDTAppliesTo"                => CADEdgeType::GDTAppliesTo,
        "MadeOf"                      => CADEdgeType::MadeOf,
        "ParametricGeneratesMesh"     => CADEdgeType::ParametricGeneratesMesh,
        "ProvidesJointGeometry"       => CADEdgeType::ProvidesJointGeometry,
        "ProvidesActuatorSpec"        => CADEdgeType::ProvidesActuatorSpec,
        "ConstraintLimitsDeformation" => CADEdgeType::ConstraintLimitsDeformation,
        "ToleranceAffectsAssemblyFit" => CADEdgeType::ToleranceAffectsAssemblyFit,
        "MatesWidth"                  => CADEdgeType::MatesWidth,
        "Affects"                     => CADEdgeType::Affects,
        "Enables"                     => CADEdgeType::Enables,
        "Prevents"                    => CADEdgeType::Prevents,
        "CausedBy"                    => CADEdgeType::CausedBy,
        "FunctionalRole"              => CADEdgeType::FunctionalRole,
        "DerivedFrom"                 => CADEdgeType::DerivedFrom,
        "SimilarTo"                   => CADEdgeType::SimilarTo,
        "Performs"                    => CADEdgeType::Performs,
        "PartOf"                      => CADEdgeType::PartOf,
        _                             => CADEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// POST /zsei/query helper — same contract the other modality pipelines use
/// (chemistry/dna/eeg): envelope `{query, session_token}`, success-gated,
/// returns the inner `result`.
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

/// Real, bidirectional ZSEI relationship at the container level — same
/// idempotent pattern as math/text/image/audio/video/dna/eeg/chemistry's
/// `add_relationship`/`add_cross_modal_relationship`. CAD's `LinkToModality`
/// handler used to only add a `CrossModalRef` node to its own internal
/// graph, referencing the target by id but never writing anything the
/// target container (or anything outside this one graph) could see.
async fn add_cross_modal_relationship(container_id: u64, target_id: u64) -> Result<(), String> {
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

    zsei_query(serde_json::json!({
        "UpdateContainer": {
            "container_id": container_id,
            "updates": { "context": context }
        }
    }))
    .await?;
    Ok(())
}

/// Persist the built graph as a real ModalityGraph container (parent =
/// project), then write the full node/edge payload to
/// `{OZONE_ZSEI_DATA_DIR}/graphs/cad_{container_id}.json` and point the
/// container's storage at it — the exact chemistry/dna/eeg revival pattern.
async fn persist_cad_graph(graph: &mut CADGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("cad".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("CAD graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "ParametricCad", "created_at": now,
                "updated_at": now, "provenance": "cad-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["cad"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/cad_{}.json", new_id);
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
async fn create_graph(executor: &PipelineExecutor, analysis: CADAnalysisResult, project_id: u64, run_judge: bool) -> CADModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("cad", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<CADModalityOutput, String> {
    let pending = graph_enrich::read_pending("cad", graph_id)?;
    if !judge {
        return Ok(CADModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let CADModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<CADModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a CADModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("cad", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: CADAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> CADModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("CAD:feature_type_fill", &mut analysis.features, "feature_type", &["Extrude", "Revolve", "Sweep", "Loft", "ExtrudeCut", "RevolveCut", "SweepCut", "LoftCut", "Fillet", "Chamfer", "Shell", "Draft", "Rib", "Hole", "HoleType", "Thread", "ThreadType", "Mirror", "LinearPattern", "CircularPattern", "CurvePattern", "Scale", "Flange", "Bend", "Unfold", "HemFlanged", "StructuralMember", "TrimExtend", "GussetWeld", "BooleanAdd", "BooleanSubtract", "BooleanIntersect", "Combine", "WorkPlane", "WorkAxis", "WorkPoint", "SewSurface", "ThickenSurface", "Boundary", "ImportedBody"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("CAD:material_class_fill", &mut analysis.materials, "material_class", &["Steel", "Aluminum", "Titanium", "CopperAlloy", "Plastic", "Composite", "Ceramic", "Rubber", "Glass", "Wood", "Foam"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("joint_geometry", "JointGeometryNode"), ("sketch_constraints", "SketchConstraintNode"), ("drawing_annotations", "DrawingAnnotationNode")]);
    let mut supplied = supplied_records::records(&analysis, &["processing_notes", "author", "cad_system", "creation_date", "drawing_annotations", "sketch_constraints", "is_assembly"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    for c in &analysis.assembly_constraints { if let Some(v) = joints::of(c) { supplied.push(("joint_geometry".to_string(), v)); } }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<CADGraphNode> = Vec::new();
    let mut edges: Vec<CADGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // 2026-12-18 (master prompt 0.13 B): the assembly's function is a model label, so the structural pass asks for none. The judged pass (`EnrichGraph`) rebuilds the graph with it.
    let function_class_opt = if run_judge { executor.classify_assembly_function(&analysis).await } else { None };
    let function_class = function_class_opt.clone().unwrap_or_else(|| if run_judge { "unclassified (the model call failed; no label)".to_string() } else { graph_enrich::PENDING_LABEL.to_string() });

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(CADGraphNode {
        node_id: root_id, node_type: CADNodeType::CADDocument,
        content: format!("CAD [{}]: format={} parts={} assemblies={} features={} constraints={}",
            function_class, analysis.source_format, analysis.parts.len(), analysis.assemblies.len(),
            analysis.features.len(), analysis.assembly_constraints.len()),
        materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut k: Vec<String> = vec!["cad".into(), "parametric".into()]; if let Some(x) = &function_class_opt { k.push(x.to_lowercase()); } k },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── MATERIALS ──
    let mut mat_name_to_nid: HashMap<String, u64> = HashMap::new();
    for mat in &analysis.materials {
        let mid = node_id;
        nodes.push(CADGraphNode {
            node_id: mid, node_type: CADNodeType::MaterialNode,
            content: format!("Material: {} ({}) ρ={:.0}kg/m³ E={:?}GPa σy={:?}MPa",
                mat.name, shown_type(&mat.material_class, run_judge), mat.density_kg_m3, mat.youngs_modulus_gpa, mat.yield_strength_mpa),
            material_name: Some(mat.name.clone()),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Material/{}", project_id, graph_id, mat.material_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut k = vec!["material".to_string(), mat.name.to_lowercase()]; if not_stated::is_stated(&mat.material_class) { k.push(format!("{:?}", mat.material_class).to_lowercase()); } k },
            hotness_score: 0.0,
            embedding_hint: Some(format!("material: {} class: {}", mat.name, shown_type(&mat.material_class, run_judge))),
            ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: mid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        mat_name_to_nid.insert(mat.name.clone(), mid);
        node_id += 1;
    }

    // ── PARTS ──
    let mut part_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for part in &analysis.parts {
        let pid = node_id;
        nodes.push(CADGraphNode {
            node_id: pid, node_type: CADNodeType::PartNode,
            content: format!("Part: {} rev={:?} features={} faces={} mass={:?}kg mat={}",
                part.name, part.revision, part.feature_count, part.face_count,
                part.mass_kg, part.material_name.as_deref().unwrap_or("none")),
            part_number: part.part_number.clone(), revision: part.revision.clone(),
            mass_kg: part.mass_kg, material_name: part.material_name.clone(),
            bounding_box: Some(part.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Part/{}", project_id, graph_id, part.part_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["part".into(), part.name.to_lowercase()]; if let Some(ref pn) = part.part_number { kw.push(pn.clone()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, never awaited inline.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let p_id = project_id;
            let g_id = graph_id;
            let n_id = pid;
            let part_name = part.name.clone();
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": p_id,
                        "modality": "parametric_cad",
                        "graph_id": g_id,
                        "node_id": n_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": format!("PartNode:{}", part_name),
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        // Part → material
        if let Some(ref mat_name) = part.material_name {
            if let Some(&mat_nid) = mat_name_to_nid.get(mat_name) {
                edges.push(CADGraphEdge { edge_id, from_node: pid, to_node: mat_nid, edge_type: CADEdgeType::MadeOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // Cross-modal: part → 3D mesh (109)
        edges.push(CADGraphEdge {
            edge_id, from_node: pid, to_node: pid,
            edge_type: CADEdgeType::ParametricGeneratesMesh, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p },
            ..Default::default()
        });
        edge_id += 1;
        part_id_to_nid.insert(part.part_id, pid);
        node_id += 1;
    }

    // ── ASSEMBLIES ──
    let mut asm_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for asm in &analysis.assemblies {
        let aid = node_id;
        nodes.push(CADGraphNode {
            node_id: aid, node_type: CADNodeType::AssemblyNode,
            content: format!("Assembly: {} components={} constraints={} dof={} fully={} mass={:?}kg",
                asm.name, asm.component_count, asm.constraint_count,
                asm.degree_of_freedom, asm.fully_constrained, asm.total_mass_kg),
            part_number: asm.part_number.clone(),
            dof: Some(asm.degree_of_freedom),
            mass_kg: asm.total_mass_kg,
            bounding_box: Some(asm.bounding_box.clone()),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Assembly/{}", project_id, graph_id, asm.assembly_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["assembly".into(), asm.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: aid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        asm_id_to_nid.insert(asm.assembly_id, aid);
        node_id += 1;
    }

    // ── COMPONENT INSTANCES ──
    for comp in &analysis.components {
        let cid = node_id;
        nodes.push(CADGraphNode {
            node_id: cid, node_type: CADNodeType::ComponentInstanceNode,
            content: format!("Instance: {} qty={} suppressed={}", comp.instance_name, comp.quantity, comp.suppressed),
            is_suppressed: Some(comp.suppressed),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Instance/{}", project_id, graph_id, comp.instance_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["instance".into(), comp.instance_name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });

        // Instance → parent assembly
        if let Some(&asm_nid) = asm_id_to_nid.get(&comp.parent_assembly_id) {
            edges.push(CADGraphEdge { edge_id, from_node: asm_nid, to_node: cid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // Instance is instance of part
        if comp.is_part {
            if let Some(&part_nid) = part_id_to_nid.get(&comp.part_or_assembly_id) {
                edges.push(CADGraphEdge { edge_id, from_node: cid, to_node: part_nid, edge_type: CADEdgeType::InstanceOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        } else {
            if let Some(&sub_asm_nid) = asm_id_to_nid.get(&comp.part_or_assembly_id) {
                edges.push(CADGraphEdge { edge_id, from_node: cid, to_node: sub_asm_nid, edge_type: CADEdgeType::ChildOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── FEATURES ──
    let mut feat_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for feat in &analysis.features {
        let fid = node_id;
        // every parameter of the feature is written into the node (it was the first 3 — measured data left off the graph)
        let param_summary: Vec<String> = feat.parameters.iter().map(|(k, v)| format!("{}={:.2}", k, v)).collect();
        nodes.push(CADGraphNode {
            node_id: fid, node_type: CADNodeType::FeatureNode,
            content: format!("Feature {}: {} [{}] suppressed={}",
                shown_type(&feat.feature_type, run_judge), feat.name, param_summary.join(","), feat.is_suppressed),
            feature_type: if not_stated::is_stated(&feat.feature_type) { Some(format!("{:?}", feat.feature_type)) } else { None },   // not stated = absent (the query code reads None as untyped)
            is_suppressed: Some(feat.is_suppressed),
            // 2026-12-06: the parameters are kept as data too, not only in the text (UpdateGraph changes them)
            parameters: feat.parameters.clone(),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Feature/{}", project_id, graph_id, feat.feature_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["feature".to_string()]; if not_stated::is_stated(&feat.feature_type) { kw.push(format!("{:?}", feat.feature_type).to_lowercase()); } kw.push(feat.name.to_lowercase()); kw },
            hotness_score: 0.0,
            ..Default::default()
        });

        // RequiresMaterial (2026-12-03): a material the source states for THIS feature
        if let Some(&mat_nid) = feat.required_material.as_ref().and_then(|m| mat_name_to_nid.get(m)) {
            edges.push(CADGraphEdge { edge_id, from_node: fid, to_node: mat_nid, edge_type: CADEdgeType::RequiresMaterial, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }

        // Feature → parent part
        if let Some(&part_nid) = part_id_to_nid.get(&feat.part_id) {
            edges.push(CADGraphEdge { edge_id, from_node: part_nid, to_node: fid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        feat_id_to_nid.insert(feat.feature_id, fid);
        node_id += 1;
    }

    // Feature parent-child hierarchy
    for feat in &analysis.features {
        if let Some(&feat_nid) = feat_id_to_nid.get(&feat.feature_id) {
            for parent_id in &feat.parent_feature_ids {
                if let Some(&parent_nid) = feat_id_to_nid.get(parent_id) {
                    edges.push(CADGraphEdge { edge_id, from_node: parent_nid, to_node: feat_nid, edge_type: CADEdgeType::ParentFeature, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
    }

    // ── SKETCHES ──
    let mut sketch_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for sketch in &analysis.sketches {
        let sid = node_id;
        nodes.push(CADGraphNode {
            node_id: sid, node_type: CADNodeType::SketchNode,
            content: format!("Sketch: {} entities={} constrs={} dims={} fully={}",
                sketch.name, sketch.entity_count, sketch.constraint_count, sketch.dimension_count, sketch.fully_constrained),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Sketch/{}", project_id, graph_id, sketch.sketch_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["sketch".into(), sketch.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        // Sketch → part
        if let Some(&part_nid) = part_id_to_nid.get(&sketch.part_id) {
            edges.push(CADGraphEdge { edge_id, from_node: part_nid, to_node: sid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // Feature driven by sketch
        for feat in analysis.features.iter().filter(|f| f.sketch_id == Some(sketch.sketch_id)) {
            if let Some(&feat_nid) = feat_id_to_nid.get(&feat.feature_id) {
                edges.push(CADGraphEdge { edge_id, from_node: feat_nid, to_node: sid, edge_type: CADEdgeType::DrivenBySketch, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        sketch_id_to_nid.insert(sketch.sketch_id, sid);
        node_id += 1;
    }

    // ── ASSEMBLY CONSTRAINTS ──
    let mut constr_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for constr in &analysis.assembly_constraints {
        let cid = node_id;
        nodes.push(CADGraphNode {
            node_id: cid, node_type: CADNodeType::AssemblyConstraintNode,
            content: format!("Constraint {:?}: offset={:?}mm angle={:?}° dof_removed={}",
                constr.constraint_type, constr.offset_mm, constr.angle_deg, constr.dof_removed),
            dof: Some(constr.dof_removed),
            // 2026-12-06: the constraint itself is kept on its node as data, with its suppressed flag
            is_suppressed: Some(constr.is_suppressed),
            constraint: Some(constr.clone()),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Constraint/{}", project_id, graph_id, constr.constraint_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["constraint".into(), format!("{:?}", constr.constraint_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Constraint ConstrainedBy components
        if let Some(&ca_nid) = part_id_to_nid.get(&constr.component_a_id).or_else(|| asm_id_to_nid.get(&constr.component_a_id)) {
            edges.push(CADGraphEdge { edge_id, from_node: ca_nid, to_node: cid, edge_type: CADEdgeType::ConstrainedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        if let Some(&cb_nid) = part_id_to_nid.get(&constr.component_b_id).or_else(|| asm_id_to_nid.get(&constr.component_b_id)) {
            edges.push(CADGraphEdge { edge_id, from_node: cb_nid, to_node: cid, edge_type: CADEdgeType::ConstrainedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }

        // ConstrainsComponent (2026-12-02): the constraint → each of the two components it names (the inverse of ConstrainedBy above, stated by the same two ids)
        for component in [constr.component_a_id, constr.component_b_id] {
            if let Some(&c_nid) = part_id_to_nid.get(&component).or_else(|| asm_id_to_nid.get(&component)) {
                edges.push(CADGraphEdge { edge_id, from_node: cid, to_node: c_nid, edge_type: CADEdgeType::ConstrainsComponent, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        // MatesWidth (2026-12-03): a stated WIDTH mate joins its two components
        if let AssemblyConstraintType::Width { width_mm } = &constr.constraint_type {
            if let (Some(&a), Some(&b)) = (part_id_to_nid.get(&constr.component_a_id).or_else(|| asm_id_to_nid.get(&constr.component_a_id)), part_id_to_nid.get(&constr.component_b_id).or_else(|| asm_id_to_nid.get(&constr.component_b_id))) {
                let mut properties = HashMap::new();
                properties.insert("width_mm".to_string(), serde_json::json!(width_mm));
                edges.push(CADGraphEdge { edge_id, from_node: a, to_node: b, edge_type: CADEdgeType::MatesWidth, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }

        // Joint geometry → kinematics: every mate that defines a kinematic pair, with the axis and point it states (joints.rs)
        if let Some(joint) = joints::of(constr) {
            edges.push(CADGraphEdge {
                edge_id, from_node: cid, to_node: cid,
                edge_type: CADEdgeType::ProvidesJointGeometry, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("kinematics")); p.insert("constraint_type".into(), serde_json::json!(format!("{:?}", constr.constraint_type))); p.insert("joint".into(), joint); p },
                ..Default::default()
            });
            edge_id += 1;
        }

        constr_id_to_nid.insert(constr.constraint_id, cid);
        node_id += 1;
    }

    // ── DIMENSIONS ──
    let mut dim_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for dim in &analysis.dimensions {
        let did = node_id;
        nodes.push(CADGraphNode {
            node_id: did, node_type: CADNodeType::DimensionNode,
            content: format!("Dim {:?}: {}={:.4}{:?} ref={} driven={}",
                dim.dim_type, dim.name.as_deref().unwrap_or("dim"), dim.nominal_value,
                dim.unit, dim.is_reference, dim.is_driven),
            nominal_value: Some(dim.nominal_value),
            unit: Some(format!("{:?}", dim.unit)),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Dim/{}", project_id, graph_id, dim.dimension_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["dimension".into(), format!("{:?}", dim.dim_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: did, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        if let Some(feat_id) = dim.feature_id {
            if let Some(&feat_nid) = feat_id_to_nid.get(&feat_id) {
                edges.push(CADGraphEdge { edge_id, from_node: did, to_node: feat_nid, edge_type: CADEdgeType::DimensionsFeature, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        dim_id_to_nid.insert(dim.dimension_id, did);
        node_id += 1;
    }

    // ── TOLERANCES ──
    let mut tol_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for tol in &analysis.tolerances {
        let tid = node_id;
        nodes.push(CADGraphNode {
            node_id: tid, node_type: CADNodeType::ToleranceNode,
            content: format!("Tol {:?}: +{:.4}/{:.4} class={:?} bilateral={}",
                tol.tolerance_type, tol.upper_deviation, tol.lower_deviation,
                tol.tolerance_class, tol.is_bilateral),
            nominal_value: Some(0.0), upper_deviation: Some(tol.upper_deviation), lower_deviation: Some(tol.lower_deviation),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/Tol/{}", project_id, graph_id, tol.tolerance_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["tolerance".into(), format!("{:?}", tol.tolerance_type).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: tid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Tolerance → dimensions
        for &dim_id in &tol.referenced_dimension_ids {
            if let Some(&dim_nid) = dim_id_to_nid.get(&dim_id) {
                edges.push(CADGraphEdge { edge_id, from_node: tid, to_node: dim_nid, edge_type: CADEdgeType::ToleratesFeature, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        tol_id_to_nid.insert(tol.tolerance_id, tid);
        node_id += 1;
    }

    // ToleranceChain (2026-12-03): consecutive members of each STATED stack, in its order
    for chain in &analysis.tolerance_chains {
        for pair in chain.tolerance_ids.windows(2) {
            let (Some(&a), Some(&b)) = (tol_id_to_nid.get(&pair[0]), tol_id_to_nid.get(&pair[1])) else { continue };
            let mut properties = HashMap::new();
            properties.insert("chain".to_string(), serde_json::json!(chain.name));
            edges.push(CADGraphEdge { edge_id, from_node: a, to_node: b, edge_type: CADEdgeType::ToleranceChain, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── GD&T FRAMES ──
    for gdt in &analysis.gdt_frames {
        let gid = node_id;
        nodes.push(CADGraphNode {
            node_id: gid, node_type: CADNodeType::GDTFrameNode,
            // Never-compiled bug (E0277, found 2026-09-29): a Vec<&String>
            // has no Display impl. join(", ") gives a real readable
            // "datums=A, B" content string instead of leaking Rust's
            // debug-format brackets/quotes into a field other code treats
            // as human-readable text (matching every other modality's
            // node `content` convention).
            content: format!("GDT {:?}: ±{:.4}mm datums={} MMC={:?}",
                gdt.characteristic, gdt.tolerance_value_mm,
                gdt.datum_references.iter().map(|d| d.datum_label.as_str()).collect::<Vec<_>>().join(", "),
                matches!(gdt.material_condition, MaterialCondition::MMC)),
            nominal_value: Some(gdt.tolerance_value_mm),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/GDT/{}", project_id, graph_id, gdt.frame_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["gdt".into(), format!("{:?}", gdt.characteristic).to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: gid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── MASS PROPERTIES ──
    for mp in &analysis.mass_properties {
        let mpid = node_id;
        nodes.push(CADGraphNode {
            node_id: mpid, node_type: CADNodeType::MassPropertiesNode,
            content: format!("MassProps: mass={:.4}kg vol={:.2}mm³ cog=({:.2},{:.2},{:.2})",
                mp.mass_kg, mp.volume_mm3, mp.cog_mm[0], mp.cog_mm[1], mp.cog_mm[2]),
            mass_kg: Some(mp.mass_kg),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/MassProps/{}", project_id, graph_id, mp.part_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["mass-properties".into(), "inertia".into()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&part_nid) = part_id_to_nid.get(&mp.part_id) {
            edges.push(CADGraphEdge { edge_id, from_node: part_nid, to_node: mpid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        // MassProps cross-modal: → control system (122) for dynamics model
        edges.push(CADGraphEdge { edge_id, from_node: mpid, to_node: mpid, edge_type: CADEdgeType::ProvidesActuatorSpec, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("control_systems")); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── DRAWING VIEWS ──
    for view in analysis.drawing_views.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let vid = node_id;
        nodes.push(CADGraphNode {
            node_id: vid, node_type: CADNodeType::DrawingViewNode,
            content: format!("DrawView {:?}: {} scale={:.3}", view.view_type, view.name, view.scale),
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/DrawView/{}", project_id, graph_id, view.view_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["drawing".into(), format!("{:?}", view.view_type).to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: vid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── BOM ──
    for bom_entry in analysis.bom_entries.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let bid = node_id;
        nodes.push(CADGraphNode {
            node_id: bid, node_type: CADNodeType::BOMEntryNode,
            content: format!("BOM[L{}]: {} {} qty={} make={:?} buy={:?}",
                bom_entry.level, bom_entry.part_number, bom_entry.description,
                bom_entry.quantity, bom_entry.is_make, bom_entry.is_purchased),
            part_number: Some(bom_entry.part_number.clone()),
            mass_kg: bom_entry.unit_mass_kg,
            materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/BOM/{}", project_id, graph_id, bom_entry.entry_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["bom".into(), bom_entry.part_number.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        if let Some(&part_nid) = bom_entry.part_id.and_then(|id| part_id_to_nid.get(&id)) {
            edges.push(CADGraphEdge { edge_id, from_node: bid, to_node: part_nid, edge_type: CADEdgeType::References, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        edges.push(CADGraphEdge { edge_id, from_node: root_id, to_node: bid, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): the B-REP, which the analysis carries (`bodies`, `faces`, `edges`, `vertices`) but the builder never graphed. Product step: SolidBodyNode / FaceNode / EdgeNode / VertexNode (every one, nothing capped), `Contains` part→body→face/edge/vertex, then the relations the ids give exactly: `AdjacentFace` (face↔face from `adjacent_face_ids`, once per pair), `BoundsFace` (edge → face from `face.bounding_edge_ids` and `edge.adjacent_face_ids`, once per pair), `ConnectsVertex` (edge → its start and end vertex), `FeatureCreatesFace` (feature → each face in `faces_created` that exists), `FeatureCreatesBody` (feature → the body of a face it created) and `FeatureConsumesBody` (feature → the body of a face it consumed, only when that face is still present in the analysis). Ids that resolve to no node are skipped (never invented). `ParametricDrivesFeature` means a parametric EQUATION drives a feature parameter (not sketch→feature) and needs the parametric-relations product — left in the triage.
    {
        let mut body_nid: HashMap<u64, u64> = HashMap::new(); let mut face_nid: HashMap<u64, u64> = HashMap::new(); let mut edge_nid: HashMap<u64, u64> = HashMap::new(); let mut vert_nid: HashMap<u64, u64> = HashMap::new();
        macro_rules! mk { ($ty:expr, $label:expr, $kw:expr, $path:expr) => {{ let id = node_id; nodes.push(CADGraphNode { node_id: id, node_type: $ty, content: $label, materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/{}", project_id, graph_id, $path)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec![$kw.into()], hotness_score: 0.0, ..Default::default() }); node_id += 1; id }}; }
        macro_rules! link { ($a:expr, $b:expr, $t:expr) => {{ edges.push(CADGraphEdge { edge_id, from_node: $a, to_node: $b, edge_type: $t, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }}; }
        for b in &analysis.bodies { let id = mk!(CADNodeType::SolidBodyNode, format!("Body {} solid={} faces={} edges={} vertices={}", b.name, b.is_solid, b.face_count, b.edge_count, b.vertex_count), "body", format!("Body/{}", b.body_id)); body_nid.insert(b.body_id, id); if let Some(&p) = part_id_to_nid.get(&b.part_id) { link!(p, id, CADEdgeType::Contains); } }
        for f in &analysis.faces { let id = mk!(CADNodeType::FaceNode, format!("Face {} {:?}{}{}", f.face_id, f.surface_type, if f.area_mm2.is_finite() { format!(" area {:.3}mm²", f.area_mm2) } else { String::new() }, f.curvature.map(|c| format!(" curvature {c:.4}/mm")).unwrap_or_default()), "face", format!("Face/{}", f.face_id)); face_nid.insert(f.face_id, id); if let Some(&b) = body_nid.get(&f.body_id) { link!(b, id, CADEdgeType::Contains); } }
        for e in &analysis.edges { let id = mk!(CADNodeType::EdgeNode, format!("Edge {} {:?} {:.2}mm", e.edge_id, e.curve_type, e.length_mm), "edge", format!("Edge/{}", e.edge_id)); edge_nid.insert(e.edge_id, id); if let Some(&b) = body_nid.get(&e.body_id) { link!(b, id, CADEdgeType::Contains); } }
        for v in &analysis.vertices { let id = mk!(CADNodeType::VertexNode, format!("Vertex {} ({:.2},{:.2},{:.2})mm", v.vertex_id, v.position_mm[0], v.position_mm[1], v.position_mm[2]), "vertex", format!("Vertex/{}", v.vertex_id)); vert_nid.insert(v.vertex_id, id); }
        let mut seen_adj: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new(); let mut seen_bound: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for f in &analysis.faces { if let Some(&a) = face_nid.get(&f.face_id) {
            for o in &f.adjacent_face_ids { if let Some(&b) = face_nid.get(o) { let key = (f.face_id.min(*o), f.face_id.max(*o)); if f.face_id != *o && seen_adj.insert(key) { link!(a, b, CADEdgeType::AdjacentFace); } } }
            for eid in &f.bounding_edge_ids { if let Some(&en) = edge_nid.get(eid) { if seen_bound.insert((*eid, f.face_id)) { link!(en, a, CADEdgeType::BoundsFace); } } }
        } }
        for e in &analysis.edges { if let Some(&en) = edge_nid.get(&e.edge_id) {
            for fid in &e.adjacent_face_ids { if let Some(&fnid) = face_nid.get(fid) { if seen_bound.insert((e.edge_id, *fid)) { link!(en, fnid, CADEdgeType::BoundsFace); } } }
            for vid in [e.start_vertex_id, e.end_vertex_id] { if let Some(&vn) = vert_nid.get(&vid) { link!(en, vn, CADEdgeType::ConnectsVertex); } }
        } }
        // PARALLEL / PERPENDICULAR / CONCENTRIC (2026-12-16): from the normals and axes the reader extracted; a face with neither takes no part
        {
            let input: Vec<face_axes::F> = analysis.faces.iter().filter_map(|f| match (f.normal, f.axis_direction, f.axis_origin_mm) {
                (_, Some(dir), Some(origin)) => Some(face_axes::F { id: f.face_id, body: f.body_id, dir, origin_mm: Some(origin) }),
                (Some(dir), _, _) if matches!(f.surface_type, SurfaceType::Plane) => Some(face_axes::F { id: f.face_id, body: f.body_id, dir, origin_mm: None }),
                _ => None,
            }).collect();
            let rel = face_axes::relate(&input);
            let mut dir_nid: Vec<u64> = Vec::new();
            for (k, d) in rel.directions.iter().enumerate() {
                let id = mk!(CADNodeType::DirectionNode, format!("Direction ({:.6},{:.6},{:.6}) shared by {} face(s); same within {:e}", d.dir[0], d.dir[1], d.dir[2], d.faces.len(), face_axes::ANGULAR), "direction", format!("Direction/{}/{}", d.body, k));
                if let Some(&b) = body_nid.get(&d.body) { link!(b, id, CADEdgeType::Contains); }
                for fid in &d.faces { if let Some(&fnid) = face_nid.get(fid) { link!(fnid, id, CADEdgeType::AlignedWith); } }
                dir_nid.push(id);
            }
            for (i, j) in &rel.perpendicular { link!(dir_nid[*i], dir_nid[*j], CADEdgeType::PerpendicularTo); }
            for (k, a) in rel.axes.iter().enumerate() {
                let id = mk!(CADNodeType::AxisNode, format!("Axis through ({:.4},{:.4},{:.4})mm along ({:.6},{:.6},{:.6}); {} concentric face(s), same line within {}mm", a.origin_mm[0], a.origin_mm[1], a.origin_mm[2], a.dir[0], a.dir[1], a.dir[2], a.faces.len(), face_axes::LINEAR_MM), "axis", format!("Axis/{}/{}", a.body, k));
                if let Some(&b) = body_nid.get(&a.body) { link!(b, id, CADEdgeType::Contains); }
                for fid in &a.faces { if let Some(&fnid) = face_nid.get(fid) { link!(fnid, id, CADEdgeType::OnAxis); } }
            }
        }
        // ParametricDrivesFeature (2026-12-02): a parametric relation that names the feature on its left-hand side
        for rel in &analysis.parametric_relations {
            let Some(&fnode) = rel.lhs_feature_id.as_ref().and_then(|f| feat_id_to_nid.get(f)) else { continue };
            let rn = mk!(CADNodeType::ParametricRelationNode, format!("Relation {}: {}", rel.name, rel.expression), "parametric", format!("Relation/{}", rel.relation_id));
            link!(root_id, rn, CADEdgeType::Contains);
            link!(rn, fnode, CADEdgeType::ParametricDrivesFeature);
        }
        // GDTAppliesTo (2026-12-02): each GD&T frame → every face it states it applies to (frame node found by its path; unknown face ids give no edge)
        for gdt in &analysis.gdt_frames {
            let suffix = format!("/GDT/{}", gdt.frame_id);
            let Some(gn) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id) else { continue };
            for fid in &gdt.applies_to_face_ids { if let Some(&fnid) = face_nid.get(fid) { link!(gn, fnid, CADEdgeType::GDTAppliesTo); } }
            // DatumOf (2026-12-03): each face of a datum this frame references → the frame
            for d in &gdt.datum_references { for fid in &d.face_ids { if let Some(&fnid) = face_nid.get(fid) { link!(fnid, gn, CADEdgeType::DatumOf); } } }
        }
        let face_body: HashMap<u64, u64> = analysis.faces.iter().map(|f| (f.face_id, f.body_id)).collect();
        for feat in &analysis.features { if let Some(&fnode) = feat_id_to_nid.get(&feat.feature_id) {
            let mut bodies_c: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new(); let mut bodies_x: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
            for fid in &feat.faces_created { if let Some(&fnid) = face_nid.get(fid) { link!(fnode, fnid, CADEdgeType::FeatureCreatesFace); if let Some(b) = face_body.get(fid) { bodies_c.insert(*b); } } }
            for fid in &feat.faces_consumed { if let Some(b) = face_body.get(fid) { bodies_x.insert(*b); } }
            for b in bodies_c { if let Some(&bn) = body_nid.get(&b) { link!(fnode, bn, CADEdgeType::FeatureCreatesBody); } }
            for b in bodies_x { if let Some(&bn) = body_nid.get(&b) { link!(fnode, bn, CADEdgeType::FeatureConsumesBody); } }
        } }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    // 2026-12-19 (master prompt 0.13 B): a node this block makes is the judged pass's alone (it follows a judged yes). It is made here, under a shadow id, in `judged_nodes`;
    // HOOK 2 is shown it, and at the end of the build it is numbered after every structural node, so it never shifts their ids.
    let mut judged_nodes: Vec<CADGraphNode> = Vec::new();
    {
        let by = |nodes: &Vec<CADGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one stands under a shadow id and hangs under the root
        let node = |nodes: &Vec<CADGraphNode>, edges: &mut Vec<CADGraphEdge>, judged_nodes: &mut Vec<CADGraphNode>, edge_id: &mut u64, node_type: CADNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().chain(judged_nodes.iter()).find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = graph_enrich::SHADOW_BASE + judged_nodes.len() as u64;
            judged_nodes.push(CADGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(CADGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: CADEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<CADGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: CADEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(CADGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        if run_judge {
            // ConstraintLimitsDeformation: a constraint and a deformation reported for it are NOMINATED, an engineering yes/no decides
            for d in &analysis.deformations {
                let (Some(con), Some(cn)) = (analysis.assembly_constraints.iter().find(|x| x.constraint_id == d.constraint_id), by(&nodes, format!("/Constraint/{}", d.constraint_id))) else { continue };
                let q = format!("An assembly constraint of type {:?} (offset {:?} mm, angle {:?} deg, removes {} degrees of freedom). Reported deformation there: {} (stated by {}). Does this constraint limit that deformation?", con.constraint_type, con.offset_mm, con.angle_deg, con.dof_removed, d.description, d.stated_by);
                let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("cad:constraint_limits_deformation", "a deformation reported for the constraint", &q, yes);
                if yes {
                    let dn = node(&nodes, &mut edges, &mut judged_nodes, &mut edge_id, CADNodeType::DeformationNode, format!("Deformation/{}", d.constraint_id), d.description.clone());
                    link(&mut edges, &mut edge_id, cn, dn, CADEdgeType::ConstraintLimitsDeformation, record);
                }
            }
            // ToleranceAffectsAssemblyFit: a tolerance on a face of a part that a constraint joins is NOMINATED
            let body_part: HashMap<u64, u64> = analysis.bodies.iter().map(|b| (b.body_id, b.part_id)).collect();
            let face_part: HashMap<u64, u64> = analysis.faces.iter().filter_map(|f| body_part.get(&f.body_id).map(|&p| (f.face_id, p))).collect();
            for tol in &analysis.tolerances {
                let parts: std::collections::BTreeSet<u64> = tol.referenced_face_ids.iter().filter_map(|f| face_part.get(f).copied()).collect();
                for con in analysis.assembly_constraints.iter().filter(|c| parts.contains(&c.component_a_id) || parts.contains(&c.component_b_id)) {
                    let (Some(t), Some(cn)) = (by(&nodes, format!("/Tol/{}", tol.tolerance_id)), by(&nodes, format!("/Constraint/{}", con.constraint_id))) else { continue };
                    let q = format!("A {:?} tolerance (+{} / {}, class {:?}) applies to a face of a part joined by an assembly constraint of type {:?} (offset {:?} mm). Does this tolerance affect how that assembly fits?", tol.tolerance_type, tol.upper_deviation, tol.lower_deviation, tol.tolerance_class, con.constraint_type, con.offset_mm);
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("cad:tolerance_affects_fit", "tolerance on a face of a constrained part", &q, yes);
                    if yes { link(&mut edges, &mut edge_id, t, cn, CADEdgeType::ToleranceAffectsAssemblyFit, record); }
                }
            }
        }
    }

    // FEATURE RELATIONS (2026-12-16): the model proposes functional relations between features beyond the parent-child tree; the vote-guarded `infer_feature_relationships` keeps only the
    // ones a strength-N yes/no confirmed. Gated on the judge flag: a graph built with judging off spends no model call. An end that is not a feature node, a self relation and a
    // relation the graph already holds between the same two nodes are skipped.
    if run_judge && analysis.features.len() > 1 {
        for (from, to, etype, reason) in executor.infer_feature_relationships(&analysis.features).await {
            let (Some(&a), Some(&b)) = (feat_id_to_nid.get(&from), feat_id_to_nid.get(&to)) else { continue };
            if a == b || edges.iter().any(|e| e.from_node == a && e.to_node == b && std::mem::discriminant(&e.edge_type) == std::mem::discriminant(&etype)) { continue; }
            let mut properties = HashMap::new();
            properties.insert("reason".to_string(), serde_json::json!(reason));
            properties.insert("model_proposed_and_voted".to_string(), serde_json::json!("cad:feature_relation"));
            edges.push(CADGraphEdge { edge_id, from_node: a, to_node: b, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&CADGraph { graph_id, project_id, source_description: format!("{} {}", analysis.source_format, analysis.source_path.as_deref().unwrap_or("")), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("cad save_graph failed: file=assets/pipelines/modalities/CAD/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes. The nodes the judged pass alone makes are shown to it too (`hook_nodes`), with their shadow ids.
    let mut hook_nodes = nodes.clone(); hook_nodes.extend(judged_nodes.iter().cloned());
    let (inferred, zs_sem) = if run_judge { executor.infer_semantic_relationships_validated(&hook_nodes).await } else { Default::default() };
    let zs_accepted = zs_sem.accepted;
    let zs_rejected = zs_sem.rejected;
    let valid: std::collections::HashSet<u64> = hook_nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(CADGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    let mut final_graph = CADGraph { graph_id, project_id, source_description: format!("{} {}", analysis.source_format, analysis.source_path.unwrap_or_default()), nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-19 (master prompt 0.13 B): the nodes the judged pass alone makes are numbered after every structural node (the supplied records included), and every
    // edge end that named a shadow id follows
    if !judged_nodes.is_empty() {
        let mut next_node = final_graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
        let mut follows: HashMap<u64, u64> = HashMap::new();
        for n in &mut judged_nodes { follows.insert(n.node_id, next_node); n.node_id = next_node; next_node += 1; }
        for e in &mut final_graph.edges {
            if let Some(&id) = follows.get(&e.from_node) { e.from_node = id; }
            if let Some(&id) = follows.get(&e.to_node) { e.to_node = id; }
        }
        final_graph.nodes.append(&mut judged_nodes);
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("cad save_graph failed: file=assets/pipelines/modalities/CAD/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // Real ZSEI persistence — loud if it fails (no fabricated success: the
    // graph still returns, and the persist error is recorded in save_error).
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under a provisional id, so nothing above touched the stored graph; the rebuilt
    // graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("cad", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => CADModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => CADModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_cad_graph(&mut final_graph).await {
        eprintln!("cad persist: graph built but ZSEI persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    CADModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: CADModalityAction) -> Result<CADModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: CADModalityOutput) -> CADModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = CADAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.bom.as_ref().filter(|v| !v.is_empty()) { a.bom_entries.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: CADModalityAction) -> Result<CADModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        // Never-compiled bug (E0408, found 2026-09-29): AnalyzeFile's three
        // extract_* booleans were bound here but never actually read
        // anywhere in this arm's body — it only ever uses `data`, exactly
        // like the other three variants. Dropped the unused bindings
        // rather than inventing new behavior for flags nothing downstream
        // consumes; a real implementation that honors them is separate,
        // larger work (this is a compile-blocker fix, not a capability one).
        CADModalityAction::AnalyzeFile { data, judge: true, .. } => {
            // E10 §A 43: the natively read sources, then the open-shell judgement site over the result
            let out = match &data {
                CADDataSource::STEP { file_path } => native_step_analysis(&executor, file_path),
                CADDataSource::FCStd { file_path } => native_fcstd_analysis(&executor, file_path),
                CADDataSource::IGES { file_path } => native_iges_analysis(&executor, file_path),
                CADDataSource::BREP { file_path } | CADDataSource::OCC { file_path } => native_brep_analysis(&executor, file_path),
                _ => return Err("the open-shell judgement needs a natively read source (STEP / FCStd / IGES / BREP / OCC); run without `judge` for the others".into()),
            };
            Ok(judge_open_shells(&executor, out).await)
        }
        CADModalityAction::AnalyzeFile { data, .. } |
        CADModalityAction::AnalyzePart { data, .. } |
        CADModalityAction::AnalyzeAssembly { data, .. } |
        CADModalityAction::AnalyzeDrawing { data, .. } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3/T3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success. An analysis that did not run FAILS.
            // C1 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): STEP files are now READ NATIVELY (topology + exact types/normals/line lengths); other formats keep the honest refusal below.
            if let CADDataSource::STEP { file_path } = &data { return Ok(native_step_analysis(&executor, file_path)); }
            if let CADDataSource::FCStd { file_path } = &data { return Ok(native_fcstd_analysis(&executor, file_path)); }
            if let CADDataSource::IGES { file_path } = &data { return Ok(native_iges_analysis(&executor, file_path)); }
            if let CADDataSource::BREP { file_path } | CADDataSource::OCC { file_path } = &data { return Ok(native_brep_analysis(&executor, file_path)); }   // 2026-11-26
            #[allow(unreachable_code, unused_variables)]
            { return Ok(CADModalityOutput { success: false, error: Some("CAD analysis is not implemented: NO analysis was performed (the previous output guessed `is_assembly` from the file extension and returned a description-only analysis as a success); use mesh-mcp cad_step_info for STEP files".to_string()), ..Default::default() }); }
            let analysis_id = executor.generate_id();
            let (source_format, source_path, is_assembly) = match &data {
                CADDataSource::STEP { file_path } => ("STEP".into(), Some(file_path.clone()), false),
                CADDataSource::IGES { file_path } => ("IGES".into(), Some(file_path.clone()), false),
                CADDataSource::BREP { file_path } | CADDataSource::OCC { file_path } => ("BRep".into(), Some(file_path.clone()), false),
                CADDataSource::F3D { file_path } => ("F3D".into(), Some(file_path.clone()), true),
                CADDataSource::FCStd { file_path } => ("FCStd".into(), Some(file_path.clone()), true),
                CADDataSource::SLDPRT { file_path } => ("SLDPRT".into(), Some(file_path.clone()), false),
                CADDataSource::SLDASM { file_path } => ("SLDASM".into(), Some(file_path.clone()), true),
                CADDataSource::IPT { file_path } => ("IPT".into(), Some(file_path.clone()), false),
                CADDataSource::IAM { file_path } => ("IAM".into(), Some(file_path.clone()), true),
                CADDataSource::CATPART { file_path } => ("CATPART".into(), Some(file_path.clone()), false),
                CADDataSource::CATPRODUCT { file_path } => ("CATPRODUCT".into(), Some(file_path.clone()), true),
                CADDataSource::X_T { file_path } | CADDataSource::X_B { file_path } => ("Parasolid".into(), Some(file_path.clone()), false),
                CADDataSource::SAT { file_path } => ("ACIS".into(), Some(file_path.clone()), false),
                CADDataSource::JT { file_path } => ("JT".into(), Some(file_path.clone()), false),
                CADDataSource::Parametric { name, .. } => ("Parametric".into(), None, false),
                CADDataSource::AssemblyManifest { manifest_path } => ("Manifest".into(), Some(manifest_path.clone()), true),
            };
            Ok(CADModalityOutput { success: true, analysis: Some(CADAnalysisResult { analysis_id, source_format, source_path, is_assembly, ..Default::default() }), ..Default::default() })
        }

        CADModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        CADModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        CADModalityAction::UpdateGraph { graph_id, updates, project_id: _ } => {
            // 2026-12-06 (register: an echo). The batch was counted, not applied. `ModifyFeatureParameter` wrote a note and changed
            // no parameter (a feature's parameters were only words in its text); `AddConstraint` and `RemoveConstraint` fell to a
            // catch-all that counted them with nothing done; an update to a node that is not in the graph was skipped in silence.
            // Now every update is checked against the stored graph first and a batch is applied whole or not at all: an update that
            // cannot be applied is an error in the output naming its index and the reason, the graph is not saved, and nothing is
            // counted. A feature's parameters and an assembly constraint's data are kept on their nodes as data (two fields the node
            // gained); for a node built before that they are read from its text, at the two decimals the text kept. Where a node's
            // text has the shape this pipeline writes, it is rewritten to agree with its data. `project_id` is not read: a stored
            // graph is named by its id alone.
            fn kind(u: &CADUpdate) -> &'static str {
                match u {
                    CADUpdate::ModifyFeatureParameter { .. } => "ModifyFeatureParameter",
                    CADUpdate::SuppressFeature { .. } => "SuppressFeature",
                    CADUpdate::UnsuppressFeature { .. } => "UnsuppressFeature",
                    CADUpdate::UpdateMaterial { .. } => "UpdateMaterial",
                    CADUpdate::UpdateTolerance { .. } => "UpdateTolerance",
                    CADUpdate::AddConstraint { .. } => "AddConstraint",
                    CADUpdate::RemoveConstraint { .. } => "RemoveConstraint",
                    CADUpdate::UpdateDimension { .. } => "UpdateDimension",
                }
            }
            fn record(applied: &mut Vec<serde_json::Value>, i: usize, update: &str, node_id: u64, detail: String) {
                applied.push(serde_json::json!({ "index": i, "update": update, "node_id": node_id, "detail": detail }));
            }
            // a node's version moves up by one and the note says what changed
            fn bumped(n: &mut CADGraphNode, text: String, now: &str) {
                n.version += 1;
                n.version_notes.push(VersionNote {
                    version: n.version, note: text, step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                });
            }
            // the node an id names, of one of the wanted types; the error says what was wrong
            fn node_of_type<'a>(nodes: &'a [CADGraphNode], node_id: u64, want: &[CADNodeType]) -> Result<&'a CADGraphNode, String> {
                match nodes.iter().find(|n| n.node_id == node_id) {
                    None => Err(format!("node {node_id} is not in the graph")),
                    Some(n) if want.iter().any(|t| std::mem::discriminant(t) == std::mem::discriminant(&n.node_type)) => Ok(n),
                    Some(n) => Err(format!("node {node_id} is {:?}, not the kind of node this update changes", n.node_type)),
                }
            }
            fn is_component(n: &CADGraphNode) -> bool {
                matches!(n.node_type, CADNodeType::PartNode | CADNodeType::AssemblyNode | CADNodeType::ComponentInstanceNode)
            }
            // The component a constraint names: the node of that id, else the part, assembly or instance whose own id stands in its path.
            fn component_node<'a>(nodes: &'a [CADGraphNode], id: u64) -> Option<&'a CADGraphNode> {
                nodes.iter().find(|n| n.node_id == id && is_component(n)).or_else(|| {
                    nodes.iter().find(|n| {
                        is_component(n)
                            && n.materialized_path.as_deref().map_or(false, |p| {
                                p.ends_with(&format!("/Part/{id}"))
                                    || p.ends_with(&format!("/Assembly/{id}"))
                                    || p.ends_with(&format!("/Instance/{id}"))
                            })
                    })
                })
            }
            // The assembly constraint node an id names: by its node id, by the constraint's own id, by the id in its path.
            fn constraint_node<'a>(nodes: &'a [CADGraphNode], id: u64) -> Option<&'a CADGraphNode> {
                let is_constraint = |n: &CADGraphNode| matches!(n.node_type, CADNodeType::AssemblyConstraintNode);
                nodes.iter().find(|n| is_constraint(*n) && n.node_id == id)
                    .or_else(|| nodes.iter().find(|n| is_constraint(*n) && n.constraint.as_ref().map_or(false, |c| c.constraint_id == id)))
                    .or_else(|| nodes.iter().find(|n| is_constraint(*n) && n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Constraint/{id}")))))
            }
            // Replaces the first number in `text` at or after `from` with `value` written to four decimals (a leading `+` is kept).
            // None when no number stands there: the text is left as it was.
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
                let sign = if bytes[start] == b'+' { "+" } else { "" };
                Some(format!("{}{sign}{value:.4}{}", &text[..start], &text[i..]))
            }

            if updates.is_empty() {
                return Ok(CADModalityOutput {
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
                let checked: Result<(), String> = (|| match update {
                    CADUpdate::ModifyFeatureParameter { feature_node_id, parameter, .. } => {
                        node_of_type(&stored.nodes, *feature_node_id, &[CADNodeType::FeatureNode]).and_then(|n| {
                            if feature_parameters(n).contains_key(parameter.as_str()) {
                                Ok(())
                            } else {
                                let params = feature_parameters(n);
                                let mut names: Vec<String> = params.keys().cloned().collect();
                                names.sort_unstable();
                                Err(format!(
                                    "feature node {feature_node_id} has no parameter named '{parameter}' (it has: {})",
                                    if names.is_empty() { "none".to_string() } else { names.join(", ") }
                                ))
                            }
                        })
                    }
                    CADUpdate::SuppressFeature { feature_node_id } | CADUpdate::UnsuppressFeature { feature_node_id } => {
                        node_of_type(&stored.nodes, *feature_node_id, &[CADNodeType::FeatureNode]).map(|_| ())
                    }
                    CADUpdate::UpdateMaterial { part_node_id, .. } => {
                        node_of_type(&stored.nodes, *part_node_id, &[CADNodeType::PartNode, CADNodeType::AssemblyNode]).map(|_| ())
                    }
                    CADUpdate::UpdateTolerance { tolerance_node_id, upper, lower } => {
                        node_of_type(&stored.nodes, *tolerance_node_id, &[CADNodeType::ToleranceNode])
                            .map(|_| ())
                            .and_then(|_| {
                                if *upper < *lower {
                                    Err(format!("the upper deviation {upper} is below the lower deviation {lower}"))
                                } else {
                                    Ok(())
                                }
                            })
                    }
                    CADUpdate::UpdateDimension { dimension_id, .. } => {
                        node_of_type(&stored.nodes, *dimension_id, &[CADNodeType::DimensionNode]).map(|_| ())
                    }
                    CADUpdate::RemoveConstraint { constraint_id } => constraint_node(&stored.nodes, *constraint_id)
                        .map(|_| ())
                        .ok_or_else(|| format!("no assembly constraint {constraint_id} in the graph (looked up by node id, by the constraint's own id, and by the id in its path)")),
                    CADUpdate::AddConstraint { constraint } => {
                        for which in [constraint.component_a_id, constraint.component_b_id] {
                            if component_node(&stored.nodes, which).is_none() {
                                return Err(format!(
                                    "the constraint names component {which}, which is not in the graph (a part, an assembly or an instance, by node id or by the id in its path)"
                                ));
                            }
                        }
                        if constraint_node(&stored.nodes, constraint.constraint_id).is_some() {
                            return Err(format!("the graph already holds a constraint {}", constraint.constraint_id));
                        }
                        Ok(())
                    }
                })();
                if let Err(reason) = checked {
                    errors.push(serde_json::json!({ "index": i, "update": kind(update), "reason": reason }));
                }
            }
            if !errors.is_empty() {
                return Ok(CADModalityOutput {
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
            let mut applied: Vec<serde_json::Value> = Vec::new();

            for (i, update) in updates.iter().enumerate() {
                match update {
                    CADUpdate::ModifyFeatureParameter { feature_node_id, parameter, new_value } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *feature_node_id) {
                            let from_text = n.parameters.is_empty();
                            let mut params = feature_parameters(n);
                            let old = params.get(parameter.as_str()).copied();
                            params.insert(parameter.clone(), *new_value);
                            n.parameters = params;
                            // the parameter list in the node's text is rewritten to agree
                            let mut text = "its text has no parameter list to rewrite".to_string();
                            if let Some(open) = n.content.find('[') {
                                if let Some(len) = n.content[open + 1..].find(']') {
                                    let rewritten: Vec<String> = n.content[open + 1..open + 1 + len]
                                        .split(',')
                                        .map(|pair| match pair.split_once('=') {
                                            Some((k, _)) if k.trim() == parameter.as_str() => format!("{k}={new_value}"),
                                            _ => pair.to_string(),
                                        })
                                        .collect();
                                    let head = n.content[..open + 1].to_string();
                                    let tail = n.content[open + 1 + len..].to_string();
                                    n.content = format!("{head}{}{tail}", rewritten.join(","));
                                    text = "the parameter list in its text was rewritten".to_string();
                                }
                            }
                            bumped(n, format!("Parameter {} → {}", parameter, new_value), &now);
                            let change = match old {
                                Some(old) => format!("parameter '{parameter}' {old:.4} → {new_value:.4}"),
                                None => format!("parameter '{parameter}' → {new_value:.4}"),
                            };
                            let read = if from_text {
                                "; its parameters were only in its text until now (read at the two decimals the text kept)"
                            } else {
                                ""
                            };
                            record(&mut applied, i, kind(update), *feature_node_id, format!("{change}; {text}{read}"));
                        }
                    }
                    CADUpdate::SuppressFeature { feature_node_id } | CADUpdate::UnsuppressFeature { feature_node_id } => {
                        let to = matches!(update, CADUpdate::UnsuppressFeature { .. });
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *feature_node_id) {
                            // `suppressed=` in the node's text follows the data when the text carries it
                            let follows = if to { n.content.contains("suppressed=true") } else { n.content.contains("suppressed=false") };
                            n.is_suppressed = Some(to);
                            if follows {
                                n.content = if to {
                                    n.content.replace("suppressed=true", "suppressed=false")
                                } else {
                                    n.content.replace("suppressed=false", "suppressed=true")
                                };
                            }
                            bumped(n, if to { "Feature unsuppressed".to_string() } else { "Feature suppressed".to_string() }, &now);
                            record(&mut applied, i, kind(update), *feature_node_id, if follows {
                                format!("is_suppressed = {to}; the `suppressed=` in its text follows")
                            } else {
                                format!("is_suppressed = {to}; its text states none")
                            });
                        }
                    }
                    CADUpdate::UpdateMaterial { part_node_id, material_name } => {
                        let mut text = String::new();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *part_node_id) {
                            n.material_name = Some(material_name.clone());
                            text = "its text states no material".to_string();
                            if let Some(at) = n.content.find(" mat=") {
                                n.content = format!("{} mat={material_name}", &n.content[..at]);
                                text = "the `mat=` in its text was rewritten".to_string();
                            }
                            bumped(n, format!("Material → {material_name}"), &now);
                        }
                        // the material node of that name, when the graph holds one: the part requires it
                        let material_node = graph.nodes.iter()
                            .find(|m| matches!(m.node_type, CADNodeType::MaterialNode) && m.material_name.as_deref() == Some(material_name.as_str()))
                            .map(|m| m.node_id);
                        let link = match material_node {
                            Some(mid) => {
                                if graph.edges.iter().any(|e| e.from_node == *part_node_id && e.to_node == mid && matches!(e.edge_type, CADEdgeType::RequiresMaterial)) {
                                    format!("already linked to the material node {mid} of that name")
                                } else {
                                    graph.edges.push(CADGraphEdge { edge_id: next_eid, from_node: *part_node_id, to_node: mid, edge_type: CADEdgeType::RequiresMaterial, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                                    next_eid += 1;
                                    format!("linked to the material node {mid} of that name")
                                }
                            }
                            None => "no material node of that name is in the graph: the name is stored and nothing is linked".to_string(),
                        };
                        record(&mut applied, i, kind(update), *part_node_id, format!("material_name = '{material_name}'; {text}; {link}"));
                    }
                    CADUpdate::UpdateTolerance { tolerance_node_id, upper, lower } => {
                        let mut text = String::new();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *tolerance_node_id) {
                            n.upper_deviation = Some(*upper);
                            n.lower_deviation = Some(*lower);
                            text = "its text was not rewritten (not the shape this pipeline writes)".to_string();
                            if let Some(at) = n.content.find(": ") {
                                if let Some(step) = replace_number_at(&n.content, at + 2, *upper) {
                                    n.content = step;
                                    if let Some(slash) = n.content[at + 2..].find('/') {
                                        if let Some(step) = replace_number_at(&n.content, at + 2 + slash + 1, *lower) {
                                            n.content = step;
                                            text = "the deviations in its text were rewritten".to_string();
                                        }
                                    }
                                }
                            }
                            bumped(n, format!("Tolerance updated: +{:.4}/{:.4}", upper, lower), &now);
                        }
                        record(&mut applied, i, kind(update), *tolerance_node_id, format!("upper_deviation = {upper:.4}, lower_deviation = {lower:.4}; {text}"));
                    }
                    CADUpdate::UpdateDimension { dimension_id, new_value } => {
                        let mut text = String::new();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *dimension_id) {
                            n.nominal_value = Some(*new_value);
                            text = "its text was not rewritten (not the shape this pipeline writes)".to_string();
                            if let Some(eq) = n.content.find('=') {
                                if let Some(step) = replace_number_at(&n.content, eq + 1, *new_value) {
                                    n.content = step;
                                    text = "the value in its text was rewritten".to_string();
                                }
                            }
                            bumped(n, format!("Dimension → {new_value:.4}"), &now);
                        }
                        record(&mut applied, i, kind(update), *dimension_id, format!("nominal_value = {new_value:.4}; {text}"));
                    }
                    CADUpdate::AddConstraint { constraint } => {
                        let cid = next_node;
                        next_node += 1;
                        let a = component_node(&graph.nodes, constraint.component_a_id).map(|n| n.node_id);
                        let b = component_node(&graph.nodes, constraint.component_b_id).map(|n| n.node_id);
                        // the path a built graph gives a constraint: the root's path, then `/Constraint/{id}`
                        let prefix = graph.nodes.iter().find(|n| n.node_id == graph.root_node_id).and_then(|n| n.materialized_path.clone()).unwrap_or_default();
                        graph.nodes.push(CADGraphNode {
                            node_id: cid, node_type: CADNodeType::AssemblyConstraintNode,
                            content: format!("Constraint {:?}: offset={:?}mm angle={:?}° dof_removed={}",
                                constraint.constraint_type, constraint.offset_mm, constraint.angle_deg, constraint.dof_removed),
                            dof: Some(constraint.dof_removed),
                            is_suppressed: Some(constraint.is_suppressed),
                            materialized_path: Some(format!("{prefix}/Constraint/{}", constraint.constraint_id)),
                            constraint: Some(constraint.clone()),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["constraint".into(), format!("{:?}", constraint.constraint_type).to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        // wired as a built graph wires it: under the root, each component is constrained by it and it constrains each
                        let mut wired = 0usize;
                        let mut wire = |from_node: u64, to_node: u64, edge_type: CADEdgeType| {
                            graph.edges.push(CADGraphEdge { edge_id: next_eid, from_node, to_node, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                            next_eid += 1;
                            wired += 1;
                        };
                        wire(graph.root_node_id, cid, CADEdgeType::Contains);
                        for component in [a, b].into_iter().flatten() {
                            wire(component, cid, CADEdgeType::ConstrainedBy);
                            wire(cid, component, CADEdgeType::ConstrainsComponent);
                        }
                        // a stated WIDTH mate joins its two components (as a built graph wires it)
                        if let (AssemblyConstraintType::Width { width_mm }, Some(a), Some(b)) = (&constraint.constraint_type, a, b) {
                            let mut properties = HashMap::new();
                            properties.insert("width_mm".to_string(), serde_json::json!(width_mm));
                            graph.edges.push(CADGraphEdge { edge_id: next_eid, from_node: a, to_node: b, edge_type: CADEdgeType::MatesWidth, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                            next_eid += 1;
                            wired += 1;
                        }
                        record(&mut applied, i, kind(update), cid, format!(
                            "assembly constraint {} added as node {cid} ({:?}); components {:?} and {:?}; {wired} edge(s) written",
                            constraint.constraint_id, constraint.constraint_type, a, b
                        ));
                    }
                    CADUpdate::RemoveConstraint { constraint_id } => {
                        let nid = constraint_node(&graph.nodes, *constraint_id).map(|n| n.node_id);
                        if let Some(nid) = nid {
                            graph.nodes.retain(|n| n.node_id != nid);
                            let edges_before = graph.edges.len();
                            graph.edges.retain(|e| e.from_node != nid && e.to_node != nid);
                            record(&mut applied, i, kind(update), nid, format!(
                                "constraint node {nid} (constraint {constraint_id}) removed with {} edge(s)",
                                edges_before - graph.edges.len()
                            ));
                        }
                    }
                }
            }

            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("{} CAD updates applied", updates.len()),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(CADModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({
                    "updates": updates.len(), "applied": updates.len(), "not_applied": 0, "saved": true, "each": applied,
                })),
                ..Default::default()
            })
        }

        CADModalityAction::EvaluateFeature { graph_id, feature_node_id } => {
            // 2026-12-06 (register: an echo). This returned the feature node with the word "evaluated" and evaluated nothing. The
            // evaluation is what the stored graph can decide about a feature: its state (suppressed or not), its parameters (every
            // value a finite number; sizes above zero, angles in (0, 360], counts whole and at least one; and the kind of parameter
            // its type calls for), its dependencies (every parent feature and driving sketch present and not suppressed), its
            // material (the one it requires against the one its part states), and its dimensions and tolerances. Each check is
            // reported with its outcome and its reason; a check with nothing to look at says so. No geometry is rebuilt.
            fn add(checks: &mut Vec<serde_json::Value>, name: &str, outcome: &str, detail: String) {
                checks.push(serde_json::json!({ "check": name, "outcome": outcome, "detail": detail }));
            }
            // the words of a parameter's name: split at every character that is not a letter or a digit, and at every step from a
            // lower-case letter or a digit to an upper-case one (`filletRadius` is two words)
            fn words(name: &str) -> Vec<String> {
                let mut out: Vec<String> = Vec::new();
                let mut cur = String::new();
                for (i, c) in name.char_indices() {
                    let starts_word = i > 0 && c.is_uppercase() && name[..i].chars().last().map(|p| p.is_lowercase() || p.is_numeric()).unwrap_or(false);
                    if starts_word && !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    if c.is_alphanumeric() {
                        cur.extend(c.to_lowercase());
                    } else if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                if !cur.is_empty() {
                    out.push(cur);
                }
                out
            }
            // what a parameter's name says it is, judged by its whole words: `countersink_diameter` is a size, not a count
            fn kind_of(name: &str) -> Option<&'static str> {
                let words = words(name);
                let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
                if has(&["angle", "angles", "deg", "degrees", "tilt", "taper", "draft", "cone", "rotation", "azimuth", "elevation", "yaw", "roll"]) {
                    Some("angle")
                } else if has(&["count", "counts", "number", "numbers", "num", "instances", "copies", "occurrences", "repetitions", "qty", "quantity", "n"]) {
                    Some("count")
                } else if has(&[
                    "depth", "length", "width", "height", "radius", "diameter", "thickness", "distance", "spacing", "size",
                    "offset", "pitch",
                ]) {
                    Some("size")
                } else {
                    None
                }
            }
            // the kind of parameter a feature type is built on (the node keeps the type as its own text, so a `Hole { .. }` starts with "Hole")
            fn expects(feature_type: &str) -> Option<&'static str> {
                if ["Extrude", "Sweep", "Loft", "Fillet", "Chamfer", "Shell", "Hole"].iter().any(|t| feature_type.starts_with(*t)) {
                    Some("size")
                } else if feature_type.starts_with("Revolve") || feature_type.starts_with("Draft") {
                    Some("angle")
                } else if ["LinearPattern", "CircularPattern", "CurvePattern"].iter().any(|t| feature_type.starts_with(*t)) {
                    Some("count")
                } else {
                    None
                }
            }

            let graph = executor.load_graph(graph_id)?;
            let node = graph.nodes.iter().find(|n| n.node_id == feature_node_id)
                .ok_or_else(|| format!("EvaluateFeature (graph {graph_id}): feature node {feature_node_id} is not in the graph"))?;
            if !matches!(node.node_type, CADNodeType::FeatureNode) {
                return Ok(CADModalityOutput {
                    success: false,
                    error: Some(format!("EvaluateFeature (graph {graph_id}): node {feature_node_id} is {:?}, not a feature", node.node_type)),
                    graph_id: Some(graph_id),
                    ..Default::default()
                });
            }

            let mut checks: Vec<serde_json::Value> = Vec::new();

            // the type the node states
            let feature_type = node.feature_type.clone().unwrap_or_default();
            let untyped = feature_type.is_empty() || feature_type == "Unknown";
            add(&mut checks, "type", if untyped { "warn" } else { "pass" },
                if untyped { "the feature states no type".to_string() } else { format!("a {feature_type} feature") });

            // the state
            let suppressed = node.is_suppressed == Some(true);
            add(&mut checks, "state", if suppressed { "fail" } else { "pass" },
                if suppressed { "the feature is suppressed: it is not built".to_string() } else { "not suppressed".to_string() });

            // the parameters
            let params = feature_parameters(node);
            let mut names: Vec<&String> = params.keys().collect();
            names.sort();
            let mut not_numbers: Vec<String> = Vec::new();
            for (k, v) in &params {
                if !v.is_finite() {
                    not_numbers.push(k.clone());
                }
            }
            not_numbers.sort();
            add(&mut checks, "parameters are numbers", if not_numbers.is_empty() { "pass" } else { "fail" },
                if not_numbers.is_empty() {
                    if params.is_empty() { "the feature states no parameter".to_string() } else { format!("{} parameter(s), every one a finite number", params.len()) }
                } else {
                    format!("not a finite number: {}", not_numbers.join(", "))
                });
            let mut out_of_range: Vec<String> = Vec::new();
            for (k, v) in &params {
                match kind_of(k) {
                    Some("size") if *v <= 0.0 => out_of_range.push(format!("{k} = {v} (a size is above zero)")),
                    Some("angle") if *v <= 0.0 || *v > 360.0 => out_of_range.push(format!("{k} = {v}° (an angle lies in (0, 360])")),
                    Some("count") if *v < 1.0 || v.fract() != 0.0 => out_of_range.push(format!("{k} = {v} (a count is a whole number of at least one)")),
                    _ => {}
                }
            }
            out_of_range.sort();
            let judged = params.keys().filter(|k| kind_of(k).is_some()).count();
            add(&mut checks, "parameters in range",
                if !out_of_range.is_empty() { "fail" } else if judged == 0 { "not applicable" } else { "pass" },
                if !out_of_range.is_empty() {
                    out_of_range.join("; ")
                } else if judged == 0 {
                    "no parameter is named as a size, an angle or a count, so none was judged".to_string()
                } else {
                    format!("{judged} of {} parameter(s) judged by their name: sizes above zero, angles in (0, 360], counts whole and at least one", params.len())
                });
            match expects(&feature_type) {
                None => add(&mut checks, "the parameter its type calls for", "not applicable",
                    "this feature type has no parameter kind recorded for it here".to_string()),
                Some(kind) => {
                    let found = params.keys().any(|k| kind_of(k) == Some(kind));
                    add(&mut checks, "the parameter its type calls for", if found { "pass" } else { "warn" },
                        if found {
                            format!("a {feature_type} feature has a {kind} parameter")
                        } else {
                            let listed: Vec<&str> = names.iter().map(|k| k.as_str()).collect();
                            format!("a {feature_type} feature and no {kind} parameter among: {}", if listed.is_empty() { "none".to_string() } else { listed.join(", ") })
                        });
                }
            }

            // the dependencies: parent features point at it, it points at its driving sketch
            let mut dependencies: Vec<(u64, &'static str)> = Vec::new();
            dependencies.extend(graph.edges.iter()
                .filter(|e| e.to_node == feature_node_id && matches!(e.edge_type, CADEdgeType::ParentFeature))
                .map(|e| (e.from_node, "parent feature")));
            dependencies.extend(graph.edges.iter()
                .filter(|e| e.from_node == feature_node_id && matches!(e.edge_type, CADEdgeType::DrivenBySketch))
                .map(|e| (e.to_node, "driving sketch")));
            let mut broken: Vec<String> = Vec::new();
            for (id, what) in &dependencies {
                match graph.nodes.iter().find(|n| n.node_id == *id) {
                    None => broken.push(format!("{what} {id} is not in the graph")),
                    Some(n) if n.is_suppressed == Some(true) => broken.push(format!("{what} {id} is suppressed, so the feature cannot build")),
                    Some(_) => {}
                }
            }
            broken.sort();
            add(&mut checks, "dependencies",
                if !broken.is_empty() { "fail" } else if dependencies.is_empty() { "not applicable" } else { "pass" },
                if !broken.is_empty() {
                    broken.join("; ")
                } else if dependencies.is_empty() {
                    "the feature depends on no parent feature and on no sketch in the graph".to_string()
                } else {
                    format!("{} dependenc{} in the graph, every one present and not suppressed", dependencies.len(), if dependencies.len() == 1 { "y" } else { "ies" })
                });

            // the material: the one the feature requires against the one the part holding it states
            let required: Vec<String> = graph.edges.iter()
                .filter(|e| e.from_node == feature_node_id && matches!(e.edge_type, CADEdgeType::RequiresMaterial))
                .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.to_node && matches!(n.node_type, CADNodeType::MaterialNode)))
                .filter_map(|m| m.material_name.clone())
                .collect();
            let parts: Vec<&CADGraphNode> = graph.edges.iter()
                .filter(|e| e.to_node == feature_node_id && matches!(e.edge_type, CADEdgeType::Contains))
                .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.from_node && matches!(n.node_type, CADNodeType::PartNode | CADNodeType::AssemblyNode)))
                .collect();
            let required_list = required.join(", ");
            let material_check: (&str, String) = if required.is_empty() {
                ("not applicable", "no material requirement of the feature is in the graph".to_string())
            } else if parts.is_empty() {
                ("warn", format!("the feature requires {required_list} and no part holding it is in the graph"))
            } else {
                // every part holding the feature is judged; a failure anywhere fails, a part stating no material warns
                let mut judgements: Vec<String> = Vec::new();
                let mut any_fail = false;
                let mut any_warn = false;
                for p in &parts {
                    match p.material_name.as_deref() {
                        None => {
                            any_warn = true;
                            judgements.push(format!("part {} states no material", p.node_id));
                        }
                        Some(stated) if required.iter().any(|r| r.eq_ignore_ascii_case(stated)) => {
                            judgements.push(format!("part {} states {stated}", p.node_id));
                        }
                        Some(stated) => {
                            any_fail = true;
                            judgements.push(format!("part {} states {stated}, which is not among those required", p.node_id));
                        }
                    }
                }
                let outcome = if any_fail { "fail" } else if any_warn { "warn" } else { "pass" };
                (outcome, format!("the feature requires {required_list}; {}", judgements.join("; ")))
            };
            add(&mut checks, "material", material_check.0, material_check.1);

            // the dimensions on it: the nodes at the source of a `DimensionsFeature` edge; one that is not a dimension is named
            let mut not_dimensions: Vec<String> = Vec::new();
            let dimensions: Vec<&CADGraphNode> = graph.edges.iter()
                .filter(|e| e.to_node == feature_node_id && matches!(e.edge_type, CADEdgeType::DimensionsFeature))
                .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.from_node))
                .filter(|d| {
                    let is = matches!(d.node_type, CADNodeType::DimensionNode);
                    if !is {
                        not_dimensions.push(format!("node {} dimensions the feature and is {:?}, not a dimension", d.node_id, d.node_type));
                    }
                    is
                })
                .collect();
            let mut dimension_bad: Vec<String> = not_dimensions;
            for d in &dimensions {
                match d.nominal_value {
                    None => dimension_bad.push(format!("dimension {} states no value", d.node_id)),
                    Some(v) if !v.is_finite() => dimension_bad.push(format!("dimension {} is not a finite number", d.node_id)),
                    Some(_) => {}
                }
            }
            dimension_bad.sort();
            add(&mut checks, "dimensions",
                if !dimension_bad.is_empty() { "fail" } else if dimensions.is_empty() { "not applicable" } else { "pass" },
                if !dimension_bad.is_empty() {
                    dimension_bad.join("; ")
                } else if dimensions.is_empty() {
                    "no dimension in the graph applies to the feature".to_string()
                } else {
                    format!("{} dimension(s) apply to it, every one a finite number", dimensions.len())
                });

            // the tolerances: on its dimensions, and on the feature itself
            let mut tolerances: Vec<&CADGraphNode> = Vec::new();
            // a tolerance is taken once
            fn take<'a>(c: &'a CADGraphNode, tolerances: &mut Vec<&'a CADGraphNode>) {
                if matches!(c.node_type, CADNodeType::ToleranceNode) && !tolerances.iter().any(|t| t.node_id == c.node_id) {
                    tolerances.push(c);
                }
            }
            for d in &dimensions {
                for e in graph.edges.iter().filter(|e| e.to_node == d.node_id && matches!(e.edge_type, CADEdgeType::ToleratesFeature)) {
                    if let Some(c) = graph.nodes.iter().find(|n| n.node_id == e.from_node) {
                        take(c, &mut tolerances);
                    }
                }
            }
            for e in graph.edges.iter().filter(|e| e.to_node == feature_node_id && matches!(e.edge_type, CADEdgeType::ToleratesFeature)) {
                if let Some(c) = graph.nodes.iter().find(|n| n.node_id == e.from_node) {
                    take(c, &mut tolerances);
                }
            }
            let mut tolerance_bad: Vec<String> = Vec::new();
            for t in &tolerances {
                match (t.upper_deviation, t.lower_deviation) {
                    (Some(u), Some(l)) if u < l => tolerance_bad.push(format!("tolerance {} has an upper deviation below its lower", t.node_id)),
                    (Some(_), None) | (None, Some(_)) => tolerance_bad.push(format!("tolerance {} states one deviation only", t.node_id)),
                    (None, None) => tolerance_bad.push(format!("tolerance {} states no deviation", t.node_id)),
                    _ => {}
                }
            }
            tolerance_bad.sort();
            add(&mut checks, "tolerances",
                if !tolerance_bad.is_empty() { "fail" } else if tolerances.is_empty() { "not applicable" } else { "pass" },
                if !tolerance_bad.is_empty() {
                    tolerance_bad.join("; ")
                } else if tolerances.is_empty() {
                    "no tolerance in the graph applies to the feature or to its dimensions".to_string()
                } else {
                    format!("{} tolerance(s) apply, every one stating both deviations with the upper at or above the lower", tolerances.len())
                });

            let failed = checks.iter().filter(|c| c["outcome"] == "fail").count();
            let warnings = checks.iter().filter(|c| c["outcome"] == "warn").count();
            let evaluation = if failed > 0 { "does not build" } else if warnings > 0 { "builds, with warnings" } else { "builds" };
            Ok(CADModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                query_result: Some(serde_json::json!({
                    "feature": node,
                    "status": "evaluated",
                    "evaluation": evaluation,
                    "checks": checks,
                    "failed": failed,
                    "warnings": warnings,
                    "basis": "decided from the stored graph — the node's own data and its edges; no geometry was rebuilt",
                })),
                ..Default::default()
            })
        }

        CADModalityAction::SolveConstraints { graph_id, assembly_node_id } => {
            // 2026-12-06 (register: an echo). This counted the graph's `ConstrainedBy` edges — every one, in any assembly — and
            // returned the count as "constraints solved". No position is solved here: the graph holds constraints, not geometry.
            // What it does decide is the constraint state of the assembly's components. Each instance starts with six degrees of
            // freedom and each of its live constraints removes the number it states: a component left with none is fully
            // constrained, one left with some is under-constrained, and one taken below none is over-constrained (the constraints
            // beyond six are named). A suppressed constraint removes nothing; a constraint that states no number is counted as
            // unknown, never as zero. Constraints are scoped to the assembly named.
            // 2026-12-11 (static review): the first version joined constraints to instance nodes only, and the graph builder joins
            // them to the part or sub-assembly a constraint names — so on every graph the builder makes it found none and called
            // every component under-constrained. An instance now reaches its constraints through the component it instantiates
            // (`InstanceOf` / `ChildOf`), with a constraint joined to the instance node itself preferred; where the component is
            // instantiated more than once the constraints name the component and cannot be assigned to one instance, which is
            // said. What the assembly node states of its own degrees of freedom is set beside what the constraints account for;
            // the two are not reconciled here.
            let graph = executor.load_graph(graph_id)?;
            let assembly = graph.nodes.iter().find(|n| n.node_id == assembly_node_id)
                .ok_or_else(|| format!("SolveConstraints (graph {graph_id}): assembly node {assembly_node_id} is not in the graph"))?;
            if !matches!(assembly.node_type, CADNodeType::AssemblyNode | CADNodeType::CADDocument) {
                return Ok(CADModalityOutput {
                    success: false,
                    error: Some(format!("SolveConstraints (graph {graph_id}): node {assembly_node_id} is {:?}, not an assembly", assembly.node_type)),
                    graph_id: Some(graph_id),
                    ..Default::default()
                });
            }
            // the assembly's components: the instances it contains
            let members: Vec<&CADGraphNode> = graph.nodes.iter()
                .filter(|n| matches!(n.node_type, CADNodeType::ComponentInstanceNode)
                    && graph.edges.iter().any(|e| e.from_node == assembly_node_id && e.to_node == n.node_id && matches!(e.edge_type, CADEdgeType::Contains)))
                .collect();
            // How the builder joins a constraint: the constraint node is joined, by `ConstrainedBy` and `ConstrainsComponent`, to
            // the part or sub-assembly its two components name, and an instance reaches that component through `InstanceOf` or
            // `ChildOf`. A constraint added later may be joined to the instance node itself: that is the more exact record.
            let node_of = |id: u64| graph.nodes.iter().find(|n| n.node_id == id);
            let component_of = |instance: u64| {
                graph.edges.iter()
                    .filter(|e| e.from_node == instance && matches!(e.edge_type, CADEdgeType::InstanceOf | CADEdgeType::ChildOf))
                    .filter_map(|e| node_of(e.to_node))
                    .next()
            };
            let constraints_of = |id: u64| {
                let mut found: Vec<&CADGraphNode> = Vec::new();
                for e in &graph.edges {
                    let other = if e.from_node == id && matches!(e.edge_type, CADEdgeType::ConstrainedBy) {
                        e.to_node
                    } else if e.to_node == id && matches!(e.edge_type, CADEdgeType::ConstrainsComponent) {
                        e.from_node
                    } else {
                        continue;
                    };
                    if let Some(c) = node_of(other).filter(|n| matches!(n.node_type, CADNodeType::AssemblyConstraintNode)) {
                        if !found.iter().any(|f| f.node_id == c.node_id) {
                            found.push(c);
                        }
                    }
                }
                found
            };
            // a constraint's live state and the degrees it removes (None when it states no number)
            let live = |c: &CADGraphNode| c.is_suppressed != Some(true) && c.constraint.as_ref().map_or(true, |k| !k.is_suppressed);
            let removes = |c: &CADGraphNode| c.constraint.as_ref().map(|k| k.dof_removed).or(c.dof);

            let mut components: Vec<serde_json::Value> = Vec::new();
            let mut over_constrained = 0usize;
            let mut under_constrained = 0usize;
            let mut fully_constrained = 0usize;
            // how many instances of this assembly instantiate each component
            let instances_of = |component: u64| members.iter().filter(|m| component_of(m.node_id).map(|k| k.node_id) == Some(component)).count();
            for m in &members {
                // the constraints that hold this instance: those joined to the instance node itself, else those joined to the
                // component it instantiates
                let own = constraints_of(m.node_id);
                let component = component_of(m.node_id);
                let (used, scope) = if own.is_empty() {
                    match component {
                        Some(k) => (constraints_of(k.node_id), "component"),
                        None => (Vec::new(), "none"),
                    }
                } else {
                    (own, "instance")
                };
                let mut seen: Vec<u64> = Vec::new();
                let mut removed: i64 = 0;
                let mut suppressed = 0usize;
                let mut unknown = 0usize;
                let mut mine_ids: Vec<u64> = Vec::new();
                for c in used {
                    if seen.contains(&c.node_id) {
                        continue;
                    }
                    seen.push(c.node_id);
                    if !live(c) {
                        suppressed += 1;
                        continue;
                    }
                    mine_ids.push(c.node_id);
                    match removes(c) {
                        Some(d) => removed += d as i64,
                        None => unknown += 1,
                    }
                }
                // six degrees of freedom less what the live constraints remove; a constraint with an unknown count leaves the rest
                // unknown; an instance whose component is not in the graph cannot be followed to its constraints at all
                let known = unknown == 0;
                let remaining = 6 - removed;
                let state = if scope == "none" {
                    "not decidable"
                } else if removed > 6 {
                    "over-constrained"
                } else if !known {
                    "not decidable"
                } else if remaining == 0 {
                    "fully constrained"
                } else {
                    "under-constrained"
                };
                match state {
                    "over-constrained" => over_constrained += 1,
                    "under-constrained" => under_constrained += 1,
                    "fully constrained" => fully_constrained += 1,
                    _ => {}
                }
                let siblings = component.map(|k| instances_of(k.node_id)).unwrap_or(0);
                let split = if scope == "component" && siblings > 1 {
                    Some(format!(
                        "the constraints name the component, which this assembly instantiates {siblings} times: which instance each holds is not stated, so these are the component's figures and not this instance's alone"
                    ))
                } else {
                    None
                };
                components.push(serde_json::json!({
                    "component": m.node_id,
                    "component_name": m.content,
                    "instantiates": component.map(|k| k.node_id),
                    "constraint_scope": scope,
                    "instances_of_the_component": siblings,
                    "instance_split": split,
                    "constraints": mine_ids,
                    "suppressed_constraints": suppressed,
                    "constraints_without_a_count": unknown,
                    "degrees_removed": removed,
                    "degrees_remaining": if known && scope != "none" { serde_json::json!(remaining.max(0)) } else { serde_json::Value::Null },
                    "degrees_beyond_six": if removed > 6 { serde_json::json!(removed - 6) } else { serde_json::Value::Null },
                    "state": state,
                }));
            }
            // each constraint once: the nodes it is joined to and how they are related to this assembly
            let mut joins: Vec<(u64, u64, &'static str)> = Vec::new();
            for m in &members {
                for c in constraints_of(m.node_id) {
                    joins.push((m.node_id, c.node_id, "the instance"));
                }
                if let Some(k) = component_of(m.node_id) {
                    for c in constraints_of(k.node_id) {
                        joins.push((k.node_id, c.node_id, "the component an instance instantiates"));
                    }
                }
            }
            for c in constraints_of(assembly_node_id) {
                joins.push((assembly_node_id, c.node_id, "the assembly"));
            }
            let mut constraint_rows: Vec<serde_json::Value> = Vec::new();
            let mut listed: Vec<u64> = Vec::new();
            for (_, cid, _) in &joins {
                if listed.contains(cid) {
                    continue;
                }
                listed.push(*cid);
                let c = node_of(*cid);
                constraint_rows.push(serde_json::json!({
                    "constraint": cid,
                    "kind": c.and_then(|c| c.constraint.as_ref()).map(|k| format!("{:?}", k.constraint_type)),
                    "names_components": c.and_then(|c| c.constraint.as_ref()).map(|k| serde_json::json!([k.component_a_id, k.component_b_id])),
                    "joined_to": joins.iter().filter(|(_, k, _)| k == cid).map(|(j, _, how)| serde_json::json!({ "node": j, "as": how })).collect::<Vec<_>>(),
                    "live": c.map(|c| live(c)),
                    "degrees_removed": c.and_then(|c| removes(c)),
                }));
            }
            // what the constraints account for over the whole assembly, each live constraint once
            let mut accounted: i64 = 0;
            let mut uncounted = 0usize;
            for id in &listed {
                if let Some(c) = node_of(*id) {
                    if live(c) {
                        match removes(c) {
                            Some(d) => accounted += d as i64,
                            None => uncounted += 1,
                        }
                    }
                }
            }
            // what the assembly node states of itself: its degree of freedom on the node, and `fully=` in its text
            let stated_dof = assembly.dof;
            let stated_fully = assembly.content.find("fully=")
                .and_then(|at| assembly.content[at + 7..].split(|c: char| c == ' ' || c == ';').next())
                .map(|t| t == "true");
            let live_count = listed.iter().filter(|id| node_of(**id).map(|c| live(c)).unwrap_or(false)).count();
            let uncounted_note = if uncounted > 0 { format!(", and {uncounted} state(s) no number") } else { String::new() };
            let agreement = match stated_dof {
                None => "the assembly node states no degree of freedom of its own".to_string(),
                Some(d) if listed.is_empty() => format!(
                    "the assembly node states dof={d} (fully={stated_fully:?}) and no constraint in the graph touches this assembly: the stated figure is the node's own, and nothing here accounts for it"
                ),
                Some(d) => format!(
                    "the assembly node states dof={d} (fully={stated_fully:?}); the graph's constraints account for {accounted} degree-removal(s) over {live_count} live constraint(s){uncounted_note}. The two are stated side by side and not reconciled: no position was solved to confirm either"
                ),
            };
            let status = if members.is_empty() {
                "no components"
            } else if listed.is_empty() {
                "no constraint in the graph touches this assembly"
            } else if over_constrained > 0 {
                "over-constrained"
            } else if under_constrained > 0 {
                "under-constrained"
            } else if fully_constrained == members.len() {
                "fully constrained"
            } else {
                "not decidable"
            };
            Ok(CADModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                query_result: Some(serde_json::json!({
                    "assembly": assembly_node_id,
                    "status": status,
                    "components": members.len(),
                    "fully_constrained": fully_constrained,
                    "under_constrained": under_constrained,
                    "over_constrained": over_constrained,
                    "constraints": constraint_rows.len(),
                    "constraints_checked": listed.len(),
                    "assembly_states": { "degrees_of_freedom": stated_dof, "fully_constrained": stated_fully },
                    "constraints_account_for_degrees": if uncounted > 0 { serde_json::Value::Null } else { serde_json::json!(accounted) },
                    "constraints_without_a_count": uncounted,
                    "statement_against_constraints": agreement,
                    "each_component": components,
                    "each_constraint": constraint_rows,
                    "basis": "decided from the stored graph: each instance has six degrees of freedom, each live constraint removes the number it states; a constraint is reached through the component the instance instantiates unless it is joined to the instance itself; no position was solved (the graph holds constraints, not geometry)",
                })),
                ..Default::default()
            })
        }

        CADModalityAction::ComputeMassProps { graph_id, part_node_id, material_density_kg_m3 } => {
            let graph = executor.load_graph(graph_id)?;
            let Some(node) = graph.nodes.iter().find(|n| n.node_id == part_node_id) else {
                return Ok(CADModalityOutput { success: false, error: Some(format!("part node {part_node_id} not found")), ..Default::default() });
            };
            let bbox = node.bounding_box.as_ref().map(|bb| bb.size_mm[0] * bb.size_mm[1] * bb.size_mm[2]);
            let volume = node.mass_kg.filter(|_| material_density_kg_m3 > 0.0).map(|m| m / material_density_kg_m3 * 1e9);
            Ok(CADModalityOutput {
                success: true,
                mass_properties: Some(MassPropertiesResult { part_node_id, mass_kg: node.mass_kg, volume_mm3: volume, bounding_box_volume_mm3: bbox, surface_area_mm2: None, cog_mm: None }),
                ..Default::default()
            })
        }

        CADModalityAction::CheckInterference { graph_id, part_ids } => {
            let graph = executor.load_graph(graph_id)?;
            // 2026-11-26 (audit): HONEST LABELS + a corrected clearance. This is an axis-aligned BOUNDING-BOX test only (no exact B-rep
            // intersection is run): `interfering_pairs` = pairs whose boxes OVERLAP, i.e. interference CANDIDATES. `clearance_pairs` = the
            // Euclidean distance between the two boxes, sqrt(sum of squared per-axis gaps), a LOWER BOUND on the true part-to-part clearance.
            // (It was the minimum per-axis gap, which is 0 whenever the boxes overlap on any one axis: a wrong number.) Parts without a
            // bounding box are listed, not silently skipped.
            let part_nodes: Vec<&CADGraphNode> = graph.nodes.iter()
                .filter(|n| part_ids.contains(&n.node_id) || part_ids.is_empty())
                .filter(|n| matches!(n.node_type, CADNodeType::PartNode))
                .collect();
            let mut interfering: Vec<(u64, u64)> = Vec::new();
            let mut clearance: Vec<(u64, u64, f64)> = Vec::new();
            for i in 0..part_nodes.len() {
                for j in (i+1)..part_nodes.len() {
                    if let (Some(bb_a), Some(bb_b)) = (&part_nodes[i].bounding_box, &part_nodes[j].bounding_box) {
                        let overlap = (0..3).all(|k| bb_a.min_mm[k] <= bb_b.max_mm[k] && bb_a.max_mm[k] >= bb_b.min_mm[k]);
                        if overlap {
                            interfering.push((part_nodes[i].node_id, part_nodes[j].node_id));
                        } else {
                            let min_clearance = (0..3).map(|k| {
                                let g = (bb_a.min_mm[k] - bb_b.max_mm[k]).max(bb_b.min_mm[k] - bb_a.max_mm[k]).max(0.0);
                                g * g
                            }).sum::<f64>().sqrt();
                            clearance.push((part_nodes[i].node_id, part_nodes[j].node_id, min_clearance));
                        }
                    }
                }
            }
            let no_bbox: Vec<u64> = part_nodes.iter().filter(|n| n.bounding_box.is_none()).map(|n| n.node_id).collect();
            Ok(CADModalityOutput { success: true, interference: Some(InterferenceResult { interfering_pairs: interfering, clearance_pairs: clearance }),
                query_result: Some(serde_json::json!({
                    "method": "axis-aligned bounding boxes only (no exact B-rep intersection)",
                    "interfering_pairs_mean": "bounding boxes overlap: interference CANDIDATES, not confirmed contact",
                    "clearance_pairs_mean": "Euclidean distance between the boxes (mm): a lower bound on the true clearance",
                    "parts_without_bounding_box": no_bbox,
                })), ..Default::default() })
        }

        CADModalityAction::AnalyzeToleranceChain { graph_id, dimension_ids } => {
            let graph = executor.load_graph(graph_id)?;
            // 2026-12-06 (register: a dropped input and an invented zero). `dimension_ids` was never read: every tolerance node of the graph
            // was summed, and a tolerance that states no deviation counted as 0. Now the chain is the tolerances linked to the NAMED
            // dimensions (a `ToleratesFeature` edge to a DimensionNode; an id is the node's id, or the dimension id in its path); a tolerance
            // without both deviations is left out and named; the sum is the pipeline's own `compute_tolerance_stack`, which existed for this
            // and was never called. With no dimension named, every tolerance of the graph is the chain, as before — and the result says so.
            fn dimension_node<'a>(graph: &'a CADGraph, id: u64) -> Option<&'a CADGraphNode> {
                graph.nodes.iter().find(|n| matches!(n.node_type, CADNodeType::DimensionNode)
                    && (n.node_id == id || n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Dim/{id}")))))
            }
            let mut chain_nodes: Vec<&CADGraphNode> = Vec::new();
            let mut ids_not_dimensions: Vec<u64> = Vec::new();
            for &id in &dimension_ids {
                match dimension_node(&graph, id) {
                    Some(n) => chain_nodes.push(n),
                    None => ids_not_dimensions.push(id),
                }
            }
            if chain_nodes.is_empty() && !dimension_ids.is_empty() {
                return Ok(CADModalityOutput {
                    success: false,
                    error: Some(format!("AnalyzeToleranceChain (graph {graph_id}): none of the {} named ids is a dimension of this graph", dimension_ids.len())),
                    ..Default::default()
                });
            }
            let whole_graph = dimension_ids.is_empty();
            let basis = if whole_graph { "no dimension named: every tolerance of the graph, in node order" } else { "the tolerances linked to the named dimensions" };
            let mut tols: Vec<&CADGraphNode> = Vec::new();
            let mut dimensions_without_tolerance: Vec<u64> = Vec::new();
            if whole_graph {
                tols = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::ToleranceNode)).collect();
            } else {
                for d in &chain_nodes {
                    let linked: Vec<&CADGraphNode> = graph.edges.iter()
                        .filter(|e| matches!(e.edge_type, CADEdgeType::ToleratesFeature) && (e.from_node == d.node_id || e.to_node == d.node_id))
                        .filter_map(|e| graph.nodes.iter().find(|n| matches!(n.node_type, CADNodeType::ToleranceNode) && n.node_id != d.node_id && (n.node_id == e.from_node || n.node_id == e.to_node)))
                        .collect();
                    if linked.is_empty() { dimensions_without_tolerance.push(d.node_id); }
                    for t in linked { if !tols.iter().any(|x| x.node_id == t.node_id) { tols.push(t); } }
                }
            }
            if tols.is_empty() {
                return Ok(CADModalityOutput {
                    success: false,
                    error: Some(format!("AnalyzeToleranceChain (graph {graph_id}): {basis}; no tolerance is there to sum")),
                    ..Default::default()
                });
            }
            // a tolerance must state both deviations to be summed; one that does not is left out and named
            let mut with_both: Vec<ToleranceInfo> = Vec::new();
            let mut tolerances_left_out: Vec<u64> = Vec::new();
            for t in &tols {
                match (t.upper_deviation, t.lower_deviation) {
                    (Some(u), Some(l)) => with_both.push(ToleranceInfo { tolerance_id: t.node_id, upper_deviation: u, lower_deviation: l, ..Default::default() }),
                    _ => tolerances_left_out.push(t.node_id),
                }
            }
            if with_both.is_empty() {
                return Ok(CADModalityOutput {
                    success: false,
                    error: Some(format!("AnalyzeToleranceChain (graph {graph_id}): {basis}; no tolerance of the chain states both deviations")),
                    ..Default::default()
                });
            }
            let refs: Vec<&ToleranceInfo> = with_both.iter().collect();
            let result = executor.compute_tolerance_stack(&refs);
            let (worst_case, rss) = (result.total_worst_case_mm, result.total_rss_mm);
            Ok(CADModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                tolerance_chain: Some(result),
                query_result: Some(serde_json::json!({
                    "basis": basis,
                    "dimensions": chain_nodes.iter().map(|d| d.node_id).collect::<Vec<_>>(),
                    "ids_not_dimensions": ids_not_dimensions,
                    "dimensions_without_tolerance": dimensions_without_tolerance,
                    "tolerances": with_both.iter().map(|t| t.tolerance_id).collect::<Vec<_>>(),
                    "tolerances_left_out": tolerances_left_out,
                    "left_out_reason": "the tolerance node states no upper or no lower deviation",
                    "total_worst_case_mm": worst_case,
                    "total_rss_mm": rss,
                })),
                ..Default::default()
            })
        }

        CADModalityAction::GenerateBOM { graph_id, include_sub_assemblies } => {
            let graph = executor.load_graph(graph_id)?;
            let _ = include_sub_assemblies; // BOM entry nodes carry no hierarchy
            Ok(CADModalityOutput { success: true, bom: Some(bom_from_entries(&graph.nodes)), ..Default::default() })
        }

        CADModalityAction::TessellateToMesh { graph_id, part_node_id, chord_tolerance_mm, angle_tolerance_deg } => {
            // 2026-11-27: this arm was a FABRICATED SUCCESS — face_count = 100 when the node had a bounding box else 50, vertex / triangle counts derived from
            // that, and a mesh_file_path (/tmp/cad_tess_<id>.obj) that was never written. General B-rep tessellation is C5b (not built), so nothing is produced.
            let _ = (graph_id, chord_tolerance_mm, angle_tolerance_deg);
            Ok(CADModalityOutput { success: false, error: Some(format!("TessellateToMesh (part {part_node_id}): general B-rep tessellation is not built yet (C5b) — no mesh was produced and no counts are reported")), ..Default::default() })
        }

        CADModalityAction::ExportForKinematics { graph_id, joint_ids } => {
            let graph = executor.load_graph(graph_id)?;
            let joint_data: Vec<serde_json::Value> = graph.edges.iter()
                .filter(|e| matches!(e.edge_type, CADEdgeType::ProvidesJointGeometry))   // 2026-11-26: every joint edge (the .take(50) cap removed)
                .filter(|e| joint_ids.is_empty() || joint_ids.contains(&e.from_node))
                .map(|e| serde_json::json!({ "from": e.from_node, "to": e.to_node, "props": e.properties }))
                .collect();
            Ok(CADModalityOutput { success: true, query_result: Some(serde_json::json!({ "joint_data": joint_data })), ..Default::default() })
        }

        CADModalityAction::LinkToModality { graph_id, target_modality, target_graph_id, link_type } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let etype = match link_type {
                CADCrossModalLink::GeneratesMeshIn3D         => CADEdgeType::ParametricGeneratesMesh,
                CADCrossModalLink::ProvidesJointGeometry     => CADEdgeType::ProvidesJointGeometry,
                CADCrossModalLink::ProvidesActuatorSpec      => CADEdgeType::ProvidesActuatorSpec,
                CADCrossModalLink::MaterialFrom106           => CADEdgeType::MaterialComposedOf,
                CADCrossModalLink::MaterialIdentifiedBy126   => CADEdgeType::MaterialIdentifiedBy,
            };
            let ref_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            graph.nodes.push(CADGraphNode {
                node_id: ref_nid, node_type: CADNodeType::CrossModalRef,
                content: format!("CrossModal→{} graph={}", target_modality, target_graph_id),
                materialized_path: Some(format!("/Modalities/ParametricCAD/Project_{}/Graph_{}/CrossModal/{}", graph.project_id, graph_id, target_graph_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["cross-modal".into(), target_modality.clone()], hotness_score: 0.0, ..Default::default()
            });
            graph.edges.push(CADGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: ref_nid, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_graph_id".into(), serde_json::json!(target_graph_id)); p }, ..Default::default() });
            graph.state = GraphStateType::CrossLinked;
            graph.version += 1; graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now, change_type: ChangeType::CrossLinked });
            executor.save_graph(&graph)?;
            // Real, bidirectional container-level relationship — in addition
            // to the internal-graph CrossModalRef annotation above, which
            // only this graph could ever see.
            add_cross_modal_relationship(graph_id, target_graph_id).await?;
            add_cross_modal_relationship(target_graph_id, graph_id).await?;
            Ok(CADModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        CADModalityAction::ExportPart { graph_id, part_node_id, format } |
        CADModalityAction::ExportAssembly { graph_id, assembly_node_id: part_node_id, format } => {
            let ext = match &format {
                CADExportFormat::STEP => "step", CADExportFormat::IGES => "iges", CADExportFormat::OBJ => "obj",
                CADExportFormat::STL { binary: true } => "stl", CADExportFormat::STL { .. } => "stl",
                CADExportFormat::GLTF => "gltf", CADExportFormat::GLB => "glb",
                CADExportFormat::BREP => "brep", CADExportFormat::X_T => "x_t", CADExportFormat::X_B => "x_b",
                CADExportFormat::SAT => "sat", CADExportFormat::JT => "jt", CADExportFormat::USDZ => "usdz",
                CADExportFormat::DXF => "dxf", CADExportFormat::SVG => "svg",
                CADExportFormat::Custom(ext) => ext,
            };
            Ok(CADModalityOutput { success: false, error: Some(format!("CAD export to .{ext} is not built yet — no file was written (2026-11-27: this arm was a fake success reporting a /tmp path it never wrote)")), ..Default::default() })
        }

        CADModalityAction::ExportDrawing { graph_id, drawing_node_id, format } => {
            let ext = match &format {
                DrawingExportFormat::PDF => "pdf", DrawingExportFormat::SVG => "svg",
                DrawingExportFormat::DXF => "dxf", DrawingExportFormat::DWG => "dwg",
                DrawingExportFormat::PNG { .. } => "png", DrawingExportFormat::Custom(e) => e,
            };
            Ok(CADModalityOutput { success: false, error: Some(format!("CAD drawing export to .{ext} is not built yet — no file was written (2026-11-27: this arm was a fake success reporting a /tmp path it never wrote)")), ..Default::default() })
        }

        CADModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                CADGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                CADGraphQuery::FeatureTree { part_node_id } => {
                    let feats: Vec<_> = graph.edges.iter().filter(|e| e.to_node == part_node_id && matches!(e.edge_type, CADEdgeType::ParentFeature | CADEdgeType::ChildFeature)).collect();
                    serde_json::json!({ "feature_edges": feats })
                }
                CADGraphQuery::ToleranceChain { dimension_ids } => {
                    let tols: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::ToleranceNode)).collect();
                    let wc: f64 = tols.iter().map(|n| (n.upper_deviation.unwrap_or(0.0) - n.lower_deviation.unwrap_or(0.0)).abs()).sum();
                    serde_json::json!({ "tolerances": tols, "worst_case_mm": wc })
                }
                CADGraphQuery::AssemblyConstraints { assembly_node_id } => {
                    let cs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::AssemblyConstraintNode)).collect();
                    serde_json::json!({ "constraints": cs })
                }
                CADGraphQuery::MaterialsUsed => {
                    let mats: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::MaterialNode)).collect();
                    serde_json::json!({ "materials": mats })
                }
                CADGraphQuery::GDTFrames => {
                    let gdt: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::GDTFrameNode)).collect();
                    serde_json::json!({ "gdt_frames": gdt })
                }
                CADGraphQuery::BOMTree => {
                    let bom: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::BOMEntryNode)).collect();
                    serde_json::json!({ "bom": bom })
                }
                CADGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, CADEdgeType::ParametricGeneratesMesh | CADEdgeType::ProvidesJointGeometry | CADEdgeType::ProvidesActuatorSpec | CADEdgeType::MaterialComposedOf | CADEdgeType::MaterialIdentifiedBy)).collect();
                    serde_json::json!({ "links": links })
                }
                CADGraphQuery::InterfacingFaces { part_a_id, part_b_id } => {
                    let faces: Vec<_> = graph.edges.iter().filter(|e| matches!(e.edge_type, CADEdgeType::MatesWith | CADEdgeType::AdjacentFace)).collect();
                    serde_json::json!({ "interfacing_edges": faces })
                }
                CADGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                CADGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                CADGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(CADModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        CADModalityAction::ReadKicadPcb { path, judge: run_judge } => {
            let mut r = kicad::read_kicad_pcb(&path)?;
            // §A 57: the nearest-pad rule (100 nF-class C* → nearest U* pad on the same non-ground net) only NOMINATES; "does this capacitor
            // decouple this IC?" is a judgement. Each candidate carries `judgement` (the verdict record) when judged, else `nominated: true`.
            let fps = r["footprints"].clone();
            let pads = r["pads"].clone();
            let ex = &executor;
            if let Some(cands) = r.get_mut("decoupling_candidates").and_then(|c| c.as_array_mut()) {
                for c in cands.iter_mut() {
                    if !run_judge {
                        c["nominated"] = serde_json::json!(true);
                        continue;
                    }
                    let cap = c["capacitor"].as_u64().and_then(|i| fps.get(i as usize)).cloned().unwrap_or_default();
                    let net = c["net"].as_str().unwrap_or("").to_string();
                    // `ic` is the IC's FOOTPRINT INDEX (kicad.rs), like `capacitor`
                    let ic_fi = c["ic"].as_u64();
                    let ic = ic_fi.and_then(|i| fps.get(i as usize)).and_then(|f| f["reference"].as_str()).unwrap_or("?").to_string();
                    let ic_pads_on_net: Vec<String> = pads.as_array().map(|ps| ps.iter()
                        .filter(|p| p["footprint"].as_u64() == ic_fi && p["net"].as_str() == Some(net.as_str()))
                        .filter_map(|p| p["number"].as_str().map(String::from)).collect()).unwrap_or_default();
                    let question = format!(
                        "PCB decoupling check. Capacitor {} (value {}) has a pad on net \"{}\"; the nearest IC pad on that same net belongs to {} \
                         (pads on this net: {}), {:.2} mm away. Is this capacitor a decoupling / bypass capacitor for {} (placed to supply \
                         that IC's power pin on this net)?",
                        cap["reference"].as_str().unwrap_or("?"), cap["value"].as_str().unwrap_or("?"), net, ic,
                        if ic_pads_on_net.is_empty() { "not listed".to_string() } else { ic_pads_on_net.join(", ") },
                        c["distance_mm"].as_f64().unwrap_or(f64::NAN), ic);
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &question, true).await;
                    c["judgement"] = judge::verdict_record("cad:pcb_decoupling", "nearest same-net U* pad to a 100 nF-class C* (legacy rule)", &question, yes);
                }
            }
            Ok(CADModalityOutput { success: true, query_result: Some(r), ..Default::default() })
        }

        CADModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(CADModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        CADModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                CADSemanticHook::OnGraphCreated | CADSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    // Keep this run's accepted and rejected records; exact repeats are not appended twice.
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(CADGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                CADSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                CADSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = match add_cross_modal_relationship(graph_id, target_graph_id).await { Ok(()) => add_cross_modal_relationship(target_graph_id, graph_id).await, e => e };
                    if let Err(e) = linked {
                        return Ok(CADModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(CADModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        CADModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("parametric_cad", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(CADModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(CADModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        CADModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    CADHeadlessOp::RebuildAllFeatures => { not_done.push("RebuildAllFeatures: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    CADHeadlessOp::GenerateBOM { output_path } => { let _ = (&output_path,); not_done.push("GenerateBOM: not implemented (its body was empty; it used to count as success)".to_string()); }
                    CADHeadlessOp::TessellateAll { chord_tol_mm } => { let _ = (&chord_tol_mm,); not_done.push("TessellateAll: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    CADHeadlessOp::CrossLinkTo3D { graph_id_3d } => { let _ = (&graph_id_3d,); not_done.push("CrossLinkTo3D: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    other => { not_done.push(format!("{other:?}: not implemented (it was silently ignored by a catch-all arm)")); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(CADModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

/// One line per distinct part (number, description, revision, material); quantity is how many entry nodes state it. Nothing is numbered,
/// revised or classed make / buy when the graph does not say.
fn bom_from_entries(nodes: &[CADGraphNode]) -> Vec<BOMEntry> {
    let mut out: Vec<BOMEntry> = Vec::new();
    for n in nodes.iter().filter(|n| matches!(n.node_type, CADNodeType::BOMEntryNode)) {
        let (part_number, revision) = (n.part_number.clone().unwrap_or_default(), n.revision.clone().unwrap_or_default());
        match out.iter_mut().find(|e| e.part_number == part_number && e.revision == revision && e.description == n.content && e.material == n.material_name) {
            Some(e) => {
                e.quantity += 1;
                e.total_mass_kg = e.total_mass_kg.zip(n.mass_kg).map(|(a, b)| a + b);
            }
            None => out.push(BOMEntry { entry_id: n.node_id, part_number, description: n.content.clone(), revision, quantity: 1, unit_mass_kg: n.mass_kg, total_mass_kg: n.mass_kg, material: n.material_name.clone(), is_make: None, is_purchased: None, level: 0, ..Default::default() }),
        }
    }
    out
}

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("cad", source_graph::record_starts, judge::confirm_blocking) {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i+1]); i += 2; } else { i += 1; }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() { eprintln!("Usage: parametric_cad --input '<json>'"); std::process::exit(1); }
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
                "error": format!("No raw CAD data provided for action '{}' — this call appears to be a text-only mention with no attached data file; real CAD analysis requires an actual data file", action_type)
            }));
            std::process::exit(1);
        }
    }
    let input: CADModalityAction = match serde_json::from_str(&input_json) {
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

/// C1 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): build the CAD analysis from the native STEP reader. Every body/face/edge/vertex of the file (no cap). Fields Tier 1 cannot
/// measure are NaN (serialised as null = absent) and named in the notes: face area, solid volume/area, non-line edge length. `center_mm` of a face = the mean of its
/// boundary VERTICES (a boundary statistic, not the surface centroid — stated); the body bounding box = the vertex bounding box (curved faces can bulge beyond it — stated).
/// E10 §A 43 (2026-12-01): an open shell is a measured FACT (an edge used by one face; kept static); whether it is an INTENDED open surface
/// (a sheet / surface body) or a MODELLING ERROR (a solid with a gap) is a judgement — strength-N yes/no per open body with its measured
/// evidence (faces, edges, vertices, bounding box, the surface types it is made of, the file's other bodies). The verdict is recorded on the body
/// and in the processing notes; nothing is repaired or removed.
async fn judge_open_shells(executor: &PipelineExecutor, mut out: CADModalityOutput) -> CADModalityOutput {
    let Some(analysis) = out.analysis.as_mut() else { return out };
    let n_bodies = analysis.bodies.len();
    let closed = analysis.bodies.iter().filter(|b| b.is_solid).count();
    let face_types: std::collections::HashMap<u64, String> = analysis.faces.iter().map(|f| (f.face_id, format!("{:?}", f.surface_type))).collect();
    let mut notes = Vec::new();
    for b in analysis.bodies.iter_mut().filter(|b| b.is_surface) {
        let mut types: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for f in analysis.faces.iter().filter(|f| f.body_id == b.body_id) { *types.entry(face_types.get(&f.face_id).cloned().unwrap_or_default()).or_insert(0) += 1; }
        let q = format!(
            "CAD model ({} bodies, {} closed solids). Body \"{}\" is an OPEN shell (not closed): {} faces ({}), {} edges, {} vertices, bounding box \
             {:.3} × {:.3} × {:.3} mm. Is this an INTENDED open surface (a sheet or surface body designed open), rather than a modelling error (a \
             solid with a gap)?",
            n_bodies, closed, b.name, b.face_count,
            types.iter().map(|(t, n)| format!("{n} {t}")).collect::<Vec<_>>().join(", "),
            b.edge_count, b.vertex_count, b.bounding_box.size_mm[0], b.bounding_box.size_mm[1], b.bounding_box.size_mm[2]);
        let yes = judge::confirm(move |p: String| async move { executor.llm_zero_shot(&p, 20).await }, &q, true).await;
        notes.push(format!("open shell \"{}\" (body {}): judged {} (strength {})", b.name, b.body_id,
            if yes { "an INTENDED open surface" } else { "a MODELLING ERROR (a solid with a gap)" }, k_validation::configured_strength()));
        b.open_surface_judgement = Some(judge::verdict_record("cad:open_shell", "an edge used by one face (topology fact)", &q, yes));
    }
    analysis.processing_notes.extend(notes);
    out
}

fn native_step_analysis(executor: &PipelineExecutor, file_path: &str) -> CADModalityOutput {
    let text = match std::fs::read_to_string(file_path) { Ok(t) => t, Err(e) => return CADModalityOutput { success: false, error: Some(format!("cannot read {file_path}: {e}")), ..Default::default() } };
    let b = step::brep(&text);
    if b.faces.is_empty() && b.bodies.is_empty() { return CADModalityOutput { success: false, error: Some(format!("no B-rep found in {file_path} ({} entities parsed, {} parse errors; types: {:?})", b.entity_count, b.parse_errors.len(), b.entity_types.keys().take(40).collect::<Vec<_>>())), ..Default::default() }; }
    let st = |n: &str| match n { "PLANE" => SurfaceType::Plane, "CYLINDRICAL_SURFACE" => SurfaceType::Cylinder, "CONICAL_SURFACE" => SurfaceType::Cone, "SPHERICAL_SURFACE" => SurfaceType::Sphere, "TOROIDAL_SURFACE" | "DEGENERATE_TOROIDAL_SURFACE" => SurfaceType::Torus, "SURFACE_OF_REVOLUTION" => SurfaceType::Revolution, "SURFACE_OF_LINEAR_EXTRUSION" => SurfaceType::Extrusion, "OFFSET_SURFACE" => SurfaceType::Offset, x if x.starts_with("B_SPLINE_SURFACE") || x.contains("RATIONAL_B_SPLINE_SURFACE") => SurfaceType::BSplineSurface, _ => SurfaceType::Unrecognised };
    let ct = |n: &str| match n { "LINE" => CurveType::Line, "CIRCLE" => CurveType::Circle, "ELLIPSE" => CurveType::Ellipse, "PARABOLA" => CurveType::Parabola, "HYPERBOLA" => CurveType::Hyperbola, x if x.starts_with("B_SPLINE_CURVE") || x.contains("RATIONAL_B_SPLINE_CURVE") => CurveType::BSpline, _ => CurveType::Other };
    let face_body: HashMap<u64, u64> = b.faces.iter().map(|f| (f.id, f.body)).collect();
    let mut vedges: HashMap<u64, Vec<u64>> = HashMap::new(); for e in &b.edges { for v in [e.v1, e.v2] { vedges.entry(v).or_default().push(e.id); } }
    let faces: Vec<FaceInfo> = b.faces.iter().map(|f| {
        let pts: Vec<[f64; 3]> = f.edges.iter().filter_map(|eid| b.edges.iter().find(|e| e.id == *eid)).flat_map(|e| [e.v1, e.v2]).filter_map(|v| b.vertices.get(&v).copied()).collect();
        let c = if pts.is_empty() { [f64::NAN; 3] } else { let n = pts.len() as f64; [pts.iter().map(|p| p[0]).sum::<f64>() / n, pts.iter().map(|p| p[1]).sum::<f64>() / n, pts.iter().map(|p| p[2]).sum::<f64>() / n] };
        FaceInfo { curvature: if f.surface == "PLANE" { Some(0.0) } else { f.cylinder_radius_mm.filter(|r| *r > 0.0).map(|r| 1.0 / r) }, face_id: f.id, body_id: f.body, surface_type: st(&f.surface), area_mm2: f.area_mm2.unwrap_or(f64::NAN), normal: f.normal, axis_origin_mm: f.axis.map(|a| a.0), axis_direction: f.axis.map(|a| a.1), center_mm: f.centroid_mm.unwrap_or(c), adjacent_face_ids: f.adjacent.clone(), bounding_edge_ids: f.edges.clone(), ..Default::default() }
    }).collect();
    let edges: Vec<CADEdgeInfo> = b.edges.iter().map(|e| CADEdgeInfo { edge_id: e.id, body_id: e.faces.first().and_then(|f| face_body.get(f)).copied().unwrap_or(0), curve_type: ct(&e.curve), length_mm: e.length.unwrap_or(f64::NAN), start_vertex_id: e.v1, end_vertex_id: e.v2, adjacent_face_ids: e.faces.clone(), ..Default::default() }).collect();
    let vertices: Vec<VertexInfo> = b.vertices.iter().map(|(id, p)| VertexInfo { vertex_id: *id, position_mm: *p, adjacent_edge_ids: vedges.get(id).cloned().unwrap_or_default() }).collect();
    let bodies: Vec<SolidBodyInfo> = b.bodies.iter().map(|bd| {
        let fe: std::collections::BTreeSet<u64> = b.faces.iter().filter(|f| f.body == bd.id).flat_map(|f| f.edges.clone()).collect();
        let vs: std::collections::BTreeSet<u64> = b.edges.iter().filter(|e| fe.contains(&e.id)).flat_map(|e| [e.v1, e.v2]).collect();
        let pts: Vec<[f64; 3]> = vs.iter().filter_map(|v| b.vertices.get(v).copied()).collect();
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); for p in &pts { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
        let bb = if pts.is_empty() { CADBoundingBox::default() } else { let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]; CADBoundingBox { min_mm: lo, max_mm: hi, center_mm: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], size_mm: size, diagonal_mm: (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt() } };
        SolidBodyInfo { open_surface_judgement: None, centroid_mm: bd.centroid_mm, body_id: bd.id, name: bd.name.clone(), part_id: 0, is_solid: bd.closed, is_surface: !bd.closed, face_count: bd.faces.len() as u32, edge_count: fe.len() as u32, vertex_count: vs.len() as u32, volume_mm3: bd.volume_mm3.unwrap_or(f64::NAN), surface_area_mm2: bd.area_mm2.unwrap_or(f64::NAN), is_closed: bd.closed, bounding_box: bb }
    }).collect();
    let unrec: Vec<String> = b.faces.iter().filter(|f| matches!(st(&f.surface), SurfaceType::Unrecognised)).map(|f| format!("face #{}: {}", f.id, f.surface)).collect();
    // F9 (EDITED 2026-11-25): TOPOLOGY CHECKS (never a repair) — in a CLOSED solid every edge is run along exactly twice (two faces, or one face at its seam): once = open (gap), more = non-manifold
    let closed_bodies: std::collections::HashSet<u64> = b.bodies.iter().filter(|bd| bd.closed).map(|bd| bd.id).collect();
    let bad: Vec<String> = b.edges.iter().filter(|e| e.faces.iter().any(|f| closed_bodies.contains(face_body.get(f).unwrap_or(&0))) && e.uses != 2).map(|e| format!("edge #{} used {} time(s)", e.id, e.uses)).collect();
    let mut notes = b.notes.clone();
    notes.push(format!("engine: native STEP Part-21 reader; {} entities; length unit {} (×{} → mm)", b.entity_count, b.unit, b.unit_to_mm));
    notes.push(format!("C4: exact areas for {} of {} faces (a face without one is on a surface or edge the integration does not build)", b.faces.iter().filter(|f| f.area_mm2.is_some()).count(), b.faces.len()));
    notes.push("face center_mm = centroid of the face area where integrated, else mean of boundary vertices; body bounding box = vertex bounding box (curved faces may bulge beyond it)".into());
    notes.push(if bad.is_empty() { "topology check: every edge of the closed solids is used exactly twice".to_string() } else { format!("topology check: {} edges of closed solids are open or non-manifold (evidence, not repaired): {}", bad.len(), bad.join("; ")) });
    if !unrec.is_empty() { notes.push(format!("{} faces on surface entities the reader does not map (kept as Unrecognised): {}", unrec.len(), unrec.join("; "))); }
    if !b.parse_errors.is_empty() { notes.push(format!("{} instances could not be parsed (kept out of the topology, listed): {}", b.parse_errors.len(), b.parse_errors.join(" | "))); }
    // PMI (2026-12-03): the file's geometric tolerances and datums, with the faces it identifies
    let (tolerances, pmi_unread) = step::pmi(&text);
    let mut gdt_frames: Vec<GDTFrame> = Vec::new();
    for t in &tolerances {
        let characteristic = match t.kind.as_str() {
            "STRAIGHTNESS_TOLERANCE" => GDTCharacteristic::Straightness, "FLATNESS_TOLERANCE" => GDTCharacteristic::Flatness, "ROUNDNESS_TOLERANCE" => GDTCharacteristic::Circularity,
            "CYLINDRICITY_TOLERANCE" => GDTCharacteristic::Cylindricity, "LINE_PROFILE_TOLERANCE" => GDTCharacteristic::ProfileOfLine, "SURFACE_PROFILE_TOLERANCE" => GDTCharacteristic::ProfileOfSurface,
            "PARALLELISM_TOLERANCE" => GDTCharacteristic::Parallelism, "PERPENDICULARITY_TOLERANCE" => GDTCharacteristic::Perpendicularity, "ANGULARITY_TOLERANCE" => GDTCharacteristic::Angularity,
            "POSITION_TOLERANCE" => GDTCharacteristic::Position, "CONCENTRICITY_TOLERANCE" | "COAXIALITY_TOLERANCE" => GDTCharacteristic::Concentricity, "SYMMETRY_TOLERANCE" => GDTCharacteristic::Symmetry,
            "CIRCULAR_RUNOUT_TOLERANCE" => GDTCharacteristic::CircularRunout, "TOTAL_RUNOUT_TOLERANCE" => GDTCharacteristic::TotalRunout,
            other => { notes.push(format!("PMI #{}: tolerance type {other} has no CAD-vocabulary mapping (not graphed)", t.id)); continue; }
        };
        // no modifier stated = regardless of feature size (the standard's default)
        let material_condition = match t.modifier.as_deref() { Some("MAXIMUM_MATERIAL_REQUIREMENT") => MaterialCondition::MMC, Some("LEAST_MATERIAL_REQUIREMENT") => MaterialCondition::LMC, _ => MaterialCondition::RFS };
        let datum_references = t.datums.iter().enumerate().map(|(i, d)| DatumReference { datum_label: d.label.clone(), material_condition: MaterialCondition::RFS, is_primary: i == 0, face_ids: d.faces.clone() }).collect();
        gdt_frames.push(GDTFrame { frame_id: t.id, characteristic, tolerance_value_mm: t.value_mm, datum_references, applies_to_face_ids: t.faces.clone(), material_condition, projected_tolerance_zone: false, ..Default::default() });
    }
    notes.extend(pmi_unread.into_iter().map(|u| format!("PMI not read: {u}")));
    let head = step::header_file_name(&text).unwrap_or_default();
    let stated = |i: usize| head.get(i).and_then(step::header_text);
    // FILE_NAME(name, time_stamp, author, organisation, preprocessor, originating_system, authorisation)
    let analysis = CADAnalysisResult { creation_date: stated(1), author: stated(2), cad_system: stated(5).or_else(|| stated(4)), gdt_frames, analysis_id: executor.generate_id(), source_format: "STEP".into(), source_path: Some(file_path.to_string()), is_assembly: false, bodies, faces, edges, vertices, processing_notes: notes, ..Default::default() };
    CADModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
}

/// C2 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): CAD analysis from the native .FCStd reader — every document object as a FEATURE (FreeCAD type mapped where the CAD
/// vocabulary has it, else Unknown with the FreeCAD type kept in the name), numeric properties as parameters, every link as a parent dependency, sketches' geometry /
/// constraint counts and constraint types, `sketch_id` from a feature's `Profile` link. Ids are the object's position in the document (stable for one file).
fn native_fcstd_analysis(executor: &PipelineExecutor, file_path: &str) -> CADModalityOutput {
    let d = match fcstd::read(file_path) { Ok(d) => d, Err(e) => return CADModalityOutput { success: false, error: Some(e), ..Default::default() } };
    let idx: HashMap<String, u64> = d.objects.iter().enumerate().map(|(i, o)| (o.name.clone(), i as u64 + 1)).collect();
    let ft = |t: &str| match t { "PartDesign::Pad" => FeatureType::Extrude, "PartDesign::Pocket" => FeatureType::ExtrudeCut, "PartDesign::Revolution" => FeatureType::Revolve, "PartDesign::Groove" => FeatureType::RevolveCut, "PartDesign::AdditivePipe" => FeatureType::Sweep, "PartDesign::SubtractivePipe" => FeatureType::SweepCut, "PartDesign::AdditiveLoft" => FeatureType::Loft, "PartDesign::SubtractiveLoft" => FeatureType::LoftCut, "PartDesign::Fillet" => FeatureType::Fillet { constant: true }, "PartDesign::Chamfer" => FeatureType::Chamfer, "PartDesign::Thickness" => FeatureType::Shell, "PartDesign::Draft" => FeatureType::Draft, "PartDesign::Mirrored" => FeatureType::Mirror, "PartDesign::LinearPattern" => FeatureType::LinearPattern, "PartDesign::PolarPattern" => FeatureType::CircularPattern, "PartDesign::Scaled" => FeatureType::Scale, _ => FeatureType::Unknown };
    let mut children: HashMap<u64, Vec<u64>> = HashMap::new();
    for o in &d.objects { let me = idx[&o.name]; for (_, l) in &o.links { if let Some(&p) = idx.get(l) { children.entry(p).or_default().push(me); } } }
    let features: Vec<FeatureInfo> = d.objects.iter().map(|o| { let me = idx[&o.name];
        let parameters: HashMap<String, f64> = o.scalars.iter().filter_map(|(k, v)| v.parse::<f64>().ok().map(|x| (k.clone(), x))).collect();
        let parents: Vec<u64> = o.links.iter().filter_map(|(_, l)| idx.get(l).copied()).collect();
        let sketch = o.links.iter().find(|(p, _)| p == "Profile").and_then(|(_, l)| idx.get(l).copied());
        FeatureInfo { required_material: None, feature_id: me, name: format!("{} [{}]", o.label.clone().unwrap_or_else(|| o.name.clone()), o.type_), feature_type: ft(&o.type_), part_id: 0, is_suppressed: o.scalars.get("Suppressed").map_or(false, |v| v == "true"), is_parametric: o.type_.starts_with("PartDesign::") || o.type_.starts_with("Sketcher::"), parent_feature_ids: parents, child_feature_ids: children.get(&me).cloned().unwrap_or_default(), sketch_id: sketch, parameters, ..Default::default() } }).collect();
    let mut notes = d.notes.clone();
    notes.push(format!("engine: native .FCStd reader (zip + Document.xml); {} objects; dependency edges from every link property", d.objects.len()));
    for o in d.objects.iter().filter(|o| o.type_.starts_with("Sketcher::")) { let mut ct: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new(); for (t, _) in &o.sketch_constraints { *ct.entry(t.as_str()).or_insert(0) += 1; } notes.push(format!("sketch {}: {} geometry elements, {} constraints {:?}", o.name, o.sketch_geometry, o.sketch_constraints.len(), ct)); }
    let unknown: Vec<String> = d.objects.iter().filter(|o| matches!(ft(&o.type_), FeatureType::Unknown)).map(|o| o.type_.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    if !unknown.is_empty() { notes.push(format!("FreeCAD object types without a CAD-vocabulary mapping (kept as Unknown, type in the name): {}", unknown.join(", "))); }
    // C2b (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): faces from the .brp shapes — surface type per face, area from the STORED triangulation (tessellated, stated)
    let mut faces: Vec<FaceInfo> = Vec::new(); let mut bodies: Vec<SolidBodyInfo> = Vec::new();
    for (k, (name, text)) in d.brp_texts.iter().enumerate() { brep_into(name, text, k, &mut faces, &mut bodies, &mut notes); }
    // 2026-12-03: parametric relations from the expression engine — each names the object (feature) whose property it computes
    let parametric_relations: Vec<ParametricRelation> = d.objects.iter().flat_map(|o| o.expressions.iter().map(move |(path, expr)| (o, path, expr))).enumerate().map(|(i, (o, path, expr))| {
        ParametricRelation { relation_id: i as u64 + 1, name: format!("{}.{}", o.name, path), expression: format!("{path} = {expr}"), lhs_variable: path.clone(), rhs_expression: expr.clone(), lhs_feature_id: idx.get(&o.name).copied(), referenced_variables: Vec::new(), is_global: false }
    }).collect();
    let analysis = CADAnalysisResult { parametric_relations, analysis_id: executor.generate_id(), source_format: "FCStd".into(), source_path: Some(file_path.to_string()), is_assembly: false, features, faces, bodies, processing_notes: notes, ..Default::default() };
    CADModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
}

/// One OCC .brp text → faces (surface type, tessellated area) + closed-shell bodies (volume, centroid) + notes. Shared by the FCStd reader and plain .brp files (2026-11-26).
fn brep_into(name: &str, text: &str, k: usize, faces: &mut Vec<FaceInfo>, bodies: &mut Vec<SolidBodyInfo>, notes: &mut Vec<String>) {
        let b = brep::read(text);
        // C6/C7 (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): enclosed volume + centroid of each closed shell of the stored tessellation (brep::shells states why when not computed)
        match brep::shells(&b) {
            Ok(sh) => { if sh.len() > 1 { notes.push(format!("{name}: {} closed shells — listed one by one; nesting (cavities) is not resolved, so no total volume is claimed", sh.len())); }
                for (j, x) in sh.iter().enumerate() { let size = [x.bbox_max_mm[0] - x.bbox_min_mm[0], x.bbox_max_mm[1] - x.bbox_min_mm[1], x.bbox_max_mm[2] - x.bbox_min_mm[2]];
                    bodies.push(SolidBodyInfo { open_surface_judgement: None, body_id: (k as u64 + 1) * 1_000 + j as u64 + 1, name: format!("{name} shell {}", j + 1), part_id: 0, is_solid: true, is_surface: false, face_count: 0, edge_count: 0, vertex_count: 0,
                        volume_mm3: x.volume_mm3_tessellated, surface_area_mm2: f64::NAN, is_closed: true, centroid_mm: Some(x.centroid_mm),
                        bounding_box: CADBoundingBox { min_mm: x.bbox_min_mm, max_mm: x.bbox_max_mm, center_mm: [(x.bbox_min_mm[0] + x.bbox_max_mm[0]) / 2.0, (x.bbox_min_mm[1] + x.bbox_max_mm[1]) / 2.0, (x.bbox_min_mm[2] + x.bbox_max_mm[2]) / 2.0], size_mm: size, diagonal_mm: (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt() } });
                    notes.push(format!("{name} shell {}: {} triangles, enclosed volume {:.6} mm³ and centroid [{:.4}, {:.4}, {:.4}] mm from the STORED tessellation (divergence theorem; weld tolerance 1e-7 × bbox diagonal)", j + 1, x.triangles, x.volume_mm3_tessellated, x.centroid_mm[0], x.centroid_mm[1], x.centroid_mm[2])); } }
            Err(e) => notes.push(format!("{name}: volume not computed — {e}")),
        }
        notes.push(format!("{name}: native BRep — shapes {:?}; {} surfaces; {} faces; {} stored triangulations (face areas are TESSELLATED approximations at the file's deflection; volume: see the shell notes){}", b.shape_counts, b.surfaces.len(), b.faces.len(), b.tri_areas.len(), if b.notes.is_empty() { String::new() } else { format!("; {}", b.notes.join("; ")) }));
        let st = |n: &str| { let base = n.trim_start_matches("TRIMMED(").trim_start_matches("OFFSET(").trim_end_matches(')'); match base { "PLANE" => SurfaceType::Plane, "CYLINDRICAL_SURFACE" => SurfaceType::Cylinder, "CONICAL_SURFACE" => SurfaceType::Cone, "SPHERICAL_SURFACE" => SurfaceType::Sphere, "TOROIDAL_SURFACE" => SurfaceType::Torus, "B_SPLINE_SURFACE" => SurfaceType::BSplineSurface, "SURFACE_OF_REVOLUTION" => SurfaceType::Revolution, "SURFACE_OF_LINEAR_EXTRUSION" => SurfaceType::Extrusion, _ => SurfaceType::Unrecognised } };
        if b.locations > 0 { notes.push(format!("{name}: {} Location(s) in the file: surface placements may be in local frames, so no face normal or axis is taken (parallel / perpendicular / concentric are not derived)", b.locations)); }
        for f in &b.faces {
            let s = f.surface.and_then(|i| b.surfaces.get(i - 1));
            let kind = s.map(|x| st(&x.kind)).unwrap_or(SurfaceType::Unrecognised);
            let placed = s.filter(|_| b.locations == 0).and_then(|x| x.origin.zip(x.axis));
            // a plane has a normal; a cylinder / cone / torus has an axis (a sphere's centre has no direction)
            let (normal, axis_origin, axis_dir) = match (&kind, placed) { (SurfaceType::Plane, Some((_, a))) => (Some(a), None, None), (SurfaceType::Cylinder | SurfaceType::Cone | SurfaceType::Torus, Some((o, a))) => (None, Some(o), Some(a)), _ => (None, None, None) };
            faces.push(FaceInfo { face_id: (k as u64 + 1) * 1_000_000 + f.index as u64, body_id: k as u64 + 1, surface_type: kind, normal, axis_origin_mm: axis_origin, axis_direction: axis_dir, area_mm2: f.area_mm2_tessellated.unwrap_or(f64::NAN), center_mm: [f64::NAN; 3], ..Default::default() });
        }
}

/// 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): a plain OpenCASCADE .brp file (CADDataSource::BREP / OCC) is read by the same native BRep reader the FCStd path uses
/// (it was only reachable inside .FCStd archives; a .brp given directly got the "not implemented" refusal).
fn native_brep_analysis(executor: &PipelineExecutor, file_path: &str) -> CADModalityOutput {
    let text = match std::fs::read_to_string(file_path) { Ok(t) => t, Err(e) => return CADModalityOutput { success: false, error: Some(format!("cannot read {file_path}: {e} (binary BRep is not read yet — C8)")), ..Default::default() } };
    if !text.contains("CASCADE Topology") { return CADModalityOutput { success: false, error: Some(format!("{file_path}: not an OCC text BRep (no 'CASCADE Topology' header)")), ..Default::default() }; }
    let (mut faces, mut bodies, mut notes) = (Vec::new(), Vec::new(), vec!["engine: native OCC BRep text reader (brep.rs)".to_string()]);
    let name = std::path::Path::new(file_path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    brep_into(&name, &text, 0, &mut faces, &mut bodies, &mut notes);
    let analysis = CADAnalysisResult { analysis_id: executor.generate_id(), source_format: "BRep".into(), source_path: Some(file_path.to_string()), is_assembly: false, faces, bodies, processing_notes: notes, ..Default::default() };
    CADModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
}

/// C3 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): CAD analysis from the native IGES reader — faces with exact surface types and (when the file has topology) adjacency via shared
/// edges, vertices in mm, solids/shells counted, entity type counts in processing_notes. Area/volume absent (Tier 2).
fn native_iges_analysis(executor: &PipelineExecutor, file_path: &str) -> CADModalityOutput {
    let text = match std::fs::read_to_string(file_path) { Ok(t) => t, Err(e) => return CADModalityOutput { success: false, error: Some(format!("cannot read {file_path}: {e}")), ..Default::default() } };
    let r = iges::read(&text);
    if r.type_counts.is_empty() { return CADModalityOutput { success: false, error: Some(format!("{file_path}: no IGES directory entries found")), ..Default::default() }; }
    let st = |n: &str| match n { "PLANE" => SurfaceType::Plane, "CYLINDRICAL_SURFACE" => SurfaceType::Cylinder, "CONICAL_SURFACE" => SurfaceType::Cone, "SPHERICAL_SURFACE" => SurfaceType::Sphere, "TOROIDAL_SURFACE" => SurfaceType::Torus, "B_SPLINE_SURFACE" => SurfaceType::BSplineSurface, "SURFACE_OF_REVOLUTION" => SurfaceType::Revolution, "SURFACE_OF_LINEAR_EXTRUSION" => SurfaceType::Extrusion, _ => SurfaceType::Unrecognised };
    let mut faces: Vec<FaceInfo> = r.faces.iter().map(|f| FaceInfo { face_id: f.de, body_id: f.shell.unwrap_or(0), surface_type: st(&f.surface), area_mm2: f64::NAN, center_mm: [f64::NAN; 3], adjacent_face_ids: f.adjacent.clone(), bounding_edge_ids: f.edges.iter().map(|(e, i)| e * 10_000 + *i as u64).collect(), normal: if f.surface == "PLANE" { f.placement.map(|p| p.1) } else { None }, axis_origin_mm: if matches!(f.surface.as_str(), "CYLINDRICAL_SURFACE" | "CONICAL_SURFACE" | "TOROIDAL_SURFACE") { f.placement.map(|p| p.0) } else { None }, axis_direction: if matches!(f.surface.as_str(), "CYLINDRICAL_SURFACE" | "CONICAL_SURFACE" | "TOROIDAL_SURFACE") { f.placement.map(|p| p.1) } else { None }, ..Default::default() }).collect();
    let vertices: Vec<VertexInfo> = r.vertices.iter().enumerate().map(|(i, p)| VertexInfo { vertex_id: i as u64 + 1, position_mm: *p, adjacent_edge_ids: vec![] }).collect();
    let mut notes = r.notes.clone(); notes.push(format!("engine: native IGES reader; entity types {:?}; {} solids; {} faces; unit ×{} → mm; edge ids = edge-list DE × 10000 + index", r.type_counts, r.solids, r.faces.len(), r.unit_to_mm));
    let mut bodies: Vec<SolidBodyInfo> = Vec::new();
    for (de, v) in iges::solid_properties(&text) {
        match v {
            Ok(p) => {
                notes.push(format!("solid {de}: volume {:.3} mm³, area {:.3} mm², centre of mass [{:.4}, {:.4}, {:.4}] mm, moments of inertia at unit density [{:.3}, {:.3}, {:.3}] mm⁵", p.volume, p.area, p.centroid[0], p.centroid[1], p.centroid[2], p.inertia[0], p.inertia[1], p.inertia[2]));
                for (&id, &(area, centre)) in p.face_ids.iter().zip(&p.faces) {
                    if let Some(f) = faces.iter_mut().find(|f| f.face_id == id) { f.area_mm2 = area; f.center_mm = centre; f.body_id = de; }
                }
                bodies.push(SolidBodyInfo { body_id: de, is_solid: true, is_closed: true, face_count: p.faces.len() as u32, volume_mm3: p.volume, surface_area_mm2: p.area, centroid_mm: Some(p.centroid), ..Default::default() });
            }
            Err(why) => notes.push(format!("solid {de}: no volume — {why}")),
        }
    }
    if r.solids == 0 {
        for (n, v) in iges::skin_volumes(&text).into_iter().enumerate() {
            match v { Ok(v) => notes.push(format!("closed surface {}: volume {v:.3} mm³ (the file states no solid; faces oriented against each other; edges matched within 0.2% of the size)", n + 1)), Err(why) => notes.push(format!("surface group {}: no volume — {why}", n + 1)) }
        }
    }
    notes.push("face areas and centroids are not computed".into());
    let analysis = CADAnalysisResult { analysis_id: executor.generate_id(), source_format: "IGES".into(), source_path: Some(file_path.to_string()), faces, vertices, bodies, processing_notes: notes, ..Default::default() };
    CADModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(CADModalityOutput { success: true, bom: Some(vec![BOMEntry::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.bom_entries.len(), 1);
        assert!(results_as_analysis(CADModalityOutput { success: false, bom: Some(vec![BOMEntry::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(CADModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod bom_tests {
    use super::*;
    #[test]
    fn equal_parts_are_counted_and_nothing_is_made_up() {
        let n = |id: u64, name: &str, mass: Option<f64>| CADGraphNode { node_id: id, node_type: CADNodeType::BOMEntryNode, content: name.into(), mass_kg: mass, ..Default::default() };
        let b = bom_from_entries(&[n(1, "bolt", Some(0.01)), n(2, "bolt", Some(0.01)), n(3, "plate", None)]);
        assert_eq!((b.len(), b[0].quantity, b[0].total_mass_kg), (2, 2, Some(0.02)));
        assert_eq!((b[0].part_number.as_str(), b[0].revision.as_str(), b[0].is_make, b[1].total_mass_kg), ("", "", None, None));
    }
}
