//! HyperspectralImaging — Pipeline #126
//!
//! Spatial + spectral data (hundreds of bands) for material/chemical/biological
//! property extraction without physical contact.
//!
//! DISTINCT FROM:
//!   - Image (102): 3 RGB bands. Hyperspectral has 100–1000+ continuous bands.
//!     No amount of RGB processing recovers spectral curves. The information
//!     is literally absent from RGB data.
//!   - Thermal (114): single-band temperature; no spectral curves, no unmixing.
//!
//! CROSS-LINKS:
//!   106 (Chem)   → chemical composition maps validate chemistry node findings
//!   111 (Bio)    → plant stress / chlorophyll / vegetation health
//!   112 (Prot)   → protein/tissue signatures in hyperspectral medical imaging
//!   109 (3D)     → surface material properties on 3D geometry
//!   114 (Therm)  → thermal emission correlates with spectral emissivity
//!   124 (Radar)  → material signatures cross-validated radar vs spectral
//!   125 (Sonar)  → seafloor material from spectral vs acoustic signatures
//!
//! STORAGE: ZSEI containers under /Modalities/Hyperspectral/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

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
#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

// H-dep (EDITED 2026-11-26, uncompiled/untested): the native MATLAB Level-5 reader this crate's flate2 dependency was declared for — the standard hyperspectral scenes (Indian Pines,
// Salinas, Pavia, KSC, Botswana) ship as .mat cubes + ground-truth .mat label maps. Read by `ReadMatCube` below.
#[path = "../../shared/matfile.rs"]
mod matfile;
mod real;   // 2026-11-26: native handlers (see the dispatch hook in main())

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HyperspectralModalityAction {
    /// K14: native per-span measurement (see the K14 block at the end of this file).
    Measure { items: Vec<SpectrumItem> },
    /// H-dep (2026-11-26): a MATLAB .mat hyperspectral CUBE (rows × cols × bands, column-major) read natively; per-band statistics over EVERY pixel; with a ground-truth
    /// .mat label map (rows × cols), per-class pixel counts and mean spectra. `variable` picks the cube when the file holds several 3-D arrays.
    /// 2026-11-26 (EDITED, uncompiled/untested): WORKSPACE LINK action for ENVI cubes — path-only (everything is read from the .hdr + data file), returns a real
    /// HyperspectralAnalysisResult so the link flow's CreateGraph works; the full per-band / index / RX graph stays the ReadEnviCube handler (real.rs).
    AnalyzeEnvi { path: String, /** E10 §A 48: run the RX anomaly review site (host route sets it) */ #[serde(default)] judge: bool },
    ReadMatCube { path: String, #[serde(default)] variable: Option<String>, #[serde(default)] ground_truth_path: Option<String>, #[serde(default)] ground_truth_variable: Option<String> },
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze a hyperspectral/multispectral image
    Analyze {
        data: HyperspectralDataSource,
        extract_materials: bool,
        extract_chemistry: bool,
        extract_biology: bool,
        extract_anomalies: bool,
        unmix_pixels: bool,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: HyperspectralAnalysisResult,
        project_id: u64,
        /// 2026-12-03: judge the relationships a measurement only NOMINATES (strength-N yes/no). Default false; the host sets it.
        #[serde(default)]
        judge: bool,
    },
    /// Update graph with new spectral data
    UpdateGraph {
        graph_id: u64,
        new_spectra: Vec<SpectralMeasurement>,
        project_id: u64,
    },
    /// Unmix a single pixel into material fractions
    UnmixPixel {
        pixel_spectrum: Vec<f32>,
        wavelengths_nm: Vec<f32>,
        endmember_library: Vec<Endmember>,
        method: UnmixingMethod,
    },
    /// Identify material from a spectral signature
    IdentifyMaterial {
        spectrum: Vec<f32>,
        wavelengths_nm: Vec<f32>,
        context: MaterialContext,
        library: Option<Vec<Endmember>>,
    },
    /// Map chemical composition across a spatial extent
    MapChemistry {
        graph_id: u64,
        target_chemicals: Vec<String>,
        mapping_method: ChemicalMappingMethod,
    },
    /// Detect anomalies relative to background
    DetectAnomalies {
        graph_id: u64,
        method: AnomalyDetectionMethod,
        threshold_sigma: f32,
        /// 2026-12-11: optional data cube [band][line][sample] — the pixels the NAMED detector is
        /// computed on. Absent: the stored graph alone supports no named detector, so only the
        /// robust median/MAD outlier detection of the nodes' anomaly scores runs, reported AS THAT.
        #[serde(default)]
        cube: Option<Vec<Vec<Vec<f32>>>>,
        /// LocalRX / LRX / CBAD: outer window half-width in pixels (default 2, stated in the result).
        #[serde(default)]
        outer_window_half: Option<u32>,
        /// LRX only: guard window half-width in pixels (default 1, stated in the result); the
        /// background ring is the outer box minus the guard box (dual window).
        #[serde(default)]
        guard_window_half: Option<u32>,
        /// KernelRX: RBF gamma γ of exp(−γ‖x−z‖²) (default 1/bands, stated in the result).
        #[serde(default)]
        kernel_gamma: Option<f32>,
    },
    /// Apply atmospheric correction to raw radiance
    AtmosphericCorrection {
        graph_id: u64,
        method: AtmosphericCorrectionMethod,
        atmospheric_params: Option<AtmosphericParams>,
        /// 2026-12-11: optional radiance cube [band][line][sample] in the caller's radiance units —
        /// the data DOS / empirical line / QUAC are computed on. Absent: nothing is corrected and
        /// the action reports success false.
        #[serde(default)]
        radiance_cube: Option<Vec<Vec<Vec<f32>>>>,
        /// 2026-12-11: per-band centre wavelengths in nm (the unit this crate stores everywhere).
        /// Carried for the methods that need them; none of the implemented methods (DOS, empirical
        /// line, QUAC) consumes them — the MODTRAN-based ones this pipeline refuses do.
        #[serde(default)]
        wavelengths_nm: Option<Vec<f32>>,
        /// 2026-12-11: empirical-line target pairs — per target, the per-band radiance and the
        /// per-band reflectance measured over it (at least 2 usable targets are needed per band).
        #[serde(default)]
        empirical_line_targets: Option<Vec<EmpiricalLineTarget>>,
        /// 2026-12-11: DOS-with-scattering form — the corrected band is (L − L_dark)·c with THIS
        /// stated constant. Absent: plain dark object subtraction (DOS1).
        #[serde(default)]
        scattering_constant: Option<f32>,
    },
    /// Band math: compute spectral indices (NDVI, etc.)
    ComputeSpectralIndex {
        graph_id: u64,
        index: SpectralIndex,
        custom_formula: Option<String>,
    },
    /// Classify land cover / material cover
    ClassifyLandCover {
        graph_id: u64,
        classifier: ClassifierType,
        training_samples: Option<Vec<TrainingSample>>,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: HyperspectralGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: HyperspectralSemanticHook,
    },
    /// Export products
    ExportProduct {
        graph_id: u64,
        format: HyperspectralExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: HyperspectralDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<HyperspectralOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HyperspectralDataSource {
    /// Airborne/spaceborne hyperspectral (e.g., AVIRIS, HyMap, DESIS, PRISMA)
    HyperspectralFile {
        file_path: String,
        format: HSIFileFormat,
        sensor: Option<String>,
        band_count: u32,
        wavelength_range_nm: (f32, f32),
        spectral_resolution_nm: f32,
        spatial_resolution_m: f32,
    },
    /// Multispectral (4–12 bands: Landsat, Sentinel-2, WorldView)
    MultispectralFile {
        file_path: String,
        format: HSIFileFormat,
        sensor: String,
        bands: Vec<MultispectralBand>,
    },
    /// Lab hyperspectral camera (push-broom or snap-shot)
    LabHyperspectralFile {
        file_path: String,
        format: HSIFileFormat,
        wavelength_range_nm: (f32, f32),
        band_count: u32,
        spatial_resolution_um: Option<f32>,
        sample_type: LabSampleType,
    },
    /// Spectroradiometer point measurement
    PointSpectrumFile {
        file_path: String,
        format: SpectrumFormat,
        measurement_context: String,
    },
    /// Multi-temporal stack (same scene, multiple dates)
    TemporalStack {
        files: Vec<HyperspectralDataSource>,
        dates: Vec<String>,
    },
    /// Spectral library (reference spectra)
    SpectralLibrary {
        file_path: String,
        library_name: String,
        entry_count: u32,
    },
    /// Live stream from imaging spectrometer
    LiveStream { endpoint: String, sensor_type: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HSIFileFormat { ENVI, HDF4, HDF5, GeoTIFF, NetCDF, TIFF_Stack, BSQ, BIL, BIP, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpectrumFormat { ENVI_ASCII, CSV, ASD, SVC, FieldSpec, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultispectralBand {
    pub band_name: String,
    pub center_wavelength_nm: f32,
    pub bandwidth_nm: f32,
    pub file_path_or_index: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LabSampleType { SoilCrust, Mineral, PlantTissue, FoodProduct, Pharmaceutical, Textile, Polymer, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MaterialContext {
    Mineralogy, Vegetation, WaterQuality, Urban, Soil, Medical, Food, Custom(String)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UnmixingMethod { FCLS, UCLS, NCLS, SparseBayesian, NMF, VCA, NFINDR, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChemicalMappingMethod { LinearRegression, PLSR, SupportVectorRegression, NeuralNetwork, BandRatio, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AnomalyDetectionMethod { RXDetector, LocalRX, KernelRX, CBAD, LRX, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AtmosphericCorrectionMethod { FLAASH, QUAC, SCS, Empirical, DOS, ACORN, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtmosphericParams {
    pub aerosol_model: String,
    pub water_vapor_cm: f32,
    pub ozone_atm_cm: f32,
    pub elevation_m: f32,
    pub acquisition_date: String,
}

/// 2026-12-11: one empirical-line calibration target — the per-band radiance the sensor measured
/// over it and the per-band reflectance measured for it (both indexed like the cube's bands).
/// The empirical line fits, per band, reflectance = gain·radiance + offset by least squares over
/// these pairs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmpiricalLineTarget {
    pub name: String,
    pub radiance: Vec<f32>,
    pub reflectance: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClassifierType { SVM, RandomForest, MaximumLikelihood, SAM, SID, NeuralNetwork, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingSample {
    pub class_label: String,
    pub pixel_location: (u32, u32),
    pub spectrum: Vec<f32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SPECTRAL INDICES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpectralIndex {
    // Vegetation
    NDVI,           // Normalized Difference Vegetation Index
    EVI,            // Enhanced Vegetation Index
    SAVI,           // Soil Adjusted Vegetation Index
    LAI,            // Leaf Area Index
    PRI,            // Photochemical Reflectance Index
    SIPI,           // Structure Insensitive Pigment Index
    CRI,            // Carotenoid Reflectance Index
    NDRE,           // Red-Edge NDVI
    // Water
    NDWI,           // Normalized Difference Water Index
    MNDWI,          // Modified NDWI
    WRI,            // Water Ratio Index
    // Mineralogy
    ClayIndex,
    IronOxideIndex,
    CarbonateIndex,
    AluniteIndex,
    // Geology / soil
    NDSI,           // Normalized Difference Snow Index
    BSI,            // Bare Soil Index
    // Fire / burn
    NBR,            // Normalized Burn Ratio
    // Urban
    NDBI,           // Normalized Difference Built-Up Index
    // Custom
    Custom { name: String, formula: String },
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HyperspectralAnalysisResult {
    /// 2026-12-03: dated observations of the same scene, where the source states them
    #[serde(default)]
    pub temporal_observations: Vec<DatedObservation>,
    pub analysis_id: u64,

    // IMAGE PARAMETERS
    pub band_count: u32,
    pub spatial_width: u32,
    pub spatial_height: u32,
    pub wavelengths_nm: Vec<f32>,           // wavelength for each band
    pub spectral_range_nm: (f32, f32),
    pub spectral_resolution_nm: f32,
    pub spatial_resolution_m: f32,
    pub geo_extent: Option<[f64; 4]>,       // [min_lat, min_lon, max_lat, max_lon]
    pub coordinate_reference: String,
    pub sensor: Option<String>,
    pub acquisition_date: Option<String>,

    // SPECTRAL PRODUCTS
    pub spectral_signatures: Vec<SpectralSignature>,
    pub endmembers: Vec<Endmember>,         // pure material reference spectra
    pub unmixed_maps: Vec<UnmixedMap>,      // fractional abundance per material

    // MATERIAL IDENTIFICATION
    pub materials: Vec<MaterialComponent>,
    pub material_map: Option<MaterialMap>,

    // CHEMICAL COMPOSITION
    pub chemical_maps: Vec<ChemicalMap>,
    pub chemical_components: Vec<ChemicalComponent>,

    // BIOLOGICAL
    pub vegetation_indices: Vec<SpectralIndexResult>,
    pub vegetation_health: Option<VegetationHealthMap>,
    pub plant_stress_indicators: Vec<PlantStressIndicator>,

    // ANOMALIES
    pub anomaly_map: Option<AnomalyMap>,
    pub anomaly_pixels: Vec<AnomalyPixel>,

    // CLASSIFICATION
    pub land_cover_map: Option<LandCoverMap>,
    pub classified_classes: Vec<LandCoverClass>,

    // CALIBRATION
    pub atmospheric_correction_applied: bool,
    pub radiometric_correction_applied: bool,
    pub bad_band_mask: Vec<u32>,            // indices of bad bands

    // METADATA
    pub source_description: String,
    pub processing_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectralSignature {
    pub signature_id: u64,
    pub pixel_location: Option<(u32, u32)>,
    pub geo_location: Option<(f64, f64)>,
    pub wavelengths_nm: Vec<f32>,
    pub reflectance_values: Vec<f32>,       // dimensionless 0.0–1.0 (after correction)
    pub radiance_values: Option<Vec<f32>>,  // raw radiance (pre-correction)
    pub absorption_features: Vec<AbsorptionFeature>,
    pub identified_materials: Vec<String>,
    pub identified_chemicals: Vec<String>,
    pub classification_label: Option<String>,
    pub library_match: Option<LibraryMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AbsorptionFeature {
    pub feature_id: u64,
    pub center_wavelength_nm: f32,
    pub depth: f32,                         // 0.0–1.0 relative to continuum
    pub width_nm: f32,
    pub symmetry: f32,                      // 0=symmetric, positive=right-skewed
    pub associated_compound: Option<String>,
    pub molecular_bond: Option<String>,     // e.g., "O-H stretch", "C-H bend"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Endmember {
    pub endmember_id: u64,
    pub name: String,
    pub material_class: String,
    pub wavelengths_nm: Vec<f32>,
    pub reflectance: Vec<f32>,
    pub source: EndmemberSource,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EndmemberSource {
    #[default] Extracted,        // extracted from image (VCA, NFINDR, etc.)
    LibraryReference,            // from spectral library (USGS, ASTER, etc.)
    LabMeasured,                 // laboratory measurement
    UserProvided,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UnmixedMap {
    pub map_id: u64,
    pub endmember_id: u64,
    pub endmember_name: String,
    /// Fractional abundance 0.0–1.0 per pixel [row][col]
    pub abundance_grid: Vec<Vec<f32>>,
    pub mean_abundance: f32,
    pub max_abundance: f32,
    pub high_abundance_pixels: Vec<(u32, u32)>, // pixels with abundance > 0.5
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaterialComponent {
    pub material_id: u64,
    pub name: String,
    pub material_class: MaterialClass,
    /// 2026-12-03: absent when no unmixing measured it
    #[serde(default)]
    pub abundance_fraction: Option<f32>,            // 0.0–1.0 scene-wide
    pub pixel_count: u32,
    pub dominant_wavelength_nm: Option<f32>,
    pub key_absorption_features: Vec<AbsorptionFeature>,
    pub associated_chemicals: Vec<String>,
    pub geo_locations: Vec<(f64, f64)>,     // representative locations
    pub cross_modal_notes: Vec<String>,     // notes for cross-modal linking
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MaterialClass {
    #[default] Unknown,
    SilicateMinereal, OxideMinereal, CarbonateMinereal, SulfateMinereal, PhosphateMinereal,
    ClayMineral, Organic, Vegetation, Water, Ice, Snow, Urban, Soil,
    Polymer, Textile, Metal, Pharmaceutical, Food, CustomMaterial(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaterialMap {
    pub map_id: u64,
    pub width_pixels: u32,
    pub height_pixels: u32,
    /// Class index per pixel (maps to classified_classes)
    pub class_map: Vec<Vec<u16>>,
    pub class_labels: Vec<String>,
    pub overall_accuracy: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChemicalMap {
    pub map_id: u64,
    pub chemical_name: String,
    pub chemical_formula: Option<String>,
    pub unit: String,                       // e.g., "mg/L", "% dry weight"
    pub width_pixels: u32,
    pub height_pixels: u32,
    /// Concentration per pixel
    pub concentration_grid: Vec<Vec<f32>>,
    pub min_value: f32,
    pub max_value: f32,
    pub mean_value: f32,
    pub mapping_method: String,
    pub validation_r_squared: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChemicalComponent {
    pub component_id: u64,
    pub chemical_name: String,
    pub chemical_formula: Option<String>,
    pub cas_number: Option<String>,
    pub detection_wavelengths_nm: Vec<f32>,
    pub absorption_features: Vec<AbsorptionFeature>,
    pub estimated_concentration: Option<f32>,
    pub unit: Option<String>,
    pub geographic_distribution: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatedObservation {
    pub observation_id: u64,
    pub label: String,
    /// ISO 8601 date or date-time, as stated (ordered as text)
    pub acquired_at: String,
    /// the observation this one is stated to be a change from
    pub changed_from: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectralIndexResult {
    /// 2026-12-03: the vegetation health map this index assesses, where the producer states it
    #[serde(default)]
    pub health_map_id: Option<u64>,
    pub index_id: u64,
    pub index_type: String,
    pub mean_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    /// Index value per pixel [row][col]
    pub index_grid: Vec<Vec<f32>>,
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VegetationHealthMap {
    pub map_id: u64,
    pub overall_health_score: f32,          // 0.0 (poor) – 1.0 (excellent)
    pub stressed_fraction: f32,
    pub healthy_fraction: f32,
    pub senescent_fraction: f32,
    pub health_grid: Vec<Vec<f32>>,
    pub stress_causes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlantStressIndicator {
    /// 2026-12-03: the vegetation health map this stress sign belongs to, where stated
    #[serde(default)]
    pub health_map_id: Option<u64>,
    pub indicator_id: u64,
    pub stress_type: PlantStressType,
    pub wavelength_signature_nm: Vec<f32>,
    pub affected_area_fraction: f32,
    pub severity: StressSeverity,
    pub spatial_locations: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PlantStressType {
    #[default] Unknown, WaterStress, NitrogenDeficiency, ChlorophyllLoss,
    DiseaseInfection, PestDamage, HeavyMetalToxicity, FireDamage, Custom(String)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StressSeverity { #[default] None, Mild, Moderate, Severe, Critical }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnomalyMap {
    pub map_id: u64,
    pub method: String,
    pub threshold_sigma: f32,
    pub anomaly_count: u32,
    /// Anomaly score per pixel
    pub score_grid: Vec<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnomalyPixel {
    pub pixel_id: u64,
    pub pixel_location: (u32, u32),
    pub geo_location: Option<(f64, f64)>,
    pub anomaly_score: f32,
    pub spectrum: Vec<f32>,
    pub deviation_from_background: Vec<f32>,
    pub possible_cause: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LandCoverMap {
    pub map_id: u64,
    pub class_map: Vec<Vec<u16>>,
    pub overall_accuracy: Option<f32>,
    pub kappa_coefficient: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LandCoverClass {
    pub class_id: u16,
    pub label: String,
    pub pixel_count: u32,
    pub area_m2: f32,
    pub spectral_mean: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryMatch {
    pub library_name: String,
    pub matched_entry: String,
    pub match_score: f32,               // similarity metric (0.0–1.0)
    pub match_method: String,           // SAM, SID, Pearson, etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectralMeasurement {
    pub measurement_id: u64,
    pub pixel_location: (u32, u32),
    pub wavelengths_nm: Vec<f32>,
    pub values: Vec<f32>,
    pub timestamp: Option<f64>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HyperspectralNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] HyperspectralScene,      // root node — entire image dataset
    SpectralSignatureNode,              // spectral curve at a location
    EndmemberNode,                      // pure material reference spectrum
    UnmixedPixelNode,                   // sub-pixel fractional abundances
    MaterialComponentNode,              // identified material (scene-wide)
    ChemicalComponentNode,              // identified chemical
    ChemicalMapNode,                    // spatial chemical distribution
    AbsorptionFeatureNode,              // specific spectral absorption feature
    VegetationIndexNode,                // NDVI, EVI, etc.
    VegetationHealthNode,               // plant stress/health region
    AnomalyNode,                        // spectral anomaly pixel/region
    LandCoverClassNode,                 // classified land cover type
    SpectralLibraryEntry,               // reference from spectral library
    TemporalObservationNode,            // observation at a specific date
    GeographicRegionNode,               // spatial region in scene
    BandStatisticsNode,                 // per-band statistical summary
    PlantStressNode,                    // stress indicator region
    CrossModalMaterialRef,             // material cross-validated with another modality
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HyperspectralGraphNode {
    pub node_id: u64,
    pub node_type: HyperspectralNodeType,
    pub content: String,

    // SPECTRAL-SPECIFIC
    pub pixel_location: Option<(u32, u32)>,
    pub geo_location: Option<(f64, f64)>,
    pub dominant_wavelength_nm: Option<f32>,
    pub reflectance_mean: Option<f32>,
    pub band_count: Option<u32>,
    pub material_name: Option<String>,
    pub chemical_formula: Option<String>,
    pub abundance_fraction: Option<f32>,
    pub spectral_index_value: Option<f32>,
    pub anomaly_score: Option<f32>,
    pub spectral_id: Option<u64>,       // links to SpectralSignature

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
pub enum HyperspectralEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains,
    Precedes,
    PartOf,

    // ── HYPERSPECTRAL-SPECIFIC ──
    SpectralSignatureOf,                // signature belongs to material/location
    IndicatesChemicalComposition,       // signature indicates chemical presence
    UnmixesTo,                          // pixel unmixes to endmember fractions
    MatchesEndmember,                   // signature matches library endmember
    AbsorptionFeatureOf,               // absorption feature belongs to signature
    AnomalousRelativeTo,                // anomaly is relative to background
    SimilarSpectralCurve,               // spectrally similar signatures
    TemporalChangeFrom,                 // change detected relative to prior date
    SpatiallyAdjacentTo,               // neighbor pixels
    ClassifiedAs,                       // pixel/region classified as class
    VegetationIndexOf,                 // index applies to region
    StressIndicatorOf,                 // stress found in this region

    // ── CROSS-MODAL ──
    /// Links chemical component → chemistry graph (106)
    ChemicallyLinkedToGraph,
    /// Links vegetation/biology node → biology graph (111)
    LinkedToVegetationBiology,
    /// Links material surface → 3D geometry node (109)
    MaterialOnSurface3D,
    /// Links thermal emissivity → thermal node (114)
    EmissivityCorrelatesWithThermal,
    /// Links material signature → radar material signature (124)
    MaterialCrossValidatedWithRadar,
    /// Links seafloor material → sonar signature (125)
    MaterialCrossValidatedWithSonar,
    /// Links protein/tissue → proteomics node (112)
    TissueLinkedToProteomics,

    // ── UNIVERSAL SEMANTIC (Section B.1) ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HyperspectralGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: HyperspectralEdgeType,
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
pub struct HyperspectralGraph {
    pub graph_id: u64,
    pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<HyperspectralGraphNode>,
    pub edges: Vec<HyperspectralGraphEdge>,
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
pub enum HyperspectralGraphQuery {
    NodeDetail { node_id: u64 },
    MaterialsByClass { material_class: String },
    ChemicalComponents,
    AnomalyPixels { min_score: f32 },
    VegetationStressAreas,
    SpectralSignaturesInRegion { pixel_x_min: u32, pixel_x_max: u32, pixel_y_min: u32, pixel_y_max: u32 },
    EndmemberLibrary,
    CrossModalLinks { node_id: u64 },
    AGIActivity,
    AllNodes,
    AllEdges,
}

// ─────────────────────────────────────────────────────────────────────────────
// SEMANTIC HOOKS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HyperspectralSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

// ─────────────────────────────────────────────────────────────────────────────
// EXPORT / DISPLAY TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HyperspectralExportFormat {
    GeoTIFF,                // single band or RGB composite
    ENVI,                   // hyperspectral cube
    HDF5,                   // scientific arrays
    NetCDF,                 // scientific standard
    CSV,                    // material/chemical tables
    Shapefile,              // vector features
    GeoJSON,                // anomalies/materials as features
    ASTER_Library,          // spectral library format
    Custom(String),
    // 2026-12-05: plain views of the STORED graph — written (every node and edge). The formats above need the cube, its bands or spectra the graph does not hold.
    GraphML,
    Cytoscape_JSON,
    TSV_Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HyperspectralDisplayMode {
    RGBComposite,           // 3-band false-color composite
    SingleBand,             // single wavelength band
    SpectralCurveViewer,    // per-pixel spectral curve
    MaterialMap,            // material classification overlay
    ChemicalConcentration,  // chemical abundance heatmap
    AnomalyMap,             // anomaly score heatmap
    BandSelector,           // interactive band picker
    UnmixingFractions,      // endmember abundance maps
    VegetationIndex,        // NDVI etc. visualization
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HyperspectralOperation {
    ComputeAllIndices,
    UpdateMaterialMap,
    CrossValidateWithChemistry { chem_graph_id: u64 },
    CrossValidateWithRadar { radar_graph_id: u64 },
    ExportMaterialReport,
    RefineAnomalyDetection { method: AnomalyDetectionMethod },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HyperspectralModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<serde_json::Value>,
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<HyperspectralGraph>,
    pub analysis: Option<HyperspectralAnalysisResult>,
    pub unmixing_result: Option<Vec<UnmixedMap>>,
    pub material_identification: Option<MaterialComponent>,
    pub chemical_map: Option<ChemicalMap>,
    pub anomaly_map: Option<AnomalyMap>,
    pub spectral_index: Option<SpectralIndexResult>,
    pub land_cover_map: Option<LandCoverMap>,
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
pub enum ProvisionalStatus {
    #[default] Planned, Generating, Generated, Validated, Finalized, Failed, RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionNote {
    pub version: u32, pub note: String,
    pub step_index: Option<u32>, pub timestamp: String, pub change_type: ChangeType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType {
    #[default] Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default] Unknown,
    DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64), DerivedFromFile(String),
    DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType {
    #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition {
    pub from: GraphStateType, pub to: GraphStateType,
    pub timestamp: String, pub triggered_by_step: Option<u32>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR
// ─────────────────────────────────────────────────────────────────────────────

struct PipelineExecutor {
    zsei_path: String,
    prompt_pipeline_path: String,
}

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

impl HasNodeIdKeywords for HyperspectralGraphNode {
    fn nid(&self) -> u64 { self.node_id }
    fn kw(&mut self) -> &mut Vec<String> { &mut self.keywords }
}
impl HasEdgeEndsDebug for HyperspectralGraphEdge {
    fn ends(&self) -> (u64, u64) { (self.from_node, self.to_node) }
    fn type_name(&self) -> String { format!("{:?}", self.edge_type) }
}

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({
            "action": "Prompt","call_site":"hyperspectral:llm_zero_shot", "prompt": prompt, "max_tokens": max_tokens,
            "temperature": 0.05, "system_prompt": "Hyperspectral analysis. Return only valid JSON."
        });
        let output = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output().map_err(|e| format!("LLM failed: {}", e));
        let call_result: Result<serde_json::Value, String> = output.and_then(|o| {
            serde_json::from_slice(&o.stdout).map_err(|e| format!("Parse failed: {}", e))
        });
        capture::capture_zero_shot_call("hyperspectral", "llm_zero_shot", prompt, &call_result);
        let result = call_result?;
        result["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/hyperspectral_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, graph: &HyperspectralGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/hyperspectral_{}.json", graph.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/hsi_graph_{}.json", self.zsei_path, graph.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/hyperspectral_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, graph_id: u64) -> Result<HyperspectralGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/hyperspectral_{}.json", graph_id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/hsi_graph_{}.json", self.zsei_path, graph_id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", graph_id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
    }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }

    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    async fn identify_materials_from_signatures(&self, sigs: &[SpectralSignature]) -> Vec<(u64, Vec<String>, Vec<String>)> {

        if sigs.is_empty() { return vec![]; }

                let sig_list: Vec<serde_json::Value> = sigs.iter().map(|s| serde_json::json!({
                    "signature_id": s.signature_id,
                    "band_count": s.reflectance_values.len(),
                    "absorption_feature_count": s.absorption_features.len(),
                    "absorption_centers_nm": s.absorption_features.iter().map(|f| f.center_wavelength_nm).collect::<Vec<_>>(),
                    "absorption_depths": s.absorption_features.iter().map(|f| f.depth).collect::<Vec<_>>(),
                    "reflectance_max": s.reflectance_values.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
                    "reflectance_mean": if s.reflectance_values.is_empty() { 0.0 } else {
                        s.reflectance_values.iter().sum::<f32>() / s.reflectance_values.len() as f32
                    },
                    "wavelength_range_nm": [
                        s.wavelengths_nm.first().copied().unwrap_or(400.0),
                        s.wavelengths_nm.last().copied().unwrap_or(2500.0),
                    ],
                })).collect();
                // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
                // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
                // one answer of the shape the prompt requests (81 tokens by the shared estimator on a representative row), plus half as much again
                let reply_item_tokens: usize = 128;
                // the prompt with no items in it is what each batch is charged for; the same text renders every batch
                let render = |list_json: &str| format!(r#"
        Identify materials and chemicals from these hyperspectral spectral signatures.
        Each signature includes absorption feature center wavelengths and depths which
        are diagnostic of specific compounds (e.g., O-H at 1400/1900nm → water/hydroxyl,
        C-H at 2300nm → organics, Fe2+ at 900nm → iron minerals, chlorophyll red-edge → vegetation).

        Signatures:
        {list_json}

        Return ONLY valid JSON array — one entry per signature:
        [{{
          "signature_id": N,
          "identified_materials": ["material1", "material2"],
          "identified_chemicals": ["compound1", "compound2"],
          "material_class": "SilicateMinereal|OxideMinereal|CarbonateMinereal|ClayMineral|Organic|Vegetation|Water|Soil|Urban|Unknown",
          "key_absorption_assignments": [{{"wavelength_nm": 1400.0, "compound": "O-H stretch", "bond": "hydroxyl"}}]
        }}]"#);
                // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
                let fit = window_batch::first_batch_len_with_reply(&sig_list, &render(""), reply_item_tokens, |v| v.to_string());
                if fit < sigs.len() {
                    let mut out = Box::pin(self.identify_materials_from_signatures(&sigs[..fit])).await;
                    out.extend(Box::pin(self.identify_materials_from_signatures(&sigs[fit..])).await);
                    return out;
                }

                let prompt = render(&serde_json::to_string_pretty(&sig_list).unwrap_or_default());
                match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(sig_list.len(), reply_item_tokens)).await {
                    Ok(raw) => {
                        let json_str = Self::extract_json_array(&raw);
                        (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                                // an answer for this batch: it parses and names something
                                Ok(rows) if !rows.is_empty() || sigs.len() == 1 => rows,
                                // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                                // split and asked again, down to one item — never an empty answer for many items
                                _ if sigs.len() > 1 => {
                                    let mid = sigs.len() / 2;
                                    let mut both = Box::pin(self.identify_materials_from_signatures(&sigs[..mid])).await;
                                    both.extend(Box::pin(self.identify_materials_from_signatures(&sigs[mid..])).await);
                                    return both;
                                }
                                _ => Vec::new(),
                        })
                            .into_iter()
                            .filter_map(|v| {
                                let id = v["signature_id"].as_u64()?;
                                let materials: Vec<String> = v["identified_materials"].as_array()
                                    .map(|arr| arr.iter().filter_map(|m| m.as_str().map(String::from)).collect())
                                    .unwrap_or_default();
                                let chemicals: Vec<String> = v["identified_chemicals"].as_array()
                                    .map(|arr| arr.iter().filter_map(|c| c.as_str().map(String::from)).collect())
                                    .unwrap_or_default();
                                Some((id, materials, chemicals))
                            })
                            .collect()
                    }
                    Err(_) => vec![],
                }
            }

            /// 2026-12-01 (measurement belongs in the modality engine; never cut): WAS a model asked to "identify absorption features" from 20
            /// evenly-spaced samples of the spectrum (every other band cut), with depth / width / symmetry defaulted (0.0 / 20 nm / 0.0) when the
            /// reply omitted them — invented measurements. NOW the features are MEASURED on the FULL spectrum (`measure_absorption_features`:
            /// convex-hull continuum removal, one feature per hull gap, depth / width at half depth / symmetry), and the model only ATTRIBUTES a
            /// compound + bond to each measured feature (identification is a judgement; the numbers are not). An unattributed feature keeps
            /// its measurement with compound / bond absent.
            async fn infer_absorption_features(&self, spectrum: &[f32], wavelengths: &[f32]) -> Vec<AbsorptionFeature> {
                let mut features = measure_absorption_features(spectrum, wavelengths);
                if features.is_empty() { return features; }
                let items: Vec<serde_json::Value> = features.iter().map(|f| serde_json::json!({
                    "feature_id": f.feature_id, "center_wavelength_nm": f.center_wavelength_nm,
                    "depth": f.depth, "width_nm": f.width_nm, "symmetry": f.symmetry,
                })).collect();
                // 2026-12-05 (register step 0): each batch fits the reading window INCLUDING its answers — one answer per feature at
                // ABSORPTION_REPLY_ITEM_TOKENS — and each call sends the budget of its own batch (it was a fixed 600 + 1024 and 600 before,
                // whatever the model's window)
                let scaffold = Self::absorption_attribution_prompt("");
                for r in window_batch::batches_with_reply(&items, &scaffold, Self::ABSORPTION_REPLY_ITEM_TOKENS, |v| v.to_string()) {
                    for v in self.attribute_absorption_features(&items[r]).await {
                        let Some(id) = v["feature_id"].as_u64() else { continue };
                        if let Some(f) = features.iter_mut().find(|f| f.feature_id == id) {
                            f.associated_compound = v["associated_compound"].as_str().map(String::from);
                            f.molecular_bond = v["molecular_bond"].as_str().map(String::from);
                        }
                    }
                }
                features
            }

            /// One answer of the shape the prompt requests (`{"feature_id": 12, "associated_compound": "Water", "molecular_bond": "O-H stretch"}`
            /// — 21 tokens by the shared estimator), plus half as much again.
            const ABSORPTION_REPLY_ITEM_TOKENS: usize = 40;

            /// The attribution prompt over a list of measured features. `""` gives the prompt with no features — its scaffold.
            fn absorption_attribution_prompt(list_json: &str) -> String {
                format!(r#"
        These absorption features were MEASURED on a reflectance spectrum (continuum-removed; depth 0–1 relative to the continuum).
        For each feature, name the compound and molecular bond it most likely belongs to, or leave both null when none fits.
        Known absorption features by material:
        - Water/hydroxyl: 1400nm, 1900nm, 2200nm (O-H stretch/bend)
        - Carbonates: 2300nm, 2350nm (CO3 stretch)
        - Clays/micas: 2200nm, 2350nm (Al-OH, Mg-OH)
        - Iron oxides: 850–950nm (Fe2+/Fe3+)
        - Chlorophyll: 670–680nm (red absorption), 720nm (red-edge)
        - Organics/hydrocarbons: 1700nm, 2300nm (C-H bend)
        - Sulfates: 2400nm, 2480nm (S-O stretch)

        Measured features:
        {list_json}

        Return ONLY valid JSON array:
        [{{"feature_id": N, "associated_compound": "Water" | null, "molecular_bond": "O-H stretch" | null}}]"#)
            }

            /// The model's attribution of one batch of measured features. A reply that does not parse, or names nothing, for more than one
            /// feature is not an answer: the attempt is captured under this site's name and the batch is split and asked again, down to one
            /// feature — which then keeps its measurement unattributed (absent, never guessed).
            async fn attribute_absorption_features(&self, items: &[serde_json::Value]) -> Vec<serde_json::Value> {
                let prompt = Self::absorption_attribution_prompt(&serde_json::to_string_pretty(items).unwrap_or_default());
                let Ok(raw) = self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(items.len(), Self::ABSORPTION_REPLY_ITEM_TOKENS)).await else { return Vec::new() };
                let json_str = Self::extract_json_array(&raw);
                match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    Ok(rows) if !rows.is_empty() || items.len() == 1 => rows,
                    _ if items.len() > 1 => {
                        let mid = items.len() / 2;
                        let mut both = Box::pin(self.attribute_absorption_features(&items[..mid])).await;
                        both.extend(Box::pin(self.attribute_absorption_features(&items[mid..])).await);
                        both
                    }
                    _ => Vec::new(),
                }
            }

            async fn infer_semantic_relationships(
                &self,
                nodes: &[HyperspectralGraphNode],
            ) -> Vec<(u64, u64, HyperspectralEdgeType, String)> {
                self.infer_semantic_relationships_validated(nodes).await.0
            }

            async fn infer_semantic_relationships_validated(&self, nodes: &[HyperspectralGraphNode]) -> (Vec<(u64, u64, HyperspectralEdgeType, String)>, semantic_relations::Validated) {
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
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(
                &self,
                nodes: &[HyperspectralGraphNode],
            ) -> (Vec<(u64, u64, HyperspectralEdgeType, String)>, semantic_relations::Validated) {
                if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }

                let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
                    "node_id": n.node_id,
                    "type": format!("{:?}", n.node_type),
                    "content": n.content.to_string(),
                    "material": n.material_name,
                    "chemical": n.chemical_formula,
                    "wavelength_nm": n.dominant_wavelength_nm,
                    "abundance": n.abundance_fraction,
                })).collect();

                let prompt = format!(r#"
        Identify semantic relationships between these hyperspectral graph nodes that are not yet captured structurally.

        Nodes:
        {}

        Available relationship types:
        SpectralSignatureOf, IndicatesChemicalComposition, UnmixesTo, MatchesEndmember,
        AbsorptionFeatureOf, AnomalousRelativeTo, SimilarSpectralCurve, ClassifiedAs,
        VegetationIndexOf, StressIndicatorOf, Affects, CausedBy, Enables, Prevents,
        TemporalPrecedes, DerivedFrom, PartOf, FunctionalRole, InstanceOf

        Also give each item "relation" (one of: {}) and "evidence" (a phrase copied exactly from the content of one of the two nodes).

        Return ONLY valid JSON array:
        [{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief explanation", "relation": "RelationName", "evidence": "exact phrase"}}]"#,
                    serde_json::to_string_pretty(&node_list).unwrap_or_default(),
                    semantic_relations::ZSEI_RELATIONS.join(", ")
                );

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
                        let accepted = Self::accepted_edge_keys(&validated);
                        let legacy: Vec<(u64, u64, HyperspectralEdgeType, String)> = items.iter()
                            .filter_map(|v| {
                                let from = v["from_node_id"].as_u64()?;
                                let to = v["to_node_id"].as_u64()?;
                                let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                                if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                                let etype = map_hsi_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                                let reason = v["reason"].as_str().unwrap_or("").to_string();
                                Some((from, to, etype, reason))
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

            async fn infer_chemical_components_from_analysis(&self, analysis: &HyperspectralAnalysisResult) -> Vec<String> {
                if analysis.spectral_signatures.is_empty() { return vec![]; }

                let all_features: Vec<serde_json::Value> = analysis.spectral_signatures.iter()
                    .flat_map(|s| s.absorption_features.iter().map(|f| serde_json::json!({
                        "wavelength_nm": f.center_wavelength_nm,
                        "depth": f.depth,
                        "compound": f.associated_compound,
                        "bond": f.molecular_bond,
                    })))
                    .map(|v| v.to_string())
                    .collect::<std::collections::HashSet<String>>()   // deduplicate by string repr
                    .into_iter()
                    .map(|s| serde_json::from_str::<serde_json::Value>(&s).unwrap_or(serde_json::Value::Null))
                    .collect();

                let prompt = format!(r#"
        Based on these spectral absorption features detected across a hyperspectral scene,
        list the distinct chemical compounds or material groups that are present.

        Absorption features observed:
        {}

        Scene context: band range {}–{}nm, {} signatures analyzed.

        Return ONLY a valid JSON array of strings:
        ["compound1", "compound2", ...]"#,
                    serde_json::to_string_pretty(&all_features[..all_features.len().min(30)]).unwrap_or_default(),
                    analysis.spectral_range_nm.0, analysis.spectral_range_nm.1,
                    analysis.spectral_signatures.len()
                );

                match self.llm_zero_shot(&prompt, 300).await {
                    Ok(raw) => {
                        let json_str = Self::extract_json_array(&raw);
                        serde_json::from_str::<Vec<String>>(&json_str).unwrap_or_default()
                    }
                    Err(_) => vec![],
                }
            }

            fn compute_spectral_index_value(
                wavelengths: &[f32],
                reflectance: &[f32],
                index: &SpectralIndex,
            ) -> Option<f32> {
                // Helper: get reflectance at the nearest wavelength
                let band_at = |target_nm: f32| -> Option<f32> {
                    let idx = wavelengths.iter()
                        .enumerate()
                        .min_by(|(_, &a), (_, &b)| {
                            (a - target_nm).abs().partial_cmp(&(b - target_nm).abs())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })?
                        .0;
                    reflectance.get(idx).copied()
                };

                match index {
                    SpectralIndex::NDVI => {
                        let nir = band_at(842.0)?;
                        let red = band_at(665.0)?;
                        if (nir + red).abs() < 1e-6 { None } else { Some((nir - red) / (nir + red)) }
                    }
                    SpectralIndex::EVI => {
                        let nir  = band_at(842.0)?;
                        let red  = band_at(665.0)?;
                        let blue = band_at(490.0)?;
                        let denom = nir + 6.0 * red - 7.5 * blue + 1.0;
                        if denom.abs() < 1e-6 { None } else { Some(2.5 * (nir - red) / denom) }
                    }
                    SpectralIndex::SAVI => {
                        let nir = band_at(842.0)?;
                        let red = band_at(665.0)?;
                        let l = 0.5; // soil brightness correction factor
                        Some((1.0 + l) * (nir - red) / (nir + red + l))
                    }
                    SpectralIndex::NDWI => {
                        let green = band_at(560.0)?;
                        let nir   = band_at(842.0)?;
                        if (green + nir).abs() < 1e-6 { None } else { Some((green - nir) / (green + nir)) }
                    }
                    SpectralIndex::MNDWI => {
                        let green = band_at(560.0)?;
                        let swir  = band_at(1610.0)?;
                        if (green + swir).abs() < 1e-6 { None } else { Some((green - swir) / (green + swir)) }
                    }
                    SpectralIndex::NDRE => {
                        let nir      = band_at(842.0)?;
                        let red_edge = band_at(705.0)?;
                        if (nir + red_edge).abs() < 1e-6 { None } else { Some((nir - red_edge) / (nir + red_edge)) }
                    }
                    SpectralIndex::PRI => {
                        let r531 = band_at(531.0)?;
                        let r570 = band_at(570.0)?;
                        if (r531 + r570).abs() < 1e-6 { None } else { Some((r531 - r570) / (r531 + r570)) }
                    }
                    SpectralIndex::NDSI => {
                        let green = band_at(560.0)?;
                        let swir  = band_at(1610.0)?;
                        if (green + swir).abs() < 1e-6 { None } else { Some((green - swir) / (green + swir)) }
                    }
                    SpectralIndex::BSI => {
                        let blue = band_at(490.0)?;
                        let red  = band_at(665.0)?;
                        let nir  = band_at(842.0)?;
                        let swir = band_at(1610.0)?;
                        Some(((swir + red) - (nir + blue)) / ((swir + red) + (nir + blue) + 1e-6))
                    }
                    SpectralIndex::NBR => {
                        let nir  = band_at(842.0)?;
                        let swir = band_at(2190.0)?;
                        if (nir + swir).abs() < 1e-6 { None } else { Some((nir - swir) / (nir + swir)) }
                    }
                    SpectralIndex::NDBI => {
                        let swir = band_at(1610.0)?;
                        let nir  = band_at(842.0)?;
                        if (swir + nir).abs() < 1e-6 { None } else { Some((swir - nir) / (swir + nir)) }
                    }
                    SpectralIndex::ClayIndex => {
                        let r2200 = band_at(2200.0)?;
                        let r2100 = band_at(2100.0)?;
                        if r2100.abs() < 1e-6 { None } else { Some(r2200 / r2100) }
                    }
                    SpectralIndex::IronOxideIndex => {
                        let red = band_at(665.0)?;
                        let blue = band_at(490.0)?;
                        if blue.abs() < 1e-6 { None } else { Some(red / blue) }
                    }
                    SpectralIndex::CarbonateIndex => {
                        let r2340 = band_at(2340.0)?;
                        let r2200 = band_at(2200.0)?;
                        if r2200.abs() < 1e-6 { None } else { Some(r2340 / r2200) }
                    }
                    SpectralIndex::AluniteIndex => {
                        let r2200 = band_at(2200.0)?;
                        let r1750 = band_at(1750.0)?;
                        if r1750.abs() < 1e-6 { None } else { Some(r2200 / r1750) }
                    }
                    SpectralIndex::LAI | SpectralIndex::SIPI | SpectralIndex::CRI | SpectralIndex::WRI => {
                        // Complex indices: use NDVI-based proxy
                        let nir = band_at(842.0)?;
                        let red = band_at(665.0)?;
                        let ndvi = if (nir + red).abs() > 1e-6 { (nir - red) / (nir + red) } else { 0.0 };
                        Some(ndvi) // normalized difference (nir-red)/(nir+red), unscaled
                    }
                    SpectralIndex::Custom { formula, .. } => {
                        // Custom band math is NOT evaluated here (no formula parser): the index is ABSENT, never a made-up 0.0
                        None
                    }
                }
            }
        }

        fn map_hsi_edge_str(s: &str) -> HyperspectralEdgeType {
            match s {
                "SpectralSignatureOf"            => HyperspectralEdgeType::SpectralSignatureOf,
                "IndicatesChemicalComposition"   => HyperspectralEdgeType::IndicatesChemicalComposition,
                "UnmixesTo"                      => HyperspectralEdgeType::UnmixesTo,
                "MatchesEndmember"               => HyperspectralEdgeType::MatchesEndmember,
                "AbsorptionFeatureOf"            => HyperspectralEdgeType::AbsorptionFeatureOf,
                "AnomalousRelativeTo"            => HyperspectralEdgeType::AnomalousRelativeTo,
                "SimilarSpectralCurve"           => HyperspectralEdgeType::SimilarSpectralCurve,
                "TemporalChangeFrom"             => HyperspectralEdgeType::TemporalChangeFrom,
                "SpatiallyAdjacentTo"            => HyperspectralEdgeType::SpatiallyAdjacentTo,
                "ClassifiedAs"                   => HyperspectralEdgeType::ClassifiedAs,
                "VegetationIndexOf"              => HyperspectralEdgeType::VegetationIndexOf,
                "StressIndicatorOf"              => HyperspectralEdgeType::StressIndicatorOf,
                "ChemicallyLinkedToGraph"        => HyperspectralEdgeType::ChemicallyLinkedToGraph,
                "LinkedToVegetationBiology"      => HyperspectralEdgeType::LinkedToVegetationBiology,
                "MaterialOnSurface3D"            => HyperspectralEdgeType::MaterialOnSurface3D,
                "EmissivityCorrelatesWithThermal"=> HyperspectralEdgeType::EmissivityCorrelatesWithThermal,
                "MaterialCrossValidatedWithRadar"=> HyperspectralEdgeType::MaterialCrossValidatedWithRadar,
                "MaterialCrossValidatedWithSonar"=> HyperspectralEdgeType::MaterialCrossValidatedWithSonar,
                "TissueLinkedToProteomics"       => HyperspectralEdgeType::TissueLinkedToProteomics,
                "Affects"         => HyperspectralEdgeType::Affects,
                "Implies"         => HyperspectralEdgeType::Implies,
                "CausedBy"        => HyperspectralEdgeType::CausedBy,
                "Enables"         => HyperspectralEdgeType::Enables,
                "Prevents"        => HyperspectralEdgeType::Prevents,
                "TemporalPrecedes"=> HyperspectralEdgeType::TemporalPrecedes,
                "TemporalFollows" => HyperspectralEdgeType::TemporalFollows,
                "DerivedFrom"     => HyperspectralEdgeType::DerivedFrom,
                "VersionOf"       => HyperspectralEdgeType::VersionOf,
                "PartOf"          => HyperspectralEdgeType::PartOf,
                "FunctionalRole"  => HyperspectralEdgeType::FunctionalRole,
                "InstanceOf"      => HyperspectralEdgeType::InstanceOf,
                _                 => HyperspectralEdgeType::Affects,
            }
        }

        // ─────────────────────────────────────────────────────────────────────────────
        // GRAPH CREATION
        // ─────────────────────────────────────────────────────────────────────────────

        /// POST /zsei/query helper — same contract the other modality pipelines
        /// use: envelope `{query, session_token}`, success-gated, inner `result`.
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


        async fn persist_hyperspectral_graph(graph: &mut HyperspectralGraph) -> Result<(), String> {
            drop_self_loops_pending(&mut graph.nodes, &mut graph.edges);
            let keywords: Vec<String> = {
                let mut k: Vec<String> = graph.nodes.iter()
                    .flat_map(|n| n.keywords.iter().cloned())
                    .collect();
                k.sort(); k.dedup();
                if k.is_empty() { k.push("hyperspectral".to_string()); }
                // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
                k
            };
            let name = format!("Hyperspectral graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let container = serde_json::json!({
                "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
                "local_state": {
                    "metadata": {"container_type": "ModalityGraph", "modality": "Unknown", "created_at": now,
                        "updated_at": now, "provenance": "hyperspectral-pipeline", "permissions": 0, "owner_id": 0,
                        "name": name, "materialized_path": null},
                    "context": {"categories": [], "methodologies": [], "keywords": keywords,
                        "topics": ["hyperspectral"], "relationships": [], "learned_associations": [], "embedding": null},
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
            let rel = format!("graphs/hyperspectral_{}.json", new_id);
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

        /// An ENVI spectral library as an analysis: one signature per named spectrum, its name as the classification label the library states.
        fn spectral_library_analysis(executor: &PipelineExecutor, hdr_path: &str, h: &real::Header) -> Result<HyperspectralAnalysisResult, String> {
            let stem = hdr_path.trim_end_matches(".hdr").trim_end_matches(".HDR").to_string();
            let data_path = ["", ".sli", ".dat"].iter().map(|e| format!("{stem}{e}")).find(|p| p != hdr_path && std::path::Path::new(p).is_file()).ok_or("the library's data file (.sli) is not next to the header")?;
            let bytes = std::fs::read(&data_path).map_err(|e| format!("cannot read {data_path}: {e}"))?;
            let (spectra, notes) = real::library_spectra(h, &bytes)?;
            if spectra.is_empty() { return Err(format!("no spectrum could be taken: {}", notes.join("; "))); }
            let unit = h.wavelength_units.to_lowercase();
            let to_nm = if unit.starts_with("micro") || unit == "um" || unit == "µm" { 1000.0 } else { 1.0 };
            let wavelengths: Vec<f32> = h.wavelengths.iter().map(|w| (w * to_nm) as f32).collect();
            let spectral_signatures: Vec<SpectralSignature> = spectra.into_iter().enumerate().map(|(i, (name, values))| SpectralSignature {
                signature_id: i as u64 + 1, pixel_location: None, geo_location: None, wavelengths_nm: wavelengths.clone(), reflectance_values: values.into_iter().map(|v| v as f32).collect(),
                radiance_values: None, absorption_features: Vec::new(), identified_materials: Vec::new(), identified_chemicals: Vec::new(), classification_label: Some(name), library_match: None,
            }).collect();
            let mut analysis = HyperspectralAnalysisResult { analysis_id: executor.generate_id(), band_count: h.samples as u32, wavelengths_nm: wavelengths.clone(), spectral_signatures, source_description: format!("ENVI spectral library {hdr_path}"), ..Default::default() };
            analysis.spectral_range_nm = (wavelengths.iter().cloned().fold(f32::INFINITY, f32::min), wavelengths.iter().cloned().fold(f32::NEG_INFINITY, f32::max));
            if !notes.is_empty() { analysis.source_description.push_str(&format!(" ({})", notes.join("; "))); }
            Ok(analysis)
        }

        async fn create_graph(
            executor: &PipelineExecutor,
            analysis: HyperspectralAnalysisResult,
            project_id: u64,
            run_judge: bool,
        ) -> HyperspectralModalityOutput {
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let supplied = supplied_records::records(&analysis, &["acquisition_date", "bad_band_mask", "chemical_maps", "classified_classes"]);
            let graph_id = executor.generate_id();
            let now = executor.now_iso8601();
            let mut nodes: Vec<HyperspectralGraphNode> = Vec::new();
            let mut edges: Vec<HyperspectralGraphEdge> = Vec::new();
            let mut node_id: u64 = 1;
            let mut edge_id: u64 = 1;

            // ── ROOT NODE ──
            let root_id = node_id;
            nodes.push(HyperspectralGraphNode {
                node_id: root_id,
                node_type: HyperspectralNodeType::HyperspectralScene,
                content: format!(
                    "HSI scene: {}×{}px {}bands {}–{}nm sensor={:?} sigs={} materials={} chemicals={}",
                    analysis.spatial_width, analysis.spatial_height, analysis.band_count,
                    analysis.spectral_range_nm.0, analysis.spectral_range_nm.1,
                    analysis.sensor,
                    analysis.spectral_signatures.len(),
                    analysis.materials.len(),
                    analysis.chemical_components.len(),
                ),
                band_count: Some(analysis.band_count),
                dominant_wavelength_nm: Some((analysis.spectral_range_nm.0 + analysis.spectral_range_nm.1) / 2.0),
                materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}", project_id, graph_id)),
                provisional: false,
                provisional_status: ProvisionalStatus::Finalized,
                version: 1,
                version_notes: vec![VersionNote {
                    version: 1, note: "Initial graph creation".into(),
                    step_index: None, timestamp: now.clone(), change_type: ChangeType::Created,
                }],
                keywords: vec!["hyperspectral".into(), "spectral".into(),
                    analysis.sensor.clone().unwrap_or_else(|| "unknown_sensor".into())],
                hotness_score: 0.0,
                ..Default::default()
            });
            node_id += 1;

            // ── ENDMEMBER NODES ──
            let endmember_node_ids: Vec<(u64, u64)> = analysis.endmembers.iter().map(|em| {
                let emid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: emid,
                    node_type: HyperspectralNodeType::EndmemberNode,
                    content: format!("Endmember: {} class={} source={:?} bands={}",
                        em.name, em.material_class, em.source, em.wavelengths_nm.len()),
                    material_name: Some(em.name.clone()),
                    band_count: Some(em.wavelengths_nm.len() as u32),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Endmember/{}", project_id, graph_id, em.endmember_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["endmember".into(), em.material_class.clone(), em.name.to_lowercase()],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: emid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
                (em.endmember_id, emid)
            }).collect();

            // ── MATERIAL COMPONENT NODES ──
            let material_node_ids: Vec<(u64, u64)> = analysis.materials.iter().map(|mat| {
                let mid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: mid,
                    node_type: HyperspectralNodeType::MaterialComponentNode,
                    content: format!("Material: {} ({:?}) abundance={:?} pixels={}",
                        mat.name, mat.material_class, mat.abundance_fraction, mat.pixel_count),
                    material_name: Some(mat.name.clone()),
                    abundance_fraction: mat.abundance_fraction,
                    dominant_wavelength_nm: mat.dominant_wavelength_nm,
                    geo_location: mat.geo_locations.first().copied(),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Material/{}", project_id, graph_id, mat.material_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: {
                        let mut kw = vec!["material".into(), mat.name.to_lowercase()];
                        kw.extend(mat.associated_chemicals.iter().map(|c| c.to_lowercase()));
                        kw
                    },
                    hotness_score: 0.0,
                    embedding_hint: Some(format!("material: {} class: {:?}", mat.name, mat.material_class)),
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: mid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
                // pattern as 3D/main.rs's first real producer): best-effort
                // report of this real material node as it's connected.
                {
                    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
                    let pid = project_id;
                    let gid = graph_id;
                    let nid = mid;
                    let rid = root_id;
                    tokio::spawn(async move {
                        let client = reqwest::Client::new();
                        let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                            .json(&serde_json::json!({
                                "project_id": pid,
                                "modality": "hyperspectral",
                                "graph_id": gid,
                                "node_id": nid,
                                "related_node_id": rid,
                                "node_type": "MaterialComponentNode",
                                "operation": "node_created",
                            }))
                            .timeout(std::time::Duration::from_secs(2))
                            .send().await;
                    });
                }
                edge_id += 1; node_id += 1;
                (mat.material_id, mid)
            }).collect();

            // ── SPECTRAL SIGNATURE NODES ──
            let sig_node_ids: Vec<(u64, u64)> = analysis.spectral_signatures.iter().map(   /* 2026-11-26: every signature (the 200 cap removed) */|sig| {
                let sid = node_id;
                let mean_r = if sig.reflectance_values.is_empty() { 0.0 }
                    else { sig.reflectance_values.iter().sum::<f32>() / sig.reflectance_values.len() as f32 };

                nodes.push(HyperspectralGraphNode {
                    node_id: sid,
                    node_type: HyperspectralNodeType::SpectralSignatureNode,
                    content: format!("Spectral sig: bands={} mean_r={:.3} features={} materials={:?}",
                        sig.reflectance_values.len(), mean_r,
                        sig.absorption_features.len(),
                        sig.identified_materials.first().map(|s| s.as_str()).unwrap_or("unknown")),
                    pixel_location: sig.pixel_location,
                    geo_location: sig.geo_location,
                    reflectance_mean: Some(mean_r),
                    band_count: Some(sig.reflectance_values.len() as u32),
                    spectral_id: Some(sig.signature_id),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Signature/{}", project_id, graph_id, sig.signature_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: {
                        let mut kw = vec!["spectrum".into()];
                        kw.extend(sig.identified_materials.iter().map(|m| m.to_lowercase()));
                        kw.extend(sig.identified_chemicals.iter().map(|c| c.to_lowercase()));
                        kw
                    },
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: sid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1;

                // Absorption feature sub-nodes (up to 5 per signature)
                for feat in sig.absorption_features.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
                    let fid = node_id + 1;
                    nodes.push(HyperspectralGraphNode {
                        node_id: fid,
                        node_type: HyperspectralNodeType::AbsorptionFeatureNode,
                        content: format!("Absorption: {:.0}nm depth={:.2} w={:.0}nm compound={:?} bond={:?}",
                            feat.center_wavelength_nm, feat.depth, feat.width_nm,
                            feat.associated_compound, feat.molecular_bond),
                        dominant_wavelength_nm: Some(feat.center_wavelength_nm),
                        materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Signature/{}/Feature/{}", project_id, graph_id, sig.signature_id, feat.feature_id)),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: {
                            let mut kw = vec!["absorption".into(), format!("{:.0}nm", feat.center_wavelength_nm)];
                            if let Some(ref c) = feat.associated_compound { kw.push(c.to_lowercase()); }
                            kw
                        },
                        hotness_score: 0.0,
                        ..Default::default()
                    });
                    edges.push(HyperspectralGraphEdge {
                        edge_id, from_node: sid, to_node: fid,
                        edge_type: HyperspectralEdgeType::AbsorptionFeatureOf, weight: 1.0,
                        provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                        ..Default::default()
                    });
                    edge_id += 1; node_id += 1;
                }

                // Signature → material component edges (SpectralSignatureOf)
                for mat_name in &sig.identified_materials {
                    if let Some((_, mat_nid)) = material_node_ids.iter()
                        .find(|(mid, _)| analysis.materials.iter().any(|m| m.material_id == *mid && m.name == *mat_name))
                    {
                        edges.push(HyperspectralGraphEdge {
                            edge_id, from_node: sid, to_node: *mat_nid,
                            edge_type: HyperspectralEdgeType::SpectralSignatureOf, weight: 1.0,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                            ..Default::default()
                        });
                        edge_id += 1;
                    }
                }

                // Library match → endmember edges
                if let Some(ref lm) = sig.library_match {
                    if let Some((_, em_nid)) = endmember_node_ids.iter()
                        .find(|(eid, _)| analysis.endmembers.iter().any(|e| e.endmember_id == *eid && e.name == lm.matched_entry))
                    {
                        edges.push(HyperspectralGraphEdge {
                            edge_id, from_node: sid, to_node: *em_nid,
                            edge_type: HyperspectralEdgeType::MatchesEndmember, weight: lm.match_score,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                            properties: {
                                let mut p = HashMap::new();
                                p.insert("match_score".into(), serde_json::json!(lm.match_score));
                                p.insert("match_method".into(), serde_json::json!(&lm.match_method));
                                p.insert("library".into(), serde_json::json!(&lm.library_name));
                                p
                            },
                            ..Default::default()
                        });
                        edge_id += 1;
                    }
                }

                node_id += 1;
                (sig.signature_id, sid)
            }).collect();
            // SimilarSpectralCurve (2026-12-03, JUDGED): each signature's NEAREST other signature by spectral angle (same wavelengths only) is nominated
            if run_judge {
                let angle = |a: &[f32], b: &[f32]| -> Option<f64> {
                    let dot: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64) * (*y as f64)).sum();
                    let (na, nb) = (a.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt(), b.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt());
                    (a.len() == b.len() && na > 0.0 && nb > 0.0).then(|| (dot / (na * nb)).clamp(-1.0, 1.0).acos().to_degrees())
                };
                let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
                for a in &analysis.spectral_signatures {
                    let nearest = analysis.spectral_signatures.iter()
                        .filter(|b| b.signature_id != a.signature_id && b.wavelengths_nm == a.wavelengths_nm)
                        .filter_map(|b| angle(&a.reflectance_values, &b.reflectance_values).map(|d| (d, b)))
                        .min_by(|x, y| x.0.total_cmp(&y.0));
                    let Some((d, b)) = nearest else { continue };
                    if !asked.insert((a.signature_id.min(b.signature_id), a.signature_id.max(b.signature_id))) { continue; }
                    let find = |id: u64| sig_node_ids.iter().find(|x| x.0 == id).map(|x| x.1);
                    let (Some(an), Some(bn)) = (find(a.signature_id), find(b.signature_id)) else { continue };
                    let features = |s: &SpectralSignature| format!("{:?}", s.absorption_features);
                    let q = format!(
                        "Two spectral reflectance curves over the same {} bands ({:?} to {:?} nm). Spectral angle between them: {:.3} degrees. Absorption features of the first: {}. \
                         Of the second: {}. Are these two curves similar (consistent with the same kind of surface)?",
                        a.wavelengths_nm.len(), a.wavelengths_nm.first(), a.wavelengths_nm.last(), d, features(a), features(b));
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("hyperspectral:similar_curve", "nearest signature by spectral angle", &q, yes);
                    if yes {
                        let mut properties = HashMap::new();
                        properties.insert("spectral_angle_deg".to_string(), serde_json::json!(d));
                        properties.insert("judgement".to_string(), record);
                        edges.push(HyperspectralGraphEdge { edge_id, from_node: an, to_node: bn, edge_type: HyperspectralEdgeType::SimilarSpectralCurve, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
            // ClassifiedAs (2026-12-02): a signature's stated classification label → the material of that name, else a class node for the label
            {
                let mut class_nid: HashMap<String, u64> = analysis.materials.iter().filter_map(|m| material_node_ids.iter().find(|x| x.0 == m.material_id).map(|x| (m.name.clone(), x.1))).collect();
                for sig in &analysis.spectral_signatures {
                    let Some(label) = sig.classification_label.as_ref().filter(|l| !l.is_empty()) else { continue };
                    let Some(&(_, sid)) = sig_node_ids.iter().find(|x| x.0 == sig.signature_id) else { continue };
                    let target = match class_nid.get(label) {
                        Some(&n) => n,
                        None => {
                            let n = node_id;
                            node_id += 1;
                            nodes.push(HyperspectralGraphNode { node_id: n, node_type: HyperspectralNodeType::LandCoverClassNode, content: format!("Class {label}"), materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Class/{}", project_id, graph_id, label)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["class".into(), label.to_lowercase()], hotness_score: 0.0, ..Default::default() });
                            edges.push(HyperspectralGraphEdge { edge_id, from_node: root_id, to_node: n, edge_type: HyperspectralEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                            edge_id += 1;
                            class_nid.insert(label.clone(), n);
                            n
                        }
                    };
                    edges.push(HyperspectralGraphEdge { edge_id, from_node: sid, to_node: target, edge_type: HyperspectralEdgeType::ClassifiedAs, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }

            // ── CHEMICAL COMPONENT NODES ──
            for chem in &analysis.chemical_components {
                let cid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: cid,
                    node_type: HyperspectralNodeType::ChemicalComponentNode,
                    content: format!("Chemical: {} formula={:?} conc={:?}{:?} features={}",
                        chem.chemical_name, chem.chemical_formula,
                        chem.estimated_concentration, chem.unit,
                        chem.absorption_features.len()),
                    chemical_formula: chem.chemical_formula.clone(),
                    material_name: Some(chem.chemical_name.clone()),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Chemical/{}", project_id, graph_id, chem.component_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: {
                        let mut kw = vec!["chemical".into(), chem.chemical_name.to_lowercase()];
                        if let Some(ref f) = chem.chemical_formula { kw.push(f.to_lowercase()); }
                        kw
                    },
                    hotness_score: 0.0,
                    embedding_hint: Some(format!("chemical: {} formula: {:?}", chem.chemical_name, chem.chemical_formula)),
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: cid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1;

                // Signature → chemical (IndicatesChemicalComposition)
                for (_, sig_nid) in sig_node_ids.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
                    edges.push(HyperspectralGraphEdge {
                        edge_id, from_node: *sig_nid, to_node: cid,
                        edge_type: HyperspectralEdgeType::IndicatesChemicalComposition, weight: 1.0,
                        provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                        properties: {
                            let mut p = HashMap::new();
                            if let Some(conc) = chem.estimated_concentration {
                                p.insert("estimated_concentration".into(), serde_json::json!(conc));
                            }
                            p.insert("unit".into(), serde_json::json!(&chem.unit));
                            p
                        },
                        ..Default::default()
                    });
                    edge_id += 1;
                }

                // Cross-modal: chemical → chemistry graph (106)
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: cid, to_node: cid,
                    edge_type: HyperspectralEdgeType::ChemicallyLinkedToGraph, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                    properties: {
                        let mut p = HashMap::new();
                        p.insert("target_modality".into(), serde_json::json!("chemistry"));
                        p.insert("chemical_name".into(), serde_json::json!(&chem.chemical_name));
                        p
                    },
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
            }

            // ── VEGETATION INDEX NODES ──
            for vi in &analysis.vegetation_indices {
                let vid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: vid,
                    node_type: HyperspectralNodeType::VegetationIndexNode,
                    content: format!("Veg index {}: mean={:.3} min={:.3} max={:.3} | {}",
                        vi.index_type, vi.mean_value, vi.min_value, vi.max_value, vi.interpretation),
                    spectral_index_value: Some(vi.mean_value),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/VegIndex/{}", project_id, graph_id, vi.index_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["vegetation-index".into(), vi.index_type.to_lowercase()],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: vid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
            }

            // ── VEGETATION HEALTH NODE ──
            if let Some(ref vh) = analysis.vegetation_health {
                let vhid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: vhid,
                    node_type: HyperspectralNodeType::VegetationHealthNode,
                    content: format!("Veg health: score={:.2} stressed={:.1}% healthy={:.1}% causes={:?}",
                        vh.overall_health_score, vh.stressed_fraction * 100.0,
                        vh.healthy_fraction * 100.0,
                        vh.stress_causes.first().map(|s| s.as_str()).unwrap_or("none")),
                    spectral_index_value: Some(vh.overall_health_score),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/VegHealth", project_id, graph_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["vegetation-health".into(), "stress".into()],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: vhid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1;

                // Cross-modal: vegetation → biology (111)
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: vhid, to_node: vhid,
                    edge_type: HyperspectralEdgeType::LinkedToVegetationBiology, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                    properties: {
                        let mut p = HashMap::new();
                        p.insert("target_modality".into(), serde_json::json!("biology"));
                        p
                    },
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
            }

            // ── PLANT STRESS NODES ──
            for stress in &analysis.plant_stress_indicators {
                let stid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: stid,
                    node_type: HyperspectralNodeType::PlantStressNode,
                    content: format!("Plant stress {:?}: severity={:?} area={:.1}%",
                        stress.stress_type, stress.severity, stress.affected_area_fraction * 100.0),
                    abundance_fraction: Some(stress.affected_area_fraction),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Stress/{}", project_id, graph_id, stress.indicator_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["plant-stress".into(), format!("{:?}", stress.stress_type).to_lowercase()],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: stid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
            }

            // ── ANOMALY NODES ──
            for anomaly in analysis.anomaly_pixels.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
                let aid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: aid,
                    node_type: HyperspectralNodeType::AnomalyNode,
                    content: format!("Anomaly: px=({},{}) score={:.3} cause={:?}",
                        anomaly.pixel_location.0, anomaly.pixel_location.1,
                        anomaly.anomaly_score, anomaly.possible_cause),
                    pixel_location: Some(anomaly.pixel_location),
                    geo_location: anomaly.geo_location,
                    anomaly_score: Some(anomaly.anomaly_score),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Anomaly/{}", project_id, graph_id, anomaly.pixel_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: {
                        let mut kw = vec!["anomaly".into()];
                        if let Some(ref cause) = anomaly.possible_cause { kw.push(cause.to_lowercase()); }
                        kw
                    },
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: aid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1;

                // Anomaly → background comparison
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: aid, to_node: root_id,
                    edge_type: HyperspectralEdgeType::AnomalousRelativeTo, weight: anomaly.anomaly_score,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1; node_id += 1;
            }

            // ── UNMIXED MAP NODES ──
            for umap in &analysis.unmixed_maps {
                let umid = node_id;
                nodes.push(HyperspectralGraphNode {
                    node_id: umid,
                    node_type: HyperspectralNodeType::UnmixedPixelNode,
                    content: format!("Unmixed map: endmember={} mean_abund={:.3} max={:.3}",
                        umap.endmember_name, umap.mean_abundance, umap.max_abundance),
                    abundance_fraction: Some(umap.mean_abundance),
                    material_name: Some(umap.endmember_name.clone()),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Unmixed/{}", project_id, graph_id, umap.map_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["unmixed".into(), "abundance".into(), umap.endmember_name.to_lowercase()],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: root_id, to_node: umid,
                    edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    ..Default::default()
                });
                edge_id += 1;

                // Unmixed map → endmember (UnmixesTo)
                if let Some((_, em_nid)) = endmember_node_ids.iter()
                    .find(|(eid, _)| *eid == umap.endmember_id)
                {
                    edges.push(HyperspectralGraphEdge {
                        edge_id, from_node: umid, to_node: *em_nid,
                        edge_type: HyperspectralEdgeType::UnmixesTo, weight: umap.mean_abundance,
                        provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                        ..Default::default()
                    });
                    edge_id += 1;
                }
                node_id += 1;
            }

            // ── CROSS-MODAL REFS ──
            // Material → 3D surface (109)
            for (_, mat_nid) in &material_node_ids {
                edges.push(HyperspectralGraphEdge {
                    edge_id, from_node: *mat_nid, to_node: *mat_nid,
                    edge_type: HyperspectralEdgeType::MaterialOnSurface3D, weight: 1.0,
                    provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                    properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("3d")); p },
                    ..Default::default()
                });
                edge_id += 1;
            }

            // 2026-12-03: stated health links, dated observations and measured adjacency of material-map classes
            {
                let by = |nodes: &Vec<HyperspectralGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
                let health = analysis.vegetation_health.as_ref().and_then(|vh| nodes.iter().find(|n| matches!(n.node_type, HyperspectralNodeType::VegetationHealthNode)).map(|n| (vh.map_id, n.node_id)));
                let link = |edges: &mut Vec<HyperspectralGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: HyperspectralEdgeType| {
                    edges.push(HyperspectralGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    *edge_id += 1;
                };
                if let Some((map_id, hn)) = health {
                    for vi in analysis.vegetation_indices.iter().filter(|v| v.health_map_id == Some(map_id)) {
                        if let Some(vn) = by(&nodes, format!("/VegIndex/{}", vi.index_id)) { link(&mut edges, &mut edge_id, vn, hn, HyperspectralEdgeType::VegetationIndexOf); }
                    }
                    for st in analysis.plant_stress_indicators.iter().filter(|v| v.health_map_id == Some(map_id)) {
                        if let Some(sn) = by(&nodes, format!("/Stress/{}", st.indicator_id)) { link(&mut edges, &mut edge_id, sn, hn, HyperspectralEdgeType::StressIndicatorOf); }
                    }
                }
                // dated observations: Precedes in date order, TemporalChangeFrom where stated
                let mut observations: Vec<&DatedObservation> = analysis.temporal_observations.iter().filter(|o| !o.acquired_at.is_empty()).collect();
                observations.sort_by(|a, b| a.acquired_at.cmp(&b.acquired_at));
                let mut obs_nid: HashMap<u64, u64> = HashMap::new();
                for o in &observations {
                    let n = node_id;
                    node_id += 1;
                    nodes.push(HyperspectralGraphNode { node_id: n, node_type: HyperspectralNodeType::TemporalObservationNode, content: format!("Observation {} acquired {}", o.label, o.acquired_at), materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Observation/{}", project_id, graph_id, o.observation_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["observation".into()], hotness_score: 0.0, ..Default::default() });
                    link(&mut edges, &mut edge_id, root_id, n, HyperspectralEdgeType::Contains);
                    obs_nid.insert(o.observation_id, n);
                }
                for w in observations.windows(2) {
                    if w[0].acquired_at == w[1].acquired_at { continue; }
                    if let (Some(&a), Some(&b)) = (obs_nid.get(&w[0].observation_id), obs_nid.get(&w[1].observation_id)) { link(&mut edges, &mut edge_id, a, b, HyperspectralEdgeType::Precedes); }
                }
                for o in &observations {
                    if let (Some(&a), Some(&b)) = (obs_nid.get(&o.observation_id), o.changed_from.as_ref().and_then(|id| obs_nid.get(id))) { link(&mut edges, &mut edge_id, a, b, HyperspectralEdgeType::TemporalChangeFrom); }
                }
                // SpatiallyAdjacentTo: two material-map classes whose pixels share a 4-neighbour boundary (counted), joined where a class label names a material component exactly
                if let Some(map) = analysis.material_map.as_ref() {
                    let mut borders: std::collections::BTreeMap<(u16, u16), u64> = std::collections::BTreeMap::new();
                    for (y, row) in map.class_map.iter().enumerate() {
                        for (x, &c) in row.iter().enumerate() {
                            for other in [row.get(x + 1).copied(), map.class_map.get(y + 1).and_then(|r| r.get(x)).copied()].into_iter().flatten() {
                                if other != c { *borders.entry((c.min(other), c.max(other))).or_insert(0) += 1; }
                            }
                        }
                    }
                    let material = |nodes: &Vec<HyperspectralGraphNode>, class: u16| map.class_labels.get(class as usize).and_then(|label| analysis.materials.iter().find(|m| &m.name == label)).and_then(|m| by(nodes, format!("/Material/{}", m.material_id)));
                    for ((a, b), pixels) in borders {
                        if let (Some(x), Some(y)) = (material(&nodes, a), material(&nodes, b)) {
                            let mut properties = HashMap::new();
                            properties.insert("boundary_pixel_pairs".to_string(), serde_json::json!(pixels));
                            edges.push(HyperspectralGraphEdge { edge_id, from_node: x, to_node: y, edge_type: HyperspectralEdgeType::SpatiallyAdjacentTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                            edge_id += 1;
                        }
                    }
                }
            }

            // K17 (EDITED 2026-11-25, uncompiled/untested): `PartOf` = the stored inverse of every `Contains` (child → parent) so part-whole is reachable inbound. `Precedes` / `SpatiallyAdjacentTo` are NOT derivable: the nodes carry no time or spatial geometry (chunk index only) — reserved in reserved_edge_types.json until the analysis records tile/scene extents.
            {
                let parts: Vec<(u64, u64)> = edges.iter().filter(|e| matches!(e.edge_type, HyperspectralEdgeType::Contains)).map(|e| (e.to_node, e.from_node)).collect();
                for (child, parent) in parts { edges.push(HyperspectralGraphEdge { edge_id, from_node: child, to_node: parent, edge_type: HyperspectralEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            }

            // ── HOOK 1: OnGraphCreated → save initial ──
            let mut save_errors: Vec<String> = Vec::new();
            if let Err(e) = executor.save_graph(&HyperspectralGraph {
                graph_id, project_id, source_description: analysis.source_description.clone(),
                nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id,
                state: GraphStateType::Created,
                state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }],
                created_at: now.clone(), updated_at: now.clone(), version: 1,
                zero_shot_relations: vec![], zero_shot_rejected: vec![],
                version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
            }) {
                eprintln!("hyperspectral save_graph failed: file=assets/pipelines/modalities/hyperspectral/main.rs container={graph_id} stage=created error={e}");
                save_errors.push(format!("created: {e}"));
            }

            // ── HOOK 2: OnInferRelationships ──
            let (inferred, zs) = executor.infer_semantic_relationships_validated(&nodes).await;
            let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
            let valid_ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
            for (from, to, etype, reason) in inferred {
                if valid_ids.contains(&from) && valid_ids.contains(&to) {
                    edges.push(HyperspectralGraphEdge {
                        edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                        provenance: EdgeProvenance::DerivedFromHook, version: 1,
                        properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                        ..Default::default()
                    });
                    edge_id += 1;
                }
            }

            // ── HOOK 3: OnEdgeCompletion → hotness update, dedup ──
            let mut deg: HashMap<u64, u32> = HashMap::new();
            for e in &edges {
                *deg.entry(e.from_node).or_insert(0) += 1;
                *deg.entry(e.to_node).or_insert(0) += 1;
            }
            let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
            for n in &mut nodes {
                if let Some(&d) = deg.get(&n.node_id) {
                    let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.2) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
                }
            }
            // Remove self-loops used as placeholder cross-modal markers (keep only real cross-modal)
            edges.retain(|e| e.from_node != e.to_node ||
                matches!(e.edge_type,
                    HyperspectralEdgeType::ChemicallyLinkedToGraph |
                    HyperspectralEdgeType::LinkedToVegetationBiology |
                    HyperspectralEdgeType::MaterialOnSurface3D |
                    HyperspectralEdgeType::EmissivityCorrelatesWithThermal |
                    HyperspectralEdgeType::MaterialCrossValidatedWithRadar |
                    HyperspectralEdgeType::MaterialCrossValidatedWithSonar |
                    HyperspectralEdgeType::TissueLinkedToProteomics
                )
            );

            let mut final_graph = HyperspectralGraph {
                graph_id, project_id, source_description: analysis.source_description,
                nodes, edges, root_node_id: root_id,
                state: GraphStateType::SemanticEnriched,
                state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::SemanticEnriched, timestamp: now.clone(), triggered_by_step: None }],
                created_at: now.clone(), updated_at: now.clone(), version: 1,
                version_notes: vec![VersionNote { version: 1, note: "Semantic enrichment complete".into(), step_index: None, timestamp: now, change_type: ChangeType::EnrichedBySemantic }],
                zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
            };
            if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
                eprintln!("hyperspectral create_graph: supplied records not drawn: {e}");
            }
            if let Err(e) = executor.save_graph(&final_graph) {
                eprintln!("hyperspectral save_graph failed: file=assets/pipelines/modalities/hyperspectral/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
                save_errors.push(format!("enriched: {e}"));
            }
            if let Err(e) = persist_hyperspectral_graph(&mut final_graph).await {
                eprintln!("hyperspectral persist: graph built but ZSEI persistence failed: {e}");
            }
            HyperspectralModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
        }

        // ─────────────────────────────────────────────────────────────────────────────
        // MAIN EXECUTION
        // ─────────────────────────────────────────────────────────────────────────────

        /// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
        pub async fn execute(input: HyperspectralModalityAction) -> Result<HyperspectralModalityOutput, String> {
            execute_action(input).await.map(results_as_analysis)
        }

        /// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
        /// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
        fn results_as_analysis(mut out: HyperspectralModalityOutput) -> HyperspectralModalityOutput {
            if !out.success || out.analysis.is_some() { return out; }
            let mut a = HyperspectralAnalysisResult::default();
            let mut any = false;
            if let Some(v) = out.unmixing_result.as_ref().filter(|v| !v.is_empty()) { a.unmixed_maps.extend(v.iter().cloned()); any = true; }
            if let Some(v) = &out.material_identification { a.materials.push(v.clone()); any = true; }
            if let Some(v) = &out.chemical_map { a.chemical_maps.push(v.clone()); any = true; }
            if let Some(v) = &out.anomaly_map { a.anomaly_map = Some(v.clone()); any = true; }
            if let Some(v) = &out.spectral_index { a.vegetation_indices.push(v.clone()); any = true; }
            if let Some(v) = &out.land_cover_map { a.land_cover_map = Some(v.clone()); any = true; }
            if any { out.analysis = Some(a); }
            out
        }

        async fn execute_action(input: HyperspectralModalityAction) -> Result<HyperspectralModalityOutput, String> {
            let executor = PipelineExecutor::new();

            match input {
                HyperspectralModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
                    match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                        Ok(outcome) => Ok(HyperspectralModalityOutput {
                            success: true,
                            link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                            ..Default::default()
                        }),
                        Err(e) => Ok(HyperspectralModalityOutput { success: false, error: Some(e), ..Default::default() }),
                    }
                }
                HyperspectralModalityAction::Measure { items } => Ok(HyperspectralModalityOutput { success: true, measured: Some(measure_spectra(&items)), ..Default::default() }),
                HyperspectralModalityAction::AnalyzeEnvi { path, judge: run_judge } => {
                    let text = match std::fs::read_to_string(&path) { Ok(t) => t, Err(e) => return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() }) };
                    let h = match real::parse_header(&text) { Ok(h) => h, Err(e) => return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() }) };
                    // 2026-12-03: a SPECTRAL LIBRARY is a list of named spectra, not an image cube (it was read as a one-band cube)
                    if h.is_spectral_library() {
                        return Ok(match spectral_library_analysis(&executor, &path, &h) {
                            Ok(res) => HyperspectralModalityOutput { success: true, analysis: Some(res), ..Default::default() },
                            Err(e) => HyperspectralModalityOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() },
                        });
                    }
                    // the data itself is decoded by the same handler (proves the cube is readable; its per-band statistics are reported, nothing invented)
                    let probe_raw = real::try_handle(&serde_json::json!({"type": "ReadEnviCube", "hdr_path": path}).to_string());
                    let probe_raw = match (probe_raw, run_judge) { (Some(s), true) => Some(judge_rx_anomalies(s).await), (p, _) => p };
                    let probe: serde_json::Value = probe_raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null);
                    if probe.get("success").and_then(|x| x.as_bool()) != Some(true) { return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{path}: cube not readable — {}", probe.get("error").and_then(|e| e.as_str()).unwrap_or("no result"))), ..Default::default() }); }
                    let to_nm = |w: f64| -> f64 { let u = h.wavelength_units.to_lowercase(); if u.starts_with("micro") || u == "um" || u == "µm" { w * 1000.0 } else { w } };
                    let wl: Vec<f32> = h.wavelengths.iter().map(|w| to_nm(*w) as f32).collect();
                    let mut diffs: Vec<f32> = wl.windows(2).map(|w| (w[1] - w[0]).abs()).collect(); diffs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let res = HyperspectralAnalysisResult { analysis_id: executor.generate_id(), band_count: h.bands as u32, spatial_width: h.samples as u32, spatial_height: h.lines as u32,
                        spectral_range_nm: (wl.iter().cloned().fold(f32::INFINITY, f32::min), wl.iter().cloned().fold(f32::NEG_INFINITY, f32::max)),
                        spectral_resolution_nm: diffs.get(diffs.len().saturating_sub(1) / 2).copied().unwrap_or(f32::NAN), spatial_resolution_m: f32::NAN, wavelengths_nm: wl,
                        source_description: format!("native ENVI read of {path}: {}×{}×{} {} ({}); wavelength units {:?}; per-band statistics and indices in the ReadEnviCube graph", h.samples, h.lines, h.bands, h.interleave, if h.big_endian { "big-endian" } else { "little-endian" }, h.wavelength_units),
                        ..Default::default() };
                    Ok(HyperspectralModalityOutput { success: true, analysis: Some(res), measured: probe.get("results").cloned(), ..Default::default() })
                }
                HyperspectralModalityAction::ReadMatCube { path, variable, ground_truth_path, ground_truth_variable } => match read_mat_cube(&path, variable.as_deref(), ground_truth_path.as_deref(), ground_truth_variable.as_deref()) {
                    Ok(v) => Ok(HyperspectralModalityOutput { success: true, measured: Some(v), ..Default::default() }),
                    Err(e) => Ok(HyperspectralModalityOutput { success: false, error: Some(e), ..Default::default() }),
                },
                HyperspectralModalityAction::Analyze {
                    data, extract_materials, extract_chemistry, extract_biology, extract_anomalies, unmix_pixels
                } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                        HyperspectralDataSource::HyperspectralFile { file_path, sensor, band_count, wavelength_range_nm, spatial_resolution_m, .. } =>
                            format!("HSI: {} sensor={:?} bands={} range={}–{}nm res={}m",
                                file_path, sensor, band_count, wavelength_range_nm.0, wavelength_range_nm.1, spatial_resolution_m),
                        HyperspectralDataSource::MultispectralFile { file_path, sensor, bands, .. } =>
                            format!("MSI: {} sensor={} bands={}", file_path, sensor, bands.len()),
                        HyperspectralDataSource::LabHyperspectralFile { file_path, band_count, wavelength_range_nm, sample_type, .. } =>
                            format!("Lab HSI: {} bands={} range={}–{}nm sample={:?}", file_path, band_count, wavelength_range_nm.0, wavelength_range_nm.1, sample_type),
                        HyperspectralDataSource::PointSpectrumFile { file_path, .. } =>
                            format!("Point spectrum: {}", file_path),
                        HyperspectralDataSource::TemporalStack { files, dates } =>
                            format!("Temporal stack: {} scenes dates={:?}", files.len(), dates),
                        HyperspectralDataSource::SpectralLibrary { library_name, entry_count, .. } =>
                            format!("Spectral library: {} {} entries", library_name, entry_count),
                        HyperspectralDataSource::LiveStream { endpoint, sensor_type } =>
                            format!("Live stream: {} sensor={}", endpoint, sensor_type),
                    };
            return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{} — received: {}", "hyperspectral analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a hyperspectral analysis provider (MCP) to enable it", source_description)), ..Default::default() });
                }

                HyperspectralModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
                    Ok(create_graph(&executor, analysis, project_id, run_judge).await)
                }

                HyperspectralModalityAction::UpdateGraph { graph_id, new_spectra, project_id } => {
                    let mut graph = executor.load_graph(graph_id)?;
                    let now = executor.now_iso8601();
                    let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    let initial = graph.nodes.len();

                    for meas in &new_spectra {
                        let mean_r = if meas.values.is_empty() { 0.0 }
                            else { meas.values.iter().sum::<f32>() / meas.values.len() as f32 };
                        graph.nodes.push(HyperspectralGraphNode {
                            node_id: next_nid,
                            node_type: HyperspectralNodeType::SpectralSignatureNode,
                            content: format!("Updated spectrum: px=({},{}) bands={} mean_r={:.3}",
                                meas.pixel_location.0, meas.pixel_location.1, meas.values.len(), mean_r),
                            pixel_location: Some(meas.pixel_location),
                            reflectance_mean: Some(mean_r),
                            band_count: Some(meas.values.len() as u32),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["spectrum".into(), "updated".into()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(HyperspectralGraphEdge {
                            edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid,
                            edge_type: HyperspectralEdgeType::Contains, weight: 1.0,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                        });
                        next_eid += 1; next_nid += 1;
                    }
                    graph.version += 1; graph.updated_at = now.clone();
                    graph.state = GraphStateType::Updated;
                    graph.version_notes.push(VersionNote {
                        version: graph.version,
                        note: format!("Updated: {} new spectra → {} new nodes", new_spectra.len(), graph.nodes.len() - initial),
                        step_index: None, timestamp: now, change_type: ChangeType::Updated,
                    });
                    executor.save_graph(&graph)?;
                    Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
                }

                HyperspectralModalityAction::UnmixPixel { pixel_spectrum, wavelengths_nm, endmember_library, method } => {
                    // 2026-12-11 (register: an invented detector). The arm computed 1 − angle/π from the
                    // spectral angles to the endmembers, normalised those proxies to sum to 1, called the
                    // result "FCLS", and never read `method`. Now the NAMED method is solved on the
                    // supplied spectra (endmembers whose band count does not match the pixel's are named
                    // in the result, not silently dropped): UCLS through the normal equations
                    // (Gauss–Jordan, pivot-checked); NCLS by the Lawson–Hanson active set; FCLS fully
                    // constrained (Heinz & Chang 2001: the sum-to-one equation appended as the row δ·1ᵀ /
                    // value δ with this implementation's stated weighting δ = 1e4, then the active set);
                    // NMF = Lee–Seung multiplicative updates with the endmembers fixed (stated
                    // iterations); SparseBayesian = the ARD evidence loop (Tipping 2001); VCA/NFINDR are
                    // scene-based endmember EXTRACTION algorithms and are refused with the reason (a
                    // single pixel spectrum is no scene); custom names are refused. The abundances, the
                    // reconstructed spectrum, its RMSE and the spectral angle (as itself) are returned;
                    // a rank-deficient endmember matrix is stated and the minimum-norm solution labelled.
                    let bad_bands: Vec<usize> = pixel_spectrum.iter().enumerate().filter(|(_, v)| !v.is_finite()).map(|(i, _)| i).collect();
                    if !bad_bands.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("the pixel spectrum carries non-finite values at band indices {:?}", bad_bands)), ..Default::default() });
                    }
                    if pixel_spectrum.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some("the pixel spectrum is empty — nothing to unmix".into()), ..Default::default() });
                    }
                    let b_bands = pixel_spectrum.len();
                    let mut excluded: Vec<serde_json::Value> = Vec::new();
                    let mut usable: Vec<&Endmember> = Vec::new();
                    for (i, em) in endmember_library.iter().enumerate() {
                        if em.reflectance.len() != b_bands {
                            excluded.push(serde_json::json!({"index": i, "endmember": em.name, "reason": format!("its spectrum carries {} values, the pixel spectrum carries {b_bands} bands", em.reflectance.len())}));
                        } else if em.reflectance.iter().any(|v| !v.is_finite()) {
                            excluded.push(serde_json::json!({"index": i, "endmember": em.name, "reason": "its spectrum carries a non-finite value"}));
                        } else {
                            usable.push(em);
                        }
                    }
                    if usable.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("no usable endmember: {} supplied, all excluded (reasons in no result — there is nothing to report them against; band counts must match the pixel's {b_bands} bands)", endmember_library.len())), ..Default::default() });
                    }
                    let e = usable.len();
                    let g: Vec<Vec<f64>> = (0..b_bands).map(|r| usable.iter().map(|em| em.reflectance[r] as f64).collect()).collect();
                    let s: Vec<f64> = pixel_spectrum.iter().map(|v| *v as f64).collect();
                    let piv = independent_columns(&g, e);
                    let full_rank = piv.len() == e;
                    let dropped_names: Vec<String> = (0..e).filter(|j| !piv.contains(j)).map(|j| usable[*j].name.clone()).collect();
                    let solve_fail = |what: &str| HyperspectralModalityOutput { success: false, error: Some(format!("{what}: the linear solver failed (numerically singular or non-convergent) — no abundance was computed")), ..Default::default() };
                    let (abundances, method_applied, rank_note): (Vec<f64>, String, Option<String>) = match &method {
                        UnmixingMethod::UCLS => {
                            match ucls_abundances(&g, &s, e, full_rank) {
                                Some((a, minnorm)) => {
                                    let note = minnorm.then(|| format!("MINIMUM-NORM: the endmember matrix is rank deficient ({} of {e} endmembers independent; dependent: {}); the reported abundances are the minimum-norm least-squares solution a = G⁺s, computed via the full-rank factorization G = C·R", piv.len(), dropped_names.join(", ")));
                                    (a, "UCLS (unconstrained least squares through the normal equations (GᵀG)a = Gᵀs, solved by Gauss–Jordan with a pivot check)".to_string(), note)
                                }
                                None => return Ok(solve_fail("UCLS")),
                            }
                        }
                        UnmixingMethod::NCLS => {
                            let (a, note) = if full_rank {
                                (nnls(&g, &s), None)
                            } else {
                                let gr = restrict_columns(&g, &piv);
                                (nnls(&gr, &s).map(|v| { let mut a = vec![0.0f64; e]; for (k, &j) in piv.iter().enumerate() { a[j] = v[k]; } a }),
                                 Some(format!("RANK DEFICIENT ({} of {e} endmembers independent): NNLS solved on the retained endmembers; the dependent ones ({}) hold abundance 0 (their least-squares solution is not unique)", piv.len(), dropped_names.join(", "))))
                            };
                            match a {
                                Some(a) => (a, "NCLS (non-negative least squares by the Lawson–Hanson active set)".to_string(), note),
                                None => return Ok(solve_fail("NCLS")),
                            }
                        }
                        UnmixingMethod::FCLS => {
                            let (ga, sa) = fcls_augmented(&g, &s, FCLS_DELTA);
                            let piv_a = independent_columns(&ga, e);
                            let full_a = piv_a.len() == e;
                            let (a, note) = if full_a {
                                (nnls(&ga, &sa), None)
                            } else {
                                let gr = restrict_columns(&ga, &piv_a);
                                (nnls(&gr, &sa).map(|v| { let mut a = vec![0.0f64; e]; for (k, &j) in piv_a.iter().enumerate() { a[j] = v[k]; } a }),
                                 Some(format!("RANK DEFICIENT even with the sum-to-one row ({} of {e} endmembers independent): FCLS solved on the retained endmembers; the others hold abundance 0", piv_a.len())))
                            };
                            match a {
                                Some(a) => (a, format!("FCLS (fully constrained, Heinz & Chang 2001: the sum-to-one equation appended as the row δ·1ᵀ / value δ with this implementation's stated weighting δ = {FCLS_DELTA:.0e}, then the Lawson–Hanson active set enforces non-negativity)"), note),
                                None => return Ok(solve_fail("FCLS")),
                            }
                        }
                        UnmixingMethod::NMF => {
                            (nmf_abundances(&g, &s, e, NMF_ITERATIONS),
                             format!("NMF (Lee–Seung multiplicative updates a ← a ⊙ (Gᵀs) ⊘ (GᵀG a)) with the endmembers held fixed, started from the uniform vector, {NMF_ITERATIONS} iterations (stated); a denominator ≤ 0 for a component leaves that component unchanged; no sum-to-one constraint is applied"), None)
                        }
                        UnmixingMethod::SparseBayesian => {
                            match sparse_bayesian_abundances(&g, &s, e, SBL_MAX_ITERATIONS) {
                                Ok(a) => (a, format!("SparseBayesian (evidence-maximising ARD loop, Tipping 2001: Σ = (β GᵀG + diag α)⁻¹, μ = β Σ Gᵀs, αᵢ ← γᵢ/μᵢ² with μ² ≤ 1e-300 mapped to the α cap 1e12 (stated numerical guard), β ← (B − Σγ)/‖s − Gμ‖², β updated only while the numerator is positive; {SBL_MAX_ITERATIONS} iterations max (stated)). μ is the posterior mean and is NOT constrained non-negative"), None),
                                Err(why) => return Ok(solve_fail(&format!("SparseBayesian ({why})"))),
                            }
                        }
                        UnmixingMethod::VCA | UnmixingMethod::NFINDR => {
                            return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{:?} is an endmember-EXTRACTION algorithm: it needs the scene's pixel matrix to search for simplex vertices / pure pixels, and this action carries a single pixel spectrum and no scene — no abundance was computed", method)), ..Default::default() })
                        }
                        UnmixingMethod::Custom(name) => {
                            return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("Custom unmixing method '{name}' is not implemented in this pipeline — no abundance was computed")), ..Default::default() })
                        }
                    };
                    let reconstructed: Vec<f64> = (0..b_bands).map(|r| (0..e).map(|c| g[r][c] * abundances[c]).sum::<f64>()).collect();
                    let resid_sq: f64 = (0..b_bands).map(|r| { let d = s[r] - reconstructed[r]; d * d }).sum::<f64>();
                    let rmse = (resid_sq / b_bands as f64).sqrt();
                    if abundances.iter().any(|v| !v.is_finite()) || reconstructed.iter().any(|v| !v.is_finite()) || !rmse.is_finite() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some("the solver produced non-finite abundances / reconstruction for these spectra — no abundance is reported (nothing invented in its place)".to_string()), ..Default::default() });
                    }
                    let sam = match spectral_angle_degrees(&s, &reconstructed) {
                        Some(deg) => serde_json::json!(deg),
                        None => serde_json::json!({"absent": "the measured or reconstructed spectrum has zero norm — no spectral angle"}),
                    };
                    let wl_note = format!("the pixel's wavelengths_nm ({} entries) are echoed but unused: the solvers run on band indices, not wavelengths", wavelengths_nm.len());
                    let pixel_wl = serde_json::json!(wavelengths_nm);
                    let basis = format!("solved on the supplied pixel spectrum ({} bands) against {} usable endmember spectra ({} supplied{}); abundances, the reconstructed spectrum G·a, its RMSE and the spectral angle (as itself) are reported", b_bands, e, endmember_library.len(), if excluded.is_empty() { String::new() } else { format!(", {} excluded — reasons in the result", excluded.len()) });
                    let detail = serde_json::json!({
                        "action": "UnmixPixel",
                        "method_requested": format!("{:?}", method),
                        "method_applied": method_applied,
                        "basis": basis,
                        "pixel_wavelengths_nm": pixel_wl,
                        "pixel_wavelengths_note": wl_note,
                        "endmembers_used": usable.iter().map(|em| em.name.clone()).collect::<Vec<String>>(),
                        "endmembers_excluded": excluded,
                        "abundances": usable.iter().zip(abundances.iter()).map(|(em, a)| serde_json::json!({"endmember": em.name, "abundance": a})).collect::<Vec<serde_json::Value>>(),
                        "reconstructed_spectrum": reconstructed,
                        "rmse": rmse,
                        "spectral_angle_deg": sam,
                        "rank_note": rank_note,
                    });
                    let unmixed_maps: Vec<UnmixedMap> = usable.iter().zip(abundances.iter()).map(|(em, &a)| {
                        let frac = a as f32;
                        UnmixedMap {
                            map_id: executor.generate_id(),
                            endmember_id: em.endmember_id,
                            endmember_name: em.name.clone(),
                            abundance_grid: vec![vec![frac]],
                            mean_abundance: frac, max_abundance: frac,
                            high_abundance_pixels: if frac > 0.5 { vec![(0, 0)] } else { vec![] },
                        }
                    }).collect();
                    Ok(HyperspectralModalityOutput { success: true, unmixing_result: Some(unmixed_maps), measured: Some(detail), ..Default::default() })
                }

                HyperspectralModalityAction::IdentifyMaterial { spectrum, wavelengths_nm, context, library } => {
                    let features = executor.infer_absorption_features(&spectrum, &wavelengths_nm).await;

                    let material_name = if let Some(ref lib) = library {
                        // Compute SAM match against library
                        lib.iter().map(|em| {
                            let dot: f32 = spectrum.iter().zip(em.reflectance.iter()).map(|(a, b)| a * b).sum();
                            let ma: f32 = spectrum.iter().map(|v| v * v).sum::<f32>().sqrt();
                            let mb: f32 = em.reflectance.iter().map(|v| v * v).sum::<f32>().sqrt();
                            let score = if ma < 1e-8 || mb < 1e-8 { 0.0 }
                                else { (dot / (ma * mb)).clamp(-1.0, 1.0).acos() };
                            (score, em.name.clone())
                        })
                        .min_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                        .map(|(_, name)| name)
                        .unwrap_or_else(|| "unidentified (empty spectral library)".to_string())
                    } else {
                        // LLM-based identification
                        let abs_summary: Vec<_> = features.iter().map(|f| serde_json::json!({
                            "wavelength_nm": f.center_wavelength_nm, "depth": f.depth,
                            "compound": f.associated_compound, "bond": f.molecular_bond,
                        })).collect();
                        let prompt = format!(r#"
        Identify the material from these spectral absorption features.
        Context domain: {:?}
        Absorption features: {}
        Return ONLY the material name as a plain string, nothing else."#,
                            context, serde_json::to_string_pretty(&abs_summary).unwrap_or_default());
                        // 2026-12-01 (no silent default): a failed call was "Unknown" as if judged; now the name says the identification failed.
                        executor.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await.map(|x| x.trim().to_string()).ok().filter(|x| !x.is_empty())
                            .unwrap_or_else(|| "unidentified (the model call failed)".to_string())
                    };

                    Ok(HyperspectralModalityOutput {
                        success: true,
                        material_identification: Some(MaterialComponent {
                            material_id: executor.generate_id(),
                            name: material_name,
                            material_class: MaterialClass::Unknown,
                            abundance_fraction: None, pixel_count: 1,
                            key_absorption_features: features,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                }

                HyperspectralModalityAction::MapChemistry { graph_id, target_chemicals, mapping_method } => {
                    let graph = executor.load_graph(graph_id)?;
                    // Produce one ChemicalMap per target chemical
                    let maps: Vec<ChemicalMap> = target_chemicals.iter().enumerate().map(|(i, chem_name)| {
                        ChemicalMap {
                            map_id: executor.generate_id(),
                            chemical_name: chem_name.clone(),
                            chemical_formula: None,
                            unit: "% dry weight".into(),
                            width_pixels: 1, height_pixels: 1,
                            concentration_grid: vec![vec![0.0]],
                            min_value: 0.0, max_value: 0.0, mean_value: 0.0,
                            mapping_method: format!("{:?}", mapping_method),
                            validation_r_squared: None,
                        }
                    }).collect();
                    Ok(HyperspectralModalityOutput { success: true, chemical_map: maps.into_iter().next(), ..Default::default() })
                }

                HyperspectralModalityAction::DetectAnomalies { graph_id, method, threshold_sigma, cube, outer_window_half, guard_window_half, kernel_gamma } => {
                    // 2026-12-11 (register: an echo). The arm filtered the stored nodes' `anomaly_score`
                    // above `threshold_sigma / 10.0` (a rule no input states) and returned a one-cell
                    // `score_grid` holding the COUNT, not scores. Now, when the action carries a `cube`
                    // ([band][line][sample]), the NAMED detector is computed on it: RX = the squared
                    // Mahalanobis distance of each pixel from the background mean, with the background
                    // covariance and its inverse computed here (Gauss–Jordan, pivot-checked; constant
                    // bands are dropped and linearly dependent bands are removed by Gram–Schmidt, so a
                    // singular covariance — more bands than pixels, a constant band — is reported and
                    // the distance is computed on the non-degenerate band subspace); LocalRX = the same
                    // against the stated local window (the pixel itself excluded, fitted per window);
                    // LRX = the local RX with the DUAL window stated (outer box minus guard box);
                    // KernelRX = the kernelised RX (Kwon & Nasrabadi form) with the RBF kernel, its
                    // gamma stated (input or the default 1/bands); CBAD = the cosine of the angle
                    // between a pixel and its local mean, anomalies being SMALL cosines (threshold
                    // mean − kσ). The threshold is mean ± threshold_sigma·σ of the COMPUTED scores —
                    // never sigma/10. A custom method name is refused (success false). With NO cube,
                    // the stored graph supports no named detector: a robust median/MAD outlier
                    // detection (modified z-score 0.6745·(x−median)/MAD, threshold in those units)
                    // runs over the nodes' anomaly_score and is reported AS THAT, not as the named
                    // detector. The cube path does not read the graph: the computation uses only the
                    // supplied pixels.
                    if let Some(c) = cube.as_ref() {
                        return match detect_anomalies_on_cube(c, &method, threshold_sigma, outer_window_half, guard_window_half, kernel_gamma, executor.generate_id()) {
                            Ok(run) => Ok(HyperspectralModalityOutput { success: true, anomaly_map: Some(run.anomaly_map), measured: Some(run.detail), ..Default::default() }),
                            Err(e) => Ok(HyperspectralModalityOutput { success: false, error: Some(e), ..Default::default() }),
                        };
                    }
                    let graph = executor.load_graph(graph_id)?;
                    let scored: Vec<(u64, f64)> = graph.nodes.iter()
                        .filter_map(|n| n.anomaly_score.filter(|s| s.is_finite()).map(|s| (n.node_id, s as f64)))
                        .collect();
                    if scored.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some("the stored graph's nodes carry no finite anomaly_score — nothing to detect outliers over (supply `cube` to run the named detector on pixels)".into()), ..Default::default() });
                    }
                    let values: Vec<f64> = scored.iter().map(|x| x.1).collect();
                    let (median, mad, z) = match robust_modified_z(&values) {
                        Some(t) => t,
                        None => return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("MAD of the {} stored anomaly scores is 0 (all scores identical) — no outlier can be named", scored.len())), ..Default::default() }),
                    };
                    let thr = threshold_sigma as f64;
                    let mut anomaly_count = 0u32;
                    let mut anomaly_node_ids: Vec<u64> = Vec::new();
                    let nodes_json: Vec<serde_json::Value> = scored.iter().enumerate().map(|(i, (id, s))| {
                        let hit = z[i] > thr;
                        if hit { anomaly_count += 1; anomaly_node_ids.push(*id); }
                        serde_json::json!({"node_id": id, "anomaly_score": s, "modified_z": z[i], "above_threshold": hit})
                    }).collect();
                    let amap = AnomalyMap {
                        map_id: executor.generate_id(),
                        method: format!("robust median/MAD modified z-score (0.6745·(x−median)/MAD) over the stored nodes' anomaly_score — NOT {method:?}: the graph carries no cube for it"),
                        threshold_sigma,
                        anomaly_count,
                        score_grid: vec![z.iter().map(|v| *v as f32).collect::<Vec<f32>>()],
                    };
                    let detail = serde_json::json!({
                        "action": "DetectAnomalies", "graph_id": graph_id,
                        "method_applied": "robust median/MAD modified z-score (0.6745·(x−median)/MAD)",
                        "basis": format!("NO cube in the action: the named detector is NOT run. Computed from the stored graph alone: the {} nodes' anomaly_score values → median {}, MAD {}, modified z-scores; the threshold applies in those units", scored.len(), median, mad),
                        "median": median, "mad": mad,
                        "threshold_rule": format!("modified z > {threshold_sigma}"),
                        "nodes": nodes_json,
                        "anomaly_node_ids": anomaly_node_ids,
                    });
                    Ok(HyperspectralModalityOutput { success: true, anomaly_map: Some(amap), measured: Some(detail), ..Default::default() })
                }

                HyperspectralModalityAction::AtmosphericCorrection { graph_id, method, atmospheric_params, radiance_cube, wavelengths_nm, empirical_line_targets, scattering_constant } => {
                    // 2026-12-11 (register: an echo — `success: true` over "requested — NOT applied").
                    // The arm only wrote a version note recording the request and returned success.
                    // Now the correction is COMPUTED when the action carries `radiance_cube`
                    // ([band][line][sample], radiance as supplied): DOS = dark object subtraction,
                    // per band the darkest pixel of the cube (corrected = L − L_dark; with
                    // `scattering_constant` supplied, the DOS-with-scattering form
                    // corrected = (L − L_dark)·c is applied and c is named in the result); Empirical =
                    // per-band gain/offset fitted by least squares from the radiance/reflectance pairs
                    // in `empirical_line_targets`; QUAC = the in-scene empirical line with the
                    // published mean-endmember-reflectance assumption ≈ 0.19 (Bernstein et al.), the
                    // simplified target-finding implemented (the brightest tenth of the pixels by
                    // band-mean radiance against the darkest pixel's spectrum) stated in the result.
                    // FLAASH and ACORN are MODTRAN-based licensed radiative-transfer codes: refused BY
                    // NAME with success false. SCS is defined nowhere in this crate (no code or
                    // comment states what it computes): refused with success false. Custom names are
                    // refused. A call with no cube is refused: nothing is marked corrected that was
                    // not. Every refusal still records the request in the graph, as before, and
                    // reports success false.
                    fn refuse(mut graph: HyperspectralGraph, executor: &PipelineExecutor, method_dbg: &str, reason: String, now: &str) -> Result<HyperspectralModalityOutput, String> {
                        graph.version += 1;
                        graph.updated_at = now.to_string();
                        graph.version_notes.push(VersionNote {
                            version: graph.version,
                            note: format!("Atmospheric correction REQUESTED ({method_dbg}) — NOT applied: {reason}"),
                            step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                        });
                        executor.save_graph(&graph)?;
                        Ok(HyperspectralModalityOutput { success: false, graph_id: Some(graph.graph_id), graph: Some(graph), error: Some(reason), ..Default::default() })
                    }
                    let mut graph = executor.load_graph(graph_id)?;
                    let now = executor.now_iso8601();
                    let method_dbg = format!("{:?}", method);
                    let refused_reason = match &method {
                        AtmosphericCorrectionMethod::FLAASH => Some("FLAASH is a MODTRAN-based radiative-transfer correction (licensed code): it is not implemented in this pipeline — no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::ACORN => Some("ACORN is a MODTRAN-based radiative-transfer correction (licensed code): it is not implemented in this pipeline — no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::SCS => Some("SCS is not defined anywhere in this crate — no code or comment states what it should compute, so it is reported as not implemented and no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::Custom(name) => Some(format!("Custom atmospheric correction method '{name}' is not implemented in this pipeline — no correction was applied")),
                        _ => None,
                    };
                    if let Some(reason) = refused_reason {
                        return refuse(graph, &executor, &method_dbg, reason, &now);
                    }
                    let Some(cube) = radiance_cube else {
                        return refuse(graph, &executor, &method_dbg, "the action carries no radiance_cube — the correction has no data to compute on, so nothing is corrected".to_string(), &now);
                    };
                    let (pixels, bands, lines, samples) = match cube_pixels(&cube) {
                        Ok(v) => v,
                        Err(e) => return refuse(graph, &executor, &method_dbg, format!("the supplied radiance_cube is not a usable [band][line][sample] cube: {e}"), &now),
                    };
                    let (fits, method_applied, per_band_notes): (Vec<Option<(f64, f64)>>, String, Vec<serde_json::Value>) = match &method {
                        AtmosphericCorrectionMethod::DOS => {
                            let darks = per_band_minima(&pixels, bands);
                            let applied = match scattering_constant {
                                Some(c) => format!("DOS with scattering: per band (L − L_dark)·c with the stated scattering constant c = {c}; the dark object is the band's darkest pixel"),
                                None => "DOS1 dark object subtraction: per band L − L_dark with the dark object = the band's darkest pixel".to_string(),
                            };
                            (dos_fits(&darks, scattering_constant), applied, Vec::new())
                        }
                        AtmosphericCorrectionMethod::Empirical => {
                            let mut ok: Vec<&EmpiricalLineTarget> = Vec::new();
                            let mut notes: Vec<serde_json::Value> = Vec::new();
                            if let Some(ts) = empirical_line_targets.as_ref() {
                                for (i, t) in ts.iter().enumerate() {
                                    if t.radiance.len() != bands || t.reflectance.len() != bands {
                                        notes.push(serde_json::json!({"target": t.name, "index": i, "reason": format!("target spectra carry radiance {} / reflectance {} values; the cube has {bands} bands", t.radiance.len(), t.reflectance.len())}));
                                    } else if t.radiance.iter().chain(t.reflectance.iter()).any(|v| !v.is_finite()) {
                                        notes.push(serde_json::json!({"target": t.name, "index": i, "reason": "a target value is not finite"}));
                                    } else {
                                        ok.push(t);
                                    }
                                }
                            }
                            if ok.len() < 2 {
                                let reason = format!("the empirical line needs at least 2 usable radiance/reflectance target pairs ({} usable of {} supplied) — no band can be fitted", ok.len(), empirical_line_targets.as_ref().map(|t| t.len()).unwrap_or(0));
                                return refuse(graph, &executor, &method_dbg, reason, &now);
                            }
                            let (fits, failures) = empirical_line_fits(&ok, bands);
                            let applied = format!("empirical line: per-band least-squares gain/offset from {} radiance/reflectance target pairs", ok.len());
                            (fits, applied, failures)
                        }
                        AtmosphericCorrectionMethod::QUAC => {
                            let (fits, notes) = quac_gains_offsets(&pixels, bands, lines, samples)?;
                            let applied = "QUAC (simplified, stated): per-band in-scene empirical line ρ = 0.19·(L − L_shade)/(L̄_em − L_shade); endmember candidates = the brightest tenth of the pixels by band-mean radiance, shade = the darkest pixel's spectrum; the 0.19 is the published mean-endmember-reflectance assumption (Bernstein et al. 2008/2012)".to_string();
                            (fits, applied, notes)
                        }
                        m => return refuse(graph, &executor, &method_dbg, format!("internal dispatch: {m:?} reached no computation branch"), &now),
                    };
                    let (corrected, applied_flags) = apply_gains_offsets(&cube, &fits);
                    let mut not_corrected = per_band_notes.clone();
                    for b in 0..bands {
                        if fits[b].is_none() {
                            not_corrected.push(serde_json::json!({"band": b, "reason": "no gain/offset was fitted for this band (see the per-band notes)"}));
                        } else if !applied_flags[b] {
                            not_corrected.push(serde_json::json!({"band": b, "reason": "the corrected values are not finite (the gain/offset overflows this band) — the original radiance is kept"}));
                        }
                    }
                    if applied_flags.iter().all(|ok| !*ok) {
                        let first = not_corrected.first().and_then(|v| v["reason"].as_str()).unwrap_or("no band could be corrected");
                        return refuse(graph, &executor, &method_dbg, format!("no band could be corrected: {first}"), &now);
                    }
                    let gains_json: Vec<serde_json::Value> = fits.iter().enumerate().map(|(b, f)| match f {
                        Some((g, o)) => serde_json::json!({"band": b, "gain": g, "offset": o}),
                        None => serde_json::json!({"band": b, "not_fitted": true}),
                    }).collect();
                    let params_note = match atmospheric_params {
                        Some(_) => "atmospheric_params supplied (aerosol model, water vapour, ozone, elevation, acquisition date) — none of the implemented methods (DOS, empirical line, QUAC) consumes them; the MODTRAN-based methods (FLAASH, ACORN) would".to_string(),
                        None => "atmospheric_params absent: not supplied — not needed by the implemented methods".to_string(),
                    };
                    let corrected_count = applied_flags.iter().filter(|ok| **ok).count();
                    let note_tail = if not_corrected.is_empty() { String::new() } else { format!("; {} band/entry not corrected — named in the result", not_corrected.len()) };
                    graph.version += 1;
                    graph.updated_at = now.clone();
                    graph.version_notes.push(VersionNote {
                        version: graph.version,
                        note: format!("Atmospheric correction APPLIED ({method_applied}) on the supplied {bands}-band radiance cube: per-band gains/offsets computed and the corrected cube returned ({corrected_count} band(s) corrected{note_tail})"),
                        step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated,
                    });
                    let detail = serde_json::json!({
                        "action": "AtmosphericCorrection", "graph_id": graph_id,
                        "method_requested": &method_dbg,
                        "method_applied": method_applied,
                        "basis": format!("computed from the supplied radiance_cube ({} bands × {} lines × {} samples, values used as supplied); corrected = gain·L + offset per band; the radiance unit is the caller's own (the action carries no unit field)", bands, lines, samples),
                        "cube_shape_bands_lines_samples": [bands, lines, samples],
                        "wavelengths_nm": match &wavelengths_nm {
                            Some(w) => serde_json::json!(w),
                            None => serde_json::json!({"absent": "not supplied; none of the implemented methods (DOS, empirical line, QUAC) consumes wavelengths (the MODTRAN-based methods this pipeline refuses do)"}),
                        },
                        "atmospheric_params_note": params_note,
                        "gains_offsets_per_band": gains_json,
                        "corrected_cube": corrected,
                        "bands_not_corrected": not_corrected,
                    });
                    executor.save_graph(&graph)?;
                    Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), measured: Some(detail), ..Default::default() })
                }

                HyperspectralModalityAction::ComputeSpectralIndex { graph_id, index, custom_formula } => {
                    let graph = executor.load_graph(graph_id)?;
                    // Compute index from signature nodes
                    let sig_nodes: Vec<&HyperspectralGraphNode> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, HyperspectralNodeType::SpectralSignatureNode))
                        .collect();
                    let index_name = format!("{:?}", index);
                    let _ = (&index_name, &sig_nodes, &custom_formula);
                    // HONEST: the cube's band values are not stored in the graph, so no index can be computed here
                    // (the previous constant 0.35 was a fabricated value). Use the `ComputeCubeIndex` action with an ENVI cube.
                    Ok(HyperspectralModalityOutput { success: false, error: Some("spectral index needs band values: graph nodes do not carry the cube; run ComputeCubeIndex with an ENVI cube path".to_string()), ..Default::default() })
                }

                HyperspectralModalityAction::ClassifyLandCover { graph_id, classifier, training_samples } => {
                    // 2026-11-27: this arm was a FABRICATED SUCCESS — a 1x1 class map [[0]] and an invented 5 classes when no training samples were given.
                    // No classifier is built here (supervised or unsupervised), so nothing is classified.
                    let _ = (graph_id, classifier, training_samples);
                    Ok(HyperspectralModalityOutput { success: false, error: Some("ClassifyLandCover: no land-cover classifier is built in this pipeline yet — no class map is returned (the old arm returned a fabricated 1x1 map)".to_string()), ..Default::default() })
                }

                HyperspectralModalityAction::QueryGraph { graph_id, query } => {
                    let graph = executor.load_graph(graph_id)?;
                    let result = match query {
                        HyperspectralGraphQuery::NodeDetail { node_id } => {
                            let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                            let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                            let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                            serde_json::json!({ "node": node, "incoming_edges": incoming, "outgoing_edges": outgoing })
                        }
                        HyperspectralGraphQuery::MaterialsByClass { material_class } => {
                            let mats: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::MaterialComponentNode))
                                .filter(|n| n.material_name.as_deref().map(|m| m.to_lowercase().contains(&material_class.to_lowercase())).unwrap_or(false))
                                .collect();
                            serde_json::json!({ "materials": mats })
                        }
                        HyperspectralGraphQuery::ChemicalComponents => {
                            let chems: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::ChemicalComponentNode))
                                .collect();
                            serde_json::json!({ "chemicals": chems })
                        }
                        HyperspectralGraphQuery::AnomalyPixels { min_score } => {
                            let anomalies: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::AnomalyNode))
                                .filter(|n| n.anomaly_score.map(|s| s >= min_score).unwrap_or(false))
                                .collect();
                            serde_json::json!({ "anomalies": anomalies })
                        }
                        HyperspectralGraphQuery::VegetationStressAreas => {
                            let stress: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::PlantStressNode | HyperspectralNodeType::VegetationHealthNode))
                                .collect();
                            serde_json::json!({ "stress_areas": stress })
                        }
                        HyperspectralGraphQuery::SpectralSignaturesInRegion { pixel_x_min, pixel_x_max, pixel_y_min, pixel_y_max } => {
                            let sigs: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::SpectralSignatureNode))
                                .filter(|n| n.pixel_location.map(|(x, y)| x >= pixel_x_min && x <= pixel_x_max && y >= pixel_y_min && y <= pixel_y_max).unwrap_or(false))
                                .collect();
                            serde_json::json!({ "signatures": sigs })
                        }
                        HyperspectralGraphQuery::EndmemberLibrary => {
                            let ems: Vec<_> = graph.nodes.iter()
                                .filter(|n| matches!(n.node_type, HyperspectralNodeType::EndmemberNode | HyperspectralNodeType::SpectralLibraryEntry))
                                .collect();
                            serde_json::json!({ "endmembers": ems })
                        }
                        HyperspectralGraphQuery::CrossModalLinks { node_id } => {
                            let links: Vec<_> = graph.edges.iter()
                                .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                                    && matches!(e.edge_type,
                                        HyperspectralEdgeType::ChemicallyLinkedToGraph |
                                        HyperspectralEdgeType::LinkedToVegetationBiology |
                                        HyperspectralEdgeType::MaterialOnSurface3D |
                                        HyperspectralEdgeType::EmissivityCorrelatesWithThermal |
                                        HyperspectralEdgeType::MaterialCrossValidatedWithRadar |
                                        HyperspectralEdgeType::MaterialCrossValidatedWithSonar |
                                        HyperspectralEdgeType::TissueLinkedToProteomics
                                    ))
                                .collect();
                            serde_json::json!({ "links": links })
                        }
                        HyperspectralGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),
                        HyperspectralGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                        HyperspectralGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
                    };
                    Ok(HyperspectralModalityOutput { success: true, query_result: Some(result), ..Default::default() })
                }

                HyperspectralModalityAction::GetGraph { graph_id } => {
                    let graph = executor.load_graph(graph_id)?;
                    Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
                }

                HyperspectralModalityAction::TriggerSemanticHook { graph_id, hook } => {
                    let mut graph = executor.load_graph(graph_id)?;
                    let now = executor.now_iso8601();
                    match hook {
                        HyperspectralSemanticHook::OnGraphCreated => {
                            graph.state = GraphStateType::SemanticEnriched;
                        }
                        HyperspectralSemanticHook::OnInferRelationships => {
                            let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                            graph.zero_shot_relations.extend(zs.accepted);
                            graph.zero_shot_rejected.extend(zs.rejected);
                            let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                            for (from, to, etype, reason) in new_edges {
                                if valid.contains(&from) && valid.contains(&to) && from != to {
                                    graph.edges.push(HyperspectralGraphEdge {
                                        edge_id: next_eid, from_node: from, to_node: to,
                                        edge_type: etype, weight: 1.0,
                                        provenance: EdgeProvenance::DerivedFromHook, version: 1,
                                        properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                                        ..Default::default()
                                    });
                                    next_eid += 1;
                                }
                            }
                        }
                        HyperspectralSemanticHook::OnEdgeCompletion => {
                            let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                            graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                        }
                        HyperspectralSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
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
                    Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
                }

                HyperspectralModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-05: a plain view of the STORED graph is written — GraphML, Cytoscape JSON or a TSV edge list (shared/graph_export.rs; every node and edge) under
            // `<data>/exports/`; a write that fails is an error. The cube and library formats (GeoTIFF, ENVI, HDF5, NetCDF, material tables, Shapefile, GeoJSON, ASTER …)
            // need the cube, its bands or spectra the stored graph does not hold: they still fail below, by name.
            if matches!(format, HyperspectralExportFormat::GraphML | HyperspectralExportFormat::Cytoscape_JSON | HyperspectralExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<graph_export::XNode> = graph.nodes.iter().map(|n| graph_export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<graph_export::XEdge> = graph.edges.iter().map(|e| graph_export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let view = match format { HyperspectralExportFormat::GraphML => graph_export::View::GraphML, HyperspectralExportFormat::Cytoscape_JSON => graph_export::View::CytoscapeJson, _ => graph_export::View::Tsv };
                return Ok(match graph_export::write("hyperspectral", graph_id, executor.generate_id(), view, &nodes, &edges) {
                    Ok(path) => HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path), ..Default::default() },
                    Err(e) => HyperspectralModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS — naming the format asked for.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{:?} has no writer in this pipeline: the stored graph holds no cube, bands or spectra for that format — nothing was written (GraphML, Cytoscape_JSON and TSV_Network are written)", format)), ..Default::default() }); }
                    let export_path = format!("/tmp/hsi_export_{}_{:?}.dat", graph_id, format);
                    // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
                    Ok(HyperspectralModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
                }

                HyperspectralModalityAction::StreamToUI { graph_id, .. } => {

                    // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

                    // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

                    let graph = executor.load_graph(graph_id)?;

                    let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

                    match stream_ui::stream_graph("hyperspectral", &value, "").await {

                        Ok(r) => {

                            let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                            Ok(HyperspectralModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                        }

                        Err(e) => Ok(HyperspectralModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

                    }

                }

                HyperspectralModalityAction::HeadlessProcess { graph_id, operations } => {
                    let mut graph = executor.load_graph(graph_id)?;
                    let now = executor.now_iso8601();
                    let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
                    for op in operations {
                        match op {
                            HyperspectralOperation::ComputeAllIndices => { not_done.push("ComputeAllIndices: not done — the stored graph holds RESULTS, not the source data / model this needs; run ComputeCubeIndex with the cube (the previous body only wrote a version note claiming the work)".to_string()); }
                            HyperspectralOperation::UpdateMaterialMap => { not_done.push("UpdateMaterialMap: not done — the stored graph holds RESULTS, not the source data / model this needs; run the cube analysis with the cube (the previous body only wrote a version note claiming the work)".to_string()); }
                            HyperspectralOperation::CrossValidateWithChemistry { chem_graph_id } => { let _ = (&chem_graph_id,); not_done.push("CrossValidateWithChemistry: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                            HyperspectralOperation::CrossValidateWithRadar { radar_graph_id } => { let _ = (&radar_graph_id,); not_done.push("CrossValidateWithRadar: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                            HyperspectralOperation::ExportMaterialReport => { not_done.push("ExportMaterialReport: not implemented (its body was empty; it used to count as success)".to_string()); }
                            HyperspectralOperation::RefineAnomalyDetection { method } => { let _ = (&method,); not_done.push("RefineAnomalyDetection: not implemented (its body was empty; it used to count as success)".to_string()); }
                        }
                    }
                    graph.updated_at = now;
                    executor.save_graph(&graph)?;
                    Ok(HyperspectralModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
                }
            }
        }

        // ─────────────────────────────────────────────────────────────────────────────
        // MAIN
        // ─────────────────────────────────────────────────────────────────────────────

/// E10 §A 48 (2026-12-01): the RX threshold (mean + σ·k of the scores) only NOMINATES anomaly pixels. Nominated pixels are grouped into
/// 8-connected REGIONS (the NearTo edges the engine derived) and each region is judged once, strength-N yes/no, with its measured evidence
/// (pixel count, bounding box shape — a 1-pixel-wide line suggests a sensor stripe —, max / mean RX score against the threshold): "a genuine
/// spectral anomaly that warrants review?". Every pixel of the region carries the verdict record (`attributes.review_judgement`); nothing is
/// removed (a NO is a reviewed nomination, kept).
async fn judge_rx_anomalies(out: String) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&out) else { return out };
    let thr = v["results"]["anomaly"]["threshold"].as_f64().unwrap_or(f64::NAN);
    let sigma = v["results"]["anomaly"]["sigma"].as_f64().unwrap_or(f64::NAN);
    let nodes = v["graph"]["nodes"].as_array().cloned().unwrap_or_default();
    let idx: std::collections::HashMap<String, usize> = nodes.iter().enumerate()
        .filter(|(_, n)| n["kind"].as_str() == Some("AnomalyPixel"))
        .filter_map(|(i, n)| Some((n["key"].as_str()?.to_string(), i))).collect();
    if idx.is_empty() { return out; }
    let mut parent: std::collections::HashMap<usize, usize> = idx.values().map(|&i| (i, i)).collect();
    fn root(p: &mut std::collections::HashMap<usize, usize>, x: usize) -> usize { let mut r = x; while p[&r] != r { r = p[&r]; } p.insert(x, r); r }
    for e in v["graph"]["edges"].as_array().cloned().unwrap_or_default() {
        if e["relation"].as_str() != Some("NearTo") { continue; }
        if let (Some(&a), Some(&b)) = (e["from"].as_str().and_then(|k| idx.get(k)), e["to"].as_str().and_then(|k| idx.get(k))) {
            let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
            if ra != rb { parent.insert(rb, ra); }
        }
    }
    let mut regions: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    let members: Vec<usize> = idx.values().copied().collect();
    for i in members { let r = root(&mut parent, i); regions.entry(r).or_default().push(i); }
    let executor = PipelineExecutor::new();
    let ex = &executor;
    let mut verdicts: Vec<(Vec<usize>, serde_json::Value)> = Vec::new();
    for (_, px) in regions {
        let scores: Vec<f64> = px.iter().filter_map(|&i| nodes[i]["attributes"]["rx_score"].as_f64()).collect();
        let geoms: Vec<(f64, f64)> = px.iter().filter_map(|&i| Some((nodes[i]["attributes"]["geom"]["x"].as_f64()?, nodes[i]["attributes"]["geom"]["y"].as_f64()?))).collect();
        let (x0, x1) = geoms.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), g| (a.min(g.0), b.max(g.0)));
        let (y0, y1) = geoms.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), g| (a.min(g.1), b.max(g.1)));
        let max = scores.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let mean = scores.iter().sum::<f64>() / scores.len().max(1) as f64;
        let q = format!(
            "Hyperspectral image, global RX anomaly detector (Mahalanobis distance of each pixel's spectrum from the scene). Threshold = mean + \
             {sigma} σ of the scores = {thr:.3}. A connected region of {} pixel(s) is above it, spanning {:.0}×{:.0} pixels (x {:.0}–{:.0}, y {:.0}–{:.0}); \
             its RX scores: max {max:.3}, mean {mean:.3}. Is this a GENUINE spectral anomaly that warrants review (not a sensor stripe, an image \
             edge, or noise)?",
            px.len(), x1 - x0 + 1.0, y1 - y0 + 1.0, x0, x1, y0, y1);
        let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
        verdicts.push((px, judge::verdict_record("hyperspectral:rx_anomaly_review", &format!("RX score >= mean + {sigma}·σ (threshold rule)"), &q, yes)));
    }
    // the per-region verdicts also go into results.anomaly.review (callers that keep only `results` — AnalyzeEnvi — still see them)
    v["results"]["anomaly"]["review"] = serde_json::json!(verdicts.iter().map(|(px, rec)| serde_json::json!({"pixels": px.len(), "judgement": rec})).collect::<Vec<_>>());
    if let Some(ns) = v["graph"]["nodes"].as_array_mut() {
        for (px, rec) in verdicts { for i in px { ns[i]["attributes"]["review_judgement"] = rec.clone(); } }
    }
    v.to_string()
}

        fn main() {
            let args: Vec<String> = std::env::args().collect();
            let mut input_json = String::new();
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); i += 2; }
                else { i += 1; }
            }
            // 2026-11-26 (EDITED, uncompiled): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
            if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
            if input_json.is_empty() {
                eprintln!("Usage: hyperspectral_imaging --input '<json>'");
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
    // 2026-11-26 (EDITED, uncompiled/untested): real.rs WIRED — its native handler (ReadEnviCube / ComputeCubeIndex) was written (c5af961) but the module was never declared, so the
    // action this crate's own messages point to could not run. It answers only its own action types; everything else falls through to the typed dispatch.
    if let Some(out) = real::try_handle(&input_json) {
        // E10 §A 48: `"judge": true` runs the RX anomaly REVIEW site over the nominated anomaly regions
        let want_judge = serde_json::from_str::<serde_json::Value>(&input_json).ok().and_then(|v| v.get("judge").and_then(|j| j.as_bool())).unwrap_or(false);
        let out = if want_judge {
            match tokio::runtime::Runtime::new() {
                Ok(rt) => rt.block_on(judge_rx_anomalies(out)),
                Err(e) => { eprintln!("hyperspectral: no async runtime for the judgement site ({e}); anomalies stay unjudged nominations"); out }
            }
        } else { out };
        println!("{}", out);
        return;
    }
            // RAW-DATA DESIGN LADDER (2026-10-16): an `Analyze` call with no
            // `data` field at all is a text-only mention with nothing real
            // to analyze (the orchestrator detected this modality in prompt
            // text, no attached data file) — a deliberate honest refusal
            // here, not an accidental type-mismatch parse error. A call that
            // DOES include `data` but with a malformed/unrecognized shape
            // still falls through to the normal parse error below, since
            // that's a real, reportable input problem, not "no data
            // provided."
            if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
                if probe.get("type").and_then(|t| t.as_str()) == Some("Analyze") && probe.get("data").is_none() {
                    println!("{}", serde_json::json!({"success": false, "error": "No raw hyperspectral data provided — this call appears to be a text-only mention with no attached data file; real hyperspectral analysis requires an actual data file"}));
                    std::process::exit(1);
                }
            }
            let input: HyperspectralModalityAction = match serde_json::from_str(&input_json) {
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

// ===== K14 (EDITED 2026-11-25, uncompiled/untested): native per-span `Measure` — same contract as the audio/EEG Measure: spans in, measured descriptors out, `too_short`/`empty`/`invalid` reported (never padded, never invented). =====
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureSpan { pub id: String, pub start_s: f64, pub end_s: f64 }
#[allow(dead_code)]
fn mz_q(v: &mut Vec<f64>, p: f64) -> serde_json::Value { if v.is_empty() { return serde_json::Value::Null; } v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); serde_json::json!(v[(((v.len() - 1) as f64) * p) as usize]) }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SpectrumItem { pub id: String, pub wavelengths_nm: Vec<f32>, pub values: Vec<f32> }
/// Spectrum descriptors per item: band count / range, mean, value-weighted centroid (nm), least-squares slope (per µm), peak wavelength, and CONTINUUM-REMOVED absorption (upper convex hull continuum; depth = 1 − value/hull): deepest depth and its wavelength. Wavelengths must be strictly increasing and match `values`, else `invalid` with the reason.
/// H-dep (EDITED 2026-11-26, uncompiled/untested): native .mat cube reader (see `ReadMatCube`). Column-major: value(r, c, b) = re[r + rows·(c + cols·b)]. No pixel or band cap.
/// Choosing among several variables is never guessed: one 3-D numeric array is taken, several without `variable` is an error naming them. Label 0 is reported like any class
/// (the benchmark scenes use it for "unlabelled", which is the dataset's convention — stated, not applied).
fn read_mat_cube(path: &str, variable: Option<&str>, gt_path: Option<&str>, gt_var: Option<&str>) -> Result<serde_json::Value, String> {
    fn pick<'a>(vars: &'a std::collections::BTreeMap<String, matfile::MatVal>, want: Option<&str>, rank: usize, what: &str) -> Result<(&'a String, &'a matfile::MatVal), String> {
        if let Some(w) = want { return vars.get_key_value(w).ok_or_else(|| format!("variable '{w}' not in the file (has: {})", vars.keys().cloned().collect::<Vec<_>>().join(", "))); }
        let c: Vec<_> = vars.iter().filter(|(_, v)| v.as_f64s().is_some() && v.dims().len() == rank).collect();
        match c.len() { 1 => Ok(c[0]), 0 => Err(format!("no {rank}-D numeric array ({what}) in the file (variables: {})", vars.keys().cloned().collect::<Vec<_>>().join(", "))),
            _ => Err(format!("several {rank}-D numeric arrays ({}) — name the {what} with the variable field", c.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", "))) }
    }
    let vars = matfile::read(path)?;
    let (name, cube) = pick(&vars, variable, 3, "cube")?;
    let d = cube.dims().to_vec(); if d.len() != 3 { return Err(format!("'{name}' has dims {d:?}, not rows × cols × bands")); }
    let (rows, cols, bands) = (d[0], d[1], d[2]); let re = cube.as_f64s().ok_or("cube is not numeric")?; let px = rows * cols;
    if re.len() != px * bands { return Err(format!("'{name}': {} values for dims {d:?}", re.len())); }
    let band = |b: usize| &re[b * px..(b + 1) * px];
    let stats: Vec<serde_json::Value> = (0..bands).map(|b| { let v = band(b); let n = v.len() as f64; let m = v.iter().sum::<f64>() / n; let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n;
        serde_json::json!({"band": b + 1, "mean": m, "std": var.sqrt(), "min": v.iter().cloned().fold(f64::INFINITY, f64::min), "max": v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)}) }).collect();
    let mut out = serde_json::json!({"engine": "native MATLAB Level-5 reader (shared/matfile.rs)", "file": path, "variable": name, "class": match cube { matfile::MatVal::Num { class, .. } => *class, _ => "?" },
        "rows": rows, "cols": cols, "bands": bands, "pixels": px, "band_stats": stats, "layout": "column-major rows × cols × bands as stored"});
    if let Some(g) = gt_path {
        let gv = matfile::read(g)?; let (gname, gt) = pick(&gv, gt_var, 2, "label map")?;
        if gt.dims() != [rows, cols] { return Err(format!("label map '{gname}' dims {:?} do not match the cube's {rows} × {cols}", gt.dims())); }
        let lab = gt.as_f64s().ok_or("label map is not numeric")?;
        let mut cls: std::collections::BTreeMap<i64, (usize, Vec<f64>)> = std::collections::BTreeMap::new();
        for p in 0..px { let e = cls.entry(lab[p] as i64).or_insert_with(|| (0, vec![0.0; bands])); e.0 += 1; for b in 0..bands { e.1[b] += re[b * px + p]; } }
        out["ground_truth"] = serde_json::json!({"file": g, "variable": gname, "classes": cls.iter().map(|(k, (n, s))| serde_json::json!({"label": k, "pixels": n, "mean_spectrum": s.iter().map(|x| x / *n as f64).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "note": "every label is reported, 0 included (the benchmark scenes use 0 for unlabelled pixels — the dataset's convention, not applied here)"});
    }
    Ok(out)
}

fn measure_spectra(items: &[SpectrumItem]) -> serde_json::Value {
    let mut out = Vec::new();
    for it in items {
        let n = it.values.len();
        if n < 3 || it.wavelengths_nm.len() != n { out.push(serde_json::json!({ "id": it.id, "status": "invalid", "reason": "need >= 3 bands and wavelengths_nm of equal length" })); continue; }
        if it.wavelengths_nm.windows(2).any(|w| !(w[1] > w[0])) { out.push(serde_json::json!({ "id": it.id, "status": "invalid", "reason": "wavelengths_nm must be strictly increasing" })); continue; }
        let x: Vec<f64> = it.wavelengths_nm.iter().map(|v| *v as f64).collect(); let y: Vec<f64> = it.values.iter().map(|v| *v as f64).collect();
        let mean = y.iter().sum::<f64>() / n as f64; let sum_y: f64 = y.iter().sum();
        let centroid = if sum_y > 0.0 { Some(x.iter().zip(y.iter()).map(|(a, b)| a * b).sum::<f64>() / sum_y) } else { None };
        let um: Vec<f64> = x.iter().map(|v| v / 1000.0).collect(); let mu = um.iter().sum::<f64>() / n as f64;
        let sxx: f64 = um.iter().map(|u| (u - mu).powi(2)).sum(); let sxy: f64 = um.iter().zip(y.iter()).map(|(u, v)| (u - mu) * (v - mean)).sum();
        let slope = if sxx > 0.0 { Some(sxy / sxx) } else { None };
        let pk = (0..n).max_by(|&i, &j| y[i].partial_cmp(&y[j]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
        // upper hull (monotone chain)
        let mut h: Vec<usize> = Vec::new();
        for i in 0..n { while h.len() >= 2 { let (a, b) = (h[h.len() - 2], h[h.len() - 1]); let cross = (x[b] - x[a]) * (y[i] - y[a]) - (y[b] - y[a]) * (x[i] - x[a]); if cross >= 0.0 { h.pop(); } else { break; } } h.push(i); }
        let (mut best, mut best_nm) = (0.0f64, None);
        for w in h.windows(2) { for k in w[0]..=w[1] { let t = (x[k] - x[w[0]]) / (x[w[1]] - x[w[0]]); let hv = y[w[0]] + t * (y[w[1]] - y[w[0]]); if hv > 0.0 { let d = 1.0 - y[k] / hv; if d > best { best = d; best_nm = Some(x[k]); } } } }
        out.push(serde_json::json!({ "id": it.id, "status": "ok", "bands": n, "range_nm": [x[0], x[n - 1]], "mean": mean, "centroid_nm": centroid, "slope_per_um": slope, "peak_nm": x[pk], "deepest_absorption_depth": best, "deepest_absorption_nm": best_nm }));
    }
    serde_json::json!({ "spectra": out, "method": "continuum removal against the upper convex hull of the spectrum; slope = least squares of value on wavelength in µm" })
}

/// MEASURED absorption features (2026-12-01; the engine measures, the model only names). Standard continuum removal:
///   1. the continuum = the upper convex hull of (wavelength, reflectance) over the FULL spectrum (every band);
///   2. continuum-removed reflectance cr = r / hull;
///   3. each gap between consecutive hull vertices with a band below the hull is one feature: centre = the band of minimum cr,
///      depth = 1 − cr_min, width = full width where cr ≤ 1 − depth/2 (walking out from the centre inside the gap),
///      symmetry = (right half − left half) / width (0 = symmetric, positive = right-skewed, as the struct documents).
/// Nothing is thresholded or invented: a gap whose minimum is not below the continuum is not a feature. Bands must be in wavelength order
/// (sorted here by wavelength; NaN bands are skipped).
fn measure_absorption_features(spectrum: &[f32], wavelengths: &[f32]) -> Vec<AbsorptionFeature> {
    let mut pts: Vec<(f32, f32)> = spectrum.iter().zip(wavelengths.iter()).filter(|(r, w)| r.is_finite() && w.is_finite()).map(|(r, w)| (*w, *r)).collect();
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let n = pts.len();
    if n < 3 { return vec![]; }
    // upper hull (monotone chain), as indices into pts
    let mut hull: Vec<usize> = Vec::new();
    for i in 0..n {
        while hull.len() >= 2 {
            let (a, b) = (pts[hull[hull.len() - 2]], pts[hull[hull.len() - 1]]);
            let c = pts[i];
            let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            if cross >= 0.0 { hull.pop(); } else { break; }
        }
        hull.push(i);
    }
    let cont = |i: usize, a: usize, b: usize| -> f32 {
        let (pa, pb) = (pts[a], pts[b]);
        if (pb.0 - pa.0).abs() < f32::EPSILON { return pa.1; }
        pa.1 + (pb.1 - pa.1) * (pts[i].0 - pa.0) / (pb.0 - pa.0)
    };
    let mut out = Vec::new();
    for w in hull.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a + 1 { continue; }
        let cr: Vec<(usize, f32)> = ((a + 1)..b).filter_map(|i| { let c = cont(i, a, b); if c > 0.0 { Some((i, pts[i].1 / c)) } else { None } }).collect();
        let Some(&(m, cr_min)) = cr.iter().min_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal)) else { continue };
        if cr_min >= 1.0 { continue; }
        let depth = 1.0 - cr_min;
        let half = 1.0 - depth / 2.0;
        let crv = |i: usize| -> f32 { let c = cont(i, a, b); if c > 0.0 { pts[i].1 / c } else { 1.0 } };
        let mut l = m;
        while l > a && crv(l - 1) <= half { l -= 1; }
        let mut r = m;
        while r < b && crv(r + 1) <= half { r += 1; }
        let width = pts[r].0 - pts[l].0;
        let symmetry = if width > 0.0 { ((pts[r].0 - pts[m].0) - (pts[m].0 - pts[l].0)) / width } else { 0.0 };
        out.push(AbsorptionFeature {
            feature_id: out.len() as u64 + 1,
            center_wavelength_nm: pts[m].0,
            depth,
            width_nm: width,
            symmetry,
            associated_compound: None,
            molecular_bond: None,
        });
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// 2026-12-11: REAL COMPUTATIONS for the DetectAnomalies / AtmosphericCorrection /
// UnmixPixel arms. No new dependency (Cargo.toml untouched): the linear algebra
// is implemented here — Gauss–Jordan with pivot checks, Gram–Schmidt column
// independence, the Lawson–Hanson active set, the ARD evidence loop.
// ─────────────────────────────────────────────────────────────────────────────

/// Pivot tolerance for the Gauss–Jordan solvers below (same order as real.rs's solve_inverse).
const PIVOT_TOL: f64 = 1e-12;
/// A column joins the independent basis when its residual keeps a relative norm above this.
const REL_DEP_TOL: f64 = 1e-9;
/// FCLS sum-to-one weighting δ (the appended row/column of Heinz & Chang 2001): this
/// implementation's stated value — large enough that the equality binds; named in every FCLS result.
const FCLS_DELTA: f64 = 1.0e4;
/// NMF multiplicative-update iterations (stated in every NMF result).
const NMF_ITERATIONS: u32 = 200;
/// Sparse-Bayesian ARD iteration cap (stated in every SparseBayesian result).
const SBL_MAX_ITERATIONS: u32 = 500;

/// Gauss–Jordan inverse with partial pivoting; None when singular, non-square or empty.
fn gauss_jordan_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return None; }
    let mut m: Vec<Vec<f64>> = a.iter().enumerate()
        .map(|(i, row)| { let mut r = row.clone(); r.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 })); r })
        .collect();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| m[x][c].abs().partial_cmp(&m[y][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if m[p][c].abs() < PIVOT_TOL { return None; }
        m.swap(c, p);
        let d = m[c][c];
        for j in 0..2 * n { m[c][j] /= d; }
        for i in 0..n {
            if i != c {
                let f = m[i][c];
                if f != 0.0 { for j in 0..2 * n { m[i][j] -= f * m[c][j]; } }
            }
        }
    }
    Some(m.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// Solves A x = b by Gauss–Jordan with partial pivoting on the augmented matrix;
/// None when singular or the shapes do not match.
fn solve_linear_system(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a.len();
    if n == 0 || b.len() != n || a.iter().any(|r| r.len() != n) { return None; }
    let mut aug: Vec<Vec<f64>> = a.iter().enumerate().map(|(i, row)| { let mut r = row.clone(); r.push(b[i]); r }).collect();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| aug[x][c].abs().partial_cmp(&aug[y][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if aug[p][c].abs() < PIVOT_TOL { return None; }
        aug.swap(c, p);
        let d = aug[c][c];
        for j in c..=n { aug[c][j] /= d; }
        for i in 0..n {
            if i != c {
                let f = aug[i][c];
                if f != 0.0 { for j in c..=n { aug[i][j] -= f * aug[c][j]; } }
            }
        }
    }
    Some((0..n).map(|i| aug[i][n]).collect())
}

/// Indices of a maximal set of linearly independent columns of a row-major matrix (modified
/// Gram–Schmidt over the columns). Used to rank an endmember matrix and to find the non-degenerate
/// band subspace when a covariance is singular. Empty when the shape is inconsistent.
fn independent_columns(m: &[Vec<f64>], n_cols: usize) -> Vec<usize> {
    let n_rows = m.len();
    if n_cols == 0 || m.iter().any(|r| r.len() < n_cols) { return Vec::new(); }
    let mut basis: Vec<Vec<f64>> = Vec::new(); // orthonormalised kept columns
    let mut kept: Vec<usize> = Vec::new();
    for c in 0..n_cols {
        let mut v: Vec<f64> = (0..n_rows).map(|r| m[r][c]).collect();
        let orig_norm: f64 = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if !orig_norm.is_finite() || orig_norm <= 0.0 { continue; }
        for b in &basis {
            let proj: f64 = v.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            for (x, y) in v.iter_mut().zip(b) { *x -= proj * y; }
        }
        let resid: f64 = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if resid > REL_DEP_TOL * orig_norm {
            let inv = 1.0 / resid;
            for x in v.iter_mut() { *x *= inv; }
            basis.push(v);
            kept.push(c);
        }
    }
    kept
}

/// The rows of `m` restricted to the given column indices.
fn restrict_columns(m: &[Vec<f64>], cols: &[usize]) -> Vec<Vec<f64>> {
    m.iter().map(|row| cols.iter().map(|&c| row[c]).collect()).collect()
}

/// The Mahalanobis background fitted on `pixels` (pixel-major band vectors, all of equal length):
/// the mean and the covariance over the NON-DEGENERATE band subspace. Zero-variance bands are
/// dropped first, then bands linearly dependent on the kept ones (Gram–Schmidt over the centred
/// band columns), so the covariance of the retained bands is positive definite whenever the pixel
/// count exceeds its width — a singular covariance (more bands than pixels, a constant band) is
/// thus detected, reported, and the distance computed on the retained subspace.
#[derive(Debug)]
struct MahalanobisFit {
    n_pixels: usize,
    bands_used: Vec<usize>,
    constant_bands: Vec<usize>,
    dependent_bands: Vec<usize>,
    /// mean over ALL bands (scores index it through `bands_used`)
    mean: Vec<f64>,
    inv_cov: Vec<Vec<f64>>,
}

fn fit_mahalanobis_background(pixels: &[Vec<f64>]) -> Result<MahalanobisFit, String> {
    let n = pixels.len();
    let b = pixels.first().map(|p| p.len()).unwrap_or(0);
    if n < 2 { return Err(format!("a background covariance needs at least 2 pixels (got {n})")); }
    if b == 0 { return Err("the pixel spectra carry no bands".to_string()); }
    if pixels.iter().any(|p| p.len() != b) { return Err("pixel spectra of unequal band counts".to_string()); }
    if pixels.iter().flatten().any(|v| !v.is_finite()) { return Err("a background pixel value is not finite".to_string()); }
    let mean: Vec<f64> = (0..b).map(|k| pixels.iter().map(|p| p[k]).sum::<f64>() / n as f64).collect();
    // zero-variance (constant) bands first
    let mut constant_bands = Vec::new();
    let mut kept: Vec<usize> = Vec::new();
    for k in 0..b {
        let var: f64 = pixels.iter().map(|p| { let d = p[k] - mean[k]; d * d }).sum::<f64>() / n as f64;
        if var <= 1e-30 { constant_bands.push(k); } else { kept.push(k); }
    }
    if kept.is_empty() { return Err("every band is constant across the background pixels — no covariance exists".to_string()); }
    // centred columns of the kept bands, then the independent subset (so the covariance is invertible)
    let centred: Vec<Vec<f64>> = (0..n).map(|p| kept.iter().map(|&k| pixels[p][k] - mean[k]).collect()).collect();
    let indep = independent_columns(&centred, kept.len());
    let dependent_bands: Vec<usize> = (0..kept.len()).filter(|ki| !indep.contains(ki)).map(|ki| kept[*ki]).collect();
    let bands_used: Vec<usize> = indep.iter().map(|&ki| kept[ki]).collect();
    let bu = bands_used.len();
    let mut cov = vec![vec![0.0f64; bu]; bu];
    for p in pixels {
        let d: Vec<f64> = bands_used.iter().map(|&k| p[k] - mean[k]).collect();
        for i in 0..bu { for j in 0..bu { cov[i][j] += d[i] * d[j]; } }
    }
    for i in 0..bu { for j in 0..bu { cov[i][j] /= n as f64; } }
    let inv_cov = gauss_jordan_inverse(&cov).ok_or_else(|| "the background covariance over the retained bands could not be inverted".to_string())?;
    Ok(MahalanobisFit { n_pixels: n, bands_used, constant_bands, dependent_bands, mean, inv_cov })
}

/// One-line statement of which bands the background covariance was fitted on.
fn fit_description(fit: &MahalanobisFit) -> String {
    if fit.constant_bands.is_empty() && fit.dependent_bands.is_empty() {
        format!("covariance full rank over all {} bands", fit.bands_used.len())
    } else {
        format!("covariance computed on the non-degenerate band subspace {:?} (constant bands dropped {:?}, linearly dependent bands removed {:?})", fit.bands_used, fit.constant_bands, fit.dependent_bands)
    }
}

/// RX score per pixel: the squared Mahalanobis distance zᵀΣ⁻¹z of the pixel from the background
/// mean over the fitted band subspace.
fn mahalanobis_scores(fit: &MahalanobisFit, pixels: &[Vec<f64>]) -> Result<Vec<f64>, String> {
    pixels.iter().map(|p| {
        if p.len() != fit.mean.len() { return Err(format!("pixel spectrum has {} bands, the background was fitted on {}", p.len(), fit.mean.len())); }
        let mut acc = 0.0f64;
        for i in 0..fit.bands_used.len() {
            let di = p[fit.bands_used[i]] - fit.mean[fit.bands_used[i]];
            for j in 0..fit.bands_used.len() {
                let dj = p[fit.bands_used[j]] - fit.mean[fit.bands_used[j]];
                acc += di * fit.inv_cov[i][j] * dj;
            }
        }
        Ok(acc)
    }).collect()
}

/// Mean and population standard deviation of the scores, and the threshold mean ± sigma·std
/// (`above = true` flags large scores; `false` flags small ones — CBAD's small cosines).
fn sigma_threshold(scores: &[f64], sigma: f32, above: bool) -> (f64, f64, f64) {
    let n = scores.len() as f64;
    let mean = scores.iter().sum::<f64>() / n;
    let var = scores.iter().map(|x| { let d = x - mean; d * d }).sum::<f64>() / n;
    let std = var.sqrt();
    let thr = if above { mean + sigma as f64 * std } else { mean - sigma as f64 * std };
    (mean, std, thr)
}

fn grid_from_scores(scores: &[f64], lines: usize, samples: usize) -> Vec<Vec<f32>> {
    (0..lines).map(|l| (0..samples).map(|s| scores[l * samples + s] as f32).collect()).collect()
}

fn count_anomalies(scores: &[f64], thr: f64, samples: usize, above: bool) -> (u32, Vec<serde_json::Value>) {
    let mut count = 0u32;
    let mut out = Vec::new();
    for (p, &v) in scores.iter().enumerate() {
        if (above && v >= thr) || (!above && v <= thr) {
            count += 1;
            out.push(serde_json::json!({"line": p / samples, "sample": p % samples, "score": v}));
        }
    }
    (count, out)
}

/// A supplied cube [band][line][sample] → pixel-major band vectors (f64), row-major over
/// (line, sample). Every band must carry the same lines and every line the same samples;
/// non-finite cells are refused. Returns (pixels, bands, lines, samples).
fn cube_pixels(cube: &[Vec<Vec<f32>>]) -> Result<(Vec<Vec<f64>>, usize, usize, usize), String> {
    let bands = cube.len();
    if bands == 0 { return Err("the cube carries no bands".to_string()); }
    let lines = cube[0].len();
    if lines == 0 { return Err("the cube carries no lines".to_string()); }
    let samples = cube[0][0].len();
    if samples == 0 { return Err("the cube carries no samples".to_string()); }
    for (b, band) in cube.iter().enumerate() {
        if band.len() != lines { return Err(format!("band {b} carries {} lines, band 0 carries {lines}", band.len())); }
        for (l, line) in band.iter().enumerate() {
            if line.len() != samples { return Err(format!("band {b} line {l} carries {} samples, band 0 line 0 carries {samples}", line.len())); }
            if line.iter().any(|v| !v.is_finite()) { return Err(format!("band {b} line {l} carries a non-finite value")); }
        }
    }
    let mut pixels = vec![vec![0.0f64; bands]; lines * samples];
    for (b, band) in cube.iter().enumerate() {
        for (l, line) in band.iter().enumerate() {
            for (s, &v) in line.iter().enumerate() {
                pixels[l * samples + s][b] = v as f64;
            }
        }
    }
    Ok((pixels, bands, lines, samples))
}

/// Pixel indices in the local neighbourhood of (line, sample): the box of half-width `outer`,
/// excluding either the guard box of half-width `guard` (dual window) or the pixel alone
/// (`exclude_pixel_only`). Boxes clip at the scene borders.
fn local_background_indices(lines: usize, samples: usize, line: usize, sample: usize, outer: u32, guard: u32, exclude_pixel_only: bool) -> Vec<usize> {
    let outer_i = outer as usize;
    let guard_i = guard as usize;
    let lo_l = line.saturating_sub(outer_i);
    let hi_l = (line + outer_i + 1).min(lines);
    let lo_s = sample.saturating_sub(outer_i);
    let hi_s = (sample + outer_i + 1).min(samples);
    let mut out = Vec::new();
    for l in lo_l..hi_l {
        for s in lo_s..hi_s {
            let keep = if exclude_pixel_only {
                !(l == line && s == sample)
            } else {
                let dl = if l > line { l - line } else { line - l };
                let ds = if s > sample { s - sample } else { sample - s };
                dl > guard_i || ds > guard_i
            };
            if keep { out.push(l * samples + s); }
        }
    }
    out
}

/// Scores every pixel against its own neighbourhood. `use_cosine` gives CBAD's cosine to the local
/// mean (small = anomalous); otherwise the local RX squared Mahalanobis distance, the neighbourhood
/// fitted per window (constant/dependent bands dropped per window). Returns one score per pixel
/// (None where the neighbourhood cannot support the statistic) with the per-pixel reasons.
fn local_neighbourhood_scores(
    pixels: &[Vec<f64>], lines: usize, samples: usize,
    outer: u32, guard: u32, exclude_pixel_only: bool, use_cosine: bool,
) -> (Vec<Option<f64>>, Vec<serde_json::Value>) {
    let npx = lines * samples;
    let mut scores: Vec<Option<f64>> = vec![None; npx];
    let mut failures = Vec::new();
    for l in 0..lines {
        for s in 0..samples {
            let p = l * samples + s;
            let idx = local_background_indices(lines, samples, l, s, outer, guard, exclude_pixel_only);
            if use_cosine {
                if idx.is_empty() {
                    failures.push(serde_json::json!({"line": l, "sample": s, "reason": format!("no neighbour in the local window (outer half-width {outer})")}));
                    continue;
                }
                let mut mean = vec![0.0f64; pixels[p].len()];
                for &i in &idx { for (k, v) in pixels[i].iter().enumerate() { mean[k] += v; } }
                for v in mean.iter_mut() { *v /= idx.len() as f64; }
                let dot: f64 = pixels[p].iter().zip(&mean).map(|(x, y)| x * y).sum::<f64>();
                let np = pixels[p].iter().map(|x| x * x).sum::<f64>().sqrt();
                let nm = mean.iter().map(|x| x * x).sum::<f64>().sqrt();
                if np <= 1e-12 || nm <= 1e-12 {
                    failures.push(serde_json::json!({"line": l, "sample": s, "reason": "the pixel spectrum or the local mean has zero norm — the cosine is undefined"}));
                    continue;
                }
                let cos = (dot / (np * nm)).clamp(-1.0, 1.0);
                if !cos.is_finite() {
                    failures.push(serde_json::json!({"line": l, "sample": s, "reason": "the cosine is not finite (the dot product overflows on these values)"}));
                    continue;
                }
                scores[p] = Some(cos);
            } else {
                if idx.len() < 2 {
                    failures.push(serde_json::json!({"line": l, "sample": s, "reason": format!("the neighbourhood holds {} background pixel(s); at least 2 are needed for a covariance", idx.len())}));
                    continue;
                }
                let bg: Vec<Vec<f64>> = idx.iter().map(|&i| pixels[i].clone()).collect();
                let fit = match fit_mahalanobis_background(&bg) {
                    Ok(f) => f,
                    Err(e) => { failures.push(serde_json::json!({"line": l, "sample": s, "reason": e})); continue; }
                };
                match mahalanobis_scores(&fit, std::slice::from_ref(&pixels[p])) {
                    Ok(sc) if sc[0].is_finite() => scores[p] = Some(sc[0]),
                    Ok(_) => failures.push(serde_json::json!({"line": l, "sample": s, "reason": "the local score is not finite (the covariance inverse overflows on this window)"})),
                    Err(e) => failures.push(serde_json::json!({"line": l, "sample": s, "reason": e})),
                }
            }
        }
    }
    (scores, failures)
}

/// The kernelised RX (Kwon & Nasrabadi form) over all pixels: the RBF kernel gram matrix K
/// (K[i][j] = exp(−γ‖xᵢ−xⱼ‖²), γ stated), ridged by λ = 1e-6·trace(K)/N (stated), inverted by
/// Gauss–Jordan; score(r) = (k_r − k̄)ᵀK⁻¹(k_r − k̄) with k̄ = K·1/N.
fn kernel_rx_scores(pixels: &[Vec<f64>], bands: usize, gamma: f64) -> Result<Vec<f64>, String> {
    let npx = pixels.len();
    if npx < 2 { return Err(format!("the kernelised RX needs at least 2 pixels (got {npx})")); }
    if npx > 8192 {
        return Err(format!("the kernelised RX needs the {npx}×{npx} kernel gram matrix (≈ {:.1} GiB as f64) inverted in memory — above this implementation's computability bound (8192 pixels); no score was computed", npx as f64 * npx as f64 * 8.0 / 1073741824.0));
    }
    let mut k = vec![vec![0.0f64; npx]; npx];
    for i in 0..npx {
        for j in (i + 1)..npx {
            let d2: f64 = (0..bands).map(|b| { let d = pixels[i][b] - pixels[j][b]; d * d }).sum::<f64>();
            let v = (-gamma * d2).exp();
            k[i][j] = v;
            k[j][i] = v;
        }
        k[i][i] = 1.0; // exp(0)
    }
    let ridge = 1e-6 * (0..npx).map(|i| k[i][i]).sum::<f64>() / npx as f64;
    for i in 0..npx { k[i][i] += ridge; }
    let inv = gauss_jordan_inverse(&k).ok_or_else(|| "the kernel gram matrix stays singular under the stated ridge — the kernelised RX is not computable for this cube".to_string())?;
    let k_mu: Vec<f64> = (0..npx).map(|j| (0..npx).map(|i| k[i][j]).sum::<f64>() / npx as f64).collect();
    Ok((0..npx).map(|i| {
        let z: Vec<f64> = (0..npx).map(|a| k[i][a] - k_mu[a]).collect();
        let mut acc = 0.0f64;
        for a in 0..npx { for b in 0..npx { acc += z[a] * inv[a][b] * z[b]; } }
        acc
    }).collect())
}

/// Everything one cube run of DetectAnomalies reports.
struct CubeAnomalyRun {
    anomaly_map: AnomalyMap,
    detail: serde_json::Value,
}

/// Computes the NAMED anomaly detector on a supplied cube. Errors state why the detector could not
/// run (shape, too few pixels, singular background that even the subspace cannot fix, custom name).
fn detect_anomalies_on_cube(
    cube: &[Vec<Vec<f32>>],
    method: &AnomalyDetectionMethod,
    threshold_sigma: f32,
    outer_window_half: Option<u32>,
    guard_window_half: Option<u32>,
    kernel_gamma: Option<f32>,
    map_id: u64,
) -> Result<CubeAnomalyRun, String> {
    let (pixels, bands, lines, samples) = cube_pixels(cube)?;
    let npx = lines * samples;
    match method {
        AnomalyDetectionMethod::RXDetector => {
            let fit = fit_mahalanobis_background(&pixels)?;
            let scores = mahalanobis_scores(&fit, &pixels)?;
            if scores.iter().any(|s| !s.is_finite()) {
                return Err("the RX scores are not finite for this cube (the covariance inverse overflows the arithmetic on these values) — no score is reported".to_string());
            }
            let (mean, std, thr) = sigma_threshold(&scores, threshold_sigma, true);
            let (anomaly_count, anomalies) = count_anomalies(&scores, thr, samples, true);
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?} (global RX: squared Mahalanobis distance of each pixel from the scene background; covariance inverted by Gauss–Jordan with a pivot check)", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid_from_scores(&scores, lines, samples),
            };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": "global RX (squared Mahalanobis distance zᵀΣ⁻¹z from the background mean)",
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples): background = all {} pixels; {}", bands, lines, samples, fit.n_pixels, fit_description(&fit)),
                "bands_used": fit.bands_used,
                "constant_bands": fit.constant_bands,
                "dependent_bands": fit.dependent_bands,
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "anomaly_count": anomaly_count, "anomalies": anomalies,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::KernelRX => {
            let gamma = kernel_gamma.unwrap_or(1.0 / bands as f32) as f64;
            let scores = kernel_rx_scores(&pixels, bands, gamma)?;
            if scores.iter().any(|s| !s.is_finite()) {
                return Err("the kernelised RX scores are not finite for this cube (the gram inverse overflows the arithmetic on these values) — no score is reported".to_string());
            }
            let (mean, std, thr) = sigma_threshold(&scores, threshold_sigma, true);
            let (anomaly_count, anomalies) = count_anomalies(&scores, thr, samples, true);
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?} (kernelised RX, Kwon & Nasrabadi form, RBF kernel exp(−γ‖x−z‖²))", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid_from_scores(&scores, lines, samples),
            };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": "kernelised RX (Kwon & Nasrabadi): score(r) = (k_r − k̄)ᵀK⁻¹(k_r − k̄) over the RBF kernel gram matrix K",
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples): kernel = RBF exp(−γ‖x−z‖²) with γ = {gamma} ({}); gram matrix {npx}×{npx}, ridged by λ = 1e-6·trace(K)/N (stated), inverted by Gauss–Jordan", bands, lines, samples, if kernel_gamma.is_some() { "input kernel_gamma" } else { "the default 1/bands" }),
                "kernel": "RBF exp(−γ‖x−z‖²)", "gamma": gamma,
                "gamma_source": if kernel_gamma.is_some() { "input kernel_gamma" } else { "default 1/bands (stated)" },
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "anomaly_count": anomaly_count, "anomalies": anomalies,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::LocalRX | AnomalyDetectionMethod::LRX | AnomalyDetectionMethod::CBAD => {
            let use_cosine = matches!(method, AnomalyDetectionMethod::CBAD);
            let is_lrx = matches!(method, AnomalyDetectionMethod::LRX);
            let (outer, guard, exclude_pixel_only) = if use_cosine {
                (outer_window_half.unwrap_or(2), 0u32, true)
            } else if is_lrx {
                let outer = outer_window_half.unwrap_or(2);
                let guard = guard_window_half.unwrap_or(1);
                if outer <= guard {
                    return Err(format!("LRX's dual window needs the guard half-width ({guard}) strictly smaller than the outer half-width ({outer}): with outer ≤ guard the background ring is empty"));
                }
                (outer, guard, false)
            } else {
                (outer_window_half.unwrap_or(2), 0u32, true)
            };
            let (scores, failures) = local_neighbourhood_scores(&pixels, lines, samples, outer, guard, exclude_pixel_only, use_cosine);
            let scored: Vec<(usize, f64)> = scores.iter().enumerate()
                .filter_map(|(p, s)| match s { Some(v) => Some((p, *v)), None => None })
                .collect();
            if scored.is_empty() {
                let reason = failures.first().and_then(|f| f["reason"].as_str()).unwrap_or("the neighbourhoods cannot support the detector");
                return Err(format!("no pixel could be scored by {method:?} — first reason: {reason}"));
            }
            let vals: Vec<f64> = scored.iter().map(|x| x.1).collect();
            let (mean, std, thr) = sigma_threshold(&vals, threshold_sigma, !use_cosine);
            let mut anomaly_count = 0u32;
            let mut anomalies = Vec::new();
            for (p, v) in &scored {
                let hit = if use_cosine { *v <= thr } else { *v >= thr };
                if hit {
                    anomaly_count += 1;
                    anomalies.push(serde_json::json!({"line": p / samples, "sample": p % samples, "score": v}));
                }
            }
            let grid: Vec<Vec<f32>> = (0..lines).map(|l| (0..samples).map(|s| scores[l * samples + s].map(|v| v as f32).unwrap_or(0.0)).collect()).collect();
            let unscored: Vec<serde_json::Value> = scores.iter().enumerate()
                .filter_map(|(p, s)| if s.is_none() { Some(serde_json::json!({"line": p / samples, "sample": p % samples})) } else { None })
                .collect();
            let method_name = if use_cosine {
                "CBAD (cosine of the angle between each pixel and its local mean; anomalies are SMALL cosines — the threshold is mean − kσ)"
            } else if is_lrx {
                "LRX (local RX against the DUAL window stated: the outer box minus the guard box, fitted per window)"
            } else {
                "LocalRX (local RX against the stated local window, the pixel itself excluded, fitted per window)"
            };
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?}: {method_name}", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid,
            };
            let window_note = if is_lrx { format!("outer half-width {outer}, guard half-width {guard}") } else { format!("outer half-width {outer}") };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": method_name,
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples), each pixel scored against its own neighbourhood ({}; defaults stated because the input names no size); {}", bands, lines, samples, window_note, if use_cosine { "score = cos(pixel, local mean), the mean over the window minus the pixel" } else { "score = squared Mahalanobis distance, covariance fitted per neighbourhood (constant/dependent bands dropped per window)" }),
                "window": { "outer_half": outer, "guard_half": guard, "note": "defaults stated here when the input names no size" },
                "threshold_rule": if use_cosine { format!("mean − {threshold_sigma}·σ of the computed scores (small cosines are the anomalies)") } else { format!("mean + {threshold_sigma}·σ of the computed scores") },
                "score_mean": mean, "score_std": std, "threshold": thr,
                "anomaly_count": anomaly_count, "anomalies": anomalies,
                "unscored_pixels": unscored,
                "unscored_note": "grid cells for these pixels hold 0.0 placeholders; they are excluded from the threshold statistics and the anomaly count",
                "unscored_reasons": failures,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::Custom(name) => Err(format!("Custom anomaly detection method '{name}' is not implemented in this pipeline — no detector was run")),
    }
}

/// Median, MAD and the modified z-score 0.6745·(x − median)/MAD per value (the median of an even
/// list is the average of its middle two). None when the list is empty or the MAD is 0 (all values
/// identical — no outlier can be named).
fn robust_modified_z(values: &[f64]) -> Option<(f64, f64, Vec<f64>)> {
    if values.is_empty() { return None; }
    let median = |mut v: Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mid = v.len() / 2;
        if v.len() % 2 == 1 { v[mid] } else { (v[mid - 1] + v[mid]) / 2.0 }
    };
    let med = median(values.to_vec());
    let devs: Vec<f64> = values.iter().map(|x| (x - med).abs()).collect();
    let mad = median(devs);
    if !(mad > 0.0) { return None; }
    Some((med, mad, values.iter().map(|x| 0.6745 * (x - med) / mad).collect()))
}

/// Per-band dark object: the minimum radiance of the band over every pixel of the cube.
fn per_band_minima(pixels: &[Vec<f64>], bands: usize) -> Vec<f64> {
    (0..bands).map(|b| pixels.iter().map(|p| p[b]).fold(f64::INFINITY, f64::min)).collect()
}

/// DOS fits: corrected = L − L_dark (gain 1, offset −L_dark); with the stated scattering constant c
/// the DOS-with-scattering form corrected = (L − L_dark)·c is gain c, offset −c·L_dark. A fit whose
/// gain or offset is not finite (a huge stated constant) is dropped and the band reported unfitted.
fn dos_fits(darks: &[f64], scattering_constant: Option<f32>) -> Vec<Option<(f64, f64)>> {
    darks.iter().map(|&d| {
        let fit = match scattering_constant {
            Some(c) => { let cf = c as f64; (cf, -cf * d) }
            None => (1.0, -d),
        };
        fit.is_finite().then_some(fit)
    }).collect()
}

/// Empirical line: per-band least-squares gain/offset over the target pairs
/// (reflectance = gain·radiance + offset). A band with no radiance spread across the targets is
/// not fitted and the reason is returned with it.
fn empirical_line_fits(targets: &[&EmpiricalLineTarget], bands: usize) -> (Vec<Option<(f64, f64)>>, Vec<serde_json::Value>) {
    let mut fits = Vec::with_capacity(bands);
    let mut failures = Vec::new();
    for b in 0..bands {
        let n = targets.len() as f64;
        let sx: f64 = targets.iter().map(|t| t.radiance[b] as f64).sum::<f64>();
        let sy: f64 = targets.iter().map(|t| t.reflectance[b] as f64).sum::<f64>();
        let sxx: f64 = targets.iter().map(|t| { let x = t.radiance[b] as f64; x * x }).sum::<f64>();
        let sxy: f64 = targets.iter().map(|t| t.radiance[b] as f64 * t.reflectance[b] as f64).sum::<f64>();
        let det = n * sxx - sx * sx;
        if det.abs() <= PIVOT_TOL {
            failures.push(serde_json::json!({"band": b, "reason": format!("{} usable targets with no radiance spread in this band — no line can be fitted", targets.len())}));
            fits.push(None);
            continue;
        }
        let gain = (n * sxy - sx * sy) / det;
        let offset = (sy - gain * sx) / n;
        if gain.is_finite() && offset.is_finite() {
            fits.push(Some((gain, offset)));
        } else {
            failures.push(serde_json::json!({"band": b, "reason": "the fitted gain/offset is not finite (the target values overflow the arithmetic) — no line is reported for this band"}));
            fits.push(None);
        }
    }
    (fits, failures)
}

/// Simplified QUAC (Bernstein et al. 2008/2012): the per-band in-scene empirical line
/// ρ = 0.19·(L − L_shade)/(L̄_em − L_shade). Target finding AS IMPLEMENTED (stated in the result):
/// endmember candidates = the brightest tenth of the pixels by band-mean radiance (an extreme
/// projection onto the brightness axis); shade = the spectrum of the single darkest pixel. The 0.19
/// is the published assumption that a scene's mean endmember reflectance ≈ 0.19. A band where the
/// endmember mean does not exceed the shade gets no gain and is named. Returns per-band
/// (gain, offset) fits and the notes.
fn quac_gains_offsets(pixels: &[Vec<f64>], bands: usize, lines: usize, samples: usize) -> Result<(Vec<Option<(f64, f64)>>, Vec<serde_json::Value>), String> {
    let npx = lines * samples;
    let brightness: Vec<f64> = pixels.iter().map(|p| p.iter().sum::<f64>() / bands as f64).collect();
    let mut order: Vec<usize> = (0..npx).collect();
    order.sort_by(|&a, &b| brightness[b].partial_cmp(&brightness[a]).unwrap_or(std::cmp::Ordering::Equal)); // descending
    let n_cand = (npx / 10).max(1);
    let mean_em: Vec<f64> = (0..bands).map(|b| order[..n_cand].iter().map(|&p| pixels[p][b]).sum::<f64>() / n_cand as f64).collect();
    let shade_p = order[npx - 1]; // the darkest pixel (npx ≥ 1: the cube is validated)
    let shade = pixels[shade_p].clone();
    let mut fits = Vec::with_capacity(bands);
    let mut notes = Vec::new();
    for b in 0..bands {
        let denom = mean_em[b] - shade[b];
        if denom <= 1e-12 {
            notes.push(serde_json::json!({"band": b, "reason": "the endmember mean does not exceed the shade in this band — no QUAC gain can be formed"}));
            fits.push(None);
            continue;
        }
        let gain = 0.19 / denom;
        let fit = (gain, -gain * shade[b]);
        if fit.0.is_finite() && fit.1.is_finite() {
            fits.push(Some(fit));
        } else {
            notes.push(serde_json::json!({"band": b, "reason": "the QUAC gain is not finite for this band (the shade/mean radiance overflows the arithmetic)"}));
            fits.push(None);
        }
    }
    if fits.iter().all(Option::is_none) {
        return Err("in every band the endmember mean does not exceed the shade — no QUAC gain can be formed for this cube".to_string());
    }
    Ok((fits, notes))
}

/// Applies per-band gain/offset (corrected = gain·L + offset) where a fit is given; bands without a
/// fit keep the original radiance. Returns the cube and, per band, whether it holds corrected
/// finite values (a band whose correction overflows reverts to the original radiance).
fn apply_gains_offsets(cube: &[Vec<Vec<f32>>], fits: &[Option<(f64, f64)>]) -> (Vec<Vec<Vec<f32>>>, Vec<bool>) {
    let mut corrected = cube.to_vec();
    let mut flags = Vec::with_capacity(fits.len());
    for (b, fit) in fits.iter().enumerate() {
        let Some((g, o)) = *fit else { flags.push(false); continue; };
        let mut band_ok = true;
        for line in corrected[b].iter_mut() {
            for cell in line.iter_mut() {
                let v = *cell as f64 * g + o;
                if v.is_finite() { *cell = v as f32; } else { band_ok = false; }
            }
        }
        if !band_ok { corrected[b] = cube[b].clone(); }
        flags.push(band_ok);
    }
    (corrected, flags)
}

/// Unconstrained least squares through the normal equations. With a full-rank endmember matrix the
/// solution is unique; a rank-deficient matrix returns the MINIMUM-NORM least-squares solution
/// (the second tuple member is true): with G = C·R the full-rank factorization (C = the independent
/// columns, R = (CᵀC)⁻¹CᵀG), a = G⁺s = Rᵀ(R Rᵀ)⁻¹(CᵀC)⁻¹Cᵀ s.
fn ucls_abundances(g: &[Vec<f64>], s: &[f64], n_cols: usize, full_rank: bool) -> Option<(Vec<f64>, bool)> {
    let rows = g.len();
    if full_rank {
        let ata: Vec<Vec<f64>> = (0..n_cols).map(|i| (0..n_cols).map(|j| (0..rows).map(|r| g[r][i] * g[r][j]).sum::<f64>()).collect()).collect();
        let atb: Vec<f64> = (0..n_cols).map(|i| (0..rows).map(|r| g[r][i] * s[r]).sum::<f64>()).collect();
        solve_linear_system(&ata, &atb).map(|x| (x, false))
    } else {
        let piv = independent_columns(g, n_cols);
        if piv.is_empty() { return None; }
        let r_n = piv.len();
        let c: Vec<Vec<f64>> = restrict_columns(g, &piv);
        let ctc: Vec<Vec<f64>> = (0..r_n).map(|i| (0..r_n).map(|j| (0..rows).map(|rr| c[rr][i] * c[rr][j]).sum::<f64>()).collect()).collect();
        let ctc_inv = gauss_jordan_inverse(&ctc)?;
        let mut d_mat = vec![vec![0.0f64; n_cols]; r_n]; // D = CᵀG
        for i in 0..r_n { for j in 0..n_cols { d_mat[i][j] = (0..rows).map(|rr| c[rr][i] * g[rr][j]).sum::<f64>(); } }
        let mut r_mat = vec![vec![0.0f64; n_cols]; r_n]; // R = (CᵀC)⁻¹D
        for i in 0..r_n { for j in 0..n_cols { r_mat[i][j] = (0..r_n).map(|k| ctc_inv[i][k] * d_mat[k][j]).sum::<f64>(); } }
        let rrt: Vec<Vec<f64>> = (0..r_n).map(|i| (0..r_n).map(|j| (0..n_cols).map(|k| r_mat[i][k] * r_mat[j][k]).sum::<f64>()).collect()).collect();
        let m_inv = gauss_jordan_inverse(&rrt)?;
        let u: Vec<f64> = (0..r_n).map(|i| (0..rows).map(|rr| c[rr][i] * s[rr]).sum::<f64>()).collect();
        let v: Vec<f64> = (0..r_n).map(|i| (0..r_n).map(|k| m_inv[i][k] * u[k]).sum::<f64>()).collect();
        let a: Vec<f64> = (0..n_cols).map(|j| (0..r_n).map(|i| r_mat[i][j] * v[i]).sum::<f64>()).collect();
        Some((a, true))
    }
}

/// The FCLS augmented system (Heinz & Chang 2001): the endmember matrix gains the row δ·1ᵀ and the
/// pixel spectrum the value δ, so the sum-to-one equality enters the least squares weighted by δ.
fn fcls_augmented(g: &[Vec<f64>], s: &[f64], delta: f64) -> (Vec<Vec<f64>>, Vec<f64>) {
    let mut ga = g.to_vec();
    ga.push(vec![delta; g.first().map(|r| r.len()).unwrap_or(0)]);
    let mut sa = s.to_vec();
    sa.push(delta);
    (ga, sa)
}

/// Lawson–Hanson active-set non-negative least squares: min ‖A x − b‖₂ with x ≥ 0. The columns of A
/// must be linearly independent (the caller restricts rank-deficient matrices first), so every
/// passive-set normal-equation system is invertible. The iteration caps are numerical guards (the
/// algorithm terminates in finite steps in exact arithmetic); None reports a solver failure.
fn nnls(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let rows = a.len();
    let n = a.first().map(|r| r.len()).unwrap_or(0);
    if n == 0 || rows == 0 || b.len() != rows || a.iter().any(|r| r.len() != n) { return None; }
    let ata: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (0..rows).map(|r| a[r][i] * a[r][j]).sum::<f64>()).collect()).collect();
    let atb: Vec<f64> = (0..n).map(|i| (0..rows).map(|r| a[r][i] * b[r]).sum::<f64>()).collect();
    let eps = 1e-12 * (1.0 + atb.iter().fold(0.0f64, |m, v| m.max(v.abs())));
    let mut passive = vec![false; n];
    let mut x = vec![0.0f64; n];
    let mut optimal = false;
    for _ in 0..(10 * n + 10) {
        // w = Aᵀ(b − A x)
        let ax: Vec<f64> = (0..rows).map(|r| (0..n).map(|j| a[r][j] * x[j]).sum::<f64>()).collect();
        let w: Vec<f64> = (0..n).map(|i| (0..rows).map(|r| a[r][i] * (b[r] - ax[r])).sum::<f64>()).collect();
        let mut best: Option<usize> = None;
        for j in 0..n {
            if passive[j] { continue; }
            if best.map_or(true, |bj| w[j] > w[bj]) { best = Some(j); }
        }
        match best {
            Some(j) if w[j] > eps => passive[j] = true,
            _ => { optimal = true; break; }
        }
        // inner active-set adjustment
        let mut feasible = false;
        for _ in 0..(4 * n + 8) {
            let p: Vec<usize> = (0..n).filter(|&j| passive[j]).collect();
            if p.is_empty() { feasible = true; break; } // everything stepped out; the outer loop reconsiders w
            let m: Vec<Vec<f64>> = p.iter().map(|&i| p.iter().map(|&j| ata[i][j]).collect()).collect();
            let rhs: Vec<f64> = p.iter().map(|&i| atb[i]).collect();
            let z = solve_linear_system(&m, &rhs)?;
            if z.iter().all(|&v| v > eps) {
                for (k, &j) in p.iter().enumerate() { x[j] = z[k]; }
                feasible = true;
                break;
            }
            // step α along (z − x) until a component hits zero
            let mut alpha = f64::INFINITY;
            for (k, &j) in p.iter().enumerate() {
                if z[k] <= eps {
                    let den = x[j] - z[k];
                    if den > 0.0 { alpha = alpha.min(x[j] / den); }
                }
            }
            if !alpha.is_finite() { return None; }
            for (k, &j) in p.iter().enumerate() { x[j] += alpha * (z[k] - x[j]); }
            let mut removed = false;
            for &j in p.iter() {
                if x[j] <= eps { x[j] = 0.0; passive[j] = false; removed = true; }
            }
            if !removed { return None; }
        }
        if !feasible { return None; }
    }
    if !optimal { return None; } // the iteration guard tripped — reported, never returned as a solution
    Some(x)
}

