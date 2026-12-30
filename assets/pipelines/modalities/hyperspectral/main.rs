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

mod indices;   // 2026-12-16: NDVI from the stated band values (definition + convention stated in the file)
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

// H-dep (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): the native MATLAB Level-5 reader this crate's flate2 dependency was declared for — the standard hyperspectral scenes (Indian Pines,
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
    /// 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): WORKSPACE LINK action for ENVI cubes — path-only (everything is read from the .hdr + data file), returns a real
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
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the creation's own build id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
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
        /// "first_derivative", "second_derivative" or "absorbance", applied to the pixel and every endmember before solving; absent = as given.
        /// The answer states which was used. (On measured plastic mixtures the derivative found far more trace material.)
        /// "judged" (call-site row 133): one of the three, or none, is picked on the spectrum and the endmember names and put to the strength-N vote; no confirmed pick = as given.
        #[serde(default)]
        preprocessing: Option<String>,
        /// 2026-12-12: the scene the pixel belongs to ([band][line][sample]) — what VCA and NFINDR
        /// extract their endmembers from (they are endmember-EXTRACTION algorithms, not solvers).
        /// Absent for the other methods; absent for VCA / NFINDR → refused by name, nothing computed.
        #[serde(default)]
        scene_cube: Option<Vec<Vec<Vec<f32>>>>,
        /// 2026-12-12: how many endmembers VCA / NFINDR extract from the scene (2..=bands). The
        /// count is the caller's estimate of the scene's dimensionality; absent → refused by name.
        #[serde(default)]
        endmember_count: Option<usize>,
        /// 2026-12-12: VCA only — the signal-to-noise ratio in dB that selects its projection branch
        /// (the reference code's `snr_input`). Absent: estimated from the scene as the reference does.
        #[serde(default)]
        vca_snr_db: Option<f32>,
    },
    /// Identify material from a spectral signature
    IdentifyMaterial {
        spectrum: Vec<f32>,
        wavelengths_nm: Vec<f32>,
        context: MaterialContext,
        library: Option<Vec<Endmember>>,
        /// 2026-12-16: judge the material CLASS of a model-named material (strength-N yes/no; the host sets it). A library match states its own class and is never voted.
        #[serde(default)]
        judge: bool,
    },
    /// Map chemical composition across a spatial extent
    MapChemistry {
        graph_id: u64,
        target_chemicals: Vec<String>,
        mapping_method: ChemicalMappingMethod,
        /// [band][line][sample]; without it there is nothing to map
        #[serde(default)]
        cube: Option<Vec<Vec<Vec<f32>>>>,
        /// one reference spectrum per target chemical, on the cube's bands
        #[serde(default)]
        references: Vec<Vec<f64>>,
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
        /// CBAD: the number of background clusters k-means segments the scene into (the input's k;
        /// Carlotto's detector is defined for a stated count). Absent → refused by name.
        #[serde(default)]
        cluster_count: Option<usize>,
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
        /// 2026-12-12: QUAC only — the reference library of material reflectance spectra whose
        /// average endmember spectrum is the numerator of QUAC's gain (Bernstein et al. 2012, Eq. 3).
        /// The crate ships no QUAC material library; absent → QUAC is refused by name.
        #[serde(default)]
        quac_reference_library: Option<Vec<Endmember>>,
        /// 2026-12-12: QUAC only — how many endmembers are selected from the scene and from the
        /// reference library (the paper's default is 50; fewer when the scene or library is smaller).
        #[serde(default)]
        quac_endmember_count: Option<usize>,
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub center_wavelength_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub water_vapor_cm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub ozone_atm_cm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub radiance: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub reflectance: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClassifierType { SVM, RandomForest, MaximumLikelihood, SAM, SID, NeuralNetwork, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingSample {
    pub class_label: String,
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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

/// One band of the cube summarised over all its pixels (2026-12-15: measured by ReadMatCube and left in `measured`; now part of the analysis and the graph).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BandStatistic {
    pub band: u32,
    pub wavelength_nm: Option<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)] pub mean: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)] pub std: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)] pub min: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)] pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HyperspectralAnalysisResult {
    /// 2026-12-03: dated observations of the same scene, where the source states them
    #[serde(default)]
    pub temporal_observations: Vec<DatedObservation>,
    /// per-band summaries over all pixels, where the source's reader measured them (MATLAB cube: every band)
    #[serde(default)]
    pub band_statistics: Vec<BandStatistic>,
    pub analysis_id: u64,

    // IMAGE PARAMETERS
    pub band_count: u32,
    pub spatial_width: u32,
    pub spatial_height: u32,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub wavelengths_nm: Vec<f32>,           // wavelength for each band
    #[serde(deserialize_with = "crate::nan_null::pair", default)]
    pub spectral_range_nm: (f32, f32),
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub spectral_resolution_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub spatial_resolution_m: f32,
    #[serde(deserialize_with = "crate::nan_null::maybe", default)]
    pub geo_extent: Option<[f64; 4]>,       // [min_lat, min_lon, max_lat, max_lon]
    /// 2026-12-16: references to materials in another modality's graph (a chemistry molecule, a haptic material ...), each as the source STATES it: the target modality and a name or id.
    /// Each becomes a CrossModalMaterialRef placeholder node; nothing is inferred into this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cross_modal_refs: Vec<serde_json::Value>,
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
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub wavelengths_nm: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub center_wavelength_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub depth: f32,                         // 0.0–1.0 relative to continuum
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub width_nm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub symmetry: f32,                      // 0=symmetric, positive=right-skewed
    pub associated_compound: Option<String>,
    pub molecular_bond: Option<String>,     // e.g., "O-H stretch", "C-H bend"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Endmember {
    pub endmember_id: u64,
    pub name: String,
    pub material_class: String,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub wavelengths_nm: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_abundance: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_value: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_value: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mean_value: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub min_value: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub max_value: f32,
    /// Index value per pixel [row][col]
    pub index_grid: Vec<Vec<f32>>,
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VegetationHealthMap {
    pub map_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub overall_health_score: f32,          // 0.0 (poor) – 1.0 (excellent)
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub stressed_fraction: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub healthy_fraction: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub wavelength_signature_nm: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub anomaly_score: f32,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub spectrum: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub area_m2: f32,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub spectral_mean: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryMatch {
    pub library_name: String,
    pub matched_entry: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub match_score: f32,               // similarity metric (0.0–1.0)
    pub match_method: String,           // SAM, SID, Pearson, etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpectralMeasurement {
    pub measurement_id: u64,
    pub pixel_location: (u32, u32),
    #[serde(deserialize_with = "crate::nan_null::list", default)]
    pub wavelengths_nm: Vec<f32>,
    #[serde(deserialize_with = "crate::nan_null::list", default)]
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
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.identify_materials_from_signatures_proposed(sigs).await;
        crate::judge::vote_labels("hyperspectral:material_from_signature", proposed, |x| crate::judge::evidence_for(sigs, "signature_id", x.0).map(|e| (e, format!("materials {:?}; chemicals {:?}", x.1, x.2))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn identify_materials_from_signatures_proposed(&self, sigs: &[SpectralSignature]) -> Vec<(u64, Vec<String>, Vec<String>)> {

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
                    let mut out = Box::pin(self.identify_materials_from_signatures_proposed(&sigs[..fit])).await;
                    out.extend(Box::pin(self.identify_materials_from_signatures_proposed(&sigs[fit..])).await);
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
                                    let mut both = Box::pin(self.identify_materials_from_signatures_proposed(&sigs[..mid])).await;
                                    both.extend(Box::pin(self.identify_materials_from_signatures_proposed(&sigs[mid..])).await);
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
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_absorption_features_proposed(spectrum, wavelengths).await;
        let measured = serde_json::json!({ "reflectance": spectrum, "wavelengths_nm": wavelengths }).to_string();
        crate::judge::vote_labels("hyperspectral:absorption_feature", proposed, |x| Some((measured.clone(), format!("an absorption feature: {}", serde_json::to_string(x).unwrap_or_default()))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

            async fn infer_absorption_features_proposed(&self, spectrum: &[f32], wavelengths: &[f32]) -> Vec<AbsorptionFeature> {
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
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.attribute_absorption_features_proposed(items).await;
        crate::judge::vote_labels("hyperspectral:absorption_attribution", proposed, |x| {
            let fid = x.get("feature_id").cloned();
            let own = items.iter().find(|i| fid.is_some() && i.get("feature_id") == fid.as_ref()).map(|i| i.to_string()).unwrap_or_else(|| serde_json::to_string(items).unwrap_or_default());
            Some((own, format!("attributed as: {x}")))
        }, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

            async fn attribute_absorption_features_proposed(&self, items: &[serde_json::Value]) -> Vec<serde_json::Value> {
                let prompt = Self::absorption_attribution_prompt(&serde_json::to_string_pretty(items).unwrap_or_default());
                let Ok(raw) = self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(items.len(), Self::ABSORPTION_REPLY_ITEM_TOKENS)).await else { return Vec::new() };
                let json_str = Self::extract_json_array(&raw);
                match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    Ok(rows) if !rows.is_empty() || items.len() == 1 => rows,
                    _ if items.len() > 1 => {
                        let mid = items.len() / 2;
                        let mut both = Box::pin(self.attribute_absorption_features_proposed(&items[..mid])).await;
                        both.extend(Box::pin(self.attribute_absorption_features_proposed(&items[mid..])).await);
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
        // NOMINATION -> JUDGE (2026-12-16): these were written as edges after a structural check only. Each is voted on; a NO is no edge, and its accepted record goes with it (the update path persists `accepted`).
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (legacy_all, refused) = crate::judge::vote_relations("hyperspectral:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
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
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_chemical_components_from_analysis_proposed(analysis).await;
        let evidence = crate::judge::summary_of(analysis);
        crate::judge::vote_labels("hyperspectral:chemical_component", proposed, |x| Some((evidence.clone(), x.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

            async fn infer_chemical_components_from_analysis_proposed(&self, analysis: &HyperspectralAnalysisResult) -> Vec<String> {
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
                    serde_json::to_string_pretty(&all_features).unwrap_or_default(),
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
                    "metadata": {"container_type": "ModalityGraph", "modality": "Hyperspectral", "created_at": now,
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

        /// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
        /// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
        async fn create_graph(
            executor: &PipelineExecutor,
            analysis: HyperspectralAnalysisResult,
            project_id: u64,
            run_judge: bool,
        ) -> HyperspectralModalityOutput {
            let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
            if let Some(e) = graph_enrich::after_creation("hyperspectral", out.success, out.graph_id, run_judge) {
                out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
            }
            out
        }

        /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads what the structural creation kept, runs this crate's own build with the judge on
        /// under the creation's build id (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote
        /// that cannot be obtained is asked again by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
        async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<HyperspectralModalityOutput, String> {
            let pending = graph_enrich::read_pending("hyperspectral", graph_id)?;
            if !judge {
                return Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
            }
            let HyperspectralModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<HyperspectralModalityAction>(pending["input"].clone())
                .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a HyperspectralModalityAction CreateGraph: {e}"))?
            else {
                return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
            };
            graph_enrich::set_replaying(true);
            let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
            graph_enrich::set_replaying(false);
            if out.success {
                if let Err(e) = graph_enrich::drop_pending("hyperspectral", graph_id) {
                    eprintln!("graph_enrich: {e}");
                }
            }
            Ok(out)
        }

        /// The build of one hyperspectral graph. `into_graph_id`: Some when this is the judged pass of a stored graph (nothing is created; the rebuilt graph is merged
        /// into the stored one under that id).
        async fn create_graph_into(
            executor: &PipelineExecutor,
            analysis: HyperspectralAnalysisResult,
            project_id: u64,
            run_judge: bool,
            into_graph_id: Option<u64>,
        ) -> HyperspectralModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("hyperspectral:material_class_fill", &mut analysis.materials, "material_class", &["SilicateMinereal", "OxideMinereal", "CarbonateMinereal", "SulfateMinereal", "PhosphateMinereal", "ClayMineral", "Organic", "Vegetation", "Water", "Ice", "Snow", "Urban", "Soil", "Polymer", "Textile", "Metal", "Pharmaceutical", "Food"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("hyperspectral:stress_type_fill", &mut analysis.plant_stress_indicators, "stress_type", &["WaterStress", "NitrogenDeficiency", "ChlorophyllLoss", "DiseaseInfection", "PestDamage", "HeavyMetalToxicity", "FireDamage"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("cross_modal_refs", "CrossModalMaterialRef"), ("geo_region", "GeographicRegionNode"), ("chemical_maps", "ChemicalMapNode")]);
    let mut supplied = supplied_records::records(&analysis, &["acquisition_date", "bad_band_mask", "chemical_maps", "classified_classes", "atmospheric_correction_applied", "radiometric_correction_applied", "processing_notes"]);
    // 2026-12-16: declared node types whose data this analysis already carries
    supplied.extend(analysis.cross_modal_refs.iter().map(|r| ("cross_modal_refs".to_string(), r.clone())));
            if let Some(e) = analysis.geo_extent { supplied.push(("geo_region".to_string(), serde_json::json!({ "min_lat": e[0], "min_lon": e[1], "max_lat": e[2], "max_lon": e[3], "coordinate_reference": analysis.coordinate_reference }))); }
            // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
            let graph_id = graph_enrich::build_id(executor.generate_id());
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
                // 2026-12-16: NDVI of the SCENE-MEAN spectrum (indices.rs; absent when no band lies near 670 / 800 nm; not the mean of per-pixel NDVI)
                spectral_index_value: indices::ndvi(&analysis.band_statistics.iter().filter_map(|b| b.wavelength_nm.map(|w| (w, b.mean))).collect::<Vec<_>>()).map(|v| v as f32),
                materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}", project_id, graph_id)),
                provisional: false,
                provisional_status: ProvisionalStatus::Finalized,
                version: 1,
                version_notes: vec![VersionNote {
                    version: 1, note: "Initial graph creation".into(),
                    step_index: None, timestamp: now.clone(), change_type: ChangeType::Created,
                }],
                keywords: { let mut k: Vec<String> = vec!["hyperspectral".into(), "spectral".into()]; if let Some(sn) = analysis.sensor.clone() { k.push(sn); } k },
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
                        em.name, if not_stated::is_unknown_label(&em.material_class) { "not stated" } else { em.material_class.as_str() }, em.source, em.wavelengths_nm.len()),
                    material_name: Some(em.name.clone()),
                    band_count: Some(em.wavelengths_nm.len() as u32),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Endmember/{}", project_id, graph_id, em.endmember_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: { let mut k = vec!["endmember".to_string()]; if !not_stated::is_unknown_label(&em.material_class) { k.push(em.material_class.clone()); } k.push(em.name.to_lowercase()); k },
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
                    content: format!("Material: {} ({}) abundance={:?} pixels={}",
                        mat.name, not_stated::shown(&mat.material_class), mat.abundance_fraction, mat.pixel_count),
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
                    embedding_hint: Some(format!("material: {} class: {}", mat.name, not_stated::shown(&mat.material_class))),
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
                        if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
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

            // ── BAND STATISTICS NODES (2026-12-15): each band's summary over all pixels, joined to the scene ──
            for bs in &analysis.band_statistics {
                nodes.push(HyperspectralGraphNode {
                    node_id,
                    node_type: HyperspectralNodeType::BandStatisticsNode,
                    content: format!("Band {}: mean {:.4} std {:.4} min {:.4} max {:.4}", bs.band, bs.mean, bs.std, bs.min, bs.max),
                    dominant_wavelength_nm: bs.wavelength_nm,
                    reflectance_mean: Some(bs.mean as f32),
                    band_count: Some(bs.band),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Band/{}", project_id, graph_id, bs.band)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: vec!["band".into(), format!("band{}", bs.band)],
                    hotness_score: 0.0,
                    ..Default::default()
                });
                edges.push(HyperspectralGraphEdge { edge_id, from_node: root_id, to_node: node_id, edge_type: HyperspectralEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1; node_id += 1;
            }

            // ── SPECTRAL SIGNATURE NODES ──
            let sig_node_ids: Vec<(u64, u64)> = analysis.spectral_signatures.iter().map(   /* 2026-11-26: every signature (the 200 cap removed) */|sig| {
                let sid = node_id;
                let mean_r = if sig.reflectance_values.is_empty() { 0.0 }
                    else { sig.reflectance_values.iter().sum::<f32>() / sig.reflectance_values.len() as f32 };

                nodes.push(HyperspectralGraphNode {
                    node_id: sid,
                    node_type: HyperspectralNodeType::SpectralSignatureNode,
                    // the whole spectrum is on the node (reflectance, else the file's own radiance / counts), every band, so it is readable from the graph alone
                    content: format!("Spectral sig{}: bands={} mean_r={:.3} features={}{}; {}=[{}]",
                        sig.classification_label.as_ref().map(|l| format!(" {l}")).unwrap_or_default(),
                        sig.reflectance_values.len().max(sig.radiance_values.as_ref().map_or(0, |r| r.len())), mean_r,
                        sig.absorption_features.len(),
                        sig.identified_materials.first().map(|s| format!(" materials={:?}", s.as_str())).unwrap_or_else(|| " materials=not stated".to_string()),   // 2026-12-16: no material identified is said so; "unknown" was a name nobody stated
                        if sig.reflectance_values.is_empty() { "radiance" } else { "reflectance" },
                        if sig.reflectance_values.is_empty() { sig.radiance_values.iter().flatten().map(|v| v.to_string()).collect::<Vec<_>>().join(",") } else { sig.reflectance_values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",") }),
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
            // 2026-12-16: a match to a library entry that is not one of this analysis's endmembers used to leave nothing in the graph. One SpectralLibraryEntry node per (library, entry), each matching signature joined to it.
            {
                let mut entry_nid: HashMap<(String, String), u64> = HashMap::new();
                for sig in &analysis.spectral_signatures {
                    let Some(lm) = sig.library_match.as_ref() else { continue };
                    if analysis.endmembers.iter().any(|e| e.name == lm.matched_entry && endmember_node_ids.iter().any(|(id, _)| *id == e.endmember_id)) { continue; }
                    let Some(&(_, sig_nid)) = sig_node_ids.iter().find(|(id, _)| *id == sig.signature_id) else { continue };
                    let key = (lm.library_name.clone(), lm.matched_entry.clone());
                    let nid = match entry_nid.get(&key) {
                        Some(&n) => n,
                        None => {
                            let n = nodes.iter().map(|x| x.node_id).max().unwrap_or(0).max(node_id) + 1;
                            node_id = n + 1;
                            nodes.push(HyperspectralGraphNode {
                                node_id: n,
                                node_type: HyperspectralNodeType::SpectralLibraryEntry,
                                content: format!("Library entry: {} (library {})", lm.matched_entry, lm.library_name),
                                materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/LibraryEntry/{}", project_id, graph_id, n)),
                                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                                keywords: vec!["library-entry".into(), lm.matched_entry.to_lowercase()],
                                ..Default::default()
                            });
                            entry_nid.insert(key, n);
                            n
                        }
                    };
                    let properties = HashMap::from([("match_score".to_string(), serde_json::json!(lm.match_score)), ("match_method".to_string(), serde_json::json!(&lm.match_method)), ("library".to_string(), serde_json::json!(&lm.library_name))]);
                    edges.push(HyperspectralGraphEdge { edge_id, from_node: sig_nid, to_node: nid, edge_type: HyperspectralEdgeType::MatchesEndmember, weight: lm.match_score, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                    edge_id += 1;
                }
            }
            // MATERIALS and CHEMICALS the model proposes (2026-12-16), each already confirmed by a strength-N yes/no inside its labeller. Gated on the judge flag: no model call otherwise.
            // What the analysis states (`identified_materials`, `identified_chemicals`, `materials`, `chemical_components`) is untouched; the judged ones are added beside it, marked model-proposed.
            if run_judge {
                for (sig_id, materials, chemicals) in executor.identify_materials_from_signatures(&analysis.spectral_signatures).await {
                    let Some(&(_, sig_nid)) = sig_node_ids.iter().find(|x| x.0 == sig_id) else { continue };
                    let Some(sig) = analysis.spectral_signatures.iter().find(|s| s.signature_id == sig_id) else { continue };
                    let new_m: Vec<&String> = materials.iter().filter(|m| !sig.identified_materials.iter().any(|s| s.eq_ignore_ascii_case(m))).collect();
                    let new_c: Vec<&String> = chemicals.iter().filter(|c| !sig.identified_chemicals.iter().any(|s| s.eq_ignore_ascii_case(c))).collect();
                    if new_m.is_empty() && new_c.is_empty() { continue; }
                    if let Some(n) = nodes.iter_mut().find(|n| n.node_id == sig_nid) {
                        n.content.push_str(&format!(" | judged materials {:?}, judged chemicals {:?} (model-proposed, voted)", new_m, new_c));
                        for k in new_m.iter().chain(new_c.iter()) { let k = k.to_lowercase(); if !n.keywords.contains(&k) { n.keywords.push(k); } }
                    }
                }
                let judged_components = executor.infer_chemical_components_from_analysis(&analysis).await;
                let new_components: Vec<&String> = judged_components.iter().filter(|c| !analysis.chemical_components.iter().any(|s| s.chemical_name.eq_ignore_ascii_case(c))).collect();
                if !new_components.is_empty() { if let Some(r) = nodes.iter_mut().find(|n| n.node_id == root_id) { r.content.push_str(&format!(" | judged chemical components {:?} (model-proposed, voted)", new_components)); } }
            }
            // SimilarSpectralCurve (2026-12-03, JUDGED): each signature's NEAREST other signature by spectral angle (same wavelengths only) is nominated
            if run_judge {
                let angle = |a: &[f32], b: &[f32]| -> Option<f64> {
                    let dot: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64) * (*y as f64)).sum();
                    let (na, nb) = (a.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt(), b.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt());
                    (a.len() == b.len() && na > 0.0 && nb > 0.0).then(|| (dot / (na * nb)).clamp(-1.0, 1.0).acos().to_degrees())
                };
                let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
                for a in &analysis.spectral_signatures {
                    // (2026-12-19; operator: nothing limiting per modality) the NEAREST other signature only used to be nominated, so a signature with several curves of its
                    // own kind was asked about one. Every other signature over the same wavelengths whose spectral angle is at most twice the nearest's is nominated now;
                    // each pair is asked once.
                    let mut candidates: Vec<(f64, &SpectralSignature)> = analysis.spectral_signatures.iter()
                        .filter(|b| b.signature_id != a.signature_id && b.wavelengths_nm == a.wavelengths_nm)
                        .filter_map(|b| angle(&a.reflectance_values, &b.reflectance_values).map(|d| (d, b))).collect();
                    candidates.sort_by(|x, y| x.0.total_cmp(&y.0));
                    let Some(&(nearest, _)) = candidates.first() else { continue };
                    for &(d, b) in candidates.iter().filter(|(d, _)| *d <= nearest * 2.0) {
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
                    let record = judge::verdict_record("hyperspectral:similar_curve", "a signature by spectral angle (the nearest, or within twice the nearest's angle)", &q, yes);
                    if yes {
                        let mut properties = HashMap::new();
                        properties.insert("spectral_angle_deg".to_string(), serde_json::json!(d));
                        properties.insert("judgement".to_string(), record);
                        edges.push(HyperspectralGraphEdge { edge_id, from_node: an, to_node: bn, edge_type: HyperspectralEdgeType::SimilarSpectralCurve, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                        edge_id += 1;
                    }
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
                    content: format!("Plant stress {}: severity={:?} area={:.1}%",
                        not_stated::shown(&stress.stress_type), stress.severity, stress.affected_area_fraction * 100.0),
                    abundance_fraction: Some(stress.affected_area_fraction),
                    materialized_path: Some(format!("/Modalities/Hyperspectral/Project_{}/Graph_{}/Stress/{}", project_id, graph_id, stress.indicator_id)),
                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                    keywords: { let mut k = vec!["plant-stress".to_string()]; if not_stated::is_stated(&stress.stress_type) { k.push(format!("{:?}", stress.stress_type).to_lowercase()); } k },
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

            // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): `PartOf` = the stored inverse of every `Contains` (child → parent) so part-whole is reachable inbound. `Precedes` / `SpatiallyAdjacentTo` are NOT derivable: the nodes carry no time or spatial geometry (chunk index only) — reserved in reserved_edge_types.json until the analysis records tile/scene extents.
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
            // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the
            // edges this block makes.
            let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&nodes).await } else { Default::default() };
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

            // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
            // then takes the judged graph's state and keeps both passes' history lines and notes.
            let mut final_graph = HyperspectralGraph {
                graph_id, project_id, source_description: analysis.source_description,
                nodes, edges, root_node_id: root_id,
                state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
                state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
                created_at: now.clone(), updated_at: now.clone(), version: 1,
                version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
                zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
            };
            if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
                save_errors.push(format!("supplied records not drawn: {e}"));
            }
            if let Err(e) = executor.save_graph(&final_graph) {
                eprintln!("hyperspectral save_graph failed: file=assets/pipelines/modalities/hyperspectral/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
                save_errors.push(format!("enriched: {e}"));
            }
            // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
            // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
            if let Some(existing) = into_graph_id {
                drop_self_loops_pending(&mut final_graph.nodes, &mut final_graph.edges); // the rule the persist applies to a creation: a self-loop with no target node becomes a keyword on its node
                let built_as = final_graph.graph_id;
                final_graph.graph_id = existing;
                let judged = match serde_json::to_value(&final_graph) {
                    Ok(rebuilt) => graph_enrich::finish("hyperspectral", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
                    Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
                };
                return match judged {
                    // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
                    // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
                    Ok(report) => HyperspectralModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
                    Err(e) => HyperspectralModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
                };
            } else if let Err(e) = persist_hyperspectral_graph(&mut final_graph).await {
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
                    Ok(v) => match mat_cube_analysis(&executor, &path, &v, ground_truth_path.as_deref(), ground_truth_variable.as_deref()) {
                        Ok(a) => Ok(HyperspectralModalityOutput { success: true, measured: Some(v), analysis: Some(a), ..Default::default() }),
                        Err(e) => Ok(HyperspectralModalityOutput { success: false, measured: Some(v), error: Some(e), ..Default::default() }),
                    },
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
                // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
                HyperspectralModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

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

                HyperspectralModalityAction::UnmixPixel { mut pixel_spectrum, mut wavelengths_nm, mut endmember_library, method, preprocessing, mut scene_cube, endmember_count, vca_snr_db } => {
                    let (preprocessing, preprocessing_basis): (Option<String>, String) = if preprocessing.as_deref() == Some("judged") {
                        let finite: Vec<f32> = pixel_spectrum.iter().copied().filter(|v| v.is_finite()).collect();
                        let evidence = format!("a pixel spectrum of {} bands from {:?} to {:?} nm, values {:?} to {:?}, to be unmixed against these endmembers: {}. first_derivative and second_derivative remove offset / slope and sharpen narrow absorption features (and amplify noise, and drop 7 bands at each end); absorbance suits mixing that is linear in absorbance and needs positive reflectance; as_given applies nothing", pixel_spectrum.len(), wavelengths_nm.first(), wavelengths_nm.last(), finite.iter().cloned().reduce(f32::min), finite.iter().cloned().reduce(f32::max), endmember_library.iter().map(|e| e.name.clone()).collect::<Vec<_>>().join(", "));
                        let ex = &executor;
                        match crate::judge::pick_declared("hyperspectral:unmix_preprocessing", &evidence, &["as_given", "first_derivative", "second_derivative", "absorbance"], |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await {
                            Some(k) if k == "as_given" => (None, "judged: as given".to_string()),
                            Some(k) => (Some(k.clone()), format!("judged: {k}")),
                            None => (None, "judging was asked and no preprocessing was confirmed: as given".to_string()),
                        }
                    } else {
                        let basis = if preprocessing.is_some() { "stated by the caller" } else { "none stated: as given" };
                        (preprocessing, basis.to_string())
                    };
                    if let Some(kind) = preprocessing.as_deref() {
                        if scene_cube.take().is_some() { return Ok(HyperspectralModalityOutput { success: false, error: Some("preprocessing is not applied to a scene: give endmembers, or no preprocessing".into()), ..Default::default() }); }
                        let apply = |v: &[f32]| preprocess(v, kind);
                        let lengths_agree = endmember_library.iter().all(|e| e.reflectance.len() == pixel_spectrum.len());
                        if !lengths_agree { return Ok(HyperspectralModalityOutput { success: false, error: Some("preprocessing needs every endmember on the pixel's bands".into()), ..Default::default() }); }
                        pixel_spectrum = match apply(&pixel_spectrum) { Ok(v) => v, Err(e) => return Ok(HyperspectralModalityOutput { success: false, error: Some(e), ..Default::default() }) };
                        for e in endmember_library.iter_mut() { e.reflectance = match apply(&e.reflectance) { Ok(v) => v, Err(why) => return Ok(HyperspectralModalityOutput { success: false, error: Some(why), ..Default::default() }) }; }
                        if pixel_spectrum.len() < wavelengths_nm.len() {
                            let cut = (wavelengths_nm.len() - pixel_spectrum.len()) / 2;
                            wavelengths_nm = wavelengths_nm[cut..cut + pixel_spectrum.len()].to_vec();
                        }
                    }
                    // 2026-12-11 (register: an invented detector). The arm computed 1 − angle/π from the
                    // spectral angles to the endmembers, normalised those proxies to sum to 1, called the
                    // result "FCLS", and never read `method`. Now the NAMED method is solved on the
                    // supplied spectra: UCLS through the normal equations (Gauss–Jordan, pivot-checked
                    // against the matrix's own scale); NCLS by the Lawson–Hanson active set; FCLS fully
                    // constrained (Heinz & Chang 2001: the sum-to-one equation appended as the row δ·1ᵀ /
                    // value δ with this implementation's stated weighting, δ = 1e4 × the largest endmember value; δ = 1e4, then the active set);
                    // NMF = Lee–Seung multiplicative updates with the endmembers fixed (stated
                    // iterations); SparseBayesian = the ARD evidence loop (Tipping 2001).
                    // 2026-12-12: VCA and NFINDR are endmember-EXTRACTION algorithms — the 2026-12-11
                    // build refused them with "needs a scene". The scene is now an input
                    // (`scene_cube` + `endmember_count`): the named algorithm extracts the endmembers
                    // from the scene (VCA as published, both projection branches; N-FINDR by simplex
                    // volume) and the pixel is then unmixed against them by FCLS — the companion this
                    // implementation states, because the two names say how endmembers are FOUND, not
                    // how abundances are constrained. Custom names are refused.
                    // Endmembers whose band count does not match the pixel's are named in the result, never
                    // silently dropped; the abundances, the reconstructed spectrum, its RMSE and the
                    // spectral angle (as itself) are returned; a rank-deficient endmember matrix is
                    // stated for every method. The 2026-12-11 similarity proxies stay, uncalled, as
                    // `spectral_angle_similarity_fractions`.
                    let bad_bands: Vec<usize> = pixel_spectrum.iter().enumerate().filter(|(_, v)| !v.is_finite()).map(|(i, _)| i).collect();
                    if !bad_bands.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("the pixel spectrum carries non-finite values at band indices {:?}", bad_bands)), ..Default::default() });
                    }
                    if pixel_spectrum.is_empty() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some("the pixel spectrum is empty — nothing to unmix".into()), ..Default::default() });
                    }
                    let b_bands = pixel_spectrum.len();
                    let s: Vec<f64> = pixel_spectrum.iter().map(|v| *v as f64).collect();
                    let mut extraction: Option<serde_json::Value> = None;
                    let mut library_note: Option<String> = None;
                    let mut excluded: Vec<serde_json::Value> = Vec::new();
                    // (the endmember matrix band-major, (id, name) per column, the method whose solver runs)
                    let (g, entries, solve_with): (Vec<Vec<f64>>, Vec<(u64, String)>, UnmixingMethod) = match &method {
                        UnmixingMethod::VCA | UnmixingMethod::NFINDR => {
                            let Some(scene) = scene_cube.as_ref() else {
                                return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{method:?} is an endmember-EXTRACTION algorithm: it derives its endmembers from a scene, and this request names no scene_cube ([band][line][sample]) — no abundance was computed")), ..Default::default() });
                            };
                            let Some(p) = endmember_count else {
                                return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{method:?} needs how many endmembers to extract: the request names no endmember_count — no abundance was computed")), ..Default::default() });
                            };
                            let (scene_pixels, scene_bands, scene_lines, scene_samples) = match cube_pixels(scene) {
                                Ok(v) => v,
                                Err(e) => return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("the supplied scene_cube is not a usable [band][line][sample] cube: {e}")), ..Default::default() }),
                            };
                            if scene_bands != b_bands {
                                return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("the pixel spectrum carries {b_bands} bands and the scene_cube {scene_bands} — the pixel cannot be unmixed against this scene")), ..Default::default() });
                            }
                            let seed = executor.generate_id();
                            let found = if matches!(method, UnmixingMethod::VCA) {
                                vca_extract(&scene_pixels, p, vca_snr_db.map(|v| v as f64), seed)
                            } else {
                                nfindr_extract(&scene_pixels, p)
                            };
                            let run = match found {
                                Ok(r) => r,
                                Err(e) => return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("{method:?}: {e}")), ..Default::default() }),
                            };
                            let mut ext = run.detail.clone();
                            ext["scene_shape_bands_lines_samples"] = serde_json::json!([scene_bands, scene_lines, scene_samples]);
                            ext["endmembers"] = serde_json::Value::Array(run.endmembers.iter().map(|em| serde_json::json!({"pixel": em.pixel, "line": em.pixel / scene_samples, "sample": em.pixel % scene_samples, "spectrum": em.spectrum})).collect::<Vec<serde_json::Value>>());
                            ext["unmixing_after_extraction"] = serde_json::Value::from("FCLS — this implementation's stated companion (VCA / N-FINDR name how the endmembers are found; the abundance constraint is not part of them)");
                            extraction = Some(ext);
                            library_note = Some(format!("endmember_library ({} supplied) is not read by an extraction method: {:?} derives its endmembers from scene_cube", endmember_library.len(), method));
                            let g: Vec<Vec<f64>> = (0..b_bands).map(|r| run.endmembers.iter().map(|em| em.spectrum[r]).collect()).collect();
                            let entries: Vec<(u64, String)> = (1..=run.endmembers.len()).map(|i| (executor.generate_id(), format!("{:?} endmember {i}", method))).collect();
                            (g, entries, UnmixingMethod::FCLS)
                        }
                        _ => {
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
                                // 2026-12-12: the reasons used to be dropped here ("reasons in no result")
                                let why = if endmember_library.is_empty() {
                                    "the endmember library is empty".to_string()
                                } else {
                                    let reasons: Vec<String> = excluded.iter().map(|x| format!("{}: {}", x["endmember"].as_str().unwrap_or(""), x["reason"].as_str().unwrap_or(""))).collect();
                                    format!("{} supplied, every one excluded — {}", endmember_library.len(), reasons.join("; "))
                                };
                                return Ok(HyperspectralModalityOutput { success: false, error: Some(format!("no usable endmember ({why}); an endmember's spectrum must carry the pixel's {b_bands} bands, all finite")), ..Default::default() });
                            }
                            let g: Vec<Vec<f64>> = (0..b_bands).map(|r| usable.iter().map(|em| em.reflectance[r] as f64).collect()).collect();
                            let entries: Vec<(u64, String)> = usable.iter().map(|em| (em.endmember_id, em.name.clone())).collect();
                            (g, entries, method.clone())
                        }
                    };
                    let e = entries.len();
                    let piv = independent_columns(&g, e);
                    let names: Vec<&str> = entries.iter().map(|(_, n)| n.as_str()).collect();
                    let (abundances, method_applied, rank_note) = match unmix_pixel_by_method(&g, &s, e, &names, &piv, &solve_with) {
                        Ok(v) => v,
                        Err(why) => return Ok(HyperspectralModalityOutput { success: false, error: Some(why), ..Default::default() }),
                    };
                    let reconstructed: Vec<f64> = (0..b_bands).map(|r| (0..e).map(|c| g[r][c] * abundances[c]).sum::<f64>()).collect();
                    let resid_sq: f64 = (0..b_bands).map(|r| { let d = s[r] - reconstructed[r]; d * d }).sum::<f64>();
                    let rmse = (resid_sq / b_bands as f64).sqrt();
                    if abundances.iter().any(|v| !v.is_finite()) || reconstructed.iter().any(|v| !v.is_finite()) || !rmse.is_finite() {
                        return Ok(HyperspectralModalityOutput { success: false, error: Some("the solver produced non-finite abundances / reconstruction for these spectra — no abundance is reported (nothing invented in its place)".to_string()), ..Default::default() });
                    }
                    let sam = match spectral_angle_degrees(&s, &reconstructed) {
                        Some(deg) => serde_json::json!(deg),
                        None => serde_json::json!({"absent": "the measured or the reconstructed spectrum has zero norm, or the angle is not finite on these values — no spectral angle"}),
                    };
                    let wl_note = format!("the pixel's wavelengths_nm ({} entries) are echoed but unused: the solvers run on band indices, not wavelengths", wavelengths_nm.len());
                    let pixel_wl = serde_json::json!(wavelengths_nm);
                    let (a_min, a_max) = abundances.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
                    let basis = format!("solved on the supplied pixel spectrum ({} bands) against {} endmember spectra ({}{}); abundances, the reconstructed spectrum G·a, its RMSE and the spectral angle (as itself) are reported", b_bands, e,
                        if extraction.is_some() { format!("extracted from the scene_cube by {:?}", method) } else { format!("usable of {} supplied", endmember_library.len()) },
                        if excluded.is_empty() { String::new() } else { format!(", {} excluded — reasons in the result", excluded.len()) });
                    let detail = serde_json::json!({
                        "action": "UnmixPixel",
                        "method_requested": format!("{:?}", method),
                        "preprocessing": preprocessing.clone().unwrap_or_else(|| "as_given".to_string()),
                        "preprocessing_basis": preprocessing_basis,
                        "method_applied": if extraction.is_some() { format!("{method_applied} — run as the unmixing step after {:?} extraction", method) } else { method_applied },
                        "basis": basis,
                        "extraction": extraction,
                        "endmember_library_note": library_note,
                        "pixel_wavelengths_nm": pixel_wl,
                        "pixel_wavelengths_note": wl_note,
                        "endmembers_used": entries.iter().map(|(id, n)| serde_json::json!({"endmember_id": id, "endmember": n})).collect::<Vec<serde_json::Value>>(),
                        "endmembers_excluded": excluded,
                        "abundances": entries.iter().zip(abundances.iter()).map(|((_, n), a)| serde_json::json!({"endmember": n, "abundance": a})).collect::<Vec<serde_json::Value>>(),
                        "abundance_min": a_min, "abundance_max": a_max, "abundance_sum": abundances.iter().sum::<f64>(),
                        "abundance_range_note": "the abundances are as the named method solved them: a fraction in 0..1 only where the method constrains them so (NCLS ≥ 0; FCLS ≥ 0 and summing to 1 where the system allows it); UnmixedMap.abundance_grid holds the same value",
                        "reconstructed_spectrum": reconstructed,
                        "rmse": rmse,
                        "spectral_angle_deg": sam,
                        "rank_note": rank_note,
                    });
                    let unmixed_maps: Vec<UnmixedMap> = entries.iter().zip(abundances.iter()).map(|((id, n), &a)| {
                        let frac = a as f32;
                        UnmixedMap {
                            map_id: executor.generate_id(),
                            endmember_id: *id,
                            endmember_name: n.clone(),
                            abundance_grid: vec![vec![frac]],
                            mean_abundance: frac, max_abundance: frac,
                            high_abundance_pixels: if frac > 0.5 { vec![(0, 0)] } else { vec![] },
                        }
                    }).collect();
                    Ok(HyperspectralModalityOutput { success: true, unmixing_result: Some(unmixed_maps), measured: Some(detail), ..Default::default() })
                }
                HyperspectralModalityAction::IdentifyMaterial { spectrum, wavelengths_nm, context, library, judge } => {
                    let features = executor.infer_absorption_features(&spectrum, &wavelengths_nm).await;

                    let (material_name, read_class): (String, Option<String>) = if let Some(ref lib) = library {
                        // Compute SAM match against library
                        lib.iter().filter_map(|em| {
                            let dot: f32 = spectrum.iter().zip(em.reflectance.iter()).map(|(a, b)| a * b).sum();
                            let ma: f32 = spectrum.iter().map(|v| v * v).sum::<f32>().sqrt();
                            let mb: f32 = em.reflectance.iter().map(|v| v * v).sum::<f32>().sqrt();
                            // 2026-12-16: a zero-norm spectrum has NO spectral angle. It was scored 0.0, which is a perfect match, so an empty entry won every identification.
                            if !(ma >= 1e-8 && mb >= 1e-8 && dot.is_finite()) || em.reflectance.len() != spectrum.len() { return None; }
                            Some(((dot / (ma * mb)).clamp(-1.0, 1.0).acos(), em.name.clone(), em.material_class.clone()))
                        })
                        .min_by(|(a, _, _), (b, _, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                        // the matched entry STATES its class: it is read, not judged
                        .map(|(_, name, class)| (name, Some(class)))
                        .unwrap_or_else(|| ("unidentified (no library entry has the spectrum's length and a non-zero norm)".to_string(), None))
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
                        (executor.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await.map(|x| x.trim().to_string()).ok().filter(|x| !x.is_empty())
                            .unwrap_or_else(|| "unidentified (the model call failed)".to_string()), None)
                    };
                    // 2026-12-16: the CLASS (rule nominates, judge decides): read from the library entry when one matched; otherwise, when judging is asked, one declared class is picked for the named material and voted (site material_class).
                    // No pick or a NO leaves it Unknown (a row goes to the review store).
                    let material_class = match read_class.filter(|c| !not_stated::is_unknown_label(c)) {
                        // the library states a class as text: a declared class is read as it, any other stated text is kept as CustomMaterial (stated, not dropped)
                        Some(c) => serde_json::from_value::<MaterialClass>(serde_json::json!(c.trim())).unwrap_or_else(|_| MaterialClass::CustomMaterial(c)),
                        None if judge && !material_name.starts_with("unidentified") => {
                            let evidence = format!("material named from its spectrum: {material_name}; {} absorption feature(s) measured", features.len());
                            let variants = ["SilicateMinereal", "OxideMinereal", "CarbonateMinereal", "SulfateMinereal", "PhosphateMinereal", "ClayMineral", "Organic", "Vegetation", "Water", "Ice", "Snow", "Urban", "Soil", "Polymer", "Textile", "Metal", "Pharmaceutical", "Food"];
                            let ex = &executor;
                            match crate::judge::pick_declared("hyperspectral:material_class", &evidence, &variants, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await {
                                Some(n) => serde_json::from_value::<MaterialClass>(serde_json::json!(n)).unwrap_or(MaterialClass::Unknown),
                                None => MaterialClass::Unknown,
                            }
                        }
                        None => MaterialClass::Unknown,
                    };

                    Ok(HyperspectralModalityOutput {
                        success: true,
                        material_identification: Some(MaterialComponent {
                            material_id: executor.generate_id(),
                            name: material_name,
                            material_class,
                            abundance_fraction: None, pixel_count: 1,
                            key_absorption_features: features,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                }

                HyperspectralModalityAction::MapChemistry { graph_id: _, target_chemicals, mapping_method, cube, references } => {
                    Ok(match cube.ok_or_else(|| "no cube is given: nothing can be mapped".to_string()).and_then(|c| angle_map(&c, &target_chemicals, &references)) {
                        // one map per call, as before: the first target (ask again for the others)
                        Ok((name, grid)) => {
                            let all: Vec<f32> = grid.iter().flatten().copied().filter(|v| v.is_finite()).collect();
                            let (min, max) = (all.iter().copied().fold(f32::INFINITY, f32::min), all.iter().copied().fold(f32::NEG_INFINITY, f32::max));
                            HyperspectralModalityOutput { success: true, chemical_map: Some(ChemicalMap {
                                map_id: executor.generate_id(),
                                chemical_name: name,
                                chemical_formula: None,
                                unit: "spectral angle to the reference, degrees (smaller = closer; not a concentration: that needs a calibration)".into(),
                                width_pixels: grid.first().map_or(0, |r| r.len() as u32), height_pixels: grid.len() as u32,
                                min_value: min, max_value: max, mean_value: all.iter().sum::<f32>() / all.len().max(1) as f32,
                                concentration_grid: grid,
                                mapping_method: format!("spectral angle (requested {mapping_method:?})"),
                                validation_r_squared: None,
                            }), ..Default::default() }
                        }
                        Err(e) => HyperspectralModalityOutput { success: false, error: Some(e), ..Default::default() },
                    })
                }

                HyperspectralModalityAction::DetectAnomalies { graph_id, method, threshold_sigma, cube, outer_window_half, guard_window_half, kernel_gamma, cluster_count } => {
                    // 2026-12-11 (register: an echo). The arm filtered the stored nodes' `anomaly_score`
                    // above `threshold_sigma / 10.0` (a rule no input states) and returned a one-cell
                    // `score_grid` holding the COUNT, not scores. Now, when the action carries a `cube`
                    // ([band][line][sample]), the NAMED detector is computed on it: RX = the squared
                    // Mahalanobis distance of each pixel from the background mean, with the background
                    // covariance and its inverse computed here (Gauss–Jordan, pivot-checked against the
                    // matrix's own scale; constant bands are dropped and linearly dependent bands are
                    // removed by Gram–Schmidt, so a singular covariance — more bands than pixels, a
                    // constant band — is reported and the distance is computed on the non-degenerate
                    // band subspace); LocalRX = the same against the stated local window (the pixel
                    // itself excluded, fitted per window); LRX = the local RX with the DUAL window
                    // stated (outer box minus guard box); KernelRX = the kernel RX of Kwon & Nasrabadi
                    // 2005 over the feature-space-CENTRED RBF gram matrix, its gamma stated (input or
                    // the default 1/bands); CBAD = Carlotto's cluster-based detector (2005): k-means
                    // over the scene with the input `cluster_count`, each pixel tested by the RX
                    // statistic of its own cluster. 2026-12-12: the 2026-12-11 build computed a cosine
                    // to the local mean under the name CBAD — an invented meaning, now superseded.
                    // The threshold is mean + threshold_sigma·σ of the COMPUTED scores — never
                    // sigma/10. Each arm states its operation count and refuses above a named bound
                    // instead of running for hours. A custom method name is refused (success false).
                    // With NO cube, the stored graph supports no named detector: a robust median/MAD
                    // outlier detection (modified z-score 0.6745·(x−median)/MAD, threshold in those
                    // units) runs over the nodes' anomaly_score and is reported AS THAT, not as the
                    // named detector. The cube path does not read the graph: the computation uses
                    // only the supplied pixels.
                    if let Some(c) = cube.as_ref() {
                        return match detect_anomalies_on_cube(c, &method, threshold_sigma, outer_window_half, guard_window_half, kernel_gamma, cluster_count, executor.generate_id()) {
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

                HyperspectralModalityAction::AtmosphericCorrection { graph_id, method, atmospheric_params, radiance_cube, wavelengths_nm, empirical_line_targets, scattering_constant, quac_reference_library, quac_endmember_count } => {
                    // 2026-12-11 (register: an echo — `success: true` over "requested — NOT applied").
                    // The arm only wrote a version note recording the request and returned success.
                    // Now the correction is COMPUTED when the action carries `radiance_cube`
                    // ([band][line][sample], radiance as supplied):
                    // DOS = dark object subtraction, per band the darkest pixel of the cube
                    // (corrected = L − L_dark; with `scattering_constant` supplied, the result is scaled
                    // by it: corrected = (L − L_dark)·c, c named in the result);
                    // Empirical = per-band gain/offset fitted by least squares from the
                    // radiance/reflectance pairs in `empirical_line_targets`;
                    // QUAC (2026-12-12, rebuilt) = Eqs. (2)–(3) of Bernstein et al. 2012 — see
                    // `quac_fits`. The 2026-12-11 build ran another formula under the name (a 0.19 line
                    // between the brightest tenth and the darkest pixel), kept uncalled beside it.
                    // FLAASH and ACORN are MODTRAN-based radiative-transfer corrections: refused BY NAME
                    // with success false (this build has no radiative-transfer engine). SCS is defined
                    // nowhere in this crate and no atmospheric-correction method of that name was found;
                    // refused with success false. Custom names are refused. A call with no cube is
                    // refused: nothing is marked corrected that was not. Every refusal still records the
                    // request in the graph, as before, reports success false, and — 2026-12-12 — carries
                    // what the caller supplied (parameters, cube shape, counts) in `measured`, which the
                    // 2026-12-11 refusal dropped.
                    fn refuse(mut graph: HyperspectralGraph, executor: &PipelineExecutor, method_dbg: &str, reason: String, request: serde_json::Value, now: &str) -> Result<HyperspectralModalityOutput, String> {
                        graph.version += 1;
                        graph.updated_at = now.to_string();
                        graph.version_notes.push(VersionNote {
                            version: graph.version,
                            note: format!("Atmospheric correction REQUESTED ({method_dbg}) — NOT applied: {reason}"),
                            step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                        });
                        executor.save_graph(&graph)?;
                        let measured = serde_json::json!({
                            "action": "AtmosphericCorrection", "graph_id": graph.graph_id,
                            "request_recorded": request,
                            "outcome": "refused — nothing corrected",
                            "reason": reason,
                        });
                        Ok(HyperspectralModalityOutput { success: false, graph_id: Some(graph.graph_id), graph: Some(graph), measured: Some(measured), error: Some(reason), ..Default::default() })
                    }
                    let mut graph = executor.load_graph(graph_id)?;
                    let now = executor.now_iso8601();
                    let method_dbg = format!("{:?}", method);
                    let cube_shape: serde_json::Value = radiance_cube.as_ref()
                        .map(|c| serde_json::json!([c.len(), c.first().map(|b| b.len()).unwrap_or(0), c.first().and_then(|b| b.first()).map(|l| l.len()).unwrap_or(0)]))
                        .unwrap_or(serde_json::Value::Null);
                    let request = serde_json::json!({
                        "method": &method_dbg,
                        "atmospheric_params": atmospheric_params,
                        "radiance_cube_shape_bands_lines_samples": cube_shape,
                        "wavelength_count": wavelengths_nm.as_ref().map(|w| w.len()),
                        "empirical_line_target_count": empirical_line_targets.as_ref().map(|t| t.len()),
                        "scattering_constant": scattering_constant,
                        "quac_reference_library_count": quac_reference_library.as_ref().map(|l| l.len()),
                        "quac_endmember_count": quac_endmember_count,
                    });
                    let refused_reason = match &method {
                        AtmosphericCorrectionMethod::FLAASH => Some("FLAASH is a MODTRAN-based radiative-transfer correction: it needs the MODTRAN radiative-transfer engine, which is not part of this build — not implemented in this pipeline; no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::ACORN => Some("ACORN is a MODTRAN-based radiative-transfer correction: it needs the MODTRAN radiative-transfer engine, which is not part of this build — not implemented in this pipeline; no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::SCS => Some("SCS is defined nowhere in this crate (no code or comment states what it should compute), and no atmospheric-correction method published under that name was found on 2026-12-12 — the acronym is used in remote sensing for the Sun–Canopy–Sensor topographic-illumination correction of Gu & Gillespie 1998, which corrects terrain illumination, not the atmosphere. Reported as not implemented; no correction was applied".to_string()),
                        AtmosphericCorrectionMethod::Custom(name) => Some(format!("Custom atmospheric correction method '{name}' is not implemented in this pipeline — no correction was applied")),
                        _ => None,
                    };
                    if let Some(reason) = refused_reason {
                        return refuse(graph, &executor, &method_dbg, reason, request, &now);
                    }
                    let Some(cube) = radiance_cube else {
                        return refuse(graph, &executor, &method_dbg, "the action carries no radiance_cube — the correction has no data to compute on, so nothing is corrected".to_string(), request, &now);
                    };
                    let (pixels, bands, lines, samples) = match cube_pixels(&cube) {
                        Ok(v) => v,
                        Err(e) => return refuse(graph, &executor, &method_dbg, format!("the supplied radiance_cube is not a usable [band][line][sample] cube: {e}"), request, &now),
                    };
                    // (fits, what was applied, the per-band notes, the method's own record when it has one)
                    let (fits, method_applied, per_band_notes, quac_record): (Vec<Option<(f64, f64)>>, String, Vec<serde_json::Value>, Option<serde_json::Value>) = match &method {
                        AtmosphericCorrectionMethod::DOS => {
                            let darks = per_band_minima(&pixels, bands);
                            let applied = match scattering_constant {
                                Some(c) => format!("dark object subtraction with a stated scaling: per band (L − L_dark)·c with the stated constant c = {c}; the dark object is the band's darkest pixel"),
                                None => "dark object subtraction (Chavez 1988): per band L − L_dark with the dark object = the band's darkest pixel".to_string(),
                            };
                            (dos_fits(&darks, scattering_constant), applied, Vec::new(), None)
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
                                // 2026-12-12: the exclusion reasons used to be dropped from this refusal
                                let reasons: Vec<String> = notes.iter().map(|x| format!("{}: {}", x["target"].as_str().unwrap_or(""), x["reason"].as_str().unwrap_or(""))).collect();
                                let reason = format!("the empirical line needs at least 2 usable radiance/reflectance target pairs ({} usable of {} supplied){}", ok.len(), empirical_line_targets.as_ref().map(|t| t.len()).unwrap_or(0), if reasons.is_empty() { String::new() } else { format!(" — excluded: {}", reasons.join("; ")) });
                                return refuse(graph, &executor, &method_dbg, reason, request, &now);
                            }
                            let (fits, failures) = empirical_line_fits(&ok, bands);
                            let applied = format!("empirical line: per-band least-squares gain/offset from {} radiance/reflectance target pairs", ok.len());
                            (fits, applied, failures, None)
                        }
                        AtmosphericCorrectionMethod::QUAC => {
                            let Some(lib) = quac_reference_library.as_ref() else {
                                return refuse(graph, &executor, &method_dbg, "QUAC's gain numerator is the average endmember spectrum of a reference LIBRARY of material reflectance spectra (Eq. 3): the request names no quac_reference_library — no correction was computed".to_string(), request, &now);
                            };
                            let run = match quac_fits(&pixels, wavelengths_nm.as_deref(), QUAC_SOLAR_TEMPERATURE_K, lib, quac_endmember_count, executor.generate_id()) {
                                Ok(r) => r,
                                // 2026-12-12: this error used to leave through `?` — unrecorded in the graph
                                Err(e) => return refuse(graph, &executor, &method_dbg, format!("QUAC: {e}"), request, &now),
                            };
                            let applied = format!("QUAC (Bernstein et al. 2012, Eqs. (2)–(3)): per band ρ = Gain·(L − Offset) with Offset = the band's lowest scene value and Gain = ⟨ρ_end⟩_lib / ⟨L_end − Offset⟩_end; {} scene endmembers selected by VCA and the library averaged over its selected endmembers; the paper's steps not applied are named in the result", run.detail["endmembers_selected"]);
                            (run.fits, applied, run.notes, Some(run.detail))
                        }
                        m => return refuse(graph, &executor, &method_dbg, format!("internal dispatch: {m:?} reached no computation branch"), request, &now),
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
                        return refuse(graph, &executor, &method_dbg, format!("no band could be corrected: {first}"), request, &now);
                    }
                    let gains_json: Vec<serde_json::Value> = fits.iter().enumerate().map(|(b, f)| match f {
                        Some((g, o)) => serde_json::json!({"band": b, "gain": g, "offset": o}),
                        None => serde_json::json!({"band": b, "not_fitted": true}),
                    }).collect();
                    let params_note = match &atmospheric_params {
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
                            None => serde_json::json!({"absent": "not supplied; none of the implemented methods requires wavelengths (QUAC's approximate reflectance transform is skipped without them, as its result states; the MODTRAN-based methods this pipeline refuses do need them)"}),
                        },
                        "atmospheric_params_note": params_note,
                        "quac": quac_record,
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
                        HyperspectralGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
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
                        // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                HyperspectralSemanticHook::OnGraphCreated | HyperspectralSemanticHook::OnInferRelationships => {
                            let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                            for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                            for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                            let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                            for (from, to, etype, reason) in new_edges {
                                if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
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
                    graph.state = GraphStateType::SemanticEnriched;
                }
                        HyperspectralSemanticHook::OnEdgeCompletion => {
                            let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                            graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                        }
                        HyperspectralSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(HyperspectralModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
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
            // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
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
    graph_enrich::remember_input(&input_json); // 2026-12-18: the creation's own input is kept for the judged pass of its graph
    // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): real.rs WIRED — its native handler (ReadEnviCube / ComputeCubeIndex) was written (c5af961) but the module was never declared, so the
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

// ===== K14 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): native per-span `Measure` — same contract as the audio/EEG Measure: spans in, measured descriptors out, `too_short`/`empty`/`invalid` reported (never padded, never invented). =====
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MeasureSpan { pub id: String, pub start_s: f64, pub end_s: f64 }
#[allow(dead_code)]
fn mz_q(v: &mut Vec<f64>, p: f64) -> serde_json::Value { if v.is_empty() { return serde_json::Value::Null; } v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)); serde_json::json!(v[(((v.len() - 1) as f64) * p) as usize]) }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SpectrumItem { pub id: String, pub wavelengths_nm: Vec<f32>, pub values: Vec<f32> }
/// Spectrum descriptors per item: band count / range, mean, value-weighted centroid (nm), least-squares slope (per µm), peak wavelength, and CONTINUUM-REMOVED absorption (upper convex hull continuum; depth = 1 − value/hull): deepest depth and its wavelength. Wavelengths must be strictly increasing and match `values`, else `invalid` with the reason.
/// H-dep (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): native .mat cube reader (see `ReadMatCube`). Column-major: value(r, c, b) = re[r + rows·(c + cols·b)]. No pixel or band cap.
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

/// The measured cube as an analysis a graph can be built from (2026-12-14: a `.mat` cube ended at band statistics, with no graph). One
/// signature per labelled class (its mean spectrum) or one for the whole scene; the values are the file's own numbers, so they are radiance /
/// counts, not reflectance; the file states no wavelengths, so none are written.
fn mat_cube_analysis(executor: &PipelineExecutor, path: &str, v: &serde_json::Value, gt_path: Option<&str>, gt_var: Option<&str>) -> Result<HyperspectralAnalysisResult, String> {
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
    let numbers = |x: &serde_json::Value| x.as_array().map(|a| a.iter().map(|y| y.as_f64().unwrap_or(f64::NAN) as f32).collect::<Vec<f32>>()).unwrap_or_default();
    let signature = |label: String, values: Vec<f32>| SpectralSignature { signature_id: executor.generate_id(), radiance_values: Some(values), classification_label: Some(label), ..Default::default() };
    let classes = v["ground_truth"]["classes"].as_array().cloned().unwrap_or_default();
    let spectral_signatures = if classes.is_empty() {
        vec![signature("scene mean".into(), v["band_stats"].as_array().map(|a| a.iter().map(|b| b["mean"].as_f64().unwrap_or(f64::NAN) as f32).collect()).unwrap_or_default())]
    } else {
        classes.iter().map(|c| signature(format!("class {} ({} pixels)", c["label"], c["pixels"]), numbers(&c["mean_spectrum"]))).collect()
    };
    let material_map = match gt_path {
        None => None,
        Some(g) => {
            let (rows, cols) = (n("rows") as usize, n("cols") as usize);
            let vars = matfile::read(g)?;
            let name = v["ground_truth"]["variable"].as_str().or(gt_var).ok_or("the label map has no variable name")?;
            let labels = vars.get(name).and_then(|m| m.as_f64s()).ok_or("the label map is not numeric")?;
            if labels.len() != rows * cols { return Err("the label map does not match the cube".into()); }
            let class_map = (0..rows).map(|r| (0..cols).map(|c| labels[c * rows + r] as u16).collect()).collect();
            Some(MaterialMap { map_id: executor.generate_id(), width_pixels: cols as u32, height_pixels: rows as u32, class_map, class_labels: classes.iter().map(|c| format!("class {}", c["label"])).collect(), ..Default::default() })
        }
    };
    Ok(HyperspectralAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("MATLAB cube {path}: {}×{}×{} ({})", n("rows"), n("cols"), n("bands"), v["class"].as_str().unwrap_or("")),
        band_count: n("bands"), spatial_width: n("cols"), spatial_height: n("rows"), spectral_range_nm: (f32::NAN, f32::NAN), spectral_resolution_nm: f32::NAN, spatial_resolution_m: f32::NAN,
        spectral_signatures, material_map,
        band_statistics: v["band_stats"].as_array().map(|a| a.iter().map(|b| BandStatistic { band: b["band"].as_u64().unwrap_or(0) as u32, wavelength_nm: None, mean: b["mean"].as_f64().unwrap_or(f64::NAN), std: b["std"].as_f64().unwrap_or(f64::NAN), min: b["min"].as_f64().unwrap_or(f64::NAN), max: b["max"].as_f64().unwrap_or(f64::NAN) }).collect()).unwrap_or_default(),
        ..Default::default() })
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

/// Pivot tolerance for the Gauss–Jordan solvers below, RELATIVE to the largest absolute entry of the
/// matrix being solved. 2026-12-12: it was an absolute 1e-12, which called a matrix of tiny values
/// singular and a matrix of huge values invertible whatever its rank.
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
/// The "effective solar temperature" of QUAC's approximate reflectance transform (Bernstein et al.
/// 2012 give 4000–4500 K depending on the sensor): this implementation's stated value, the upper end.
const QUAC_SOLAR_TEMPERATURE_K: f64 = 4500.0;

/// The largest absolute entry of a square matrix: the scale every tolerance below is taken on.
/// None when the matrix is empty, ragged, all zero, or holds a non-finite entry.
fn matrix_scale(a: &[Vec<f64>]) -> Option<f64> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return None; }
    // 2026-12-12 (first test run): f64::max IGNORES a NaN, so a matrix holding NaN passed the scale test and was inverted
    if a.iter().flatten().any(|v| !v.is_finite()) { return None; }
    let scale = a.iter().flatten().fold(0.0f64, |m, &v| m.max(v.abs()));
    if !scale.is_finite() || scale == 0.0 { return None; }
    Some(scale)
}

/// Gauss–Jordan inverse with partial pivoting; None when singular, non-square or empty.
fn gauss_jordan_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let tol = PIVOT_TOL * matrix_scale(a)?;
    let mut m: Vec<Vec<f64>> = a.iter().enumerate()
        .map(|(i, row)| { let mut r = row.clone(); r.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 })); r })
        .collect();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| m[x][c].abs().partial_cmp(&m[y][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if m[p][c].abs() < tol { return None; }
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
    if b.len() != n { return None; }
    let tol = PIVOT_TOL * matrix_scale(a)?;
    let mut aug: Vec<Vec<f64>> = a.iter().enumerate().map(|(i, row)| { let mut r = row.clone(); r.push(b[i]); r }).collect();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| aug[x][c].abs().partial_cmp(&aug[y][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if aug[p][c].abs() < tol { return None; }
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
    // zero-variance (constant) bands first — "constant" on the band's own scale: the variance is
    // compared with the band's largest squared value (an absolute cut would call every band of a
    // tiny-valued cube constant and no band of a huge-valued one)
    let mut constant_bands = Vec::new();
    let mut kept: Vec<usize> = Vec::new();
    for k in 0..b {
        let var: f64 = pixels.iter().map(|p| { let d = p[k] - mean[k]; d * d }).sum::<f64>() / n as f64;
        let scale2: f64 = pixels.iter().map(|p| p[k] * p[k]).fold(0.0f64, f64::max);
        if var <= 1e-30 * scale2 { constant_bands.push(k); } else { kept.push(k); }
    }
    if kept.is_empty() { return Err("every band is constant across the background pixels — no covariance exists".to_string()); }
    // centred columns of the kept bands, then the independent subset (so the covariance is invertible)
    let centred: Vec<Vec<f64>> = (0..n).map(|p| kept.iter().map(|&k| pixels[p][k] - mean[k]).collect()).collect();
    let indep = independent_columns(&centred, kept.len());
    let dependent_bands: Vec<usize> = (0..kept.len()).filter(|ki| !indep.contains(ki)).map(|ki| kept[ki]).collect();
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

/// Local RX: every pixel scored against its own neighbourhood by the squared Mahalanobis distance,
/// the background covariance fitted per window (constant/dependent bands dropped per window).
/// Returns one score per pixel (None where the neighbourhood cannot support the statistic) and the
/// per-pixel reasons.
fn local_neighbourhood_scores(
    pixels: &[Vec<f64>], lines: usize, samples: usize,
    outer: u32, guard: u32, exclude_pixel_only: bool,
) -> (Vec<Option<f64>>, Vec<serde_json::Value>) {
    let npx = lines * samples;
    let mut scores: Vec<Option<f64>> = vec![None; npx];
    let mut failures = Vec::new();
    for l in 0..lines {
        for s in 0..samples {
            let p = l * samples + s;
            let idx = local_background_indices(lines, samples, l, s, outer, guard, exclude_pixel_only);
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
    (scores, failures)
}

/// KEPT, CALLED BY NO ARM (2026-12-12): the cosine of the angle between each pixel and the mean of
/// its local window (the pixel itself excluded); a SMALL cosine is the anomaly. This is what the
/// 2026-12-11 build computed under the name CBAD — but CBAD is Carlotto's cluster-based detector,
/// which `cbad_scores` now runs. The cosine-to-local-mean is itself a sound local spectral-angle
/// detector, so it is kept here as the superseded algorithm rather than deleted.
#[allow(dead_code)]
fn local_cosine_scores(pixels: &[Vec<f64>], lines: usize, samples: usize, outer: u32) -> (Vec<Option<f64>>, Vec<serde_json::Value>) {
    let npx = lines * samples;
    let mut scores: Vec<Option<f64>> = vec![None; npx];
    let mut failures = Vec::new();
    for l in 0..lines {
        for s in 0..samples {
            let p = l * samples + s;
            let idx = local_background_indices(lines, samples, l, s, outer, 0, true);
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
            if np == 0.0 || nm == 0.0 {
                failures.push(serde_json::json!({"line": l, "sample": s, "reason": "the pixel spectrum or the local mean has zero norm — the cosine is undefined"}));
                continue;
            }
            let cos = (dot / (np * nm)).clamp(-1.0, 1.0);
            if !cos.is_finite() {
                failures.push(serde_json::json!({"line": l, "sample": s, "reason": "the cosine is not finite (the dot product overflows on these values)"}));
                continue;
            }
            scores[p] = Some(cos);
        }
    }
    (scores, failures)
}

/// The leading eigenvectors of a positive semidefinite matrix `m` (a covariance, or a second moment
/// over pixels)
/// by power iteration with Gram–Schmidt deflation (deterministic start, so a run is reproducible):
/// AT MOST `k` of them, largest eigenvalue first, and only those that carry variance — an eigenvalue
/// at or below 1e-12 of the trace ends the list, because a matrix of lower rank than `k` has no
/// further direction to iterate on (a reference implementation's SVD would return arbitrary
/// zero-variance completions there; each caller states how many directions IT needs). An error names
/// a non-square or non-finite matrix, or a non-convergence.
fn top_eigenvectors_symmetric(m: &[Vec<f64>], k: usize) -> Result<(Vec<Vec<f64>>, Vec<f64>), String> {
    let n = m.len();
    if n == 0 || m.iter().any(|r| r.len() != n) { return Err("the matrix is not square".to_string()); }
    if m.iter().flatten().any(|v| !v.is_finite()) { return Err("the matrix holds a non-finite entry".to_string()); }
    if k == 0 { return Ok((Vec::new(), Vec::new())); }
    if k > n { return Err(format!("{k} components were asked of a {n}×{n} matrix (at most {n} exist)")); }
    let trace: f64 = (0..n).map(|i| m[i][i]).sum();
    let apply = |v: &[f64]| -> Vec<f64> { (0..n).map(|i| (0..n).map(|j| m[i][j] * v[j]).sum::<f64>()).collect() };
    let orthogonalise = |v: &mut Vec<f64>, basis: &[Vec<f64>]| {
        for _ in 0..2 {
            for b in basis {
                let proj: f64 = v.iter().zip(b).map(|(x, y)| x * y).sum();
                for (x, y) in v.iter_mut().zip(b) { *x -= proj * y; }
            }
        }
    };
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    for c in 0..k {
        // The start vector must stand clear of the directions already taken AND of the matrix's null
        // space: an all-ones start exactly orthogonal to every eigenvector (a two-material scene,
        // whose leading axis is a difference of equal bands) iterates to exactly zero at once. The
        // candidates are the all-ones vector and then each axis.
        let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut v: Option<Vec<f64>> = None;
        let mut start = 0usize;
        while v.is_none() && start <= n {
            let mut cand: Vec<f64> = if start == 0 { vec![1.0 / (n as f64).sqrt(); n] } else { (0..n).map(|i| if i == start - 1 { 1.0 } else { 0.0 }).collect() };
            orthogonalise(&mut cand, &basis);
            let cn = norm(&cand);
            if cn > 1e-8 {
                for x in cand.iter_mut() { *x /= cn; }
                if norm(&apply(&cand)) > 0.0 { v = Some(cand); }
            }
            start += 1;
        }
        let mut v = match v { Some(v) => v, None => break }; // nothing left outside the directions taken: the rank is exhausted
        let mut converged = false;
        let mut value = 0.0f64;
        for _ in 0..100_000 {
            let mut next = apply(&v);
            orthogonalise(&mut next, &basis);
            let nn = next.iter().map(|x| x * x).sum::<f64>().sqrt();
            if !(nn > 0.0) { break; } // nothing left outside the directions taken: the rank is exhausted
            for x in next.iter_mut() { *x /= nn; }
            v = next;
            // Eigenvector test on the DEFLATED operator, P C v = λ v with P the projector off the
            // directions already taken and λ = vᵀ C v, on this direction's own scale. (The residual of
            // C itself would be floored by the earlier components' own small errors: a first component
            // converged to 1e-10 holds the second at ≈1e-10.) A residual below 1e-8 puts the Rayleigh
            // quotient within 1e-16 of the deflated maximum — rounding level — and a direction inside
            // a degenerate eigenspace passes at once.
            let mut cv = apply(&v);
            orthogonalise(&mut cv, &basis);
            value = v.iter().zip(&cv).map(|(x, y)| x * y).sum();
            if !(value > 0.0) { break; }
            let resid: f64 = cv.iter().zip(&v).map(|(cV, x)| { let d = cV - value * x; d * d }).sum::<f64>().sqrt() / value;
            if resid < 1e-8 { converged = true; break; }
        }
        if !converged { return Err(format!("the power iteration for component {} did not converge in 100000 steps (two eigenvalues equal to better than one part in a million) — stated rather than projected on an unverified direction", c + 1)); }
        // a direction is informative when its eigenvalue stands clear of rounding on the matrix's scale
        if !(value > 1e-12 * trace.abs().max(1e-300)) { break; }
        basis.push(v);
        values.push(value);
    }
    Ok((basis, values))
}

/// The pixel count above which the kernel RX is refused: its gram matrix is N×N and its inversion
/// is O(N³) (see `kernel_rx_scores`).
const KERNEL_RX_PIXEL_BOUND: usize = 2000;

/// The kernel RX detector (Kwon & Nasrabadi, IEEE TGRS 43(2), 2005) over all pixels: the RBF kernel
/// gram matrix K (K[i][j] = exp(−γ‖xᵢ−xⱼ‖²), γ stated) is CENTRED in feature space,
/// K̂ = K − 1ₙK − K1ₙ + 1ₙK1ₙ, and score(r) = k̂_rᵀK̂⁻¹k̂_r is the kernelised squared Mahalanobis distance
/// of pixel r from the background mean (the centred kernel mean map is the zero vector, so k̂_r is the
/// whole deviation). 2026-12-12: the 2026-12-11 build inverted the UNcentred K, which is not this
/// form. K̂ has rank ≤ N − 1, where the paper uses the pseudo-inverse from an eigendecomposition;
/// this implementation ridges the diagonal by λ = 1e-6·trace(K)/N (stated) and inverts by Gauss–Jordan.
/// The work is ≈ 3·N³ arithmetic operations (2·N³ to invert the augmented matrix, N³ for the scores)
/// and, at the peak, the gram matrix, its centred copy and the augmented copy the inverter builds:
/// 4·N²·8 bytes. Above `KERNEL_RX_PIXEL_BOUND` pixels the run is refused with both counts instead of
/// silently running for hours — tile the scene.
fn kernel_rx_scores(pixels: &[Vec<f64>], bands: usize, gamma: f64) -> Result<Vec<f64>, String> {
    let npx = pixels.len();
    if npx < 2 { return Err(format!("the kernel RX needs at least 2 pixels (got {npx})")); }
    if !(gamma.is_finite() && gamma > 0.0) { return Err(format!("the RBF kernel needs a finite positive γ (got {gamma}): exp(−γ‖x−z‖²) is a kernel for no other value")); }
    if npx > KERNEL_RX_PIXEL_BOUND {
        return Err(format!(
            "the kernel RX needs the {npx}×{npx} gram matrix centred and inverted: ≈ {:.2e} arithmetic operations (3·N³: 2·N³ to invert the augmented matrix, N³ for the scores) and {:.1} MiB held at once (4·N²·8 bytes) — above this implementation's computability bound ({KERNEL_RX_PIXEL_BOUND} pixels = {:.1e} operations, {:.1} MiB); no score was computed. Tile the scene",
            3.0 * (npx as f64).powi(3),
            npx as f64 * npx as f64 * 32.0 / 1048576.0,
            3.0 * (KERNEL_RX_PIXEL_BOUND as f64).powi(3),
            KERNEL_RX_PIXEL_BOUND as f64 * KERNEL_RX_PIXEL_BOUND as f64 * 32.0 / 1048576.0,
        ));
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
    // centre in feature space: K̂ = K − 1ₙK − K1ₙ + 1ₙK1ₙ (every row and column of K̂ then sums to 0)
    let row_mean: Vec<f64> = (0..npx).map(|i| (0..npx).map(|j| k[i][j]).sum::<f64>() / npx as f64).collect();
    let grand_mean = row_mean.iter().sum::<f64>() / npx as f64;
    for i in 0..npx {
        for j in 0..npx { k[i][j] += grand_mean - row_mean[i] - row_mean[j]; }
    }
    let k_hat = k.clone(); // the centred kernel vectors the scores are formed with (unridged)
    for i in 0..npx { k[i][i] += ridge; }
    let inv = gauss_jordan_inverse(&k).ok_or_else(|| "the centred kernel gram matrix stays singular under the stated ridge — the kernel RX is not computable for this cube".to_string())?;
    let scores: Vec<f64> = (0..npx)
        .map(|i| {
            let mut acc = 0.0f64;
            for a in 0..npx {
                let za = k_hat[i][a];
                let mut row = 0.0f64;
                for b in 0..npx { row += inv[a][b] * k_hat[i][b]; }
                acc += za * row;
            }
            acc
        })
        .collect();
    Ok(scores)
}

/// Everything one cube run of DetectAnomalies reports.
#[derive(Debug)]
struct CubeAnomalyRun {
    anomaly_map: AnomalyMap,
    detail: serde_json::Value,
}

/// The operation count above which the RX family refuses to run. Each arm states its own count
/// (pixels × band operations; a per-pixel or per-cluster covariance inversion contributes bands³).
/// 1e11 is this implementation's stated limit for returning in useful time with its scalar loops.
const RX_OPERATION_LIMIT: f64 = 1e11;

/// k-means (Lloyd's algorithm) on the scene's pixels: squared Euclidean assignment, the initial
/// centres by farthest-first traversal (the pixel farthest from the scene mean, then repeatedly the
/// pixel farthest from the centres chosen so far — deterministic, so a run is reproducible), at most
/// `max_iterations` assignment steps, ties broken to the lowest cluster index. A centre that loses
/// every pixel is dissolved and named; the run stops when an assignment step changes nothing.
struct KmeansRun {
    assignment: Vec<usize>,
    centres: Vec<Vec<f64>>,
    dissolved: Vec<usize>,
    iterations: usize,
    converged: bool,
}

fn kmeans_farthest_first(pixels: &[Vec<f64>], k: usize, max_iterations: usize) -> Result<KmeansRun, String> {
    let n = pixels.len();
    let b = pixels.first().map(|p| p.len()).unwrap_or(0);
    if k == 0 { return Err("k-means needs at least one cluster".to_string()); }
    if n < k { return Err(format!("k-means needs at least as many pixels as clusters ({n} pixels, {k} clusters)")); }
    let dist2 = |a: &[f64], c: &[f64]| a.iter().zip(c).map(|(x, y)| { let d = x - y; d * d }).sum::<f64>();
    let ord = |da: f64, db: f64| da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal);
    let mean: Vec<f64> = (0..b).map(|j| pixels.iter().map(|p| p[j]).sum::<f64>() / n as f64).collect();
    // farthest-first centres
    let first = (0..n).max_by(|&a, &c| ord(dist2(&pixels[a], &mean), dist2(&pixels[c], &mean))).unwrap();
    let mut centres: Vec<Vec<f64>> = vec![pixels[first].clone()];
    while centres.len() < k {
        let (j, d2) = (0..n)
            .map(|i| (i, centres.iter().map(|c| dist2(&pixels[i], c)).fold(f64::INFINITY, f64::min)))
            .max_by(|&(a, da), &(c, dc)| ord(da, dc).then(a.cmp(&c)))
            .unwrap();
        if !(d2 > 0.0) { break; } // every pixel already equals a centre: no further distinct centre exists
        centres.push(pixels[j].clone());
    }
    let kk = centres.len();
    let mut active = vec![true; kk];
    let mut dissolved = Vec::new();
    let mut assignment = vec![usize::MAX; n];
    let mut iterations = 0usize;
    let mut converged = false;
    for _ in 0..max_iterations {
        let mut changed = false;
        for (i, p) in pixels.iter().enumerate() {
            let (c, _) = (0..kk)
                .filter(|&c| active[c])
                .map(|c| (c, dist2(p, &centres[c])))
                .min_by(|&(a, da), &(c, dc)| ord(da, dc).then(a.cmp(&c)))
                .unwrap();
            if assignment[i] != c { assignment[i] = c; changed = true; }
        }
        iterations += 1;
        let mut dissolved_any = false;
        for c in 0..kk {
            if !active[c] { continue; }
            let members: Vec<usize> = (0..n).filter(|&i| assignment[i] == c).collect();
            if members.is_empty() {
                active[c] = false;
                dissolved.push(c);
                dissolved_any = true;
                continue;
            }
            centres[c] = (0..b).map(|j| members.iter().map(|&i| pixels[i][j]).sum::<f64>() / members.len() as f64).collect();
        }
        if !changed && !dissolved_any { converged = true; break; }
    }
    Ok(KmeansRun { assignment, centres, dissolved, iterations, converged })
}

/// CBAD, the cluster-based anomaly detector (Carlotto, IEEE TGRS 43(2), 2005: the background is
/// segmented by k-means and a pixel is tested by the RX statistic of ITS OWN cluster — the squared
/// Mahalanobis distance from the cluster mean over the cluster's covariance, fitted on that cluster's
/// pixels with constant/dependent bands dropped as in the global fit). 2026-12-12: the 2026-12-11
/// build computed a cosine to the local mean under this name — an invented meaning (kept, uncalled,
/// as `local_cosine_scores`). A cluster that cannot support a covariance (fewer than 2 pixels, or
/// every band constant) leaves its pixels unscored, with the reason. Returns the scores, the reasons
/// and the clustering record.
fn cbad_scores(pixels: &[Vec<f64>], k: usize, samples: usize) -> Result<(Vec<Option<f64>>, Vec<serde_json::Value>, serde_json::Value), String> {
    const KMEANS_MAX_ITERATIONS: usize = 100;
    let km = kmeans_farthest_first(pixels, k, KMEANS_MAX_ITERATIONS)?;
    let npx = pixels.len();
    let mut scores: Vec<Option<f64>> = vec![None; npx];
    let mut failures = Vec::new();
    let mut clusters = Vec::new();
    for c in 0..km.centres.len() {
        let members: Vec<usize> = (0..npx).filter(|&i| km.assignment[i] == c).collect();
        let mut record = serde_json::json!({"cluster": c, "pixel_count": members.len(), "centre": km.centres[c], "dissolved": km.dissolved.contains(&c)});
        let why = if members.len() < 2 { Some("the cluster holds fewer than 2 pixels — no covariance can be fitted".to_string()) } else { None };
        if let Some(why) = why {
            record["scored"] = serde_json::Value::from(false);
            record["reason"] = serde_json::Value::from(why.as_str());
            for &i in &members { failures.push(serde_json::json!({"line": i / samples, "sample": i % samples, "cluster": c, "reason": why.as_str()})); }
            clusters.push(record);
            continue;
        }
        let bg: Vec<Vec<f64>> = members.iter().map(|&i| pixels[i].clone()).collect();
        match fit_mahalanobis_background(&bg) {
            Err(e) => {
                record["scored"] = serde_json::Value::from(false);
                record["reason"] = serde_json::Value::from(e.as_str());
                for &i in &members { failures.push(serde_json::json!({"line": i / samples, "sample": i % samples, "cluster": c, "reason": e.as_str()})); }
            }
            Ok(fit) => {
                record["scored"] = serde_json::Value::from(true);
                record["bands_used"] = serde_json::json!(fit.bands_used);
                record["constant_bands"] = serde_json::json!(fit.constant_bands);
                record["dependent_bands"] = serde_json::json!(fit.dependent_bands);
                match mahalanobis_scores(&fit, &bg) {
                    Ok(sc) => {
                        for (pos, &i) in members.iter().enumerate() {
                            if sc[pos].is_finite() {
                                scores[i] = Some(sc[pos]);
                            } else {
                                failures.push(serde_json::json!({"line": i / samples, "sample": i % samples, "cluster": c, "reason": "the cluster score is not finite (the covariance inverse overflows on this cluster)"}));
                            }
                        }
                    }
                    Err(e) => {
                        for &i in &members { failures.push(serde_json::json!({"line": i / samples, "sample": i % samples, "cluster": c, "reason": e.as_str()})); }
                    }
                }
            }
        }
        clusters.push(record);
    }
    let record = serde_json::json!({
        "k_means": "Lloyd's algorithm, squared Euclidean assignment, farthest-first initial centres (deterministic), ties to the lowest cluster index",
        "clusters_requested": k,
        "clusters_formed": km.centres.len(),
        "clusters_dissolved": km.dissolved,
        "iterations": km.iterations, "iteration_limit": KMEANS_MAX_ITERATIONS, "converged": km.converged,
        "per_cluster": clusters,
    });
    Ok((scores, failures, record))
}

/// Threshold statistics and flags over the SCORED pixels of an optionally-scored grid (the unscored
/// ones take no part in mean, σ or the count): (mean, std, threshold, count, flagged pixels, the score
/// grid with null — a NaN — where a pixel is unscored, the unscored positions).
#[allow(clippy::type_complexity)]
fn threshold_option_scores(
    scores: &[Option<f64>], failures: &[serde_json::Value], threshold_sigma: f32, lines: usize, samples: usize, what: &str,
) -> Result<(f64, f64, f64, u32, Vec<serde_json::Value>, Vec<Vec<f32>>, Vec<serde_json::Value>), String> {
    let scored: Vec<(usize, f64)> = scores.iter().enumerate().filter_map(|(p, s)| s.map(|v| (p, v))).collect();
    if scored.is_empty() {
        let reason = failures.first().and_then(|f| f["reason"].as_str()).unwrap_or("the stated windows cannot support the statistic");
        return Err(format!("no pixel could be scored by {what} — first reason: {reason}"));
    }
    let vals: Vec<f64> = scored.iter().map(|x| x.1).collect();
    let (mean, std, thr) = sigma_threshold(&vals, threshold_sigma, true);
    let mut anomaly_count = 0u32;
    let mut anomalies = Vec::new();
    for (p, v) in &scored {
        if *v >= thr {
            anomaly_count += 1;
            anomalies.push(serde_json::json!({"line": p / samples, "sample": p % samples, "score": v}));
        }
    }
    let grid: Vec<Vec<f32>> = (0..lines).map(|l| (0..samples).map(|s| scores[l * samples + s].map(|v| v as f32).unwrap_or(f32::NAN)).collect()).collect();
    let unscored: Vec<serde_json::Value> = scores.iter().enumerate()
        .filter_map(|(p, s)| s.is_none().then(|| serde_json::json!({"line": p / samples, "sample": p % samples})))
        .collect();
    Ok((mean, std, thr, anomaly_count, anomalies, grid, unscored))
}

/// Computes the NAMED anomaly detector on a supplied cube. Errors state why the detector could not
/// run (shape, too few pixels, a singular background, a stated bound, a custom name).
#[allow(clippy::type_complexity)]
fn detect_anomalies_on_cube(
    cube: &[Vec<Vec<f32>>],
    method: &AnomalyDetectionMethod,
    threshold_sigma: f32,
    outer_window_half: Option<u32>,
    guard_window_half: Option<u32>,
    kernel_gamma: Option<f32>,
    cluster_count: Option<usize>,
    map_id: u64,
) -> Result<CubeAnomalyRun, String> {
    detect_anomalies_on_cube_within(cube, method, threshold_sigma, outer_window_half, guard_window_half, kernel_gamma, cluster_count, RX_OPERATION_LIMIT, map_id)
}

/// `detect_anomalies_on_cube` with the operation bound stated by the caller: the arm passes
/// `RX_OPERATION_LIMIT`; the tests lower it, since crossing the real bound takes a cube of about
/// 1e11 operations (hundreds of megabytes) that no unit test should build.
#[allow(clippy::type_complexity)]
fn detect_anomalies_on_cube_within(
    cube: &[Vec<Vec<f32>>],
    method: &AnomalyDetectionMethod,
    threshold_sigma: f32,
    outer_window_half: Option<u32>,
    guard_window_half: Option<u32>,
    kernel_gamma: Option<f32>,
    cluster_count: Option<usize>,
    operation_limit: f64,
    map_id: u64,
) -> Result<CubeAnomalyRun, String> {
    let (pixels, bands, lines, samples) = cube_pixels(cube)?;
    let npx = lines * samples;
    let too_much = |ops: f64, what: &str| -> Option<String> {
        if ops > operation_limit {
            Some(format!("{what}: ≈ {:.2e} arithmetic operations for this cube — above this implementation's computability bound ({operation_limit:.0e}); no score was computed. Tile the scene", ops))
        } else {
            None
        }
    };
    let b2 = (bands as f64).powi(2);
    match method {
        AnomalyDetectionMethod::RXDetector => {
            if let Some(why) = too_much(npx as f64 * b2 * 2.0 + b2 * bands as f64, "the global RX forms, inverts and applies the band covariance") { return Err(why); }
            let fit = fit_mahalanobis_background(&pixels)?;
            let scores = mahalanobis_scores(&fit, &pixels)?;
            if scores.iter().any(|s| !s.is_finite()) {
                return Err("the RX scores are not finite for this cube (the covariance inverse overflows the arithmetic on these values) — no score is reported".to_string());
            }
            let (mean, std, thr) = sigma_threshold(&scores, threshold_sigma, true);
            let (anomaly_count, anomalies) = count_anomalies(&scores, thr, samples, true);
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?} (global RX: squared Mahalanobis distance of each pixel from the scene background; covariance inverted by Gauss–Jordan with a relative pivot check)", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid_from_scores(&scores, lines, samples),
            };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": "global RX (Reed & Yu 1990 form: squared Mahalanobis distance zᵀΣ⁻¹z from the background mean)",
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples): background = all {} pixels; {}", bands, lines, samples, fit.n_pixels, fit_description(&fit)),
                "bands_used": fit.bands_used,
                "constant_bands": fit.constant_bands,
                "dependent_bands": fit.dependent_bands,
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores (population σ over all pixels; a score equal to the threshold counts)"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "anomaly_count": anomaly_count, "anomalies": anomalies,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::KernelRX => {
            let gamma = kernel_gamma.unwrap_or(1.0 / bands as f32) as f64;
            let scores = kernel_rx_scores(&pixels, bands, gamma)?;
            if scores.iter().any(|s| !s.is_finite()) {
                return Err("the kernel RX scores are not finite for this cube (the gram inverse overflows the arithmetic on these values) — no score is reported".to_string());
            }
            let (mean, std, thr) = sigma_threshold(&scores, threshold_sigma, true);
            let (anomaly_count, anomalies) = count_anomalies(&scores, thr, samples, true);
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?} (kernel RX, Kwon & Nasrabadi 2005: feature-space-centred RBF gram matrix; score k̂ᵀK̂⁻¹k̂)", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid_from_scores(&scores, lines, samples),
            };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": "kernel RX (Kwon & Nasrabadi 2005): score(r) = k̂_rᵀK̂⁻¹k̂_r over the feature-space-centred RBF gram matrix K̂ = K − 1ₙK − K1ₙ + 1ₙK1ₙ",
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples): kernel = RBF exp(−γ‖x−z‖²) with γ = {gamma} ({}); gram matrix {npx}×{npx}, centred in feature space, ridged on its diagonal by λ = 1e-6·trace(K)/N = 1e-6 (every diagonal entry of K is 1; the paper's pseudo-inverse is replaced by this stated ridge), inverted by Gauss–Jordan", bands, lines, samples, if kernel_gamma.is_some() { "input kernel_gamma" } else { "the default 1/bands" }),
                "kernel": "RBF exp(−γ‖x−z‖²)", "gamma": gamma,
                "gamma_source": if kernel_gamma.is_some() { "input kernel_gamma" } else { "default 1/bands (stated)" },
                "computability_bound_pixels": KERNEL_RX_PIXEL_BOUND,
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores (population σ over all pixels; a score equal to the threshold counts)"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "anomaly_count": anomaly_count, "anomalies": anomalies,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::LocalRX | AnomalyDetectionMethod::LRX => {
            let is_lrx = matches!(method, AnomalyDetectionMethod::LRX);
            let (outer, guard, exclude_pixel_only) = if is_lrx {
                let outer = outer_window_half.unwrap_or(2);
                let guard = guard_window_half.unwrap_or(1);
                if outer <= guard {
                    return Err(format!("LRX's dual window needs the guard half-width ({guard}) strictly smaller than the outer half-width ({outer}): with outer ≤ guard the background ring is empty"));
                }
                (outer, guard, false)
            } else {
                (outer_window_half.unwrap_or(2), 0u32, true)
            };
            let outer_src = if outer_window_half.is_some() { "input outer_window_half" } else { "default 2 (the input names no size)" };
            let guard_src = if !is_lrx {
                "not used by LocalRX (its window is the outer box minus the pixel alone)"
            } else if guard_window_half.is_some() {
                "input guard_window_half"
            } else {
                "default 1 (the input names no size)"
            };
            let window_pixels = (2 * outer as usize + 1).pow(2) as f64;
            if let Some(why) = too_much(npx as f64 * (window_pixels * b2 * 3.0 + b2 * bands as f64), "the local detector fits and inverts one covariance per pixel") { return Err(why); }
            let (scores, failures) = local_neighbourhood_scores(&pixels, lines, samples, outer, guard, exclude_pixel_only);
            let what = if is_lrx { "LRX" } else { "LocalRX" };
            let (mean, std, thr, anomaly_count, anomalies, grid, unscored) = threshold_option_scores(&scores, &failures, threshold_sigma, lines, samples, what)?;
            let method_name = if is_lrx {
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
            let window_note = if is_lrx { format!("outer half-width {outer} — {outer_src}; guard half-width {guard} — {guard_src}") } else { format!("outer half-width {outer} — {outer_src}; {guard_src}") };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": method_name,
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples), each pixel scored against its own neighbourhood ({}); score = squared Mahalanobis distance, covariance fitted per neighbourhood (constant/dependent bands dropped per window)", bands, lines, samples, window_note),
                "window": { "outer_half": outer, "guard_half": guard, "outer_half_source": outer_src, "guard_half_source": guard_src },
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores over the scored pixels only (population σ; a score equal to the threshold counts)"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "scored_pixel_count": scores.iter().filter(|s| s.is_some()).count(),
                "anomaly_count": anomaly_count, "anomalies": anomalies,
                "unscored_pixels": unscored,
                "unscored_note": "the score grid holds null (a NaN score) at these pixels; they take no part in the threshold statistics or the anomaly count",
                "unscored_reasons": failures,
            });
            Ok(CubeAnomalyRun { anomaly_map: amap, detail })
        }
        AnomalyDetectionMethod::CBAD => {
            let k = match cluster_count {
                Some(k) => k,
                None => return Err("CBAD segments the background by k-means before testing each pixel against its own cluster: the input names no cluster_count — no score was computed (supply cluster_count)".to_string()),
            };
            if let Some(why) = too_much(100.0 * npx as f64 * k as f64 * bands as f64 + npx as f64 * b2 * 2.0 + k as f64 * b2 * bands as f64, "CBAD clusters the scene and fits one covariance per cluster") { return Err(why); }
            let (scores, failures, clustering) = cbad_scores(&pixels, k, samples)?;
            let (mean, std, thr, anomaly_count, anomalies, grid, unscored) = threshold_option_scores(&scores, &failures, threshold_sigma, lines, samples, "CBAD")?;
            let method_name = "CBAD (cluster-based anomaly detection, Carlotto 2005: the background segmented by k-means, each pixel tested by the RX statistic — squared Mahalanobis distance — of its OWN cluster)";
            let amap = AnomalyMap {
                map_id,
                method: format!("{:?}: {method_name}", method),
                threshold_sigma,
                anomaly_count,
                score_grid: grid,
            };
            let detail = serde_json::json!({
                "action": "DetectAnomalies",
                "method_applied": method_name,
                "basis": format!("computed from the supplied cube ({} bands × {} lines × {} samples) against the input cluster_count {}", bands, lines, samples, k),
                "clustering": clustering,
                "threshold_rule": format!("mean + {threshold_sigma}·σ of the computed scores over the scored pixels only (population σ; a score equal to the threshold counts)"),
                "score_mean": mean, "score_std": std, "threshold": thr,
                "scored_pixel_count": scores.iter().filter(|s| s.is_some()).count(),
                "anomaly_count": anomaly_count, "anomalies": anomalies,
                "unscored_pixels": unscored,
                "unscored_note": "the score grid holds null (a NaN score) at these pixels; they take no part in the threshold statistics or the anomaly count",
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
        // 2026-12-12: the 2026-12-11 line called is_finite() on the (f64, f64) tuple — a compile error
        (fit.0.is_finite() && fit.1.is_finite()).then_some(fit)
    }).collect()
}

/// Empirical line: per-band least-squares gain/offset over the target pairs
/// (reflectance = gain·radiance + offset), through the CENTRED sums (gain = Σ(x−x̄)(y−ȳ)/Σ(x−x̄)²,
/// offset = ȳ − gain·x̄). A band is "without spread" — not fitted, the reason returned with it — when
/// the radiance standard deviation over the targets is below 1e-12 of the band's largest absolute
/// radiance: a spread that small is rounding, not signal. 2026-12-12: the 2026-12-11 form used the
/// raw sums n·Σxx − (Σx)² against an ABSOLUTE cut |det| > 1e-12, which refused every band of a
/// tiny-valued cube (measured: radiance 1e-9 and 2e-9, a true gain of 2e8, refused) and, on large
/// values, held about eight fewer digits than the centred sums (measured over 162,013 random target
/// sets: worst relative error 1.2e-8 against 1.1e-16).
fn empirical_line_fits(targets: &[&EmpiricalLineTarget], bands: usize) -> (Vec<Option<(f64, f64)>>, Vec<serde_json::Value>) {
    let mut fits = Vec::with_capacity(bands);
    let mut failures = Vec::new();
    let n = targets.len();
    for b in 0..bands {
        let xs: Vec<f64> = targets.iter().map(|t| t.radiance[b] as f64).collect();
        let ys: Vec<f64> = targets.iter().map(|t| t.reflectance[b] as f64).collect();
        let mx: f64 = xs.iter().sum::<f64>() / n as f64;
        let my: f64 = ys.iter().sum::<f64>() / n as f64;
        let sxx: f64 = xs.iter().map(|x| { let d = x - mx; d * d }).sum();
        let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
        let scale: f64 = xs.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        if !(sxx > PIVOT_TOL * PIVOT_TOL * scale * scale * n as f64) {
            failures.push(serde_json::json!({"band": b, "reason": format!("{} usable targets with no radiance spread in this band (standard deviation below 1e-12 of its largest absolute radiance) — no line can be fitted", targets.len())}));
            fits.push(None);
            continue;
        }
        let gain = sxy / sxx;
        let offset = my - gain * mx;
        if gain.is_finite() && offset.is_finite() {
            fits.push(Some((gain, offset)));
        } else {
            failures.push(serde_json::json!({"band": b, "reason": "the fitted gain/offset is not finite (the target values overflow the arithmetic) — no line is reported for this band"}));
            fits.push(None);
        }
    }
    (fits, failures)
}

/// One extracted endmember: the scene (or library) spectrum it was taken from and its estimate.
#[derive(Debug)]
struct ExtractedEndmember {
    pixel: usize,
    spectrum: Vec<f64>,
}

/// Everything one endmember-extraction run reports.
#[derive(Debug)]
struct ExtractionRun {
    endmembers: Vec<ExtractedEndmember>,
    detail: serde_json::Value,
}

/// A deterministic uniform generator for VCA's random projection vectors: a 64-bit linear congruential
/// generator (multiplier 6364136223846793005, increment 1442695040888963407) whose draw is the top
/// 53 bits over 2^53 — uniform on [0, 1). The reference VCA code draws from the platform's uniform
/// generator; a stated seed is used here so that a run is reproducible.
struct Uniform64 {
    state: u64,
}

impl Uniform64 {
    fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.state >> 11) as f64 / 9007199254740992.0
    }
}

/// The determinant of a square matrix by Gaussian elimination with partial pivoting (0 for a singular
/// one); None when the matrix is empty, not square, or holds a non-finite entry.
fn determinant(a: &[Vec<f64>]) -> Option<f64> {
    let n = a.len();
    if n == 0 || a.iter().any(|r| r.len() != n) { return None; }
    if a.iter().flatten().any(|v| !v.is_finite()) { return None; }
    let mut m = a.to_vec();
    let mut det = 1.0f64;
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| m[x][c].abs().partial_cmp(&m[y][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if m[p][c] == 0.0 { return Some(0.0); }
        if p != c { m.swap(c, p); det = -det; }
        det *= m[c][c];
        for i in (c + 1)..n {
            let f = m[i][c] / m[c][c];
            if f != 0.0 { for j in (c + 1)..n { m[i][j] -= f * m[c][j]; } }
        }
    }
    Some(det)
}

/// The mean of the pixel vectors (band-major).
fn pixel_mean(pixels: &[Vec<f64>]) -> Vec<f64> {
    let n = pixels.len();
    let b = pixels.first().map(|p| p.len()).unwrap_or(0);
    (0..b).map(|j| pixels.iter().map(|p| p[j]).sum::<f64>() / n as f64).collect()
}

/// The coordinates of each pixel vector in the orthonormal basis `axes` (one coordinate vector per pixel).
fn project_on_axes(pixels: &[Vec<f64>], axes: &[Vec<f64>]) -> Vec<Vec<f64>> {
    pixels.iter().map(|p| axes.iter().map(|u| u.iter().zip(p).map(|(a, x)| a * x).sum::<f64>()).collect()).collect()
}

/// The shared precondition of both extraction algorithms: p ≥ 2, p ≤ bands, p ≤ pixels.
fn check_endmember_count(p: usize, bands: usize, pixels: usize, what: &str) -> Result<(), String> {
    if p < 2 { return Err(format!("{what} extracts the vertices of a simplex of p − 1 dimensions, so p is at least 2 (got {p})")); }
    if p > bands { return Err(format!("{what} needs p no larger than the number of bands: p = {p}, bands = {bands}")); }
    if p > pixels { return Err(format!("{what} cannot extract {p} distinct endmembers from {pixels} spectra")); }
    Ok(())
}

/// VCA as published (Nascimento & Bioucas-Dias, "Vertex Component Analysis: a fast algorithm to
/// unmix hyperspectral data", IEEE TGRS 43(4), 2005, Algorithm 1) and as the authors' reference code
/// runs it (Matlab v2.1, 2004). 2026-12-12: the 2026-12-11 build refused VCA with "needs a scene";
/// the scene is now an input and the algorithm runs.
/// 1. An SNR estimate decides the branch: SNR_th = 15 + 10·log10(p) dB. `snr_db_override` replaces
///    the estimate when stated.
/// 2. SNR below SNR_th ("projection to the p − 1 subspace"): the centred data are projected on their
///    top p − 1 principal components, x = Uᵈᵀ(r − r̄), and y = [x; c·1ᵀ] with c the largest pixel
///    norm in that subspace (a p × N matrix, so the data sit in an affine hyperplane of ℝᵖ).
///    SNR at or above it ("projective projection"): the top p left singular vectors of the UNcentred
///    data, x = Uᵈᵀr, and y = x / (uᵀx + 1e-7) with u the mean of x (the 1e-7 is the reference's).
/// 3. For i = 1..p: f is a random vector of ℝᵖ made orthogonal to the directions taken so far and
///    normalised (the first one to the auxiliary unit vector, which removes the constant coordinate);
///    the pixel with the largest |fᵀy| becomes endmember i.
/// 4. The endmember is the selected pixel mapped back: U_d·x + r̄ (the subspace-projected spectrum —
///    the published estimate), or U_d·x in the projective branch.
fn vca_extract(pixels: &[Vec<f64>], p: usize, snr_db_override: Option<f64>, seed: u64) -> Result<ExtractionRun, String> {
    let n = pixels.len();
    let l = pixels.first().map(|q| q.len()).unwrap_or(0);
    check_endmember_count(p, l, n, "VCA")?;
    if pixels.iter().flatten().any(|v| !v.is_finite()) { return Err("a scene spectrum holds a non-finite value".to_string()); }
    let mean = pixel_mean(pixels);
    let centred: Vec<Vec<f64>> = pixels.iter().map(|q| q.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    // ── the reference SNR estimate: the top-p projection of the centred data against the data ──
    let (ud_p, _) = top_eigenvectors_symmetric(&sample_covariance(pixels, &mean), p)?; // at most p: an exactly low-rank scene has fewer
    let xp = project_on_axes(&centred, &ud_p); // N × (as many as are informative)
    let p_y: f64 = pixels.iter().flatten().map(|x| x * x).sum::<f64>() / n as f64;
    let p_x: f64 = xp.iter().flatten().map(|x| x * x).sum::<f64>() / n as f64 + mean.iter().map(|x| x * x).sum::<f64>();
    let snr_th = 15.0 + 10.0 * (p as f64).log10();
    // 2026-12-12 (first compile + test run): this refused ("undefined, state vca_snr_db") for an exactly low-rank
    // scene, while the test written beside it — and the authors' reference code — take the projective branch
    // there (the comparison `SNR < SNR_th` is false for 0/0 or a negative ratio) and say the SNR is undefined.
    // The value stays ABSENT (null), the branch is stated, nothing is invented.
    let (snr_db, snr_source): (Option<f64>, String) = match snr_db_override {
        Some(s) => (Some(s as f64), "the input vca_snr_db".to_string()),
        None => {
            let num = p_x - p as f64 / l as f64 * p_y;
            let den = p_y - p_x;
            if !(num > 0.0 && den > 0.0) {
                (None, format!("undefined for this scene (numerator {num}, denominator {den} not both positive; an exactly low-rank scene): the reference code's comparison SNR < SNR_th is then false, so its projective branch is taken — state vca_snr_db to choose the branch"))
            } else {
                (Some(10.0 * (num / den).log10()), "estimated from the scene as the reference code does".to_string())
            }
        }
    };
    if let Some(v) = snr_db { if !v.is_finite() { return Err(format!("the SNR used to choose VCA's branch is not finite ({v})")); } }
    let projective = match snr_db { Some(v) => !(v < snr_th), None => true }; // the reference: "if SNR < SNR_th → projection to p − 1; else projective"
    let (ud, branch): (Vec<Vec<f64>>, &'static str) = if projective {
        let second_moment: Vec<Vec<f64>> = (0..l).map(|i| (0..l).map(|j| pixels.iter().map(|q| q[i] * q[j]).sum::<f64>() / n as f64).collect()).collect();
        // an exactly low-rank scene has fewer than p directions; their coordinates are 0, so the
        // kernel vectors are padded with zero rows to the p the loop works in
        let (u, _) = top_eigenvectors_symmetric(&second_moment, p)?;
        (u, "projective projection — the reference's branch when its SNR estimate is not below SNR_th: leading singular vectors of the uncentred data, y = x / (uᵀx + 1e-7)")
    } else {
        if ud_p.len() < p - 1 {
            return Err(format!("the centred scene has only {} informative principal direction(s): the projection to the p − 1 = {} subspace needs {}, i.e. the scene holds less variation than {p} endmembers account for", ud_p.len(), p - 1, p - 1));
        }
        (ud_p[..p - 1].to_vec(), "projection to the p − 1 subspace — the reference's branch when the SNR is below SNR_th: PCA of the centred data, y = [x; c·1ᵀ]")
    };
    let d = ud.len();
    let x = if projective { project_on_axes(pixels, &ud) } else { project_on_axes(&centred, &ud) }; // N × d
    let mut y: Vec<Vec<f64>> = if projective {
        let um: Vec<f64> = (0..d).map(|i| x.iter().map(|c| c[i]).sum::<f64>() / n as f64).collect();
        (0..d).map(|i| (0..n).map(|j| x[j][i] / ((0..d).map(|k| x[j][k] * um[k]).sum::<f64>() + 1e-7)).collect()).collect()
    } else {
        let c = (0..n).map(|j| (0..d).map(|i| x[j][i] * x[j][i]).sum::<f64>()).fold(f64::NEG_INFINITY, f64::max).sqrt();
        (0..d).map(|i| (0..n).map(|j| x[j][i]).collect()).chain(std::iter::once(vec![c; n])).collect()
    };
    while y.len() < p { y.push(vec![0.0; n]); } // p × N
    if y.iter().flatten().any(|v| !v.is_finite()) {
        return Err("VCA's projected data hold a non-finite value (a pixel maps onto the projective plane at infinity)".to_string());
    }
    let orthogonalise = |v: &mut Vec<f64>, basis: &[Vec<f64>]| {
        for _ in 0..2 {
            for b in basis {
                let proj: f64 = v.iter().zip(b).map(|(a, c)| a * c).sum();
                for (a, c) in v.iter_mut().zip(b) { *a -= proj * c; }
            }
        }
    };
    let norm = |v: &[f64]| v.iter().map(|a| a * a).sum::<f64>().sqrt();
    let mut rng = Uniform64 { state: seed };
    let mut indices: Vec<usize> = Vec::with_capacity(p);
    // the auxiliary matrix starts from the unit vector in the constant coordinate (A[:, 0] := e_p)
    let mut basis: Vec<Vec<f64>> = vec![(0..p).map(|i| if i == p - 1 { 1.0 } else { 0.0 }).collect()];
    let mut repeated: Vec<usize> = Vec::new();
    for i in 0..p {
        let mut f: Vec<f64> = Vec::new();
        for attempt in 0..16 {
            let mut w: Vec<f64> = (0..p).map(|_| rng.next_f64()).collect();
            orthogonalise(&mut w, &basis);
            let wn = norm(&w);
            if wn > 1e-12 {
                for a in w.iter_mut() { *a /= wn; }
                f = w;
                break;
            }
            if attempt == 15 { return Err(format!("VCA's random draw gave no direction orthogonal to the {} endmember(s) found so far (16 draws) — the scene has fewer than p = {p} pure directions", i)); }
        }
        // the projection extreme: the FIRST pixel attaining the largest |fᵀy| (as the reference's argmax)
        let k = (0..n)
            .map(|j| (j, (0..p).map(|q| f[q] * y[q][j]).sum::<f64>().abs()))
            .max_by(|&(a, da), &(b, db)| da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal).then(b.cmp(&a)))
            .unwrap().0;
        if indices.contains(&k) { repeated.push(i); }
        if i == 0 { basis.clear(); } // A[:, 0] is overwritten by the first endmember found
        let mut v: Vec<f64> = (0..p).map(|q| y[q][k]).collect();
        let vn0 = norm(&v);
        orthogonalise(&mut v, &basis);
        let vn = norm(&v);
        if vn > 1e-12 * vn0.max(1e-300) { for a in v.iter_mut() { *a /= vn; } basis.push(v); }
        indices.push(k);
    }
    let endmembers: Vec<ExtractedEndmember> = indices.iter().map(|&k| ExtractedEndmember {
        pixel: k,
        spectrum: (0..l).map(|b| ud.iter().zip(&x[k]).map(|(u, t)| u[b] * t).sum::<f64>() + if projective { 0.0 } else { mean[b] }).collect(),
    }).collect();
    let detail = serde_json::json!({
        "branch": branch,
        "snr_db": snr_db, "snr_threshold_db": snr_th, "snr_source": snr_source,
        "projection_dimensions": d,
        "seed": seed,
        "random_draws": "64-bit LCG (a = 6364136223846793005, c = 1442695040888963407), top 53 bits / 2^53 — uniform on [0, 1)",
        "pixels_selected": indices,
        "repeated_selections": repeated,
        "estimate": if projective { "U_d·x of each selected pixel (the published estimate in the projective branch)" } else { "U_d·x + mean of each selected pixel — the subspace-projected spectrum, the published estimate; the raw pixel is at the index given" },
    });
    Ok(ExtractionRun { endmembers, detail })
}

/// N-FINDR (Winter, "N-FINDR: an algorithm for fast autonomous spectral end-member determination in
/// hyperspectral data", Proc. SPIE 3753, 1999): the pixels whose simplex has the LARGEST volume are the
/// endmembers. 2026-12-12: the 2026-12-11 build refused NFINDR with "needs a scene"; the scene is now
/// an input and the algorithm runs.
/// 1. The centred data are projected on their top p − 1 principal components (Winter uses an MNF
///    transform; PCA is the transform used here, stated).
/// 2. Initial set: Winter draws p pixels at random; this implementation's stated deterministic start
///    is successive volume maximisation (the pixel farthest from the mean, then repeatedly the pixel
///    that most enlarges the simplex), so that a run is reproducible.
/// 3. Sweeps: every pixel is tried in every vertex position and keeps the place when the volume grows;
///    the sweeps stop when one of them replaces nothing (at most `NFINDR_SWEEP_LIMIT`, then stated).
/// The volume is |det([1; e1; …; ep])| / (p − 1)! in the p − 1 principal coordinates.
fn nfindr_extract(pixels: &[Vec<f64>], p: usize) -> Result<ExtractionRun, String> {
    const NFINDR_SWEEP_LIMIT: usize = 100;
    let n = pixels.len();
    let l = pixels.first().map(|q| q.len()).unwrap_or(0);
    check_endmember_count(p, l, n, "N-FINDR")?;
    if pixels.iter().flatten().any(|v| !v.is_finite()) { return Err("a scene spectrum holds a non-finite value".to_string()); }
    let mean = pixel_mean(pixels);
    let (ud, _) = top_eigenvectors_symmetric(&sample_covariance(pixels, &mean), p - 1)?;
    if ud.len() < p - 1 {
        return Err(format!("the centred scene has only {} informative principal direction(s): N-FINDR's simplex of {p} vertices lives in p − 1 = {} of them, i.e. the scene holds less variation than {p} endmembers account for", ud.len(), p - 1));
    }
    let centred: Vec<Vec<f64>> = pixels.iter().map(|q| q.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    let y = project_on_axes(&centred, &ud); // N × (p − 1)
    let mut fact = 1.0f64;
    for q in 2..p { fact *= q as f64; } // (p − 1)!
    let volume = |set: &[usize]| -> f64 {
        let m: Vec<Vec<f64>> = set.iter().map(|&i| { let mut r = vec![1.0]; r.extend_from_slice(&y[i]); r }).collect();
        determinant(&m).unwrap_or(0.0).abs() / fact
    };
    let pick = |best: usize, dv: f64, cur: (usize, f64)| -> (usize, f64) {
        if dv > cur.1 { (best, dv) } else { cur }
    };
    // initial set
    let mut set: Vec<usize> = Vec::with_capacity(p);
    let first = (0..n).fold((0usize, f64::NEG_INFINITY), |cur, i| pick(i, y[i].iter().map(|v| v * v).sum::<f64>(), cur)).0;
    set.push(first);
    let initial: Vec<usize> = (1..p).fold(Vec::new(), |mut acc, _| {
        let mut trial = set.clone();
        let best = (0..n).filter(|i| !set.contains(i)).fold((0usize, f64::NEG_INFINITY), |cur, i| {
            trial.clear();
            trial.extend_from_slice(&set);
            trial.push(i);
            pick(i, volume(&trial), cur)
        }).0;
        set.push(best);
        acc.push(best);
        acc
    });
    let mut best_vol = volume(&set);
    let mut sweeps = 0usize;
    let mut converged = false;
    while sweeps < NFINDR_SWEEP_LIMIT {
        sweeps += 1;
        let mut replacements = 0usize;
        for cand in 0..n {
            if set.contains(&cand) { continue; }
            for k in 0..p {
                let old = set[k];
                set[k] = cand;
                let v = volume(&set);
                if v > best_vol * (1.0 + 1e-12) {
                    best_vol = v;
                    replacements += 1;
                } else {
                    set[k] = old;
                }
            }
        }
        if replacements == 0 { converged = true; break; }
    }
    let endmembers: Vec<ExtractedEndmember> = set.iter().map(|&i| ExtractedEndmember { pixel: i, spectrum: pixels[i].clone() }).collect();
    let detail = serde_json::json!({
        "projection": format!("top {} principal components of the centred data (PCA; Winter's N-FINDR uses an MNF transform)", p - 1),
        "initial_pixels": initial,
        "first_pixel": first,
        "volume_formula": format!("|det([1; e1; …; e{p}])| / ({p} − 1)! in the principal coordinates"),
        "final_volume": best_vol,
        "sweeps": sweeps, "sweep_limit": NFINDR_SWEEP_LIMIT, "converged": converged,
        "pixels_selected": set,
        "estimate": "the selected pixels' own spectra (the pure pixels)",
    });
    Ok(ExtractionRun { endmembers, detail })
}

/// The sample covariance of the pixel vectors, divided by N (band × band).
fn sample_covariance(pixels: &[Vec<f64>], mean: &[f64]) -> Vec<Vec<f64>> {
    let n = pixels.len();
    let b = mean.len();
    let mut cov = vec![vec![0.0f64; b]; b];
    for p in pixels {
        for i in 0..b {
            for j in 0..b { cov[i][j] += (p[i] - mean[i]) * (p[j] - mean[j]); }
        }
    }
    for row in cov.iter_mut() { for v in row.iter_mut() { *v /= n as f64; } }
    cov
}

/// A black-body spectrum at temperature `t_k` on the band centre wavelengths (nm), normalised to
/// unity at its peak over those bands — Planck's law B_λ = (2hc²/λ⁵) / (exp(hc/(λkT)) − 1) with the
/// SI constants h = 6.62607015e-34 J·s, c = 299792458 m/s, k = 1.380649e-23 J/K (all exact).
/// None when a wavelength is not a finite positive number (named by index in the Err string).
fn solar_black_body(wavelengths_nm: &[f32], t_k: f64) -> Result<Vec<f64>, String> {
    if !(t_k.is_finite() && t_k > 0.0) { return Err(format!("the solar black-body temperature is not a finite positive number ({t_k})")); }
    let bad: Vec<usize> = wavelengths_nm.iter().enumerate().filter(|(_, w)| !(w.is_finite() && **w > 0.0)).map(|(i, _)| i).collect();
    if !bad.is_empty() { return Err(format!("wavelengths_nm holds a non-positive or non-finite centre at band indices {bad:?}")); }
    const H: f64 = 6.62607015e-34;
    const C: f64 = 299792458.0;
    const K: f64 = 1.380649e-23;
    let curve: Vec<f64> = wavelengths_nm.iter().map(|w| {
        let lam = *w as f64 * 1e-9;
        (2.0 * H * C * C) / (lam.powi(5) * ((H * C / (lam * K * t_k)).exp() - 1.0))
    }).collect();
    let peak = curve.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if !(peak.is_finite() && peak > 0.0) { return Err(format!("the solar black-body curve has no finite positive peak on these wavelengths ({peak})")); }
    Ok(curve.into_iter().map(|v| v / peak).collect())
}

/// The QUAC material record of one run.
#[derive(Debug)]
struct QuacFits {
    fits: Vec<Option<(f64, f64)>>,
    notes: Vec<serde_json::Value>,
    detail: serde_json::Value,
}

/// QUAC's defining correction (Bernstein, Jin, Gregor & Adler-Golden, "Quick atmospheric correction
/// code: algorithm description and recent upgrades", Optical Engineering 51(11), 111719, 2012),
/// Eqs. (2)–(3): per band ρ = Gain·(L − Offset), Offset = the lowest value the band takes in the
/// scene, Gain = ⟨ρ_end⟩_lib / ⟨L_end − Offset⟩_end — the numerator the average of the endmembers
/// selected from a reference library of material reflectance spectra, the denominator the average of
/// the endmembers selected from the scene over the offset. 2026-12-12: the 2026-12-11 build ran
/// another formula under this name (kept, uncalled, as `simplified_in_scene_line_2026_12_11`).
/// As the paper runs it, and as here:
/// - before endmember selection the scene is put on an approximate reflectance scale by dividing
///   each band by a solar black-body curve normalised to unity at its peak (the paper's "effective
///   solar temperature" is 4000–4500 K depending on sensor; the stated value is used) — applied when
///   `wavelengths_nm` supplies one finite positive centre per band, otherwise not applied and said so.
///   The offset, the gain and the corrected cube stay in the caller's own units (the per-band factor
///   scales numerator and denominator alike, so the correction itself does not depend on it);
/// - the scene endmembers are E spectra selected by VCA (the paper's SMACC is not in this crate);
///   the library endmembers are E spectra selected from `library` by the same extractor — "using the
///   same selection channels and the same number of endmembers as for the scene endmembers" (a library
///   with fewer spectra than E is averaged whole, stated);
/// - NOT applied, each named in the result: bad-pixel removal, the vegetation and mud spectral
///   filters, the bright-pixel saturation filter, the 50-chunk selection, the < 650 nm baseline
///   correction of Eq. (6), and the absolute normalisation (the library's own absolute scale is used).
fn quac_fits(
    scene: &[Vec<f64>],
    wavelengths_nm: Option<&[f32]>,
    solar_temperature_k: f64,
    library: &[Endmember],
    endmember_count: Option<usize>,
    seed: u64,
) -> Result<QuacFits, String> {
    const QUAC_DEFAULT_ENDMEMBERS: usize = 50;
    let n = scene.len();
    let b = scene.first().map(|q| q.len()).unwrap_or(0);
    let mut lib: Vec<Vec<f64>> = Vec::new();
    let mut lib_excluded: Vec<serde_json::Value> = Vec::new();
    for (i, em) in library.iter().enumerate() {
        if em.reflectance.len() != b {
            lib_excluded.push(serde_json::json!({"index": i, "endmember": em.name, "reason": format!("its spectrum carries {} values, the cube has {b} bands", em.reflectance.len())}));
        } else if em.reflectance.iter().any(|v| !v.is_finite()) {
            lib_excluded.push(serde_json::json!({"index": i, "endmember": em.name, "reason": "its spectrum carries a non-finite value"}));
        } else {
            lib.push(em.reflectance.iter().map(|v| *v as f64).collect());
        }
    }
    if lib.is_empty() {
        let reasons: Vec<String> = lib_excluded.iter().map(|x| format!("{}: {}", x["endmember"].as_str().unwrap_or(""), x["reason"].as_str().unwrap_or(""))).collect();
        return Err(format!(
            "QUAC's gain numerator is the average endmember spectrum of a reference LIBRARY of material reflectance spectra (Eq. 3): {} spectra supplied, {} usable on the cube's {b} bands{}",
            library.len(), lib.len(), if reasons.is_empty() { String::new() } else { format!(" — excluded: {}", reasons.join("; ")) }
        ));
    }
    let (e, count_source) = match endmember_count {
        Some(e_asked) => {
            if e_asked < 2 { return Err(format!("QUAC selects at least 2 endmembers ({e_asked} stated)")); }
            if e_asked > b || e_asked > n { return Err(format!("QUAC cannot select the stated {e_asked} endmembers from {n} pixels of {b} bands")); }
            (e_asked, "the input quac_endmember_count".to_string())
        }
        None => {
            // the paper's default, reduced only as far as the bands force; a stated count is never altered
            let e_default = QUAC_DEFAULT_ENDMEMBERS.min(b).max(2);
            if e_default > n { return Err(format!("QUAC's default of {QUAC_DEFAULT_ENDMEMBERS} endmembers, even reduced to the band count, exceeds this scene's {n} pixels — state quac_endmember_count")); }
            (e_default, if e_default == QUAC_DEFAULT_ENDMEMBERS { format!("the paper's default ({QUAC_DEFAULT_ENDMEMBERS})") } else { format!("the paper's default ({QUAC_DEFAULT_ENDMEMBERS}) reduced to the band count") })
        }
    };
    // the approximate reflectance transform, for the endmember selection only
    let (s, normalisation): (Vec<f64>, serde_json::Value) = match wavelengths_nm {
        Some(w) => match solar_black_body(w, solar_temperature_k) {
            Ok(curve) if w.len() == b => (curve, serde_json::json!({"applied": true, "solar_temperature_k": solar_temperature_k})),
            Ok(_) => (vec![1.0; b], serde_json::json!({"applied": false, "reason": format!("wavelengths_nm holds {} centres for {b} bands", w.len())})),
            Err(why) => (vec![1.0; b], serde_json::json!({"applied": false, "reason": why})),
        },
        None => (vec![1.0; b], serde_json::json!({"applied": false, "reason": "the action supplies no wavelengths_nm"})),
    };
    let scaled: Vec<Vec<f64>> = scene.iter().map(|q| q.iter().zip(&s).map(|(x, sv)| x / sv).collect()).collect();
    let scene_run = vca_extract(&scaled, e, None, seed)?;
    let mut scene_endmembers: Vec<Vec<f64>> = Vec::new();
    let mut scene_pixels: Vec<serde_json::Value> = Vec::new();
    for em in &scene_run.endmembers {
        scene_endmembers.push(em.spectrum.iter().zip(&s).map(|(x, sv)| x * sv).collect());
        scene_pixels.push(serde_json::json!({"pixel": em.pixel, "spectrum": em.spectrum}));
    }
    let (library_average, library_selection): (Vec<f64>, serde_json::Value) = if lib.len() > e {
        let run = vca_extract(&lib, e, None, seed.wrapping_add(1))?;
        let avg: Vec<f64> = (0..b).map(|j| run.endmembers.iter().map(|em| em.spectrum[j]).sum::<f64>() / run.endmembers.len() as f64).collect();
        (avg, serde_json::json!({"method": "E endmembers selected from the library by the same extractor (VCA)", "selected_pixels": run.detail["pixels_selected"], "spectra_supplied": lib.len()}))
    } else {
        let avg: Vec<f64> = (0..b).map(|j| lib.iter().map(|q| q[j]).sum::<f64>() / lib.len() as f64).collect();
        (avg, serde_json::json!({"method": "the whole library averaged (fewer spectra than E)", "spectra_supplied": lib.len()}))
    };
    let offsets: Vec<f64> = (0..b).map(|j| scene.iter().map(|q| q[j]).fold(f64::INFINITY, f64::min)).collect();
    let mut fits = Vec::with_capacity(b);
    let mut notes = Vec::new();
    for j in 0..b {
        let denom: f64 = scene_endmembers.iter().map(|em| em[j] - offsets[j]).sum::<f64>() / scene_endmembers.len() as f64;
        let scale: f64 = scene_endmembers.iter().map(|em| em[j].abs()).fold(0.0f64, f64::max).max(offsets[j].abs());
        if !(denom > PIVOT_TOL * scale) {
            notes.push(serde_json::json!({"band": j, "reason": format!("the scene endmembers' mean does not stand above the offset in this band on its own scale (mean − offset = {denom}) — no QUAC gain can be formed")}));
            fits.push(None);
            continue;
        }
        let gain = library_average[j] / denom;
        let fit = (gain, -gain * offsets[j]);
        if fit.0.is_finite() && fit.1.is_finite() {
            fits.push(Some(fit));
        } else {
            notes.push(serde_json::json!({"band": j, "reason": "the QUAC gain is not finite for this band (the values overflow the arithmetic)"}));
            fits.push(None);
        }
    }
    let detail = serde_json::json!({
        "reference": "Bernstein, Jin, Gregor & Adler-Golden, Optical Engineering 51(11), 111719 (2012), Eqs. (2)-(3)",
        "equations": "rho = Gain * (L - Offset); Offset = the band's lowest scene value; Gain = <rho_end>_lib / <L_end - Offset>_end",
        "endmembers_selected": e,
        "endmember_count_source": count_source,
        "scene_endmember_extraction": scene_run.detail,
        "scene_endmembers": scene_pixels,
        "offsets": offsets,
        "library_selection": library_selection,
        "library_average_endmember_reflectance": library_average,
        "library_excluded": lib_excluded,
        "solar_normalisation": normalisation,
        "not_applied": [
            "bad-pixel removal",
            "the vegetation and mud spectral filters (NDVI / NDMI thresholds the paper ties to the sensor)",
            "the bright-pixel saturation filter (thresholds the paper ties to the sensor's ground sample distance)",
            "selection from 50 chunks of 20 endmembers each (the paper's SMACC; VCA on the whole scene is used here)",
            "the below-650-nm baseline correction of Eq. (6)",
            "the absolute normalisation of the Gain curve (the library's own absolute scale is used)",
        ],
    });
    Ok(QuacFits { fits, notes, detail })
}

/// KEPT, CALLED BY NO ARM (2026-12-12): the 2026-12-11 reading of QUAC — a per-band in-scene line
/// ρ = 0.19·(L − L_shade)/(L̄_em − L_shade) between the brightest tenth of the pixels and the darkest
/// pixel, with 0.19 taken as "the published mean-endmember reflectance". It is not the published
/// algorithm (`quac_fits` now runs Eqs. (2)–(3) of Bernstein et al. 2012), and no source was found for
/// the 0.19; it is kept as the superseded algorithm rather than deleted.
#[allow(dead_code)]
fn simplified_in_scene_line_2026_12_11(pixels: &[Vec<f64>], bands: usize, lines: usize, samples: usize) -> Result<(Vec<Option<(f64, f64)>>, Vec<serde_json::Value>), String> {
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
            notes.push(serde_json::json!({"band": b, "reason": "the endmember mean does not exceed the shade in this band — no gain can be formed"}));
            fits.push(None);
            continue;
        }
        let gain = 0.19 / denom;
        let fit = (gain, -gain * shade[b]);
        if fit.0.is_finite() && fit.1.is_finite() {
            fits.push(Some(fit));
        } else {
            notes.push(serde_json::json!({"band": b, "reason": "the gain is not finite for this band (the shade/mean radiance overflows the arithmetic)"}));
            fits.push(None);
        }
    }
    if fits.iter().all(Option::is_none) {
        return Err("in every band the endmember mean does not exceed the shade — no gain can be formed for this cube".to_string());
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
/// A stated preprocessing of one spectrum. first_derivative: Savitzky-Golay, window 15, quadratic (the 7 bands at each end, where
/// the window does not fit, are dropped). absorbance: −log10 of reflectance.
fn preprocess(v: &[f32], kind: &str) -> std::result::Result<Vec<f32>, String> {
    match kind {
        "first_derivative" => {
            const HALF: usize = 7;
            if v.len() < 2 * HALF + 2 { return Err("too few bands for a first derivative".to_string()); }
            let norm: f64 = (1..=HALF).map(|k| 2.0 * (k * k) as f64).sum();
            Ok((HALF..v.len() - HALF).map(|i| ((1..=HALF).map(|k| k as f64 * (v[i + k] as f64 - v[i - k] as f64)).sum::<f64>() / norm) as f32).collect())
        }
        // Savitzky-Golay second derivative, window 15, quadratic: 2·Σ(k² − S)·y / Σ(k² − S)², S = the mean of k² over the window
        "second_derivative" => {
            const HALF: usize = 7;
            if v.len() < 2 * HALF + 2 { return Err("too few bands for a second derivative".to_string()); }
            let mean = (1..=HALF).map(|k| 2.0 * (k * k) as f64).sum::<f64>() / (2 * HALF + 1) as f64;
            let w: Vec<f64> = (0..=2 * HALF).map(|i| (i as f64 - HALF as f64).powi(2) - mean).collect();
            let norm: f64 = w.iter().map(|x| x * x).sum();
            Ok((HALF..v.len() - HALF).map(|i| (2.0 * w.iter().enumerate().map(|(j, c)| c * v[i + j - HALF] as f64).sum::<f64>() / norm) as f32).collect())
        }
        "absorbance" => v.iter().map(|x| if *x > 0.0 { Ok(-x.log10()) } else { Err("absorbance needs positive reflectance".to_string()) }).collect(),
        other => Err(format!("preprocessing `{other}` is not one of first_derivative, second_derivative, absorbance")),
    }
}

fn nnls(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let rows = a.len();
    let n = a.first().map(|r| r.len()).unwrap_or(0);
    if n == 0 || rows == 0 || b.len() != rows || a.iter().any(|r| r.len() != n) { return None; }
    let ata: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (0..rows).map(|r| a[r][i] * a[r][j]).sum::<f64>()).collect()).collect();
    let atb: Vec<f64> = (0..n).map(|i| (0..rows).map(|r| a[r][i] * b[r]).sum::<f64>()).collect();
    // two tolerances with different units: `eps` judges the GRADIENT and scales with Aᵀb; `zero` judges a SOLUTION component and does not.
    // With one for both, the FCLS sum-to-one weight (δ = 1e4, so Aᵀb ≈ 1e8) made every abundance under 1e-4 count as zero, and a component
    // that solves to such a value left no feasible step: "linear solver failed" on real pixels.
    let eps = 1e-12 * (1.0 + atb.iter().fold(0.0f64, |m, v| m.max(v.abs())));
    let zero = 1e-12;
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
            if z.iter().all(|&v| v > zero) {
                for (k, &j) in p.iter().enumerate() { x[j] = z[k]; }
                feasible = true;
                break;
            }
            // step α along (z − x) until a component hits zero
            let mut alpha = f64::INFINITY;
            for (k, &j) in p.iter().enumerate() {
                if z[k] <= zero {
                    let den = x[j] - z[k];
                    if den > 0.0 { alpha = alpha.min(x[j] / den); }
                }
            }
            if !alpha.is_finite() { return None; }
            for (k, &j) in p.iter().enumerate() { x[j] += alpha * (z[k] - x[j]); }
            let mut removed = false;
            for &j in p.iter() {
                if x[j] <= zero { x[j] = 0.0; passive[j] = false; removed = true; }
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

/// Spectral angle in degrees between two equal-length spectra; None when the lengths differ, either
/// spectrum has exactly zero norm, or the cosine is not finite (overflow on these values).
/// Angle between every pixel's spectrum and the first target's reference spectrum. NaN = a zero spectrum (no angle).
fn angle_map(cube: &[Vec<Vec<f32>>], targets: &[String], references: &[Vec<f64>]) -> Result<(String, Vec<Vec<f32>>), String> {
    let name = targets.first().ok_or("no target chemical is named")?;
    let reference = references.first().ok_or_else(|| format!("no reference spectrum is given for `{name}`: nothing to compare pixels with"))?;
    let bands = cube.len();
    if bands == 0 || reference.len() != bands { return Err(format!("the reference has {} bands, the cube {bands}", reference.len())); }
    let (lines, samples) = (cube[0].len(), cube[0].first().map_or(0, |r| r.len()));
    if lines == 0 || samples == 0 || cube.iter().any(|b| b.len() != lines || b.iter().any(|r| r.len() != samples)) { return Err("the cube is empty or ragged".to_string()); }
    let grid = (0..lines).map(|l| (0..samples).map(|s| {
        let pixel: Vec<f64> = (0..bands).map(|b| cube[b][l][s] as f64).collect();
        spectral_angle_degrees(&pixel, reference).map_or(f32::NAN, |a| a as f32)
    }).collect()).collect();
    Ok((name.clone(), grid))
}

fn spectral_angle_degrees(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() { return None; }
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    // 2026-12-12: the 2026-12-11 test was na ≤ 1e-12 — an absolute cut that called a spectrum of tiny
    // values a zero spectrum; only an exact zero norm has no angle
    if na == 0.0 || nb == 0.0 { return None; }
    let cos = dot / (na * nb);
    if !cos.is_finite() { return None; }
    Some(cos.clamp(-1.0, 1.0).acos().to_degrees())
}

/// The named unmixing solver on one pixel against the endmember matrix `g` (band-major rows, one column
/// per endmember; `names` in column order; `piv` the independent columns of `g`). Returns the
/// abundances, the statement of what was applied, and the rank note when the endmember matrix is rank
/// deficient (every method states it); the Err string is the reason nothing was computed.
#[allow(clippy::type_complexity)]
fn unmix_pixel_by_method(
    g: &[Vec<f64>], s: &[f64], e: usize, names: &[&str], piv: &[usize], method: &UnmixingMethod,
) -> Result<(Vec<f64>, String, Option<String>), String> {
    let full_rank = piv.len() == e;
    let dropped_names: Vec<&str> = (0..e).filter(|j| !piv.contains(j)).map(|j| names[j]).collect();
    let rank_deficient = |how: &str| Some(format!("RANK DEFICIENT: the endmember matrix has {} of {e} endmembers independent (dependent: {}); {how}", piv.len(), dropped_names.join(", ")));
    let solver_failed = |what: &str| format!("{what}: the linear solver failed (numerically singular or non-convergent) — no abundance was computed");
    match method {
        UnmixingMethod::UCLS => match ucls_abundances(g, s, e, full_rank) {
            Some((a, minnorm)) => Ok((a, "UCLS (unconstrained least squares through the normal equations (GᵀG)a = Gᵀs, solved by Gauss–Jordan with a relative pivot check)".to_string(), minnorm.then(|| rank_deficient("the reported abundances are the MINIMUM-NORM least-squares solution a = G⁺s, computed via the full-rank factorization G = C·R")).flatten())),
            None => Err(solver_failed("UCLS")),
        },
        UnmixingMethod::NCLS => {
            let (a, note) = if full_rank {
                (nnls(g, s), None)
            } else {
                let gr = restrict_columns(g, piv);
                (nnls(&gr, s).map(|v| { let mut a = vec![0.0f64; e]; for (k, &j) in piv.iter().enumerate() { a[j] = v[k]; } a }),
                 rank_deficient("NNLS solved on the retained endmembers; the dependent ones hold abundance 0 (their least-squares solution is not unique)"))
            };
            match a {
                Some(a) => Ok((a, "NCLS (non-negative least squares by the Lawson–Hanson active set)".to_string(), note)),
                None => Err(solver_failed("NCLS")),
            }
        }
        UnmixingMethod::FCLS => {
            // the weight is relative to the data: with a fixed 1e4, derivative spectra (values ~1e-5) were swamped and the solver stopped early
            let peak = g.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
            let delta = if peak > 0.0 && peak.is_finite() { FCLS_DELTA * peak } else { FCLS_DELTA };
            let (ga, sa) = fcls_augmented(g, s, delta);
            let piv_a = independent_columns(&ga, e);
            let full_a = piv_a.len() == e;
            let (a, note) = if full_a {
                (nnls(&ga, &sa), None)
            } else {
                let gr = restrict_columns(&ga, &piv_a);
                (nnls(&gr, &sa).map(|v| { let mut a = vec![0.0f64; e]; for (k, &j) in piv_a.iter().enumerate() { a[j] = v[k]; } a }),
                 Some(format!("RANK DEFICIENT even with the sum-to-one row ({} of {e} endmembers independent; dependent: {}): FCLS solved on the retained endmembers; the dependent ones hold abundance 0", piv_a.len(), dropped_names.join(", "))))
            };
            match a {
                Some(a) => Ok((a, format!("FCLS (fully constrained, Heinz & Chang 2001: the sum-to-one equation appended as the row δ·1ᵀ / value δ with this implementation's stated weighting, δ = 1e4 × the largest endmember value; δ = {FCLS_DELTA:.0e}, then the Lawson–Hanson active set enforces non-negativity)"), note)),
                None => Err(solver_failed("FCLS")),
            }
        }
        UnmixingMethod::NMF => Ok((nmf_abundances(g, s, e, NMF_ITERATIONS),
            format!("NMF (Lee–Seung multiplicative updates a ← a ⊙ (Gᵀs) ⊘ (GᵀG a)) with the endmembers held fixed, started from the uniform vector, {NMF_ITERATIONS} iterations (stated); a denominator ≤ 0 for a component leaves that component unchanged; no sum-to-one constraint is applied"),
            rank_deficient("the least-squares solution is not unique — the multiplicative updates converge to one exact fit, chosen by their uniform start"))),
        UnmixingMethod::SparseBayesian => match sparse_bayesian_abundances(g, s, e, SBL_MAX_ITERATIONS) {
            Ok(a) => Ok((a, format!("SparseBayesian (evidence-maximising ARD loop, Tipping 2001: Σ = (β GᵀG + diag α)⁻¹, μ = β Σ Gᵀs, αᵢ ← γᵢ/μᵢ² with μ² ≤ 1e-300 mapped to the α cap 1e12 (stated numerical guard), β ← (B − Σγ)/‖s − Gμ‖², β updated only while the numerator is positive; {SBL_MAX_ITERATIONS} iterations max (stated)). μ is the posterior mean and is NOT constrained non-negative"),
                rank_deficient("the least-squares solution is not unique — the ARD prior (diag α) selects the posterior mean among the exact fits"))),
            Err(why) => Err(solver_failed(&format!("SparseBayesian ({why})"))),
        },
        UnmixingMethod::VCA | UnmixingMethod::NFINDR => Err(format!("{method:?} is an endmember-extraction algorithm: its endmembers come from scene_cube, handled before any solver is reached — no abundance was computed")),
        UnmixingMethod::Custom(name) => Err(format!("Custom unmixing method '{name}' is not implemented in this pipeline — no abundance was computed")),
    }
}

/// KEPT, CALLED BY NO ARM (2026-12-12): what UnmixPixel ran until 2026-12-11 — per endmember the
/// similarity 1 − angle/π (the spectral angle between the pixel and the endmember), normalised to sum
/// to 1. A similarity proxy, not any published unmixing rule (it was returned under the name FCLS);
/// the named solvers are `unmix_pixel_by_method`. Kept as the superseded algorithm, not deleted.
#[allow(dead_code)]
fn spectral_angle_similarity_fractions(pixel_spectrum: &[f32], endmember_library: &[Endmember]) -> Vec<f32> {
    let n_bands = pixel_spectrum.len();
    let mut fractions: Vec<f32> = endmember_library.iter().map(|em| {
        if em.reflectance.len() < n_bands { return 0.0; }
        let dot: f32 = pixel_spectrum.iter().zip(em.reflectance.iter()).map(|(a, b)| a * b).sum();
        let mag_a: f32 = pixel_spectrum.iter().map(|v| v * v).sum::<f32>().sqrt();
        let mag_b: f32 = em.reflectance.iter().take(n_bands).map(|v| v * v).sum::<f32>().sqrt();
        if mag_a < 1e-8 || mag_b < 1e-8 { 0.0 }
        else {
            let cos_angle = (dot / (mag_a * mag_b)).clamp(-1.0, 1.0);
            let angle = cos_angle.acos();
            1.0 - (angle / std::f32::consts::PI) // similarity → fraction proxy
        }
    }).collect();
    // Normalize to sum to 1 (simplex constraint)
    let total: f32 = fractions.iter().sum();
    if total > 1e-6 { fractions.iter_mut().for_each(|f| *f /= total); }
    fractions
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

    /// A JSON integer of a result, read as i64 (panics with the value shown when it is not one).
    fn num(v: &serde_json::Value) -> i64 { v.as_i64().unwrap_or_else(|| panic!("not an integer: {v}")) }

    // 2026-12-11: unit tests for the real computations behind the DetectAnomalies /
    // AtmosphericCorrection / UnmixPixel arms. 2026-12-12: extended for the rebuilt methods (CBAD as
    // Carlotto's detector, the centred kernel RX, VCA, N-FINDR, QUAC's published gain rule) and for
    // the scale-free tolerances. Every expected number is derived by hand in its comment, and each
    // was checked against a separately written Python float64 replica of the same formulas before it
    // was written here (kept as `docs/evidence/full-review/scripts/hyperspectral_replica/`). That is a
    // second arithmetic, not an independent reference implementation: none of these tests had been
    // compiled or run when it was written.

    #[test]
    fn inverts_a_2x2_matrix_and_refuses_a_singular_one() {
        // [[2,1],[1,3]]: det = 5, inverse = (1/5)·[[3, −1], [−1, 2]] = [[0.6, −0.2], [−0.2, 0.4]].
        let inv = gauss_jordan_inverse(&[vec![2.0, 1.0], vec![1.0, 3.0]]).expect("invertible");
        assert!((inv[0][0] - 0.6).abs() < 1e-12 && (inv[0][1] + 0.2).abs() < 1e-12);
        assert!((inv[1][0] + 0.2).abs() < 1e-12 && (inv[1][1] - 0.4).abs() < 1e-12);
        // [[1,2],[2,4]]: det = 0 → refused.
        assert!(gauss_jordan_inverse(&[vec![1.0, 2.0], vec![2.0, 4.0]]).is_none());
        // the pivot test is RELATIVE: the same two matrices scaled by 1e-20 and by 1e20 keep their
        // verdicts (an absolute 1e-12 refused the invertible one at 1e-20 and accepted anything at 1e20)
        for f in [1e-20, 1e20] {
            let tiny = gauss_jordan_inverse(&[vec![2.0 * f, 1.0 * f], vec![1.0 * f, 3.0 * f]]).expect("invertible at any scale");
            // (f·A)⁻¹ = A⁻¹/f, so the inverse times f is A⁻¹ and the tolerance is dimensionless (2026-12-12: this was `1e-12 * f`, a test error — 1e-32 at f = 1e-20)
            assert!((tiny[0][0] * f - 0.6).abs() < 1e-12 && (tiny[0][1] * f + 0.2).abs() < 1e-12);
            assert!(gauss_jordan_inverse(&[vec![1.0 * f, 2.0 * f], vec![2.0 * f, 4.0 * f]]).is_none());
        }
        // a matrix holding a non-finite entry has no inverse here
        assert!(gauss_jordan_inverse(&[vec![1.0, f64::NAN], vec![0.0, 1.0]]).is_none());
        assert!(determinant(&[vec![f64::INFINITY, 0.0], vec![0.0, 1.0]]).is_none());
    }

    #[test]
    fn determinant_of_known_matrices() {
        // [[1,2],[3,4]]: 1·4 − 2·3 = −2. [[1,0,2],[1,1,0],[1,3,1]] along the first row:
        // 1·(1·1 − 0·3) − 0·(…) + 2·(1·3 − 1·1) = 1 + 4 = 5. A singular one gives 0; a non-square one None.
        assert!((determinant(&[vec![1.0, 2.0], vec![3.0, 4.0]]).unwrap() + 2.0).abs() < 1e-12);
        assert!((determinant(&[vec![1.0, 0.0, 2.0], vec![1.0, 1.0, 0.0], vec![1.0, 3.0, 1.0]]).unwrap() - 5.0).abs() < 1e-12);
        assert_eq!(determinant(&[vec![1.0, 2.0], vec![2.0, 4.0]]), Some(0.0));
        assert!(determinant(&[vec![1.0, 2.0]]).is_none());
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
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::RXDetector, 0.5, None, None, None, None, 1).expect("computed");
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
    fn rx_scores_do_not_depend_on_the_scale_of_the_cube() {
        // The same cube in units 1e-18 times smaller: the Mahalanobis distance is scale-invariant, so
        // the scores are the same four (25/11, 31/11, 1/11, 31/11). 2026-12-12: the constant-band cut
        // was an absolute variance ≤ 1e-30, which made every band of this cube "constant".
        let cube = vec![
            vec![vec![0.0, 1e-18], vec![1e-18, 3e-18]],
            vec![vec![1e-18, 0.0], vec![1e-18, 2e-18]],
        ];
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::RXDetector, 0.5, None, None, None, None, 1).expect("computed at any scale");
        let g = &run.anomaly_map.score_grid;
        assert!((g[0][0] - 25.0 / 11.0).abs() < 1e-3 && (g[1][0] - 1.0 / 11.0).abs() < 1e-3, "{g:?}");
        assert!(run.detail["constant_bands"].as_array().expect("array").is_empty());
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
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::RXDetector, 1.0, None, None, None, None, 1).expect("computed on the subspace");
        assert_eq!(run.detail["bands_used"], serde_json::json!([0]));
        assert_eq!(run.detail["constant_bands"], serde_json::json!([2]));
        assert_eq!(run.detail["dependent_bands"], serde_json::json!([1]));
        assert!((run.anomaly_map.score_grid[0][0] - 1.8).abs() < 1e-6);
    }

    #[test]
    fn kernel_rx_centres_the_gram_matrix_and_ranks_the_outlier_highest() {
        // 1 band, pixels [0], [1], [2], [50], γ = 1. The kernel depends on |xᵢ − xⱼ| only, and the
        // outlier is an infinite distance from the rest (exp(−48²) underflows to exactly 0), so the
        // configuration is symmetric about the middle pixel: scores[0] = scores[2]; the outlier has
        // the largest score and the middle pixel — the one nearest to the others in kernel space —
        // the smallest. (Replica values: 0.65116, 0.47638, 0.65116, 0.84426.)
        let scene: Vec<Vec<f64>> = [0.0, 1.0, 2.0, 50.0].iter().map(|v| vec![*v]).collect();
        let s = kernel_rx_scores(&scene, 1, 1.0).expect("computed");
        assert!(s.iter().all(|v| v.is_finite()), "{s:?}");
        assert!((s[0] - s[2]).abs() < 1e-9, "{s:?}");
        assert!(s[3] > s[0] && s[0] > s[1], "{s:?}");
        assert!((s[3] - 0.844258565).abs() < 1e-6 && (s[1] - 0.476379124).abs() < 1e-6, "{s:?}");
        // three equally spaced pixels: the outer two are symmetric, the middle one is the least anomalous
        let line: Vec<Vec<f64>> = [0.0, 1.0, 2.0].iter().map(|v| vec![*v]).collect();
        let s = kernel_rx_scores(&line, 1, 1.0).expect("computed");
        assert!((s[0] - s[2]).abs() < 1e-9 && s[0] > s[1], "{s:?}");
    }

    #[test]
    fn kernel_rx_refuses_a_non_positive_gamma_and_an_oversized_scene() {
        let scene: Vec<Vec<f64>> = [0.0, 1.0].iter().map(|v| vec![*v]).collect();
        assert!(kernel_rx_scores(&scene, 1, 0.0).unwrap_err().contains("positive γ"));
        assert!(kernel_rx_scores(&scene, 1, f64::NAN).unwrap_err().contains("positive γ"));
        // 2001 pixels is one over the stated bound: refused with the count, before anything is allocated
        let big: Vec<Vec<f64>> = (0..2001).map(|_| vec![0.0]).collect();
        let why = kernel_rx_scores(&big, 1, 1.0).unwrap_err();
        assert!(why.contains("computability bound (2000 pixels") && why.contains("2001×2001"), "{why}");
        assert!(kernel_rx_scores(&[vec![0.0]], 1, 1.0).unwrap_err().contains("at least 2 pixels"));
    }

    #[test]
    fn cbad_tests_each_pixel_against_its_own_cluster() {
        // 2 bands × 3 lines × 3 samples. Four pixels sit on the unit square at the origin, four on the
        // unit square about (10.5, 10.5), and (line 1, sample 1) is the outlier (5, 5).
        // k-means (k = 2): the first centre is the pixel farthest from the scene mean — (11,11) — and
        // the second the pixel farthest from it — (0,0). Every pixel then joins its nearer centre and
        // the outlier joins the origin square (50 < 72), so the next assignment changes nothing:
        // converged in 2 iterations, clusters of 4 and 5 pixels.
        // The 4-pixel cluster has mean (10.5, 10.5) and Σ = 0.25·I, so each of its pixels scores
        // 4·(0.25 + 0.25) = 2. The 5-pixel cluster has x-values 0, 1, 0, 5, 1 and y-values 0, 0, 1, 5, 1:
        // mean (1.4, 1.4), var = 17.2/5 = 3.44, cov = 16.2/5 = 3.24, det = 3.44² − 3.24² = 1.336, and
        // Σ⁻¹ = [[3.44, −3.24], [−3.24, 3.44]]/1.336. Scores zᵀΣ⁻¹z: (5,5) → 3.6²·0.4/1.336 = 5.184/1.336;
        // (0,0) → 1.4²·0.4/1.336 = 0.784/1.336; (1,0) and (0,1) → 3.664/1.336; (1,1) → 0.064/1.336.
        // The nine scores sum to (5.184 + 0.784 + 2·3.664 + 0.064)/1.336 + 8 = 13.36/1.336 + 8 = 18,
        // so their mean is exactly 2 and at 1σ only the outlier is flagged.
        let cube = vec![
            vec![vec![0.0, 1.0, 10.0], vec![0.0, 5.0, 10.0], vec![1.0, 11.0, 11.0]], // band 0, [line][sample]
            vec![vec![0.0, 0.0, 10.0], vec![1.0, 5.0, 11.0], vec![1.0, 10.0, 11.0]], // band 1
        ];
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::CBAD, 1.0, None, None, None, Some(2), 1).expect("computed");
        let g = &run.anomaly_map.score_grid;
        assert!((g[1][1] - 5.184 / 1.336).abs() < 1e-6, "{}", g[1][1]);
        assert!((g[0][0] - 0.784 / 1.336).abs() < 1e-6, "{}", g[0][0]);
        assert!((g[0][1] - 3.664 / 1.336).abs() < 1e-6 && (g[1][0] - 3.664 / 1.336).abs() < 1e-6, "{g:?}");
        assert!((g[2][0] - 0.064 / 1.336).abs() < 1e-6, "{}", g[2][0]);
        for (l, s) in [(0, 2), (1, 2), (2, 1), (2, 2)] { assert!((g[l][s] - 2.0).abs() < 1e-9, "{}", g[l][s]); }
        let clustering = &run.detail["clustering"];
        assert_eq!(clustering["converged"], true);
        assert_eq!(num(&clustering["iterations"]), 2);
        assert_eq!(num(&clustering["clusters_formed"]), 2);
        assert_eq!(num(&clustering["per_cluster"][0]["pixel_count"]), 4);
        assert_eq!(num(&clustering["per_cluster"][1]["pixel_count"]), 5);
        assert!((run.detail["score_mean"].as_f64().unwrap() - 2.0).abs() < 1e-9);
        assert_eq!(run.anomaly_map.anomaly_count, 1);
        assert_eq!(num(&run.detail["anomalies"][0]["line"]), 1);
        assert_eq!(num(&run.detail["anomalies"][0]["sample"]), 1);
        assert!(run.detail["unscored_pixels"].as_array().unwrap().is_empty());
    }

    #[test]
    fn cbad_needs_a_stated_cluster_count() {
        let cube = vec![vec![vec![0.0, 1.0], vec![2.0, 3.0]], vec![vec![0.0, 1.0], vec![2.0, 3.5]]];
        let why = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::CBAD, 1.0, None, None, None, None, 1).unwrap_err();
        assert!(why.contains("cluster_count"), "{why}");
        // more clusters than pixels cannot be formed
        let why = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::CBAD, 1.0, None, None, None, Some(5), 1).unwrap_err();
        assert!(why.contains("as many pixels as clusters"), "{why}");
    }

    #[test]
    fn local_rx_leaves_an_unscorable_pixel_null_not_zero() {
        // 1 band × 1 line × 5 samples, [5, 1, 1, 1, 1], outer half-width 2 (the default): a pixel's
        // window is the box of samples within 2 of it, itself excluded.
        // Pixels 0, 3 and 4 see neighbours that are all 1 — a constant band, no covariance — so they
        // are unscored: their grid cells are null (a NaN), never a 0.0 that would read as a low score
        // (2026-12-12: the 2026-12-11 grid wrote 0.0 there).
        // Pixel 1 sees {5, 1, 1}: mean 7/3, variance (64/9 + 16/9 + 16/9)/3 = 32/9, and its score is
        // (1 − 7/3)²/(32/9) = 1/2. Pixel 2 sees {5, 1, 1, 1}: mean 2, variance 3, score (1 − 2)²/3 = 1/3.
        let cube = vec![vec![vec![5.0, 1.0, 1.0, 1.0, 1.0]]];
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::LocalRX, 1.0, None, None, None, None, 1).expect("computed");
        let row = &run.anomaly_map.score_grid[0];
        for i in [0, 3, 4] { assert!(row[i].is_nan(), "{row:?}"); }
        assert!((row[1] - 0.5).abs() < 1e-9 && (row[2] - 1.0 / 3.0).abs() < 1e-9, "{row:?}");
        assert_eq!(num(&run.detail["scored_pixel_count"]), 2);
        let unscored = run.detail["unscored_pixels"].as_array().unwrap().clone();
        assert_eq!(unscored.len(), 3, "{unscored:?}");
        for (l, sm) in [(0, 0), (0, 3), (0, 4)] { assert!(unscored.contains(&serde_json::json!({"line": l, "sample": sm})), "{unscored:?}"); }
        assert_eq!(run.detail["unscored_reasons"].as_array().unwrap().len(), 3);
        assert!(run.detail["unscored_reasons"][0]["reason"].as_str().unwrap().contains("constant"));
        assert_eq!(num(&run.detail["window"]["outer_half"]), 2);
        assert_eq!(run.detail["window"]["outer_half_source"], "default 2 (the input names no size)");
        // the input's window sizes and the defaults are both stated as what they are
        let run = detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::LRX, 1.0, Some(3), None, None, None, 1).expect("computed");
        assert_eq!(num(&run.detail["window"]["outer_half"]), 3);
        assert_eq!(run.detail["window"]["outer_half_source"], "input outer_window_half");
        assert_eq!(run.detail["window"]["guard_half_source"], "default 1 (the input names no size)");
        assert!(detect_anomalies_on_cube(&cube, &AnomalyDetectionMethod::LRX, 1.0, Some(1), Some(1), None, None, 1).unwrap_err().contains("strictly smaller"));
        // the operation bound is stated when it is crossed. The real one (1e11) takes a cube of
        // hundreds of megabytes to cross, so the bound is lowered through the test seam instead:
        // the 2-band × 2 × 2 cube needs 4 pixels·2²·2 + 2³ = 40 operations against a stated limit of 1
        let four = vec![vec![vec![0.0, 1.0], vec![1.0, 3.0]], vec![vec![1.0, 0.0], vec![1.0, 2.0]]];
        let why = detect_anomalies_on_cube_within(&four, &AnomalyDetectionMethod::RXDetector, 1.0, None, None, None, None, 1.0, 1).unwrap_err();
        assert!(why.contains("4.00e1 arithmetic operations") && why.contains("computability bound (1e0)") && why.contains("Tile the scene"), "{why}");
    }

    #[test]
    fn vca_finds_the_pure_pixels_in_both_projection_branches() {
        // 3 bands, 5 pixels: A = [1,0,0], B = [0,1,0] and three mixtures on the segment between them.
        // Every branch must return the two pure pixels: a projection of a segment onto a line is a
        // segment, and its extreme projections are its end points.
        // Projection to the p − 1 subspace (SNR forced to 0 dB < SNR_th = 15 + 10·log10(2) ≈ 18.0):
        // x = the first principal coordinate (mean = [0.5, 0.5, 0]): A → +0.7071, B → −0.7071, the
        // mixtures in between; the first projection extreme is A or B, the one orthogonal to it the
        // other. The estimate U_d·x + mean is the pixel itself here (it lies in the subspace).
        // Projective branch (SNR forced to 60 dB): same two pixels by the same argument.
        let scene: Vec<Vec<f64>> = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![0.5, 0.5, 0.0], vec![0.25, 0.75, 0.0], vec![0.75, 0.25, 0.0]];
        for (snr, needle) in [(Some(0.0), "p − 1 subspace"), (Some(60.0), "projective projection")] {
            let run = vca_extract(&scene, 2, snr, 7).expect("extracted");
            let mut found: Vec<usize> = run.endmembers.iter().map(|e| e.pixel).collect();
            found.sort_unstable();
            assert_eq!(found, vec![0, 1], "snr {snr:?}");
            for e in &run.endmembers {
                for b in 0..3 { assert!((e.spectrum[b] - scene[e.pixel][b]).abs() < 1e-9, "snr {snr:?}: {:?}", e.spectrum); }
            }
            assert!(run.detail["branch"].as_str().unwrap().contains(needle), "{}", run.detail["branch"]);
            assert!(((run.detail["snr_db"].as_f64().unwrap() - snr.unwrap()) as f64).abs() < 1e-12);
            assert!(run.detail["repeated_selections"].as_array().unwrap().is_empty());
        }
        // the scene's own SNR estimate is undefined for an exactly low-rank scene (0/0): the reference
        // code's comparison is then false — its projective branch — and the result says so
        let run = vca_extract(&scene, 2, None, 7).expect("extracted");
        assert!(run.detail["snr_db"].is_null());
        assert!(run.detail["snr_source"].as_str().unwrap().contains("undefined"));
        assert!(run.detail["branch"].as_str().unwrap().contains("projective projection"));
    }

    #[test]
    fn vca_and_nfindr_refuse_a_count_the_scene_cannot_hold() {
        let scene: Vec<Vec<f64>> = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![0.5, 0.5, 0.0]];
        // p above the band count
        assert!(vca_extract(&scene, 4, Some(0.0), 1).unwrap_err().contains("no larger than the number of bands"));
        // the two-material scene has ONE informative direction; the p − 1 = 2 subspace needs two
        assert!(vca_extract(&scene, 3, Some(0.0), 1).unwrap_err().contains("informative principal direction"));
        assert!(nfindr_extract(&scene, 3).unwrap_err().contains("informative principal direction"));
        // fewer endmembers than a simplex has vertices
        assert!(vca_extract(&scene, 1, None, 1).unwrap_err().contains("at least 2"));
        assert!(nfindr_extract(&scene, 1).unwrap_err().contains("at least 2"));
        // more endmembers than pixels (3 bands, so the band count is not what refuses it)
        let one: Vec<Vec<f64>> = vec![vec![1.0, 0.0, 0.0]];
        assert!(nfindr_extract(&one, 2).unwrap_err().contains("distinct endmembers"));
        assert!(vca_extract(&one, 2, Some(0.0), 1).unwrap_err().contains("distinct endmembers"));
    }

    #[test]
    fn nfindr_finds_the_largest_simplex() {
        // 3 bands, 7 pixels: A = [1,0,0], B = [0,1,0], C = [0,0,1] and four convex combinations of
        // them. The largest triangle is the one through the three pure pixels: its sides are √2 in
        // the plane x + y + z = 1, so its area is (√3/4)·2 = √3/2 ≈ 0.8660 in the two principal
        // coordinates (an orthonormal projection of the plane keeps areas). The deterministic start
        // already holds the three (the pixel farthest from the mean is B, and the two that most
        // enlarge the simplex after it are A and C), so the first sweep replaces nothing.
        let scene: Vec<Vec<f64>> = vec![
            vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![0.0, 0.0, 1.0],
            vec![1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], vec![0.5, 0.25, 0.25], vec![0.2, 0.2, 0.6], vec![0.6, 0.2, 0.2],
        ];
        let run = nfindr_extract(&scene, 3).expect("extracted");
        let mut found: Vec<usize> = run.endmembers.iter().map(|e| e.pixel).collect();
        found.sort_unstable();
        assert_eq!(found, vec![0, 1, 2]);
        assert_eq!(run.endmembers.len(), 3);
        for e in &run.endmembers { assert_eq!(e.spectrum, scene[e.pixel]); }
        assert_eq!(run.detail["converged"], true);
        assert_eq!(num(&run.detail["sweeps"]), 1);
        assert!((run.detail["final_volume"].as_f64().unwrap() - 3.0f64.sqrt() / 2.0).abs() < 1e-9, "{}", run.detail["final_volume"]);
        // a mixture put forward for a pure pixel always shrinks the triangle: the sweep keeps the set
        assert_eq!(run.detail["pixels_selected"], serde_json::json!(run.endmembers.iter().map(|e| e.pixel).collect::<Vec<usize>>()));
    }

    #[test]
    fn quac_gain_is_the_library_average_over_the_scene_endmembers_above_the_offset() {
        // Scene (2 bands, 2 pixels): A = [10, 20], B = [20, 10]; library: ρ_A = [0.25, 0.5],
        // ρ_B = [0.5, 0.25] (both exact in f32), so ⟨ρ_end⟩_lib = [0.375, 0.375] (fewer spectra than
        // E = 2 → averaged whole). Eq. (3): Offset = the band's lowest scene value = 10 in both bands;
        // ⟨L_end − Offset⟩_end = ((10 − 10) + (20 − 10))/2 = 5 in both bands;
        // Gain = 0.375/5 = 0.075 in both bands, stored as (gain, −gain·Offset) = (0.075, −0.75).
        // ρ = Gain·(L − Offset) sends A to [0, 0.75] and B to [0.75, 0].
        let scene: Vec<Vec<f64>> = vec![vec![10.0, 20.0], vec![20.0, 10.0]];
        let lib = vec![
            Endmember { endmember_id: 1, name: "A".into(), reflectance: vec![0.25, 0.5], ..Default::default() },
            Endmember { endmember_id: 2, name: "B".into(), reflectance: vec![0.5, 0.25], ..Default::default() },
        ];
        let run = quac_fits(&scene, None, 4500.0, &lib, Some(2), 5).expect("QUAC computed");
        assert_eq!(run.fits.len(), 2);
        for f in &run.fits {
            let (g, o) = f.expect("fitted");
            assert!((g - 0.075).abs() < 1e-12 && (o + 0.75).abs() < 1e-12, "({g}, {o})");
        }
        assert!(run.notes.is_empty(), "{:?}", run.notes);
        assert_eq!(num(&run.detail["endmembers_selected"]), 2);
        assert_eq!(run.detail["endmember_count_source"], "the input quac_endmember_count");
        assert_eq!(run.detail["solar_normalisation"]["applied"], false);
        assert_eq!(run.detail["library_selection"]["method"], "the whole library averaged (fewer spectra than E)");
        let avg = run.detail["library_average_endmember_reflectance"].as_array().unwrap();
        assert!((avg[0].as_f64().unwrap() - 0.375).abs() < 1e-12 && (avg[1].as_f64().unwrap() - 0.375).abs() < 1e-12);
        assert_eq!(run.detail["not_applied"].as_array().unwrap().len(), 6);
        let cube = vec![vec![vec![10.0f32, 20.0f32]], vec![vec![20.0f32, 10.0f32]]];
        let (corrected, flags) = apply_gains_offsets(&cube, &run.fits);
        assert!(flags.iter().all(|f| *f));
        assert!(corrected[0][0][0].abs() < 1e-9 && (corrected[0][0][1] - 0.75).abs() < 1e-9);
        assert!((corrected[1][0][0] - 0.75).abs() < 1e-9 && corrected[1][0][1].abs() < 1e-9);
        // no library → refused by name (the crate ships none); a stated count the bands cannot hold likewise
        assert!(quac_fits(&scene, None, 4500.0, &[], Some(2), 5).unwrap_err().contains("reference LIBRARY"));
        assert!(quac_fits(&scene, None, 4500.0, &lib, Some(3), 5).unwrap_err().contains("the stated 3 endmembers"));
        // a library spectrum that does not match the bands is named, not dropped
        let short = vec![Endmember { endmember_id: 3, name: "short".into(), reflectance: vec![0.5], ..Default::default() }];
        let why = quac_fits(&scene, None, 4500.0, &short, Some(2), 5).unwrap_err();
        assert!(why.contains("short: its spectrum carries 1 values"), "{why}");
    }

    #[test]
    fn solar_black_body_peaks_at_wiens_wavelength() {
        // Wien: λ_max = 2.8978e-3 m·K / 4500 K = 644 nm, so on [500, 600, 650, 700, 1000] nm the
        // normalised curve is 1 at 650 nm and falls away on both sides.
        // (Replica values: 0.844079, 0.987907, 1, 0.984042, 0.671727.)
        let curve = solar_black_body(&[500.0, 600.0, 650.0, 700.0, 1000.0], 4500.0).expect("computed");
        assert_eq!(curve.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap().0, 2);
        assert!((curve[2] - 1.0).abs() < 1e-12);
        assert!(curve[1] > curve[0] && curve[3] > curve[4] && curve[1] < 1.0 && curve[3] < 1.0);
        assert!((curve[4] - 0.671727).abs() < 1e-6, "{curve:?}");
        assert!(solar_black_body(&[500.0, 0.0], 4500.0).unwrap_err().contains("band indices [1]"));
        assert!(solar_black_body(&[500.0], 0.0).unwrap_err().contains("temperature"));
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
    fn second_derivative_of_a_parabola_is_constant() {
        let v: Vec<f32> = (0..40).map(|i| 3.0 * (i as f32) * (i as f32) + i as f32).collect();
        let d = preprocess(&v, "second_derivative").unwrap();
        assert_eq!(d.len(), 26);
        assert!(d.iter().all(|x| (x - 6.0).abs() < 1e-3), "{d:?}");
    }

    #[test]
    fn a_trace_abundance_below_the_gradient_tolerance_still_solves() {
        // two materials, one present at 5e-5, under the FCLS weighting
        let g: Vec<Vec<f64>> = (0..200).map(|i| { let t = i as f64 / 200.0; vec![0.2 + 0.6 * t, 0.9 - 0.5 * t * t] }).collect();
        let s: Vec<f64> = g.iter().map(|r| (1.0 - 5e-5) * r[0] + 5e-5 * r[1]).collect();
        let (ga, sa) = fcls_augmented(&g, &s, FCLS_DELTA);
        let x = nnls(&ga, &sa).expect("solves");
        assert!((x[1] - 5e-5).abs() < 1e-6, "{x:?}");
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
    fn every_solver_states_a_rank_deficient_endmember_matrix() {
        // G = [[1, 1]] with two identical columns: 1 of 2 endmembers independent, s = 2.
        // UCLS returns the minimum-norm [1, 1]. NCLS keeps the first column: [2, 0]. FCLS's augmented
        // system keeps it too: (2 + δ²)/(1 + δ²) = 1 + 1/(1 + δ²) ≈ 1.00000001 at [·, 0].
        // NMF starts uniform [0.5, 0.5]; its first update gives a·Gᵀs/(GᵀG a) = 0.5·2/1 = 1, and
        // [1, 1] is a fixed point. The ARD loop has its fixed point at α = 0.75, β = 0.75 with the
        // posterior mean μ = βΣGᵀs = 2/3 in each column (the prior shrinks it): [2/3, 2/3].
        // All five carry the rank note naming the dependent endmember.
        let g = vec![vec![1.0, 1.0]];
        let s = vec![2.0];
        let names = ["same a", "same b"];
        let piv = independent_columns(&g, 2);
        assert_eq!(piv, vec![0]);
        for (method, want) in [
            (UnmixingMethod::UCLS, vec![1.0, 1.0]),
            (UnmixingMethod::NCLS, vec![2.0, 0.0]),
            (UnmixingMethod::FCLS, vec![1.0, 0.0]), // 1.00000001, within the tolerance
            (UnmixingMethod::NMF, vec![1.0, 1.0]),
            (UnmixingMethod::SparseBayesian, vec![2.0 / 3.0, 2.0 / 3.0]),
        ] {
            let (a, applied, note) = unmix_pixel_by_method(&g, &s, 2, &names, &piv, &method).expect("solved");
            for i in 0..2 { assert!((a[i] - want[i]).abs() < 1e-6, "{method:?}: {a:?} vs {want:?}"); }
            let note = note.unwrap_or_else(|| panic!("{method:?} carries no rank note"));
            assert!(note.contains("RANK DEFICIENT") && note.contains("same b"), "{method:?}: {note}");
            assert!(!applied.is_empty());
        }
        // a full-rank matrix carries no rank note
        let (a, _, note) = unmix_pixel_by_method(&g, &s, 1, &names[..1], &[0], &UnmixingMethod::UCLS).expect("solved");
        assert!((a[0] - 2.0).abs() < 1e-12 && note.is_none());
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
        // with a stated constant c the band is scaled by it: (L − L_dark)·0.5 → [0, 2]
        let fits = dos_fits(&darks, Some(0.5));
        let (gain, offset) = fits[0].expect("fitted");
        assert!((gain - 0.5).abs() < 1e-12 && (offset + 1.5).abs() < 1e-12);
        let (corrected, flags) = apply_gains_offsets(&cube, &fits);
        assert!(flags[0] && (corrected[0][0][1] - 2.0).abs() < 1e-6);
        // a non-finite stated constant leaves the band unfitted (the 2026-12-11 line did not compile here)
        assert!(dos_fits(&darks, Some(f32::NAN))[0].is_none());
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
    fn empirical_line_is_scale_free_and_names_a_band_without_spread() {
        // Large radiance, f32-exact: 1e8 and 1e8 + 64 (the f32 step there is 8), reflectance 0.25 and
        // 0.5: gain = 0.25/64 = 1/256 = 0.00390625, offset = 0.375 − (1/256)·(1e8 + 32) = −390624.75.
        let targets = [
            EmpiricalLineTarget { name: "dark".into(), radiance: vec![1e8, 1e8, 1e-9], reflectance: vec![0.25, 0.25, 0.2] },
            EmpiricalLineTarget { name: "bright".into(), radiance: vec![1e8 + 64.0, 1e8, 2e-9], reflectance: vec![0.5, 0.5, 0.4] },
        ];
        let refs: Vec<&EmpiricalLineTarget> = targets.iter().collect();
        let (fits, failures) = empirical_line_fits(&refs, 3);
        let (gain, offset) = fits[0].expect("band 0 fitted");
        assert!((gain - 1.0 / 256.0).abs() < 1e-15 && (offset + 390624.75).abs() < 1e-6, "({gain}, {offset})");
        // band 1: both targets carry the same radiance — no spread, no line, and the reason says so
        assert!(fits[1].is_none());
        assert!(num(&failures[0]["band"]) == 1 && failures[0]["reason"].as_str().unwrap().contains("no radiance spread"), "{failures:?}");
        // band 2: radiance 1e-9 and 2e-9 — the 2026-12-11 absolute cut |n·Σxx − (Σx)²| > 1e-12 refused
        // this band (its determinant is ≈ 1e-18); the scale-free fit returns the true gain 2e8
        let (gain, offset) = fits[2].expect("band 2 fitted on tiny radiance");
        assert!((gain / 2e8 - 1.0).abs() < 1e-3 && offset.abs() < 1e-3, "({gain}, {offset})");
        // a real spread of ONE f32 step at 1e8 is a spread (three targets: 1e8, 1e8 + 8, 1e8 + 16;
        // reflectance 0.25, 0.33, 0.41 → gain = 0.08/8 = 0.01, to the f32 rounding of 0.33 and 0.41)
        let targets = [
            EmpiricalLineTarget { name: "a".into(), radiance: vec![1e8], reflectance: vec![0.25] },
            EmpiricalLineTarget { name: "b".into(), radiance: vec![1e8 + 8.0], reflectance: vec![0.33] },
            EmpiricalLineTarget { name: "c".into(), radiance: vec![1e8 + 16.0], reflectance: vec![0.41] },
        ];
        let refs: Vec<&EmpiricalLineTarget> = targets.iter().collect();
        let (fits, failures) = empirical_line_fits(&refs, 1);
        assert!(failures.is_empty() && (fits[0].unwrap().0 - 0.01).abs() < 1e-8, "{fits:?} {failures:?}");
    }

    #[test]
    fn spectral_angle_is_not_lost_on_tiny_spectra() {
        // [1e-20, 0] against [0, 1e-20]: 90°. 2026-12-12: the test was norm ≤ 1e-12 → "no angle".
        assert!((spectral_angle_degrees(&[1e-20, 0.0], &[0.0, 1e-20]).unwrap() - 90.0).abs() < 1e-9);
        assert!((spectral_angle_degrees(&[3.0, 0.0], &[3.0, 0.0]).unwrap()).abs() < 1e-12);
        assert!(spectral_angle_degrees(&[0.0, 0.0], &[1.0, 0.0]).is_none());
        assert!(spectral_angle_degrees(&[1.0], &[1.0, 2.0]).is_none());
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
        assert!(robust_modified_z(&[2.0, 2.0, 2.0]).is_none()); // MAD 0: no outlier can be named
    }

    #[test]
    fn independent_columns_finds_the_dependent_column() {
        // Columns [1,0,1], [0,1,1], [1,1,2]: the third is the sum of the first two.
        let m = vec![vec![1.0, 0.0, 1.0], vec![0.0, 1.0, 1.0], vec![1.0, 1.0, 2.0]];
        assert_eq!(independent_columns(&m, 3), vec![0, 1]);
        // and the test is relative: the same matrix in units 1e-18 gives the same answer
        let tiny: Vec<Vec<f64>> = m.iter().map(|r| r.iter().map(|v| v * 1e-18).collect()).collect();
        assert_eq!(independent_columns(&tiny, 3), vec![0, 1]);
    }
}

#[cfg(test)]
mod angle_map_tests {
    #[test]
    fn a_scaled_spectrum_is_at_zero_degrees_and_an_orthogonal_one_at_ninety() {
        // two bands, one line, two samples: pixel 0 = (2, 0), pixel 1 = (0, 3); reference (1, 0)
        let cube = vec![vec![vec![2.0, 0.0]], vec![vec![0.0, 3.0]]];
        let (name, g) = super::angle_map(&cube, &["x".into()], &[vec![1.0, 0.0]]).unwrap();
        assert_eq!(name, "x");
        assert!(g[0][0].abs() < 1e-4 && (g[0][1] - 90.0).abs() < 1e-4, "{g:?}");
        assert!(super::angle_map(&cube, &["x".into()], &[]).is_err());
        assert!(super::angle_map(&cube, &["x".into()], &[vec![1.0]]).is_err());
    }
}