/// Lee–Seung multiplicative updates for the abundance vector with the endmembers held fixed (the
/// NMF factorization of a single pixel reduces to the H update): a ← a ⊙ (Gᵀs) ⊘ (GᵀG a), started
/// from the uniform vector; a denominator ≤ 0 for a component leaves that component unchanged.
fn nmf_abundances(g: &[Vec<f64>], s: &[f64], n_cols: usize, iterations: u32) -> Vec<f64> {
    let rows = g.len();
    let gtg: Vec<Vec<f64>> = (0..n_cols).map(|i| (0..n_cols).map(|j| (0..rows).map(|r| g[r][i] * g[r][j]).sum::<f64>()).collect()).collect();
    let gts: Vec<f64> = (0..n_cols).map(|i| (0..rows).map(|r| g[r][i] * s[r]).sum::<f64>()).collect();
    let mut a = vec![1.0 / n_cols as f64; n_cols];
    for _ in 0..iterations {
        let mut next = a.clone();
        for i in 0..n_cols {
            let den: f64 = (0..n_cols).map(|j| gtg[i][j] * a[j]).sum::<f64>();
            if den > 1e-300 { next[i] = (a[i] * gts[i] / den).max(0.0); }
        }
        a = next;
    }
    a
}

/// Sparse Bayesian abundances: the evidence-maximising ARD loop (Tipping 2001) on s = G a + ε with
/// a ~ N(0, diag α⁻¹): Σ = (β GᵀG + diag α)⁻¹, μ = β Σ Gᵀs, γᵢ = max(0, 1 − αᵢΣᵢᵢ), αᵢ ← γᵢ/μᵢ²
/// (μᵢ² ≤ 1e-300 → αᵢ = 1e12, the stated numerical cap), β ← (B − Σγ)/‖s − Gμ‖² while the
/// numerator is positive. μ is the posterior mean; it is NOT constrained non-negative.
fn sparse_bayesian_abundances(g: &[Vec<f64>], s: &[f64], n_cols: usize, max_iter: u32) -> Result<Vec<f64>, String> {
    let rows = g.len();
    let gtg: Vec<Vec<f64>> = (0..n_cols).map(|i| (0..n_cols).map(|j| (0..rows).map(|r| g[r][i] * g[r][j]).sum::<f64>()).collect()).collect();
    let gts: Vec<f64> = (0..n_cols).map(|i| (0..rows).map(|r| g[r][i] * s[r]).sum::<f64>()).collect();
    let mut alpha = vec![1.0f64; n_cols];
    let mut beta = 1.0f64;
    let mut mu = vec![0.0f64; n_cols];
    for _ in 0..max_iter {
        let m: Vec<Vec<f64>> = (0..n_cols).map(|i| (0..n_cols).map(|j| beta * gtg[i][j] + if i == j { alpha[i] } else { 0.0 }).collect()).collect();
        let inv = gauss_jordan_inverse(&m).ok_or_else(|| "the sparse-Bayesian posterior precision matrix could not be inverted".to_string())?;
        mu = (0..n_cols).map(|i| beta * (0..n_cols).map(|j| inv[i][j] * gts[j]).sum::<f64>()).collect();
        let mut gamma_sum = 0.0f64;
        for i in 0..n_cols {
            let gamma_i = (1.0 - alpha[i] * inv[i][i]).max(0.0);
            gamma_sum += gamma_i;
            let mu2 = mu[i] * mu[i];
            alpha[i] = if mu2 > 1e-300 { gamma_i / mu2 } else { 1e12 };
        }
        let resid_sq: f64 = (0..rows).map(|r| { let e = s[r] - (0..n_cols).map(|j| g[r][j] * mu[j]).sum::<f64>(); e * e }).sum::<f64>();
        if resid_sq <= 1e-300 { break; }
        let num = rows as f64 - gamma_sum;
        if num > 0.0 { beta = num / resid_sq; }
        if alpha.iter().any(|v| !v.is_finite()) || !beta.is_finite() || mu.iter().any(|v| !v.is_finite()) {
            return Err("the sparse-Bayesian iteration diverged (non-finite hyperparameters)".to_string());
        }
    }
    Ok(mu)
}

/// Spectral angle in degrees between two equal-length spectra; None when either norm is ~0.
fn spectral_angle_degrees(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() { return None; }
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na <= 1e-12 || nb <= 1e-12 { return None; }
    Some((dot / (na * nb)).clamp(-1.0, 1.0).acos().to_degrees())
}

#[cfg(test)]
mod absorption_tests {
    use super::*;

    #[test]
    fn a_single_gaussian_dip_is_measured_at_its_centre_with_its_depth() {
        let wl: Vec<f32> = (0..201).map(|i| 1000.0 + i as f32 * 5.0).collect();
        let r: Vec<f32> = wl.iter().map(|w| 0.8 - 0.3 * (-((w - 1500.0) / 40.0).powi(2)).exp()).collect();
        let f = measure_absorption_features(&r, &wl);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!((f[0].center_wavelength_nm - 1500.0).abs() <= 5.0);
        assert!((f[0].depth - 0.375).abs() < 0.02, "depth {}", f[0].depth); // 0.3 / 0.8
        assert!(f[0].width_nm > 40.0 && f[0].width_nm < 100.0, "width {}", f[0].width_nm); // FWHM of exp(-(x/40)^2) ≈ 66.6 nm
        assert!(f[0].symmetry.abs() < 0.1);
    }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(HyperspectralModalityOutput { success: true, unmixing_result: Some(vec![UnmixedMap::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.unmixed_maps.len(), 1);
        assert!(results_as_analysis(HyperspectralModalityOutput { success: false, unmixing_result: Some(vec![UnmixedMap::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(HyperspectralModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

// 2026-12-11: unit tests for the real computations behind the DetectAnomalies /
// AtmosphericCorrection / UnmixPixel arms. Every expected number below is derived by hand in a
// comment (this file's test convention; the register runs the build gate later).
#[cfg(test)]
mod arm_computation_tests {
    use super::*;

    #[test]
    fn inverts_a_2x2_matrix_and_refuses_a_singular_one() {
        // [[2,1],[1,3]]: det = 5, inverse = (1/5)·[[3, −1], [−1, 2]] = [[0.6, −0.2], [−0.2, 0.4]].
        let inv = gauss_jordan_inverse(&[vec![2.0, 1.0], vec![1.0, 3.0]]).expect("invertible");
        assert!((inv[0][0] - 0.6).abs() < 1e-12 && (inv[0][1] + 0.2).abs() < 1e-12);
        assert!((inv[1][0] + 0.2).abs() < 1e-12 && (inv[1][1] - 0.4).abs() < 1e-12);
        // [[1,2],[2,4]]: det = 0 → refused.
        assert!(gauss_jordan_inverse(&[vec![1.0, 2.0], vec![2.0, 4.0]]).is_none());
    }

    #[test]
    fn rx_flags_the_pixel_that_differs_and_thresholds_by_sigma_of_the_scores() {
        // 2 bands × 2 lines × 2 samples; pixel (line 1, sample 1) = [3,2] differs from the rest
        // ([0,1], [1,0], [1,1]). Hand-derived: mean = [1.25, 1.0]; population covariance
        // = [[1.1875, 0.5], [0.5, 0.5]], det = 0.34375; scores zᵀΣ⁻¹z = [25/11, 31/11, 1/11, 31/11]
        // ≈ [2.2727, 2.8182, 0.0909, 2.8182]; score mean = 2.0, σ = √(153/121) ≈ 1.1245, so at
        // 0.5σ the threshold ≈ 2.5622 and exactly 2 pixels sit above it.
        let cube = vec![
            vec![vec![0.0, 1.0], vec![1.0, 3.0]], // band 0, [line][sample]
            vec![vec![1.0, 0.0], vec![1.0, 2.0]], // band 1
        ];
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::RXDetector, 0.5, None, None, None, 1).expect("computed");
        let g = &run.anomaly_map.score_grid;
        assert!((g[0][0] - 25.0 / 11.0).abs() < 1e-3, "{}", g[0][0]);
        assert!((g[0][1] - 31.0 / 11.0).abs() < 1e-3, "{}", g[0][1]);
        assert!((g[1][0] - 1.0 / 11.0).abs() < 1e-3, "{}", g[1][0]);
        assert!((g[1][1] - 31.0 / 11.0).abs() < 1e-3, "{}", g[1][1]);
        assert_eq!(run.anomaly_map.anomaly_count, 2);
        let thr = run.detail["threshold"].as_f64().expect("threshold");
        assert!((thr - (2.0 + 0.5 * (153.0f64 / 121.0).sqrt())).abs() < 1e-9, "{thr}");
    }

    #[test]
    fn singular_covariance_falls_to_the_independent_band_subspace() {
        // band 1 repeats band 0 and band 2 is constant, so the covariance is singular (3 bands over
        // 4 pixels with a constant band). The distance is computed on band 0 alone: var = 1.25,
        // scores = (x − 1.5)²/1.25 = [1.8, 0.2, 0.2, 1.8].
        let cube = vec![
            vec![vec![0.0, 1.0], vec![2.0, 3.0]],
            vec![vec![0.0, 1.0], vec![2.0, 3.0]],
            vec![vec![5.0, 5.0], vec![5.0, 5.0]],
        ];
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::RXDetector, 1.0, None, None, None, 1).expect("computed on the subspace");
        assert_eq!(run.detail["bands_used"], serde_json::json!([0]));
        assert_eq!(run.detail["constant_bands"], serde_json::json!([2]));
        assert_eq!(run.detail["dependent_bands"], serde_json::json!([1]));
        assert!((run.anomaly_map.score_grid[0][0] - 1.8).abs() < 1e-6);
    }

    #[test]
    fn nnls_clips_the_negative_component_the_unconstrained_solve_leaves() {
        // G = [[1,1],[1,0]], s = [−1,2]: the normal equations give a = [2, −3] (second negative).
        // NNLS: the passive set {g1} gives z = (g1ᵀs)/(g1ᵀg1) = 1/2 and w2 = g2ᵀ(s − Gx) = −1.5 ≤ 0,
        // so the solution is [0.5, 0].
        let g = vec![vec![1.0, 1.0], vec![1.0, 0.0]];
        let s = vec![-1.0, 2.0];
        let a = nnls(&g, &s).expect("solved");
        assert!((a[0] - 0.5).abs() < 1e-12 && a[1].abs() < 1e-12, "{a:?}");
        let (u, minnorm) = ucls_abundances(&g, &s, 2, true).expect("solved");
        assert!(!minnorm);
        assert!((u[0] - 2.0).abs() < 1e-12 && (u[1] + 3.0).abs() < 1e-12, "{u:?}");
    }

    #[test]
    fn fcls_abundances_stay_non_negative_and_sum_to_one() {
        // Endmembers = the identity (2 bands), s = [1.2, −0.1]. With the sum-to-one row δ·[1,1]
        // (δ = 1e4) appended, the unconstrained augmented solution has a2 < 0 (hand-derived:
        // a2 = −(0.1 + 0.3δ²)/(1 + 2δ²) < 0), so the active set clips it: a2 = 0 and
        // a1 = (1.2 + δ²)/(1 + δ²) = 1 + 0.2/(1 + δ²) ≈ 1.000000002; the abundances sum to 1.
        let g = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let s = vec![1.2, -0.1];
        let (ga, sa) = fcls_augmented(&g, &s, FCLS_DELTA);
        assert_eq!(ga.len(), 3);
        assert_eq!(ga[2], vec![FCLS_DELTA, FCLS_DELTA]);
        assert_eq!(sa.len(), 3);
        let a = nnls(&ga, &sa).expect("solved");
        let sum: f64 = a.iter().sum();
        assert!(a.iter().all(|&v| v >= -1e-12), "{a:?}");
        assert!((sum - 1.0).abs() < 1e-6, "sum {sum}");
        assert!((a[0] - 1.0).abs() < 1e-6 && a[1].abs() < 1e-6, "{a:?}");
    }

    #[test]
    fn minimum_norm_solution_is_reported_for_a_rank_deficient_endmember_matrix() {
        // G = [[1, 1]] (1 band, 2 endmembers): every a with a1 + a2 = 2 fits exactly; the
        // minimum-norm one is [1, 1] (G⁺ = Gᵀ(GGᵀ)⁻¹ = [[0.5], [0.5]]).
        let g = vec![vec![1.0, 1.0]];
        let (a, minnorm) = ucls_abundances(&g, &[2.0], 2, false).expect("solved");
        assert!(minnorm);
        assert!((a[0] - 1.0).abs() < 1e-12 && (a[1] - 1.0).abs() < 1e-12, "{a:?}");
    }

    #[test]
    fn dos_subtracts_the_known_dark_object_per_band() {
        // 1 band, values [3.0, 7.0]: the dark object is the minimum 3.0 → corrected [0.0, 4.0],
        // gain 1.0, offset −3.0 (3 − 3 = 0 and 7 − 3 = 4 exactly).
        let cube = vec![vec![vec![3.0f32, 7.0f32]]];
        let (pixels, bands, _lines, _samples) = cube_pixels(&cube).expect("cube");
        let darks = per_band_minima(&pixels, bands);
        assert!((darks[0] - 3.0).abs() < 1e-12);
        let fits = dos_fits(&darks, None);
        let (gain, offset) = fits[0].expect("fitted");
        assert!((gain - 1.0).abs() < 1e-12 && (offset + 3.0).abs() < 1e-12);
        let (corrected, flags) = apply_gains_offsets(&cube, &fits);
        assert!(flags[0]);
        assert_eq!(corrected[0][0][0], 0.0);
        assert!((corrected[0][0][1] - 4.0).abs() < 1e-6);
    }

    #[test]
    fn empirical_line_recovers_the_known_gain_and_offset() {
        // Targets (radiance 2.0, reflectance 0.1) and (4.0, 0.3): the line r = 0.1·L − 0.1 passes
        // through both, and least squares through two points recovers it exactly. The cube [2, 4]
        // corrects to [0.1, 0.3].
        let cube = vec![vec![vec![2.0f32, 4.0f32]]];
        let targets = [
            EmpiricalLineTarget { name: "dark".into(), radiance: vec![2.0], reflectance: vec![0.1] },
            EmpiricalLineTarget { name: "bright".into(), radiance: vec![4.0], reflectance: vec![0.3] },
        ];
        let refs: Vec<&EmpiricalLineTarget> = targets.iter().collect();
        let (fits, failures) = empirical_line_fits(&refs, 1);
        assert!(failures.is_empty(), "{failures:?}");
        let (gain, offset) = fits[0].expect("fitted");
        // the reflectances arrive as f32 (0.1f32 = 0.10000000149…), so the fit recovers 0.1 only to
        // ~5e-9 — the tolerance is the f32 rounding, not the solver
        assert!((gain - 0.1).abs() < 1e-6, "{gain}");
        assert!((offset + 0.1).abs() < 1e-6, "{offset}");
        let (corrected, flags) = apply_gains_offsets(&cube, &fits);
        assert!(flags[0]);
        assert!((corrected[0][0][0] - 0.1).abs() < 1e-5);
        assert!((corrected[0][0][1] - 0.3).abs() < 1e-5);
    }

    #[test]
    fn robust_modified_z_flags_only_the_outlier() {
        // Scores [1, 2, 3, 100]: median = (2+3)/2 = 2.5, MAD = (0.5+1.5)/2 = 1.0, so
        // z(100) = 0.6745·97.5 ≈ 65.76 while the rest sit within ±1.02 — only the outlier passes
        // a 3.5 threshold in modified-z units.
        let (median, mad, z) = robust_modified_z(&[1.0, 2.0, 3.0, 100.0]).expect("computed");
        assert!((median - 2.5).abs() < 1e-12 && (mad - 1.0).abs() < 1e-12);
        assert!((z[3] - 0.6745 * 97.5).abs() < 1e-9);
        assert_eq!(z.iter().filter(|&&v| v > 3.5).count(), 1);
    }

    #[test]
    fn independent_columns_finds_the_dependent_column() {
        // Columns [1,0,1], [0,1,1], [1,1,2]: the third is the sum of the first two.
        let m = vec![vec![1.0, 0.0, 1.0], vec![0.0, 1.0, 1.0], vec![1.0, 1.0, 2.0]];
        assert_eq!(independent_columns(&m, 3), vec![0, 1]);
    }
}
