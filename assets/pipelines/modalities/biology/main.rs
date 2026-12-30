//! MultiScaleBiology — Pipeline #111
//!
//! Multi-scale biological systems analysis: molecular pathways, cellular
//! processes, tissue architecture, organ function, organism physiology,
//! and population/ecological dynamics.
//!
//! COVERAGE HIERARCHY:
//!   Molecule → Pathway → Cellular Process → Cell Type → Tissue → Organ →
//!   Organ System → Organism → Population → Ecosystem
//!
//! DISTINCT FROM:
//!   - DNA (107): sequence-level; Biology is functional/systems-level.
//!     DNA tells you WHAT; Biology tells you WHAT IT DOES and HOW.
//!   - Proteomics (112): protein structure/interaction; Biology integrates
//!     across all biological scales.
//!
//! CROSS-LINKS:
//!   107 (DNA)       → gene → protein → pathway → function
//!   112 (Prot)      → protein function in biological context
//!   106 (Chem)      → metabolic chemistry, drug interactions
//!   114 (Therm)     → metabolic heat, fever, thermogenesis
//!   111↔125 (Sonar) → marine biology, species vocalizations
//!   117 (Geo)       → spatial ecology, habitat mapping
//!   113 (Haptic)    → tissue mechanics, tactile biology
//!   126 (Hyper)     → plant stress, vegetation health
//!
//! STORAGE: ZSEI containers under /Modalities/Biology/

#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/xml.rs"]
mod xml; // the shared native XML reader (also URDF / GPX / KML)
mod biopax; // 2026-12-02: native BioPAX Level 3 reader
mod gmt; // 2026-12-02: native GMT gene-set reader
mod peaks; // 2026-12-14: native BED / narrowPeak reader
mod pathway_closure; // 2026-12-16: pathway hierarchy (order-independent) and transitive gene membership
mod scrna;   // 2026-12-16: native 10x / MatrixMarket single-cell count matrix reader
mod metabolites; // 2026-12-14: native MetaboLights metabolite table reader
mod sbml; // 2026-12-02: native SBML reader — species / reactions / stated modifier roles
mod export;   // 2026-12-03: GraphML / Cytoscape / TSV views of a stored graph
mod kgml; // 2026-12-02: native KGML (KEGG pathway) reader — gene / compound / reaction rows → typed relationships
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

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
mod grn;   // 2026-11-27: native regulatory-network reader (replaces the craft-mcp grn edge reading for the graph tool)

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
pub enum BiologyModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    Analyze {
        data: BiologyDataSource,
        extract_pathways: bool,
        extract_cell_types: bool,
        extract_tissue: bool,
        extract_organism: bool,
        extract_ecology: bool,
    },
    CreateGraph {
        analysis: BiologyAnalysisResult,
        project_id: u64,
        /// 2026-12-16: ask the model for pathway-pathway and disease-pathway relations (each voted on); default false: no model call is made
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
        updates: Vec<BiologyUpdate>,
        project_id: u64,
    },
    /// Run pathway enrichment analysis
    PathwayEnrichment {
        graph_id: u64,
        gene_list: Vec<String>,
        database: PathwayDatabase,
        significance_threshold: f32,
    },
    /// Map tissue spatial architecture.
    /// 2026-12-11 (register: an echo — "a graph is built from the description; the measurement is not read"): the measurement itself is now an
    /// optional input (`measurement`: spots with coordinates and per-gene counts, the neighbourhood rule, the Gi* gene list, the permutation
    /// request). Optional + `#[serde(default)]` (the file's convention, as `judge` on `ReadRegulatoryNetwork`) so callers that only carry `data`
    /// keep deserializing; without a measurement the action fails naming what it needs instead of reporting an analysis built from words.
    /// 2026-12-25 (master prompt 0.14, W1.3e): `judge` asks each nomination the spatial rules derive (every k-means cluster as one spatial domain at `biology:spatial_domain`;
    /// every marker gene of a domain at `biology:spatial_domain_marker`) and writes the verdict beside it. Default false: the rule's claim, marked not judged.
    AnalyzeSpatialTranscriptomics {
        data: SpatialTranscriptomicsData,
        #[serde(default)]
        measurement: Option<SpatialTxMeasurement>,
        project_id: u64,
        #[serde(default)]
        judge: bool,
    },
    /// Classify cell types from expression profiles
    ClassifyCellTypes {
        expression_profiles: Vec<CellExpressionProfile>,
        reference_atlas: Option<String>,
    },
    /// Extract regulatory network from genomic data
    BuildRegulatoryNetwork {
        graph_id: u64,
        evidence_types: Vec<RegulatoryEvidenceType>,
    },
    /// Ecological community analysis
    AnalyzeCommunity {
        species_data: Vec<SpeciesObservation>,
        diversity_metrics: bool,
        network_analysis: bool,
    },
    QueryGraph { graph_id: u64, query: BiologyGraphQuery },
    /// 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): read a directed regulatory edge list natively (grn.rs: autoregulation kept, sign words /
    /// values kept, unknown signs null, every record kept, feed-forward loops). Read-only: no graph is stored by this action.
    /// E10 §A 53 / 59 (2026-12-01): `judge` runs the GRN JUDGEMENT SITES (free-text sign labels; regulatory hubs). Default false: rule output.
    ReadRegulatoryNetwork { path: String, #[serde(default)] judge: bool },
    /// 2026-12-02: NATIVE KGML read → pathway graph. Only what the file's rows state becomes an edge: `activation` / `expression` → Activates, `inhibition` / `repression` → Inhibits,
    /// `binding/association` → BoundTo, a directed PPrel / GErel regulation → UpstreamOf + DownstreamOf, reaction substrates / products → SubstrateOf / ProductOf, entries naming the
    /// reaction → CatalyzedBy, group components → PartOf. Relation subtypes with no such meaning are LISTED in `query_result.unmapped_relations`, never dropped.
    /// 2026-12-25 (master prompt 0.14, W1.3e): the signal order (UpstreamOf / DownstreamOf) is READ from a directed relation's direction, a nomination. `judge` asks each pair at
    /// `biology:kgml_signal_order` and writes the verdict on both of its edges, which stay whatever the verdict. Default false: the edges say they were not judged.
    ReadKgml { path: String, project_id: u64, #[serde(default)] judge: bool },
    /// 2026-12-02: NATIVE SBML → model graph: species and reaction nodes; reactant —SubstrateOf→ reaction, product —ProductOf→ reaction, reaction —CatalyzedBy→ a modifier whose
    /// sboTerm states a catalyst, an inhibitor-sbo modifier —Inhibits→ the reaction. Other modifiers are listed in `query_result.unmapped_modifiers`.
    ReadSbml { path: String, project_id: u64 },
    /// 2026-12-02: NATIVE GMT gene sets → one PathwayNode per set, one GeneNode per distinct gene, gene —PartOf→ set (the file's membership; unread lines listed).
    ReadGmt { path: String, project_id: u64 },
    /// 2026-12-14: NATIVE peak file (BED / narrowPeak / broadPeak, plain or gzip) → one RegulatoryElementNode per peak (coordinates, score, signal, p / q value, summit as the
    /// file states them); two peaks on one chromosome whose intervals overlap are joined by an `AssociatedWith` edge (basis: coordinates overlap). Unread lines are listed.
    ReadPeaks { path: String, project_id: u64 },
    /// 2026-12-16: NATIVE single-cell count matrix (10x MatrixMarket `matrix.mtx`, rows genes, columns cells, with `features.tsv` / `genes.tsv` and `barcodes.tsv` beside it when present) -> a scene node, one GeneNode per gene detected in any cell (cells detected in, total counts, as the matrix states them); per-cell totals ride on the query result as ONE series each; bad entries are listed gaps.
    ReadSingleCellMatrix { path: String, project_id: u64 },
    /// 2026-12-14: NATIVE metabolite assignment table (MetaboLights `m_*_maf.tsv`) → one MetaboliteNode per row with its identifier, formula, SMILES, InChI, name and every
    /// sample's abundance as the file states them; unread rows are listed.
    ReadMetabolites { path: String, project_id: u64 },
    /// 2026-12-02: NATIVE BioPAX Level 3 → pathway graph: substrate —SubstrateOf→ conversion, product —ProductOf→ conversion (RIGHT-TO-LEFT swaps the sides), conversion —CatalyzedBy→
    /// a Catalysis controller, controller —Activates / Inhibits→ controlled per `controlType`, component —PartOf→ complex / pathway. Unresolved references and controls without a
    /// stated type are listed in `query_result`.
    ReadBioPax { path: String, project_id: u64 },
    GetGraph { graph_id: u64 },
    TriggerSemanticHook { graph_id: u64, hook: BiologySemanticHook },
    ExportProduct { graph_id: u64, format: BiologyExportFormat },
    StreamToUI { graph_id: u64, session_id: String, display_mode: BiologyDisplayMode },
    HeadlessProcess { graph_id: u64, operations: Vec<BiologyOperation> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyDataSource {
    /// Pathway/network database file (KEGG, Reactome, WikiPathways)
    PathwayFile {
        file_path: String,
        format: PathwayFileFormat,
        organism: String,                // "Homo sapiens", "Mus musculus", etc.
        /// the project the file's graph is stored in; without it nothing is stored and `Analyze` says so
        #[serde(default)]
        project_id: Option<u64>,
    },
    /// Single-cell RNA sequencing
    ScRNAseqFile {
        file_path: String,
        format: ScRNAFormat,
        species: String,
        tissue: Option<String>,
        cell_count: u32,
    },
    /// Bulk RNA-seq / microarray expression
    ExpressionMatrix {
        file_path: String,
        format: ExpressionFormat,
        species: String,
        condition_labels: Vec<String>,
    },
    /// ATAC-seq / chromatin accessibility
    ChromatinAccessibility {
        file_path: String,
        format: ATACFormat,
        species: String,
    },
    /// Spatial transcriptomics (Visium, MERFISH, seqFISH)
    SpatialTranscriptomicsFile {
        file_path: String,
        format: SpatialTxFormat,
        tissue: String,
        species: String,
    },
    /// Histology / pathology image
    HistologyImage {
        file_path: String,
        stain: HistologyStain,
        tissue: String,
        magnification: f32,
        pathology_annotations: bool,
    },
    /// Species occurrence / ecological survey
    EcologicalSurvey {
        file_path: String,
        format: EcologicalFormat,
        survey_area: Option<String>,
        survey_date: Option<String>,
    },
    /// Clinical / physiological measurements
    PhysiologyData {
        file_path: String,
        data_type: PhysiologyType,
        organism: String,
        subject_count: u32,
    },
    /// Metabolomics profile
    MetabolomicsFile {
        file_path: String,
        format: MetabolomicsFormat,
        organism: String,
        tissue: Option<String>,
        platform: Option<String>,        // "LC-MS/MS", "NMR", etc.
    },
    /// Protein interaction network
    PPI_Network {
        file_path: String,
        format: PPIFormat,
        organism: String,
        confidence_threshold: f32,
    },
    /// Literature mining result
    LiteratureMining {
        text_content: String,           // extracted biological text
        source_reference: String,
        extraction_focus: Vec<BiologyFocus>,
    },
    /// Multi-omics composite
    MultiOmics {
        omics_files: Vec<BiologyDataSource>,
        integration_method: MultiOmicsIntegration,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathwayFileFormat { KGML, SBML, BioPAX, GPML, JSON_Cytoscape, GMT, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScRNAFormat { H5AD, Loom, MTX_10X, HDF5, CSV_Matrix, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExpressionFormat { TSV_GeneMatrix, CSV_GeneMatrix, HDF5, GCT, CEL_Affymetrix, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ATACFormat { BED_Peaks, BigWig, BAM, Fragment_TSV, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpatialTxFormat { Visium_H5, MERFISH_CSV, seqFISH_CSV, Slide_seq_TSV, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HistologyStain { HE, IHC, IF, Masson_Trichrome, PAS, Giemsa, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EcologicalFormat { GBIF_CSV, eBird, iNaturalist, Darwin_Core, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PhysiologyType { Electrophysiology, BloodPanel, ImageMeasurements, WearableSensors, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MetabolomicsFormat { mzXML, mzML, XCMS_CSV, MetaboAnalyst_CSV, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PPIFormat { STRING_TSV, BioGRID_TSV, IntAct_TSV, MITAB, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathwayDatabase { KEGG, Reactome, WikiPathways, GO_Biological_Process, GSEA_MSigDB, BioCarta, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyFocus { Pathways, Genes, Proteins, Diseases, Drugs, CellTypes, Tissues, Organisms }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MultiOmicsIntegration { MOFA, DIABLO, SNF, Early_Fusion, Late_Fusion, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RegulatoryEvidenceType { ChIP_Seq, ATAC_Seq, eQTL, TF_Binding, Hi_C, Literature }

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StatedCorrelation { pub a: String, pub b: String, pub coefficient: Option<f64>, pub method: Option<String>, pub stated_by: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologyAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    pub organism: String,
    pub biological_scale: BiologicalScale,

    // MOLECULAR LEVEL
    pub pathways: Vec<BiologicalPathway>,
    pub pathway_interactions: Vec<PathwayInteraction>,
    pub metabolites: Vec<Metabolite>,
    pub metabolic_reactions: Vec<MetabolicReaction>,
    pub regulatory_elements: Vec<RegulatoryElement>,
    pub transcription_factors: Vec<TranscriptionFactor>,

    // CELLULAR LEVEL
    pub cell_types: Vec<CellType>,
    pub cell_clusters: Vec<CellCluster>,
    pub cellular_processes: Vec<CellularProcess>,
    pub cell_signaling_events: Vec<SignalingEvent>,
    pub organelles: Vec<Organelle>,

    // TISSUE LEVEL
    pub tissues: Vec<TissueInfo>,
    pub tissue_compartments: Vec<TissueCompartment>,
    pub spatial_domains: Vec<SpatialDomain>,
    pub histology_features: Vec<HistologyFeature>,

    // ORGAN / SYSTEM LEVEL
    pub organs: Vec<OrganInfo>,
    pub organ_systems: Vec<OrganSystem>,
    pub physiological_states: Vec<PhysiologicalState>,

    // ORGANISM LEVEL
    pub organism_phenotypes: Vec<Phenotype>,
    /// 2026-12-03: correlations the source STATES between two named physiological states or processes
    #[serde(default)]
    pub stated_correlations: Vec<StatedCorrelation>,
    pub disease_associations: Vec<DiseaseAssociation>,
    pub drug_targets: Vec<DrugTarget>,

    // ECOLOGICAL LEVEL
    pub species_detected: Vec<SpeciesRecord>,
    pub ecological_interactions: Vec<EcologicalInteraction>,
    pub habitat_features: Vec<HabitatFeature>,
    pub biodiversity_metrics: Option<BiodiversityMetrics>,

    // REGULATORY NETWORKS
    pub gene_regulatory_network: Vec<RegulatoryEdge>,
    pub protein_interaction_network: Vec<ProteinInteraction>,

    // METADATA
    pub processing_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BiologicalScale {
    #[default] Molecular, Cellular, Tissue, Organ, Organism, Population, Ecosystem, MultiScale
}

// ── MOLECULAR TYPES ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologicalPathway {
    pub pathway_id: String,              // e.g., "hsa04010", "R-HSA-5633007"
    pub name: String,
    pub database: String,                // "KEGG", "Reactome", etc.
    pub category: PathwayCategory,
    pub gene_count: u32,
    pub gene_symbols: Vec<String>,
    pub reaction_count: u32,
    pub sub_pathway_ids: Vec<String>,
    pub parent_pathway_id: Option<String>,
    pub description: String,
    pub is_enriched: bool,               // enriched in current dataset
    pub enrichment_pvalue: Option<f64>,
    pub enrichment_fdr: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PathwayCategory {
    #[default] MetabolicPathway, SignalingPathway, CellCycle, Apoptosis,
    ImmuneSystem, NervousSystem, EndocrineSystem, GeneRegulation,
    DNARepair, ProteinProcessing, Transport, DevelopmentMorphogenesis,
    DiseasePathway, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PathwayInteraction {
    pub interaction_id: u64,
    pub pathway_a_id: String,
    pub pathway_b_id: String,
    pub interaction_type: PathwayInteractionType,
    pub shared_genes: Vec<String>,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PathwayInteractionType {
    #[default] SharedGene, CrossTalk, Sequential, Antagonistic, Synergistic, Regulatory
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Metabolite {
    pub metabolite_id: u64,
    pub name: String,
    pub chebi_id: Option<String>,
    pub hmdb_id: Option<String>,
    pub formula: Option<String>,
    pub metabolite_class: MetaboliteClass,
    pub abundance: Option<f64>,
    pub log2_fold_change: Option<f64>,
    pub pathway_ids: Vec<String>,
    pub tissue_specificity: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MetaboliteClass {
    #[default] Unknown, AminoAcid, Lipid, Carbohydrate, Nucleotide, Vitamin,
    Hormone, Neurotransmitter, SecondaryMetabolite, Xenobiotic, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetabolicReaction {
    pub reaction_id: u64,
    pub name: String,
    pub equation: String,                // e.g., "A + B → C + D"
    pub enzyme: Option<String>,          // enzyme catalyzing
    pub ec_number: Option<String>,
    pub direction: ReactionDirection,
    pub pathway_ids: Vec<String>,
    pub is_rate_limiting: bool,
    pub compartment: Option<String>,     // "cytosol", "mitochondria", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ReactionDirection { #[default] Reversible, Forward, Reverse }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegulatoryElement {
    pub element_id: u64,
    pub element_type: RegulatoryElementType,
    pub name: String,
    pub location: Option<GenomicLocation>,
    pub target_genes: Vec<String>,
    pub activity: Option<f64>,           // activity score
    pub cell_type_specificity: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RegulatoryElementType {
    #[default] Promoter, Enhancer, Silencer, Insulator,
    LncRNA, miRNA, Methylation_CpG, CTCF_Site, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GenomicLocation {
    pub chromosome: String,
    pub start: u64, pub end: u64,
    pub strand: Option<char>,
    pub build: String,    // "GRCh38", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TranscriptionFactor {
    pub tf_id: u64,
    pub gene_symbol: String,
    pub tf_family: String,              // "bHLH", "zinc finger", "homeodomain", etc.
    pub binding_motif: Option<String>,  // JASPAR ID or consensus sequence
    pub target_gene_count: u32,
    pub target_genes: Vec<String>,
    pub expression_level: Option<f64>,
    pub activity_score: Option<f64>,
    pub cell_type_specific: bool,
}

// ── CELLULAR TYPES ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CellType {
    pub cell_type_id: u64,
    pub name: String,
    pub ontology_id: Option<String>,    // CL:0000000 (Cell Ontology)
    pub parent_cell_type: Option<String>,
    pub marker_genes: Vec<String>,
    pub cell_count: Option<u32>,
    pub fraction_of_total: Option<f32>,
    pub tissue_of_origin: Vec<String>,
    pub functional_state: CellFunctionalState,
    pub differentiation_stage: Option<String>,
    pub mean_expression_profile: HashMap<String, f64>,  // gene → mean expression
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CellFunctionalState {
    #[default] Unknown, Quiescent, Activated, Proliferating, Apoptotic,
    Senescent, Differentiated, Stem, Progenitor, Transitioning, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CellCluster {
    pub cluster_id: u64,
    pub cluster_name: String,
    pub cell_type_assignment: Option<String>,
    pub cell_count: u32,
    pub resolution: f32,
    pub marker_genes: Vec<String>,
    pub mean_umap_x: f32,
    pub mean_umap_y: f32,
    pub top_de_genes: Vec<DifferentiallyExpressedGene>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DifferentiallyExpressedGene {
    pub gene_symbol: String,
    pub log2_fold_change: f64,
    pub pvalue: f64,
    pub padj: f64,
    pub base_mean: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CellularProcess {
    pub process_id: u64,
    pub name: String,
    pub go_id: Option<String>,          // GO:0006915 = "apoptotic process"
    pub process_type: CellularProcessType,
    pub associated_pathways: Vec<String>,
    pub key_proteins: Vec<String>,
    pub is_active: Option<bool>,
    pub activity_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CellularProcessType {
    #[default] Unknown, Proliferation, Apoptosis, Differentiation, Migration,
    Metabolism, Secretion, Endocytosis, Transcription, Translation,
    DNARepair, CellCycle, Autophagy, Senescence, Signaling, Adhesion,
    ImmuneResponse, InflammatoryResponse, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SignalingEvent {
    pub event_id: u64,
    pub pathway_id: Option<String>,
    pub ligand: String,
    pub receptor: String,
    pub downstream_effect: String,
    pub cell_type_sender: Option<String>,
    pub cell_type_receiver: Option<String>,
    pub evidence_strength: SignalingEvidenceLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SignalingEvidenceLevel { #[default] Inferred, Predicted, Experimental, Curated }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Organelle {
    pub organelle_id: u64,
    pub name: String,
    pub go_component_id: Option<String>,
    pub associated_processes: Vec<String>,
    pub protein_count: u32,
    pub volume_fraction: Option<f32>,
}

// ── TISSUE TYPES ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TissueInfo {
    pub tissue_id: u64,
    pub name: String,
    pub uberon_id: Option<String>,       // UBERON:0002107 = "liver"
    pub tissue_type: TissueType,
    pub cell_type_composition: Vec<(String, f32)>,  // (cell_type, fraction)
    pub key_functions: Vec<String>,
    pub associated_pathologies: Vec<String>,
    pub gene_expression_signature: Vec<String>,  // marker genes
    pub spatial_domain_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TissueType {
    #[default] Unknown, Epithelial, Connective, Muscle, Nervous,
    Lymphoid, Adipose, Bone, Cartilage, Vascular, Glandular,
    Reproductive, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TissueCompartment {
    pub compartment_id: u64,
    pub name: String,
    pub parent_tissue_id: Option<u64>,
    pub cell_types: Vec<String>,
    pub extracellular_matrix: Vec<String>,
    pub vascularity: CompartmentVascularity,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CompartmentVascularity { #[default] Unknown, Avascular, Vascular, Highly_Vascular }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpatialDomain {
    pub domain_id: u64,
    pub name: String,
    pub tissue_id: Option<u64>,
    pub dominant_cell_type: Option<String>,
    pub spatial_x: f32, pub spatial_y: f32,
    pub radius_um: f32,
    pub marker_genes: Vec<String>,
    pub pathway_activity: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistologyFeature {
    pub feature_id: u64,
    pub name: String,
    pub feature_class: HistologyFeatureClass,
    pub pixel_region: Option<PixelRegion>,
    pub severity: Option<String>,
    pub pathological: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HistologyFeatureClass {
    #[default] Unknown, Infiltrate, Fibrosis, Necrosis, Steatosis,
    Hyperplasia, Dysplasia, Neoplasm, Inflammation, VascularChange,
    NuclearAbnormality, CellularAtypia, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PixelRegion { pub x_min: u32, pub x_max: u32, pub y_min: u32, pub y_max: u32 }

// ── ORGAN / SYSTEM TYPES ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrganInfo {
    pub organ_id: u64,
    pub name: String,
    pub uberon_id: Option<String>,
    pub organ_system: OrganSystemType,
    pub tissue_ids: Vec<u64>,
    pub primary_functions: Vec<String>,
    pub associated_diseases: Vec<String>,
    pub biomarkers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrganSystem {
    pub system_id: u64,
    pub name: String,
    pub system_type: OrganSystemType,
    pub organ_ids: Vec<u64>,
    pub primary_functions: Vec<String>,
    pub key_pathways: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum OrganSystemType {
    #[default] Unknown, Cardiovascular, Respiratory, Digestive, Nervous, Endocrine,
    Immune, Musculoskeletal, Reproductive, Renal, Integumentary, Lymphatic, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PhysiologicalState {
    pub state_id: u64,
    pub name: String,
    pub state_type: PhysiologicalStateType,
    pub biomarker_values: HashMap<String, f64>,
    pub affected_pathways: Vec<String>,
    pub organ_involvement: Vec<String>,
    pub is_pathological: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhysiologicalStateType {
    #[default] Normal, Stressed, Inflamed, Hypoxic, Hyperglycemic, Acidotic,
    Alkalotic, Hyperthermic, Hypothermic, Infected, Fatigued, Custom(String),
}

// ── ORGANISM / DISEASE TYPES ─────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Phenotype {
    pub phenotype_id: u64,
    pub name: String,
    pub hp_id: Option<String>,           // HPO: "HP:0000118"
    pub mp_id: Option<String>,           // MPO for mouse
    pub phenotype_class: PhenotypeClass,
    pub associated_genes: Vec<String>,
    pub severity: PhenotypeSeverity,
    pub is_disease_related: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhenotypeClass {
    #[default] Unknown, Morphological, Behavioral, Metabolic, Immunological,
    Neurological, Cardiovascular, Reproductive, Growth, Lifespan, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PhenotypeSeverity { #[default] Mild, Moderate, Severe, Lethal, Variable }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiseaseAssociation {
    pub association_id: u64,
    pub disease_name: String,
    pub mondo_id: Option<String>,        // MONDO:0005148
    pub omim_id: Option<String>,
    pub disease_type: DiseaseType,
    pub associated_genes: Vec<String>,
    pub associated_pathways: Vec<String>,
    pub evidence_type: String,
    pub causal_variants: Vec<String>,
    pub drug_targets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DiseaseType {
    #[default] Unknown, Mendelian, Complex, Infectious, Autoimmune, Neoplastic,
    Metabolic, Neurodegenerative, Cardiovascular, Inflammatory, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DrugTarget {
    pub target_id: u64,
    pub gene_symbol: String,
    pub protein_name: String,
    pub drug_name: Option<String>,
    pub drugbank_id: Option<String>,
    pub interaction_type: DrugTargetInteraction,
    pub indication: Option<String>,
    pub pathway_context: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DrugTargetInteraction {
    #[default] Unknown, Inhibitor, Activator, Antagonist, Agonist,
    Substrate, Modulator, Binder, Custom(String),
}

// ── ECOLOGICAL TYPES ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpeciesRecord {
    pub species_id: u64,
    pub scientific_name: String,
    pub common_name: Option<String>,
    pub taxonomy: TaxonomyInfo,
    pub observation_count: u32,
    pub location: Option<[f64; 2]>,     // lat, lon
    pub habitat: Option<String>,
    pub conservation_status: ConservationStatus,
    pub acoustic_signature_id: Option<u64>,  // links to sonar/audio modality
    pub thermal_signature_id: Option<u64>,   // links to thermal modality
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaxonomyInfo {
    pub kingdom: Option<String>,
    pub phylum: Option<String>,
    pub class: Option<String>,
    pub order: Option<String>,
    pub family: Option<String>,
    pub genus: Option<String>,
    pub species: String,
    pub ncbi_taxon_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ConservationStatus {
    #[default] Unknown, Extinct, ExtinctInWild, CriticallyEndangered,
    Endangered, Vulnerable, NearThreatened, LeastConcern, DataDeficient,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EcologicalInteraction {
    pub interaction_id: u64,
    pub species_a: String,
    pub species_b: String,
    pub interaction_type: EcologicalInteractionType,
    pub strength: f32,                  // 0.0 = neutral, ±1.0 = strong
    pub evidence: String,
    pub ecosystem: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EcologicalInteractionType {
    #[default] Unknown, Predation, Parasitism, Competition, Mutualism,
    Commensalism, Amensalism, Herbivory, Pollination, Decomposition, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HabitatFeature {
    pub feature_id: u64,
    pub habitat_type: HabitatType,
    pub location: Option<[f64; 2]>,
    pub area_km2: Option<f32>,
    pub species_richness: u32,
    pub keystone_species: Vec<String>,
    pub threats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HabitatType {
    #[default] Unknown, TropicalRainforest, TemperateForest, Grassland, Desert,
    Wetland, Coral_Reef, Open_Ocean, Freshwater, Tundra, Savanna,
    MangroveForest, Estuary, Urban, Agricultural, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiodiversityMetrics {
    pub shannon_index: f64,
    pub simpson_index: f64,
    pub species_richness: u32,
    pub evenness: f64,
    pub beta_diversity: Option<f64>,
    pub functional_diversity: Option<f64>,
    pub phylogenetic_diversity: Option<f64>,
}

// ── REGULATORY / PPI ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegulatoryEdge {
    pub edge_id: u64,
    pub regulator: String,              // TF gene symbol or regulatory element ID
    pub target: String,                 // target gene symbol
    pub regulation_type: RegType,
    pub effect_size: f64,
    pub pvalue: Option<f64>,
    pub evidence_type: String,
    pub cell_type_context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RegType { #[default] Activates, Represses, Dual, Unknown }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinInteraction {
    pub ppi_id: u64,
    pub protein_a: String,
    pub protein_b: String,
    pub interaction_type: PPIType,
    pub confidence_score: f64,          // STRING-style combined score
    pub evidence_channels: Vec<String>, // "text_mining", "coexpression", "experimental"
    pub pathway_context: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PPIType {
    #[default] Unknown, PhysicalInteraction, FunctionalAssociation,
    Coexpression, TextMining, Experimental, Database,
}

// ── AUXILIARY ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CellExpressionProfile {
    pub cell_id: String,
    pub barcode: Option<String>,
    pub gene_expression: HashMap<String, f64>,
    pub total_counts: u32,
    pub umap_x: f32, pub umap_y: f32,
    pub cluster_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpatialTranscriptomicsData {
    pub file_path: String,
    pub tissue: String, pub species: String,
    pub spot_count: u32, pub gene_count: u32,
}

/// 2026-12-11 (register: an echo — the old arm graphed `SpatialTranscriptomicsData`'s description
/// words and never read a measurement): the MEASUREMENT the spatial action computes from.
/// `SpatialTranscriptomicsData` stays what it is — a description of a file (path, tissue, species,
/// declared counts); it is kept as the graph's source text and no number may come from it.
/// Everything numeric lives here. Every field is optional/defaulted (serde convention:
/// `#[serde(default)]`, as `judge` on `ReadRegulatoryNetwork`) so callers that only carry `data`
/// keep deserializing — but with no spots the action fails naming what it needs.
/// 2026-12-12: `#[serde(default)]` on the struct itself — the comment above promised that every
/// field is optional, and `spots`/`getis_ord_genes` were not: a measurement naming only `spots`
/// did not parse. A missing field is now the struct's default.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SpatialTxMeasurement {
    /// One measured capture spot per entry: coordinates in the measurement's units and the
    /// per-gene counts as measured (raw; never derived from a description).
    pub spots: Vec<SpatialSpotCounts>,
    /// The spot-neighbourhood rule for the spatial weight matrix: k nearest neighbours or a
    /// radius — the one the input states. None → k = 6 (the method's parameter, named as such
    /// in the output).
    pub neighbourhood: Option<SpatialNeighbourhood>,
    /// The genes the Getis–Ord Gi* hot/cold-spot statistic is computed for. Empty → no Gi*
    /// rows, and the output says so. A named gene no spot carries a count for is reported with
    /// that reason, not dropped.
    pub getis_ord_genes: Vec<String>,
    /// Label permutations for the permutation p-value of Moran's I (a deterministic seeded
    /// shuffle). None / 0 → no permutation p-value; the two-sided normal approximation is
    /// stated instead, and the output says so.
    pub permutations: Option<u32>,
    /// The seed of that shuffle. None → 20261211. Whatever seed is used is stated in the output.
    pub permutation_seed: Option<u64>,
}

/// One measured capture spot: its barcode as the file states it (None → `spot_<input index>`),
/// its coordinates, and the measured count of each gene at this spot.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpatialSpotCounts {
    pub barcode: Option<String>,
    pub x: f64,
    pub y: f64,
    pub counts: HashMap<String, f64>,
}

/// The stated spot-neighbourhood rule. Either form is union-symmetrized into a binary symmetric
/// weight matrix (w_ij = 1 for a neighbour pair, w_ii = 0) before any statistic uses it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpatialNeighbourhood {
    /// k nearest neighbours by Euclidean distance, per spot (distance ties by input order)
    Knn { k: usize },
    /// every other spot within this radius, in the coordinate units of the measurement (inclusive)
    Radius { radius: f64 },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpeciesObservation {
    pub species_name: String,
    pub count: u32,
    pub location: Option<[f64; 2]>,
    pub date: Option<String>,
    pub observer: Option<String>,
    /// 2026-12-17: the IUCN Red List category the SOURCE states for the species (GBIF's `iucnRedListCategory` column carries it): EX, EW, CR, EN, VU, NT, LC or DD
    #[serde(default, alias = "iucnRedListCategory")]
    pub iucn_category: Option<String>,
}

/// READ, never judged: a stated IUCN category code (or its full name) as the declared status. Anything else, or nothing, is Unknown.
fn conservation_status_of(stated: Option<&str>) -> ConservationStatus {
    match stated.map(|s| s.trim().to_uppercase().replace([' ', '_', '-'], "")).as_deref() {
        Some("EX") | Some("EXTINCT") => ConservationStatus::Extinct,
        Some("EW") | Some("EXTINCTINTHEWILD") | Some("EXTINCTINWILD") => ConservationStatus::ExtinctInWild,
        Some("CR") | Some("CRITICALLYENDANGERED") => ConservationStatus::CriticallyEndangered,
        Some("EN") | Some("ENDANGERED") => ConservationStatus::Endangered,
        Some("VU") | Some("VULNERABLE") => ConservationStatus::Vulnerable,
        Some("NT") | Some("NEARTHREATENED") => ConservationStatus::NearThreatened,
        Some("LC") | Some("LEASTCONCERN") => ConservationStatus::LeastConcern,
        Some("DD") | Some("DATADEFICIENT") => ConservationStatus::DataDeficient,
        _ => ConservationStatus::Unknown,
    }
}

#[cfg(test)]
mod conservation_status_tests {
    use super::*;
    #[test] fn a_stated_code_is_read_and_anything_else_is_unknown() {
        assert!(matches!(conservation_status_of(Some("VU")), ConservationStatus::Vulnerable));
        assert!(matches!(conservation_status_of(Some("critically endangered")), ConservationStatus::CriticallyEndangered));
        assert!(matches!(conservation_status_of(Some("NE")), ConservationStatus::Unknown));
        assert!(matches!(conservation_status_of(None), ConservationStatus::Unknown));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyUpdate {
    AddPathway { pathway: BiologicalPathway },
    UpdatePathwayActivity { pathway_id: String, activity_score: f64 },
    AddCellType { cell_type: CellType },
    UpdateCellTypeCount { cell_type_id: u64, new_count: u32 },
    AddDiseaseAssociation { association: DiseaseAssociation },
    AddSpeciesRecord { species: SpeciesRecord },
    UpdatePhysiologicalState { state_id: u64, new_state: PhysiologicalStateType },
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BiologyNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] BiologyScene,            // root
    // MOLECULAR
    PathwayNode, MetaboliteNode, MetabolicReactionNode,
    RegulatoryElementNode, TranscriptionFactorNode,
    // CELLULAR
    CellTypeNode, CellClusterNode, CellularProcessNode,
    SignalingEventNode, OrganelleNode,
    // TISSUE
    TissueNode, TissueCompartmentNode, SpatialDomainNode, HistologyFeatureNode,
    /// 2026-12-11: one measured capture location of a spatial-transcriptomics measurement (its coordinates and total/per-gene counts are on the node; AnalyzeSpatialTranscriptomics builds it from the measurement)
    SpatialSpotNode,
    // ORGAN/SYSTEM
    OrganNode, OrganSystemNode, PhysiologicalStateNode,
    // ORGANISM
    PhenotypeNode, DiseaseNode, DrugTargetNode, DrugNode,
    // ECOLOGICAL
    SpeciesNode, EcologicalInteractionNode, HabitatNode, BiodiversityNode,
    // NETWORK
    RegulatoryEdgeNode, ProteinInteractionNode,
    /// 2026-12-02: a gene / gene product entry of a pathway file (KGML `gene` / `ortholog` / `enzyme`)
    GeneNode,
    // CROSS-MODAL
    CrossModalRef,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologyGraphNode {
    pub node_id: u64,
    pub node_type: BiologyNodeType,
    pub content: String,

    // BIOLOGY-SPECIFIC
    pub biological_id: Option<String>,   // pathway ID, gene symbol, ontology ID, etc.
    pub organism: Option<String>,
    pub scale: Option<String>,
    pub gene_count: Option<u32>,
    pub expression_level: Option<f64>,
    pub is_pathological: Option<bool>,
    pub species_name: Option<String>,
    /// The tissues a cell type is found in (`tissue_of_origin`, joined) — kept on the node since 2026-12-06; `CellTypesByTissue` reads it.
    pub tissue: Option<String>,
    /// The habitat a species was recorded in — kept on the node since 2026-12-06; `SpeciesByHabitat` reads it.
    pub habitat: Option<String>,
    pub location: Option<[f64; 2]>,
    pub activity_score: Option<f64>,
    /// 2026-12-25 (master prompt 0.14, W1.3e): what a judgement says about a rule-derived claim on this node (`judged`, `judgement`), as the other template crates' nodes carry.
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
pub enum BiologyEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── MOLECULAR ──
    Activates,                   // molecule/pathway activates another
    Inhibits,                    // molecule/pathway inhibits another
    PathwayRegulatesProcess,     // pathway regulates cellular process
    MetabolizeVia,               // metabolite processed via reaction
    CatalyzedBy,                 // reaction catalyzed by enzyme
    UpstreamOf,                  // upstream in signaling
    DownstreamOf,                // downstream in signaling
    SubstrateOf,                 // substrate of enzyme/reaction
    ProductOf,                   // product of reaction
    BoundTo,                     // binds to (ligand-receptor, TF-DNA)
    Transcribes,                 // TF transcribes / regulates gene

    // ── CELLULAR ──
    ExpressedIn,                 // gene/protein expressed in cell type
    MarkerOf,                    // marker gene of cell type
    DrivesProcess,               // drives cellular process
    InhibitsProcess,             // inhibits cellular process
    OccursIn,                    // process occurs in compartment/organelle
    Differentiates,              // cell differentiates into another
    CommunicatesWith,            // cell-cell communication
    LigandReceptorOf,            // ligand-receptor pair

    // ── TISSUE ──
    LocatedIn,                   // cell/process in tissue
    ComposedOf,                  // tissue composed of cell types
    AssociatedWith,              // clinical association
    PathologyOf,                 // histological pathology in tissue
    /// 2026-12-11: two spots are spatial neighbours per the stated neighbourhood rule (k nearest / radius) — the binary symmetric weight matrix the spatial statistics use, undirected
    AdjacentTo,

    // ── ORGAN / SYSTEM ──
    RegulatesOrgan,              // pathway/cell type regulates organ function
    Part_OfSystem,               // organ part of organ system
    CorrelatesWith,              // physiological correlation

    // ── ORGANISM / DISEASE ──
    CausesDisease,               // variant/pathway causes disease
    AssociatedWithDisease,       // associated with disease
    PhenotypeOf,                 // phenotype of organism/disease
    DrugTargetedBy,              // protein targeted by drug

    // ── ECOLOGICAL ──
    Predates,                    // species A predates B
    Competes,                    // competition
    CoExistsWith,                // co-occurrence
    PolllinatesOrDispurses,      // mutualistic pollination/dispersal
    ParasitesOn,                 // parasitism
    InhabitedBy,                 // habitat inhabited by species

    // ── CROSS-MODAL ──
    /// Gene → sequence in DNA modality (107)
    GenomicSequenceIn,
    /// Protein structure in proteomics (112)
    StructureIn112,
    /// Biochemical pathway → chemistry (106)
    ChemistryOf,
    /// Metabolic heat → thermal modality (114)
    MetabolicHeatIn,
    /// Species vocalization → sonar/sound (125/110)
    AcousticSignatureIn,
    /// Vegetation health → hyperspectral (126)
    VegetationSignalIn,
    /// Spatial location → geospatial (117)
    GeospatialLocation,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologyGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: BiologyEdgeType,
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
pub struct BiologyGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<BiologyGraphNode>,
    pub edges: Vec<BiologyGraphEdge>,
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
pub enum BiologyGraphQuery {
    NodeDetail { node_id: u64 },
    PathwaysByCategory { category: String },
    CellTypesByTissue { tissue_name: String },
    DiseaseAssociations { disease_name: String },
    EnrichedPathways,
    SpeciesByHabitat { habitat_type: String },
    DrugTargets,
    RegulatedBy { gene_symbol: String },
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologySemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyExportFormat {
    SBML,           // Systems Biology Markup Language
    BioPAX,         // Biological Pathway Exchange
    GraphML,        // network graph format
    Cytoscape_JSON, // Cytoscape network
    GMT,            // gene set for GSEA
    TSV_Network,    // tab-separated edge list
    KEGG_KGML,      // KEGG pathway format
    GeoJSON,        // ecological data
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyDisplayMode {
    PathwayDiagram,         // KEGG/Reactome-style pathway
    NetworkGraph,           // force-directed PPI/GRN
    CellTypeHierarchy,      // ontology tree
    ScatterUMAP,            // scRNA UMAP plot
    SpatialMap,             // spatial transcriptomics
    HeatMap,                // expression heat map
    EcologicalNetwork,      // species interaction web
    OntologyBrowser,        // GO/HPO tree
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BiologyOperation {
    RunPathwayEnrichment { gene_list: Vec<String>, database: PathwayDatabase },
    ClusterCellTypes,
    InferSignalingPaths,
    CrossLinkToGenomics { dna_graph_id: u64 },
    CrossLinkToProteomics { prot_graph_id: u64 },
    CrossLinkToChemistry { chem_graph_id: u64 },
    ComputeBiodiversity,
    ExportNetworkFile,
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BiologyModalityOutput {
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub graph_id: Option<u64>,
    pub graph: Option<BiologyGraph>,
    pub analysis: Option<BiologyAnalysisResult>,
    pub enrichment_results: Option<Vec<BiologicalPathway>>,
    pub cell_type_assignments: Option<Vec<(String, String)>>,
    pub biodiversity: Option<BiodiversityMetrics>,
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

/// 2026-12-25 (master prompt 0.14, W1.3e): `Clone`, so a builder that holds the executor by reference can still ask its nominations through the shared
/// `judge_nominations` (each vote needs a call that owns what it captures): the clone is a owned copy of two paths.
#[derive(Clone)]
struct PipelineExecutor { zsei_path: String, prompt_pipeline_path: String }

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({"action":"Prompt","call_site":"biology:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Biological systems analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("biology", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/biology_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &BiologyGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/biology_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/biology_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/biology_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<BiologyGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/biology_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/biology_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    /// E9 (2026-12-01): was "the first 20 pathways" (pathways past 20 were never paired — a silent cut). Relationship call → the established
    /// overlapping relation windows (semantic_relations::windows_for), sized to the reading model; duplicate (a,b) pairs removed.
    async fn infer_pathway_interactions_llm(&self, pathways: &[BiologicalPathway]) -> Vec<(String, String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed: Vec<(String, String, String, String)> = self.infer_pathway_interactions_llm_proposed(pathways).await.into_iter().map(|(a, b, k)| (a, b, k, String::new())).collect();
        let describe = |id: &String| pathways.iter().find(|p| &p.pathway_id == id).map(|p| format!("pathway {} ({})", p.name, p.pathway_id));
        let (kept, _refused) = crate::judge::vote_relations("biology:pathway_interaction", proposed, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        kept.into_iter().map(|(a, b, k, _)| (a, b, k)).collect()
    }

    async fn infer_pathway_interactions_llm_proposed(&self, pathways: &[BiologicalPathway]) -> Vec<(String, String, String)> {
        if pathways.len() < 2 { return vec![]; }
        let mut all: Vec<(String, String, String)> = Vec::new();
        let sizes: Vec<usize> = pathways.iter().map(|p| p.name.len() + p.pathway_id.len() + 80).collect();
        for (a, b) in semantic_relations::windows_for(&sizes) {
            for e in self.infer_pathway_interactions_window(&pathways[a..b]).await {
                if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1) { all.push(e); }
            }
        }
        all
    }

    async fn infer_pathway_interactions_window(&self, pathways: &[BiologicalPathway]) -> Vec<(String, String, String)> {
        if pathways.len() < 2 { return vec![]; }
        let pw_list: Vec<serde_json::Value> = pathways.iter().map(|p| serde_json::json!({
            "id": p.pathway_id, "name": p.name, "category": format!("{:?}", p.category),
            "gene_count": p.gene_count, "enriched": p.is_enriched,
        })).collect();

        let prompt = format!(r#"
Identify biological pathway interactions based on known biology.

Pathways:
{}

Interaction types (exactly one of): Activates, Inhibits, UpstreamOf, DownstreamOf, CorrelatesWith

Return ONLY valid JSON array:
[{{"pathway_a": "id", "pathway_b": "id", "interaction_type": "TypeName"}}]"#,
            serde_json::to_string_pretty(&pw_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<serde_json::Value>>(&json_str).unwrap_or_default()
                    .into_iter().filter_map(|v| Some((v["pathway_a"].as_str()?.to_string(), v["pathway_b"].as_str()?.to_string(), v["interaction_type"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn classify_cell_types_llm(&self, clusters: &[CellCluster], tissue: &str) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_cell_types_llm_proposed(clusters, tissue).await;
        crate::judge::vote_labels("biology:cell_type", proposed, |x| crate::judge::evidence_for(clusters, "cluster_id", x.0).map(|e| (e, format!("{} (tissue: {tissue})", x.1))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_cell_types_llm_proposed(&self, clusters: &[CellCluster], tissue: &str) -> Vec<(u64, String)> {
        if clusters.is_empty() { return vec![]; }
        // every marker gene of a cluster is shown (it was the first 5 — a cut); the batch packer below sizes the batch by the real item
        let cl_list: Vec<serde_json::Value> = clusters.iter().map(|c| serde_json::json!({
            "cluster_id": c.cluster_id, "cell_count": c.cell_count,
            "marker_genes": c.marker_genes,
        })).collect();

        // 2026-12-05 (register step 0): this site sent every cluster in ONE prompt behind a 400-token reply (never window-sized — the
        // batch packer passed it by). Now the batch fits the READING window INCLUDING its answers (shared/window_batch.rs), split and
        // recursed in order — every cluster is sent. One answer of the shape the prompt requests ({"cluster_id": 12, "cell_type":
        // "Dendritic cell"} — 13 tokens by the shared estimator), plus half as much again.
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify scRNA-seq cell clusters from {tissue} tissue based on marker genes.
A cluster's "marker_genes" are the genes recorded with expression above 1.0 in at least one of its cells, in alphabetical order: a threshold, not a
ranking. Weigh them as such.

Clusters:
{list_json}

Return cell type names using standard nomenclature (e.g., "CD4+ T cell", "B cell", "NK cell",
"Monocyte", "Macrophage", "Dendritic cell", "Epithelial cell", "Fibroblast", "Endothelial cell").

Return ONLY valid JSON array:
[{{"cluster_id": N, "cell_type": "CellTypeName"}}]"#);
        let fit = window_batch::first_batch_len_with_reply(&cl_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < clusters.len() {
            let mut out = Box::pin(self.classify_cell_types_llm_proposed(&clusters[..fit], tissue)).await;
            out.extend(Box::pin(self.classify_cell_types_llm_proposed(&clusters[fit..], tissue)).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&cl_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(cl_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    // an answer for this batch: it parses and names something
                    Ok(rows) if !rows.is_empty() || clusters.len() == 1 => rows,
                    // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                    // split and asked again, down to one item — never an empty answer for many items
                    _ if clusters.len() > 1 => {
                        let mid = clusters.len() / 2;
                        let mut both = Box::pin(self.classify_cell_types_llm_proposed(&clusters[..mid], tissue)).await;
                        both.extend(Box::pin(self.classify_cell_types_llm_proposed(&clusters[mid..], tissue)).await);
                        return both;
                    }
                    _ => Vec::new(),
                }).into_iter().filter_map(|v| Some((v["cluster_id"].as_u64()?, v["cell_type"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_disease_pathway_associations_llm(&self, pathways: &[BiologicalPathway], diseases: &[DiseaseAssociation]) -> Vec<(String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_disease_pathway_associations_llm_proposed(pathways, diseases).await;
        crate::judge::vote_labels("biology:disease_pathway", proposed, |x| Some((format!("pathway: {}; disease: {}", x.0, x.1), "this pathway is involved in this disease".to_string())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_disease_pathway_associations_llm_proposed(&self, pathways: &[BiologicalPathway], diseases: &[DiseaseAssociation]) -> Vec<(String, String)> {
        if pathways.is_empty() || diseases.is_empty() { return vec![]; }
        // 2026-12-25 (master prompt 0.14, W1.3e): this site sent every pathway and every disease in ONE prompt behind a 500-token reply, and a reply that did not parse
        // gave nothing: a cap on the associations it can return, and a silent loss. Now the diseases are sent in batches that fit the READING window INCLUDING the answers
        // (shared/window_batch.rs), and a reply that does not parse, or that answers nothing for several diseases, has its batch split and asked again down to one
        // disease, as the cell-type proposer does. Every disease is sent.
        let pw_names: Vec<&str> = pathways.iter().map(|p| p.name.as_str()).collect();
        let dis_names: Vec<String> = diseases.iter().map(|d| d.disease_name.clone()).collect();
        let render = |list_json: &str| format!(r#"
Which pathways are most likely involved in each disease based on known biology?

Pathways: {}
Diseases: {}

Return ONLY valid JSON array, one object per pathway-disease pair:
[{{"pathway_name": "...", "disease_name": "...", "evidence": "brief reason"}}]"#, pw_names.join(", "), list_json);
        // one answer names its two names and a short reason, and one disease may draw several pathways
        let reply_item_tokens: usize = 160;
        let fit = window_batch::first_batch_len_with_reply(&dis_names, &render(""), reply_item_tokens, |v| v.clone());
        if fit < diseases.len() {
            let mut out = Box::pin(self.infer_disease_pathway_associations_llm_proposed(pathways, &diseases[..fit])).await;
            out.extend(Box::pin(self.infer_disease_pathway_associations_llm_proposed(pathways, &diseases[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&dis_names).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(dis_names.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                    // an answer for this batch: it parses and names something
                    Ok(rows) if !rows.is_empty() || diseases.len() == 1 => rows.into_iter().filter_map(|v| Some((v["pathway_name"].as_str()?.to_string(), v["disease_name"].as_str()?.to_string()))).collect(),
                    // otherwise the batch is split and asked again, down to one disease: never an empty answer for many diseases
                    _ if diseases.len() > 1 => {
                        let mid = diseases.len() / 2;
                        let mut both = Box::pin(self.infer_disease_pathway_associations_llm_proposed(pathways, &diseases[..mid])).await;
                        both.extend(Box::pin(self.infer_disease_pathway_associations_llm_proposed(pathways, &diseases[mid..])).await);
                        both
                    }
                    _ => Vec::new(),
                }
            }
            Err(_) => vec![],
        }
    }

    /// (from, to, raw label) for each validated accepted relation. The raw label
    /// is the domain label when one was mapped, else the ZSEI relation name.
    fn accepted_edge_keys(v: &semantic_relations::Validated) -> std::collections::HashSet<(String, String, String)> {
        v.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect()
    }

    async fn infer_semantic_relationships(&self, nodes: &[BiologyGraphNode]) -> Vec<(u64, u64, BiologyEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[BiologyGraphNode]) -> (Vec<(u64, u64, BiologyEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("biology:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[BiologyGraphNode]) -> (Vec<(u64, u64, BiologyEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let shown: Vec<&BiologyGraphNode> = nodes.iter().collect();
        let node_list: Vec<serde_json::Value> = shown.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "bio_id": n.biological_id, "scale": n.scale,
        })).collect();

        let prompt = format!(r#"
Identify biological relationships between these graph nodes.

Nodes: {}

Types: Activates, Inhibits, PathwayRegulatesProcess, ExpressedIn, MarkerOf,
DrivesProcess, LocatedIn, ComposedOf, CausesDisease, AssociatedWithDisease,
CoExistsWith, Predates, UpstreamOf, DownstreamOf, Affects, CausedBy,
DerivedFrom, PartOf, FunctionalRole, CorrelatesWith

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
                let legacy: Vec<(u64, u64, BiologyEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_bio_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    /// E9 + doctrines (2026-12-01). WAS: the first 30 pathways × their first 20 genes × the first 30 query genes (three silent cuts), and a
    /// model-made 0–1 "enrichment score" that the caller turned into `enrichment_fdr = 1 − score` — a FABRICATED statistic. NOW:
    ///   - every pathway is judged, in batches sized to the READING window (shared/window_batch.rs) with the FULL query gene list as the shared
    ///     scaffold; each pathway carries its full gene membership when the graph has it;
    ///   - the judgement is YES / NO per pathway (no self-reported number); no FDR / p-value is written from a model reply.
    /// A real enrichment statistic (hypergeometric over gene-set overlap) belongs in the engine and needs pathway gene membership, which these
    /// graph nodes do not carry yet (gene_symbols empty) — recorded in the E9 review as a data gap, not guessed.
    async fn compute_pathway_enrichment_llm(&self, gene_list: &[String], pathways: &[BiologicalPathway]) -> Vec<(String, bool)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.compute_pathway_enrichment_llm_proposed(gene_list, pathways).await;
        // only a YES claims anything; it is put to the vote with the overlap COMPUTED from the two lists (a model's enrichment verdict is a nomination, not a statistic)
        let (yes, no): (Vec<(String, bool)>, Vec<(String, bool)>) = proposed.into_iter().partition(|x| x.1);
        let mut out = crate::judge::vote_labels("biology:pathway_enrichment", yes, |x| {
            let p = pathways.iter().find(|p| p.pathway_id == x.0)?;
            let listed: std::collections::HashSet<String> = gene_list.iter().map(|g| g.to_uppercase()).collect();
            let hit: Vec<&String> = p.gene_symbols.iter().filter(|g| listed.contains(&g.to_uppercase())).collect();
            Some((format!("pathway {} lists {} genes; the input list has {} genes; {} are in both: {:?}", p.name, p.gene_symbols.len(), gene_list.len(), hit.len(), hit), "the gene list is enriched for this pathway".to_string()))
        }, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        out.extend(no);
        out
    }

    async fn compute_pathway_enrichment_llm_proposed(&self, gene_list: &[String], pathways: &[BiologicalPathway]) -> Vec<(String, bool)> {
        if gene_list.is_empty() || pathways.is_empty() { return vec![]; }
        let pw_info: Vec<serde_json::Value> = pathways.iter().map(|p| serde_json::json!({
            "id": p.pathway_id, "name": p.name,
            "pathway_genes": p.gene_symbols,
        })).collect();
        let genes = gene_list.join(", ");
        // QUERY-LIST CHUNKING (E9 open item, 2026-12-01): a query gene list larger than half the reading window is split into chunks that
        // each fit half the window; every pathway is judged against every chunk. Merge (asymmetric): YES when any chunk says yes (the
        // overlap is real in that chunk), NO only when EVERY chunk answered no; a pathway missing an answer from some chunk and yes from
        // none stays un-judged (absent), never defaulted.
        let (window, _) = window_batch::reading_window_tokens();
        let half = window / 2;
        if genes.len() / 4 + 1 > half && gene_list.len() > 1 {
            let mut chunks: Vec<&[String]> = Vec::new();
            let mut start = 0usize;
            let mut used = 0usize;
            for (i, g) in gene_list.iter().enumerate() {
                let t = (g.len() + 2) / 4 + 1; // + the ", " separator, so a chunk's joined estimate never exceeds `half`
                if i > start && used + t > half { chunks.push(&gene_list[start..i]); start = i; used = 0; }
                used += t;
            }
            chunks.push(&gene_list[start..]);
            // a single chunk would re-enter with the same list: never recurse on it (judged whole below; the prompt pipeline reports truncation)
            if chunks.len() > 1 {
            let mut verdicts: std::collections::HashMap<String, (bool, usize)> = std::collections::HashMap::new(); // id → (any yes, no count)
            for ch in &chunks {
                for (id, yes) in Box::pin(self.compute_pathway_enrichment_llm_proposed(ch, pathways)).await {
                    let e = verdicts.entry(id).or_insert((false, 0));
                    if yes { e.0 = true; } else { e.1 += 1; }
                }
            }
            return verdicts.into_iter().filter_map(|(id, (any_yes, nos))| {
                if any_yes { Some((id, true)) } else if nos == chunks.len() { Some((id, false)) } else { None }
            }).collect();
        }
        }
        // one answer of the shape the prompt requests (12 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Pathway enrichment judgement.

Query gene list ({}):
{}

Pathways (with gene membership where known):
{list_json}

For EACH pathway answer whether the query genes are enriched in it (substantial overlap between the query genes and the pathway's genes,
or, where membership is not listed, the pathway's known genes). Answer yes or no only; give no score.

Return ONLY valid JSON array:
[{{"pathway_id": "id", "enriched": "yes" | "no"}}]"#,
                        gene_list.len(),
                        genes);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&pw_info, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < pathways.len() {
            let mut out = Box::pin(self.compute_pathway_enrichment_llm_proposed(gene_list, &pathways[..fit])).await;
            out.extend(Box::pin(self.compute_pathway_enrichment_llm_proposed(gene_list, &pathways[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&pw_info).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(pw_info.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || pathways.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if pathways.len() > 1 => {
                            let mid = pathways.len() / 2;
                            let mut both = Box::pin(self.compute_pathway_enrichment_llm_proposed(gene_list, &pathways[..mid])).await;
                            both.extend(Box::pin(self.compute_pathway_enrichment_llm_proposed(gene_list, &pathways[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                })
                    .into_iter()
                    .filter_map(|v| {
                        let id = v["pathway_id"].as_str()?.to_string();
                        // only an explicit yes / no counts; anything else is no answer (the pathway stays un-judged, never defaulted)
                        let yes = match v["enriched"].as_str().map(|x| x.trim().to_ascii_lowercase()) {
                            Some(x) if x == "yes" => true,
                            Some(x) if x == "no" => false,
                            _ => match v["enriched"].as_bool() { Some(b) => b, None => return None },
                        };
                        Some((id, yes))
                    })
                    .collect()
            }
            Err(_) => vec![],
        }
    }
}

fn map_bio_edge_str(s: &str) -> BiologyEdgeType {
    match s {
        "Activates"              => BiologyEdgeType::Activates,
        "Inhibits"               => BiologyEdgeType::Inhibits,
        "PathwayRegulatesProcess"=> BiologyEdgeType::PathwayRegulatesProcess,
        "MetabolizeVia"          => BiologyEdgeType::MetabolizeVia,
        "CatalyzedBy"            => BiologyEdgeType::CatalyzedBy,
        "UpstreamOf"             => BiologyEdgeType::UpstreamOf,
        "DownstreamOf"           => BiologyEdgeType::DownstreamOf,
        "DownstreamOf"           => BiologyEdgeType::DownstreamOf,
        "SubstrateOf"            => BiologyEdgeType::SubstrateOf,
        "ProductOf"              => BiologyEdgeType::ProductOf,
        "BoundTo"                => BiologyEdgeType::BoundTo,
        "Transcribes"            => BiologyEdgeType::Transcribes,
        "ExpressedIn"            => BiologyEdgeType::ExpressedIn,
        "MarkerOf"               => BiologyEdgeType::MarkerOf,
        "DrivesProcess"          => BiologyEdgeType::DrivesProcess,
        "InhibitsProcess"        => BiologyEdgeType::InhibitsProcess,
        "OccursIn"               => BiologyEdgeType::OccursIn,
        "Differentiates"         => BiologyEdgeType::Differentiates,
        "CommunicatesWith"       => BiologyEdgeType::CommunicatesWith,
        "LigandReceptorOf"       => BiologyEdgeType::LigandReceptorOf,
        "LocatedIn"              => BiologyEdgeType::LocatedIn,
        "AdjacentTo"             => BiologyEdgeType::AdjacentTo,
        "ComposedOf"             => BiologyEdgeType::ComposedOf,
        "AssociatedWith"         => BiologyEdgeType::AssociatedWith,
        "PathologyOf"            => BiologyEdgeType::PathologyOf,
        "RegulatesOrgan"         => BiologyEdgeType::RegulatesOrgan,
        "CausesDisease"          => BiologyEdgeType::CausesDisease,
        "AssociatedWithDisease"  => BiologyEdgeType::AssociatedWithDisease,
        "PhenotypeOf"            => BiologyEdgeType::PhenotypeOf,
        "DrugTargetedBy"         => BiologyEdgeType::DrugTargetedBy,
        "Predates"               => BiologyEdgeType::Predates,
        "Competes"               => BiologyEdgeType::Competes,
        "CoExistsWith"           => BiologyEdgeType::CoExistsWith,
        "GenomicSequenceIn"      => BiologyEdgeType::GenomicSequenceIn,
        "ChemistryOf"            => BiologyEdgeType::ChemistryOf,
        "MetabolicHeatIn"        => BiologyEdgeType::MetabolicHeatIn,
        "AcousticSignatureIn"    => BiologyEdgeType::AcousticSignatureIn,
        "VegetationSignalIn"     => BiologyEdgeType::VegetationSignalIn,
        "GeospatialLocation"     => BiologyEdgeType::GeospatialLocation,
        "Affects"                => BiologyEdgeType::Affects,
        "CausedBy"               => BiologyEdgeType::CausedBy,
        "Enables"                => BiologyEdgeType::Enables,
        "Prevents"               => BiologyEdgeType::Prevents,
        "TemporalPrecedes"       => BiologyEdgeType::TemporalPrecedes,
        "DerivedFrom"            => BiologyEdgeType::DerivedFrom,
        "PartOf"                 => BiologyEdgeType::PartOf,
        "FunctionalRole"         => BiologyEdgeType::FunctionalRole,
        "CorrelatesWith"         => BiologyEdgeType::CorrelatesWith,
        _                        => BiologyEdgeType::Affects,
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
/// Build + persist the pathway graph of one KGML file (2026-12-02). See the action's doc for the row → edge mapping.
async fn kgml_graph(executor: &PipelineExecutor, path: &str, project_id: u64, judge: bool) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let k = match kgml::parse(&text) { Ok(k) => k, Err(e) => return fail(format!("{path}: {e}")) };
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let mut next_node: u64 = 1;
    let mut next_edge: u64 = 1;
    let title = if k.title.is_empty() { k.name.clone() } else { k.title.clone() };
    let mut add_node = |nodes: &mut Vec<BiologyGraphNode>, node_type: BiologyNodeType, content: String, bio_id: String, keywords: Vec<String>| -> u64 {
        let id = next_node;
        next_node += 1;
        nodes.push(BiologyGraphNode {
            node_id: id, node_type, content, biological_id: Some(bio_id), organism: Some(k.org.clone()).filter(|o| !o.is_empty()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Kgml/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords, hotness_score: 0.0, ..Default::default()
        });
        id
    };
    let mut add_edge = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType, basis: serde_json::Value| -> u64 {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("kgml"));
        properties.insert("basis".to_string(), basis);
        edges.push(BiologyGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
        next_edge += 1;
        next_edge - 1
    };
    let root = add_node(&mut nodes, BiologyNodeType::BiologyScene, format!("KEGG pathway {title} [{}] org={}", k.name, k.org), k.name.clone(), vec!["biology".into(), "pathway".into(), title.to_lowercase()]);
    let words = |s: &str| -> Vec<String> { s.split(|c: char| c == ',' || c.is_whitespace()).map(|w| w.trim().trim_end_matches("...").to_lowercase()).filter(|w| !w.is_empty()).collect() };
    let mut by_entry: HashMap<String, u64> = HashMap::new();
    for e in &k.entries {
        let node_type = match e.etype.as_str() { "gene" | "ortholog" | "enzyme" => BiologyNodeType::GeneNode, "compound" => BiologyNodeType::MetaboliteNode, "map" => BiologyNodeType::PathwayNode, "group" => BiologyNodeType::ProteinInteractionNode, _ => BiologyNodeType::CrossModalRef };
        let label = e.label.clone().unwrap_or_else(|| e.name.clone());
        let id = add_node(&mut nodes, node_type, format!("{} {label} [{}]", e.etype, e.name), e.name.clone(), words(&label));
        by_entry.insert(e.id.clone(), id);
        add_edge(&mut edges, root, id, BiologyEdgeType::Contains, serde_json::json!("entry of the pathway"));
    }
    for e in k.entries.iter().filter(|e| !e.components.is_empty()) {
        let Some(&group) = by_entry.get(&e.id) else { continue };
        for c in &e.components { if let Some(&m) = by_entry.get(c) { add_edge(&mut edges, m, group, BiologyEdgeType::PartOf, serde_json::json!("group component")); } }
    }
    let mut unmapped: Vec<serde_json::Value> = Vec::new();
    // the signal-order nominations: (upstream edge, downstream edge, entry a, entry b, relation type, subtype names)
    let mut signal_order: Vec<(u64, u64, u64, u64, String, Vec<String>)> = Vec::new();
    for r in &k.relations {
        let (Some(&a), Some(&b)) = (by_entry.get(&r.entry1), by_entry.get(&r.entry2)) else { unmapped.push(serde_json::json!({ "entry1": r.entry1, "entry2": r.entry2, "type": r.rtype, "reason": "an endpoint is not an entry of this file" })); continue };
        let names: Vec<String> = r.subtypes.iter().map(|s| s.0.clone()).collect();
        let basis = serde_json::json!({ "relation": r.rtype, "subtypes": names });
        let mut mapped = false;
        if names.iter().any(|n| n == "activation" || n == "expression") { add_edge(&mut edges, a, b, BiologyEdgeType::Activates, basis.clone()); mapped = true; }
        if names.iter().any(|n| n == "inhibition" || n == "repression") { add_edge(&mut edges, a, b, BiologyEdgeType::Inhibits, basis.clone()); mapped = true; }
        if names.iter().any(|n| n == "binding/association") { add_edge(&mut edges, a, b, BiologyEdgeType::BoundTo, basis.clone()); mapped = true; }
        // a directed regulation (PPrel / GErel) states the signal order entry1 → entry2
        if (r.rtype == "PPrel" || r.rtype == "GErel") && names.iter().any(|n| matches!(n.as_str(), "activation" | "inhibition" | "expression" | "repression" | "phosphorylation" | "dephosphorylation")) {
            // 2026-12-25 (W1.3e): which of the two acts UPSTREAM of the other is read here from the relation's direction: a nomination. The two edges are written; with `judge`
            // each pair is asked below and the verdict goes on both edges, which stay whatever the verdict. Without it they say they were not judged.
            let mut order_basis = basis.clone();
            order_basis["signal_order_basis"] = serde_json::json!("read from the relation's direction (entry1 to entry2); not judged");
            let upstream_edge = add_edge(&mut edges, a, b, BiologyEdgeType::UpstreamOf, order_basis.clone());
            let downstream_edge = add_edge(&mut edges, b, a, BiologyEdgeType::DownstreamOf, order_basis);
            signal_order.push((upstream_edge, downstream_edge, a, b, r.rtype.clone(), names.clone()));
            mapped = true;
        }
        if !mapped { unmapped.push(serde_json::json!({ "entry1": r.entry1, "entry2": r.entry2, "type": r.rtype, "subtypes": names })); }
    }
    for rx in &k.reactions {
        let rn = add_node(&mut nodes, BiologyNodeType::MetabolicReactionNode, format!("Reaction {} ({})", rx.name, rx.rtype), rx.name.clone(), words(&rx.name));
        add_edge(&mut edges, root, rn, BiologyEdgeType::Contains, serde_json::json!("reaction of the pathway"));
        for (rows, etype) in [(&rx.substrates, BiologyEdgeType::SubstrateOf), (&rx.products, BiologyEdgeType::ProductOf)] {
            for (cid, cname) in rows {
                // the compound's entry node; a reaction may name a compound the file draws no entry for — it gets its own node, named as the row names it
                let c = match by_entry.get(cid) { Some(&c) => c, None => { let id = add_node(&mut nodes, BiologyNodeType::MetaboliteNode, format!("compound {cname}"), cname.clone(), words(cname)); by_entry.insert(cid.clone(), id); add_edge(&mut edges, root, id, BiologyEdgeType::Contains, serde_json::json!("compound named by a reaction")); id } };
                add_edge(&mut edges, c, rn, etype.clone(), serde_json::json!({ "reaction": rx.name }));
            }
        }
        // enzymes: gene entries whose `reaction` attribute names this reaction (space-separated list in KGML)
        let names: Vec<&str> = rx.name.split_whitespace().collect();
        for e in k.entries.iter().filter(|e| e.reaction.as_deref().map(|r| r.split_whitespace().any(|x| names.contains(&x))).unwrap_or(false) && e.etype != "map" && e.etype != "compound") {
            if let Some(&g) = by_entry.get(&e.id) { add_edge(&mut edges, rn, g, BiologyEdgeType::CatalyzedBy, serde_json::json!({ "reaction": rx.name })); }
        }
    }
    // 2026-12-25 (W1.3e): with `judge`, each signal-order nomination is asked with both entries and the relation as its context; the verdict goes on both of its edges
    if judge && !signal_order.is_empty() {
        let owned = executor.clone();
        let label_of = |id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| n.content.clone()).unwrap_or_default();
        let nominations: Vec<judge::Nomination> = signal_order.iter().enumerate().map(|(i, (_, _, a, b, rtype, names))| {
            let (from, to) = (label_of(*a), label_of(*b));
            judge::Nomination { id: i as u64, site: "biology:kgml_signal_order", nominated_by: "a directed KGML relation (PPrel or GErel with a regulation subtype): its direction read as the signal's order".to_string(),
                question: format!("KEGG pathway {title} (org {}): the file states a directed {rtype} from \"{from}\" to \"{to}\" with the subtype(s) {}. Does the first act UPSTREAM of the second in this pathway's signal flow (does the signal pass from it to the other)?", k.org, names.join(", ")) }
        }).collect();
        let ask = move |_site: &str, p: String| { let owned = owned.clone(); async move { owned.llm_zero_shot(&p, 20).await } };
        for (i, verdict, yes) in judge::judge_nominations(&nominations, ask).await {
            let (upstream_edge, downstream_edge) = (signal_order[i as usize].0, signal_order[i as usize].1);
            for eid in [upstream_edge, downstream_edge] {
                if let Some(e) = edges.iter_mut().find(|e| e.edge_id == eid) {
                    if let Some(b) = e.properties.get_mut("basis").and_then(|v| v.as_object_mut()) { b.remove("signal_order_basis"); }
                    e.properties.insert("judged".to_string(), serde_json::json!(yes));
                    e.properties.insert("judgement".to_string(), verdict.clone());
                }
            }
            if !yes { judge::record_unresolved("biology:kgml_signal_order", &format!("{title}: signal order of relation {i}"), &nominations[i as usize].question); }
        }
    }
    let counts = serde_json::json!({ "pathway": k.name, "title": title, "entries": k.entries.len(), "relations": k.relations.len(), "reactions": k.reactions.len(), "nodes": nodes.len(), "edges": edges.len(), "unmapped_relations": unmapped });
    let mut graph = BiologyGraph { graph_id, project_id, source_description: format!("KGML {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// Build + persist the graph of one SBML model (2026-12-02). See the action's doc.
async fn sbml_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let m = match sbml::parse(&text) { Ok(m) => m, Err(e) => return fail(format!("{path}: {e}")) };
    if m.species.is_empty() && m.reactions.is_empty() { return fail(format!("{path}: the model states no species and no reaction")); }
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let node = |nodes: &mut Vec<BiologyGraphNode>, node_type: BiologyNodeType, content: String, bio_id: String, keyword: String| -> u64 {
        let id = nodes.len() as u64 + 1;
        nodes.push(BiologyGraphNode {
            node_id: id, node_type, content, biological_id: Some(bio_id),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Sbml/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), keyword], hotness_score: 0.0, ..Default::default()
        });
        id
    };
    let edge = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("sbml"));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    };
    let title = if m.name.is_empty() { m.id.clone() } else { m.name.clone() };
    let root = node(&mut nodes, BiologyNodeType::BiologyScene, format!("SBML model {title}"), m.id.clone(), title.to_lowercase());
    let mut by_species: HashMap<String, u64> = HashMap::new();
    for sp in &m.species {
        let name = if sp.name.is_empty() { sp.id.clone() } else { sp.name.clone() };
        let id = node(&mut nodes, BiologyNodeType::MetaboliteNode, format!("Species {name} [{}] in {}", sp.id, sp.compartment), sp.id.clone(), name.to_lowercase());
        by_species.insert(sp.id.clone(), id);
        edge(&mut edges, root, id, BiologyEdgeType::Contains);
    }
    let mut unmapped: Vec<serde_json::Value> = Vec::new();
    for r in &m.reactions {
        let name = if r.name.is_empty() { r.id.clone() } else { r.name.clone() };
        let rn = node(&mut nodes, BiologyNodeType::MetabolicReactionNode, format!("Reaction {name} [{}]", r.id), r.id.clone(), name.to_lowercase());
        edge(&mut edges, root, rn, BiologyEdgeType::Contains);
        for s in &r.reactants { match by_species.get(s) { Some(&sn) => edge(&mut edges, sn, rn, BiologyEdgeType::SubstrateOf), None => unmapped.push(serde_json::json!({ "reaction": r.id, "species": s, "reason": "reactant not in listOfSpecies" })) } }
        for s in &r.products { match by_species.get(s) { Some(&sn) => edge(&mut edges, sn, rn, BiologyEdgeType::ProductOf), None => unmapped.push(serde_json::json!({ "reaction": r.id, "species": s, "reason": "product not in listOfSpecies" })) } }
        for (s, sbo) in &r.modifiers {
            let Some(&sn) = by_species.get(s) else { unmapped.push(serde_json::json!({ "reaction": r.id, "species": s, "reason": "modifier not in listOfSpecies" })); continue };
            match sbml::role(sbo) {
                sbml::Role::Catalyst => edge(&mut edges, rn, sn, BiologyEdgeType::CatalyzedBy),
                sbml::Role::Inhibitor => edge(&mut edges, sn, rn, BiologyEdgeType::Inhibits),
                sbml::Role::Other => unmapped.push(serde_json::json!({ "reaction": r.id, "species": s, "sboTerm": sbo, "reason": "the modifier states no catalyst / inhibitor role" })),
            }
        }
    }
    let counts = serde_json::json!({ "model": title, "species": m.species.len(), "reactions": m.reactions.len(), "nodes": nodes.len(), "edges": edges.len(), "unmapped_modifiers": unmapped });
    let mut graph = BiologyGraph { graph_id, project_id, source_description: format!("SBML {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// Build + persist the graph of one GMT file (2026-12-02): set membership as the file states it.
async fn gmt_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let (sets, unread) = gmt::parse(&text);
    if sets.is_empty() { return fail(format!("{path}: no gene set could be read ({} unreadable lines)", unread.len())); }
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let node = |nodes: &mut Vec<BiologyGraphNode>, node_type: BiologyNodeType, content: String, bio_id: String| -> u64 {
        let id = nodes.len() as u64 + 1;
        nodes.push(BiologyGraphNode {
            node_id: id, node_type, content, keywords: vec!["biology".into(), bio_id.to_lowercase()], biological_id: Some(bio_id),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Gmt/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, hotness_score: 0.0, ..Default::default()
        });
        id
    };
    let edge = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType, line: usize| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("gmt"));
        properties.insert("line".to_string(), serde_json::json!(line));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    };
    let root = node(&mut nodes, BiologyNodeType::BiologyScene, format!("Gene sets from {path}"), "gene_sets".to_string());
    let mut genes: HashMap<String, u64> = HashMap::new();
    for set in &sets {
        let sn = node(&mut nodes, BiologyNodeType::PathwayNode, format!("Gene set {} — {}", set.name, set.description), set.name.clone());
        edge(&mut edges, root, sn, BiologyEdgeType::Contains, set.line);
        for g in &set.genes {
            let gn = match genes.get(g) {
                Some(&id) => id,
                None => { let id = node(&mut nodes, BiologyNodeType::GeneNode, format!("Gene {g}"), g.clone()); genes.insert(g.clone(), id); edge(&mut edges, root, id, BiologyEdgeType::Contains, set.line); id }
            };
            edge(&mut edges, gn, sn, BiologyEdgeType::PartOf, set.line);
        }
    }
    let counts = serde_json::json!({ "gene_sets": sets.len(), "genes": genes.len(), "nodes": nodes.len(), "edges": edges.len(), "unread_lines": unread.iter().map(|(l, why)| serde_json::json!({ "line": l, "reason": why })).collect::<Vec<_>>() });
    let mut graph = BiologyGraph { graph_id, project_id, source_description: format!("GMT {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// Shared by the table readers: a root scene node, typed nodes, edges with the file as their source, then save + persist.
fn finish_table_graph(executor: &PipelineExecutor, graph_id: u64, project_id: u64, source: String, nodes: Vec<BiologyGraphNode>, edges: Vec<BiologyGraphEdge>, root: u64, counts: serde_json::Value) -> impl std::future::Future<Output = BiologyModalityOutput> {
    let mut graph = BiologyGraph { graph_id, project_id, source_description: source, nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), ..Default::default() };
    let save = executor.save_graph(&graph);
    async move {
        let mut save_errors: Vec<String> = Vec::new();
        if let Err(e) = save { save_errors.push(format!("created: {e}")); }
        if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
        BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
    }
}

/// Build + persist the graph of one peak file (2026-12-14): a node per peak, an edge per overlapping pair.
async fn peaks_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match peaks::read_text(path) { Ok(t) => t, Err(e) => return fail(e) };
    let (list, unread) = peaks::parse(&text);
    if list.is_empty() { return fail(format!("{path}: no peak could be read ({} unreadable lines)", unread.len())); }
    let graph_id = executor.generate_id();
    let shown = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_else(|| "not stated".into());
    let mut nodes: Vec<BiologyGraphNode> = Vec::with_capacity(list.len() + 1);
    nodes.push(BiologyGraphNode { node_id: 1, node_type: BiologyNodeType::BiologyScene, content: format!("Peaks from {path}: {} peaks on {} chromosomes", list.len(), list.iter().map(|p| p.chrom.as_str()).collect::<std::collections::BTreeSet<_>>().len()),
        materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Peaks/1", project_id, graph_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), "peaks".into()], ..Default::default() });
    for (i, p) in list.iter().enumerate() {
        let id = i as u64 + 2;
        nodes.push(BiologyGraphNode { node_id: id, node_type: BiologyNodeType::RegulatoryElementNode,
            content: format!("Peak {}:{}-{} width {} score {} signal {} p {} q {} summit {} strand {}", p.chrom, p.start, p.end, p.end - p.start, shown(p.score), shown(p.signal), shown(p.p_value), shown(p.q_value),
                p.summit.map(|s| s.to_string()).unwrap_or_else(|| "not stated".into()), p.strand.map(|c| c.to_string()).unwrap_or_else(|| "not stated".into())),
            biological_id: Some(format!("{}:{}-{}", p.chrom, p.start, p.end)), expression_level: p.signal,
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Peaks/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), "peak".into(), p.chrom.to_lowercase()], ..Default::default() });
    }
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let mk = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType, basis: &str| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("peak file"));
        properties.insert("basis".to_string(), serde_json::json!(basis));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    };
    for i in 0..list.len() { mk(&mut edges, 1, i as u64 + 2, BiologyEdgeType::Contains, "line of the file"); }
    let pairs = peaks::overlaps(&list);
    for (a, b) in &pairs { mk(&mut edges, *a as u64 + 2, *b as u64 + 2, BiologyEdgeType::AssociatedWith, "coordinates overlap"); }
    let counts = serde_json::json!({ "peaks": list.len(), "overlapping_pairs": pairs.len(), "nodes": nodes.len(), "edges": edges.len(), "unread_lines": unread.iter().map(|(l, why)| serde_json::json!({ "line": l, "reason": why })).collect::<Vec<_>>() });
    finish_table_graph(executor, graph_id, project_id, format!("peaks {path}"), nodes, edges, 1, counts).await
}

/// Build + persist the graph of one single-cell count matrix (2026-12-16): a scene node, a GeneNode per gene detected in any cell. Cells are NOT nodes (thousands of them are a series): per-cell total counts and
/// genes detected are carried as one array each on the result; the barcodes ride with them when `barcodes.tsv` is present. Listed gaps are reported, never dropped.
async fn scrna_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let m = match scrna::parse_mtx(&text) { Ok(m) => m, Err(e) => return fail(format!("{path}: {e}")) };
    let dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let side = |names: &[&str]| -> Option<Vec<Vec<String>>> { names.iter().find_map(|n| std::fs::read_to_string(dir.join(n)).ok()).map(|t| scrna::sidecar(&t)) };
    let feats = side(&["features.tsv", "genes.tsv"]); let barcodes = side(&["barcodes.tsv"]);
    let mut gaps = m.gaps.clone();
    if feats.is_none() { gaps.push("no features.tsv / genes.tsv beside the matrix (or it is gzip-compressed, which is not decoded here): genes are named by their row number".into()); }
    if barcodes.is_none() { gaps.push("no barcodes.tsv beside the matrix (or it is gzip-compressed): cells are named by their column number".into()); }
    let (gs, cs) = scrna::stats(&m); let summary = scrna::summary(&m);
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = vec![BiologyGraphNode { node_id: 1, node_type: BiologyNodeType::BiologyScene,
        content: format!("Single-cell matrix {path}: {} genes x {} cells, {} entries, density {:.6}, total counts {}", m.genes, m.cells, m.entries.len(), summary["density"], summary["total_counts"]),
        materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/SingleCell/1", project_id, graph_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), "single-cell".into()], ..Default::default() }];
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    for (i, (cells_detected, total)) in gs.iter().enumerate() {
        if *cells_detected == 0 { continue; }
        let id = nodes.len() as u64 + 1;
        let (gid, gname) = feats.as_ref().and_then(|f| f.get(i)).map(|r| (r.first().cloned().unwrap_or_default(), r.get(1).cloned().unwrap_or_default())).unwrap_or_else(|| (format!("row {}", i + 1), String::new()));
        nodes.push(BiologyGraphNode { node_id: id, node_type: BiologyNodeType::GeneNode, content: format!("Gene {} {} detected in {} of {} cells, total counts {}", gid, gname, cells_detected, m.cells, total),
            biological_id: Some(if gname.is_empty() { gid } else { gname }), expression_level: Some(*total),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/SingleCell/{}", project_id, graph_id, id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), "gene".into()], ..Default::default() });
        let mut properties = HashMap::new(); properties.insert("basis".to_string(), serde_json::json!("a gene row of the matrix")); properties.insert("source".to_string(), serde_json::json!("single-cell matrix"));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: 1, to_node: id, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    }
    let counts = serde_json::json!({ "genes": m.genes, "cells": m.cells, "entries": m.entries.len(), "genes_detected": nodes.len() - 1, "summary": summary,
        "per_cell_total_counts": cs.iter().map(|x| x.1).collect::<Vec<_>>(), "per_cell_genes_detected": cs.iter().map(|x| x.0).collect::<Vec<_>>(),
        "barcodes": barcodes.map(|b| b.into_iter().map(|r| r.into_iter().next().unwrap_or_default()).collect::<Vec<_>>()), "gaps": gaps });
    finish_table_graph(executor, graph_id, project_id, format!("single-cell matrix {path}"), nodes, edges, 1, counts).await
}

/// Build + persist the graph of one metabolite assignment table (2026-12-14).
async fn metabolites_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let (rows, unread) = match metabolites::parse(&text) { Ok(r) => r, Err(e) => return fail(format!("{path}: {e}")) };
    if rows.is_empty() { return fail(format!("{path}: no metabolite row could be read ({} unreadable lines)", unread.len())); }
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = vec![BiologyGraphNode { node_id: 1, node_type: BiologyNodeType::BiologyScene, content: format!("Metabolites from {path}: {} rows", rows.len()),
        materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Metabolites/1", project_id, graph_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), "metabolites".into()], ..Default::default() }];
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    for r in &rows {
        let id = nodes.len() as u64 + 1;
        let get = |k: &str| r.fields.iter().find(|f| f.0 == k).map(|f| f.1.clone());
        let name = get("metabolite_identification").or_else(|| get("database_identifier")).unwrap_or_else(|| format!("row {}", r.line));
        let rest: Vec<String> = r.fields.iter().filter(|f| f.0 != "metabolite_identification").map(|f| format!("{}={}", f.0, f.1)).collect();
        let abundance: Vec<String> = r.abundances.iter().map(|a| format!("{}={}", a.0, a.1)).collect();
        let mut keywords = vec!["biology".into(), "metabolite".into(), name.to_lowercase()];
        if let Some(s) = get("smiles") { keywords.push(s); }
        nodes.push(BiologyGraphNode { node_id: id, node_type: BiologyNodeType::MetaboliteNode, content: format!("Metabolite {name}; {}; abundance: {}", rest.join("; "), if abundance.is_empty() { "none stated".into() } else { abundance.join(", ") }),
            biological_id: get("database_identifier").or(Some(name)), species_name: get("species"),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Metabolites/{}", project_id, graph_id, id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords, ..Default::default() });
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("metabolite table"));
        properties.insert("line".to_string(), serde_json::json!(r.line));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: 1, to_node: id, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    }
    let counts = serde_json::json!({ "metabolites": rows.len(), "nodes": nodes.len(), "edges": edges.len(), "unread_lines": unread.iter().map(|(l, why)| serde_json::json!({ "line": l, "reason": why })).collect::<Vec<_>>() });
    finish_table_graph(executor, graph_id, project_id, format!("metabolites {path}"), nodes, edges, 1, counts).await
}

/// Build + persist the graph of one BioPAX file (2026-12-02). See the action's doc.
async fn biopax_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> BiologyModalityOutput {
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let items = match biopax::parse(&text) { Ok(i) => i, Err(e) => return fail(format!("{path}: {e}")) };
    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let node = |nodes: &mut Vec<BiologyGraphNode>, node_type: BiologyNodeType, content: String, bio_id: String, keyword: String| -> u64 {
        let id = nodes.len() as u64 + 1;
        nodes.push(BiologyGraphNode {
            node_id: id, node_type, content, biological_id: Some(bio_id),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/BioPax/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), keyword], hotness_score: 0.0, ..Default::default()
        });
        id
    };
    let edge = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType, basis: &str| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("biopax"));
        properties.insert("basis".to_string(), serde_json::json!(basis));
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    };
    let root = node(&mut nodes, BiologyNodeType::BiologyScene, format!("BioPAX {path}"), "biopax".to_string(), "pathway".to_string());
    let mut by_id: HashMap<String, u64> = HashMap::new();
    for it in items.iter().filter(|i| !biopax::CONTROLS.contains(&i.class.as_str())) {
        let name = if it.name.is_empty() { it.id.clone() } else { it.name.clone() };
        let node_type = if it.class == "Pathway" { BiologyNodeType::PathwayNode }
            else if biopax::CONVERSIONS.contains(&it.class.as_str()) { BiologyNodeType::MetabolicReactionNode }
            else if it.class == "SmallMolecule" { BiologyNodeType::MetaboliteNode }
            else if it.class == "Complex" || biopax::INTERACTIONS.contains(&it.class.as_str()) { BiologyNodeType::ProteinInteractionNode }
            // 2026-12-25 (W1.3e): only a BioPAX `Gene` is a gene. A protein, an RNA, a DNA, a region or another physical entity is a stated class with no typed node of
            // its own (it was drawn as a gene); its stated class stays in the node's text.
            else if it.class == "Gene" { BiologyNodeType::GeneNode }
            else { BiologyNodeType::SuppliedRecord };
        let id = node(&mut nodes, node_type, format!("{} {name} [{}]", it.class, it.id), it.id.clone(), name.to_lowercase());
        by_id.insert(it.id.clone(), id);
        edge(&mut edges, root, id, BiologyEdgeType::Contains, "element of the file");
    }
    let mut unresolved: Vec<serde_json::Value> = Vec::new();
    let mut find = |id: &str, from: &str, why: &str, by_id: &HashMap<String, u64>| -> Option<u64> {
        let n = by_id.get(id).copied();
        if n.is_none() { unresolved.push(serde_json::json!({ "element": from, "reference": id, "role": why })); }
        n
    };
    for it in &items {
        if biopax::CONVERSIONS.contains(&it.class.as_str()) {
            let Some(&rn) = by_id.get(&it.id) else { continue };
            let (substrates, products) = if it.direction == "RIGHT-TO-LEFT" { (&it.right, &it.left) } else { (&it.left, &it.right) };
            for r in substrates { if let Some(n) = find(r, &it.id, "substrate", &by_id) { edge(&mut edges, n, rn, BiologyEdgeType::SubstrateOf, &it.direction); } }
            for r in products { if let Some(n) = find(r, &it.id, "product", &by_id) { edge(&mut edges, n, rn, BiologyEdgeType::ProductOf, &it.direction); } }
        }
        if !it.components.is_empty() {
            let Some(&whole) = by_id.get(&it.id) else { continue };
            for c in &it.components { if let Some(n) = by_id.get(c) { edge(&mut edges, *n, whole, BiologyEdgeType::PartOf, "component"); } }
        }
        if !it.participants.is_empty() {
            let Some(&interaction) = by_id.get(&it.id) else { continue };
            for p in &it.participants { if let Some(n) = find(p, &it.id, "participant", &by_id) { edge(&mut edges, n, interaction, BiologyEdgeType::PartOf, &it.class); } }
        }
    }
    let mut untyped_controls: Vec<String> = Vec::new();
    for it in items.iter().filter(|i| biopax::CONTROLS.contains(&i.class.as_str())) {
        for target in &it.controlled {
            let Some(t) = find(target, &it.id, "controlled", &by_id) else { continue };
            for c in &it.controller {
                let Some(c) = find(c, &it.id, "controller", &by_id) else { continue };
                if it.class == "Catalysis" { edge(&mut edges, t, c, BiologyEdgeType::CatalyzedBy, "Catalysis"); }
                else if it.control_type.starts_with("INHIBITION") { edge(&mut edges, c, t, BiologyEdgeType::Inhibits, &it.control_type); }
                else if it.control_type.starts_with("ACTIVATION") { edge(&mut edges, c, t, BiologyEdgeType::Activates, &it.control_type); }
                else { untyped_controls.push(it.id.clone()); }
            }
        }
    }
    let counts = serde_json::json!({ "elements": items.len(), "nodes": nodes.len(), "edges": edges.len(), "unresolved_references": unresolved, "controls_without_a_stated_type": untyped_controls });
    let mut graph = BiologyGraph { graph_id, project_id, source_description: format!("BioPAX {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// SPATIAL TRANSCRIPTOMICS (2026-12-11) — the measurement decides the graph and every number
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-11 (register: an echo — "a graph is built from the description; the measurement is not
/// read"). The old arm formatted `data.file_path`/`tissue`/`species` into a source description and
/// handed it to `create_graph`: a graph of words, with `spot_count`/`gene_count` never read. Now
/// the graph and every number come from the MEASUREMENT the input carries: one node per spot
/// (coordinates, total counts, every expressed gene with its count), one gene node per measured
/// gene (ExpressedIn edges carry the measured count), spatial domains found by deterministic
/// k-means over the spots' normalized expression, the spot neighbourhood graph (k nearest
/// neighbours or a radius — the rule the input states; none → k = 6, named), global Moran's I per
/// gene with its analytical expectation E[I] = −1/(N−1) and its analytical variance under the
/// normality assumption, the z-score, the two-sided normal-approximation p-value, an optional
/// seeded permutation p-value, Getis–Ord Gi* z-scores per spot for the genes the input names, and
/// the spatially variable genes ranked by |z|. The description fields stay the graph's source
/// text; no number comes from them. Without a measurement the action fails naming what it needs
/// instead of reporting an analysis built from words. Same shape as the other native builders
/// (kgml_graph / sbml_graph / gmt_graph / biopax_graph).
async fn spatial_tx_graph(executor: &PipelineExecutor, data: &SpatialTranscriptomicsData, measurement: &SpatialTxMeasurement, project_id: u64, judge: bool) -> BiologyModalityOutput {
    // 2026-12-25 (W1.3e): this graph is a creation, not a two-pass build: without `judge` a rule's claim says here that it was not judged
    let unjudged: Option<&str> = if judge { None } else { Some("not judged: the call did not ask for the judge (`judge` absent or false); the rule's claim stands as written") };
    let fail = |e: String| BiologyModalityOutput { success: false, error: Some(e), ..Default::default() };
    let (spots, bad_coords, bad_counts) = measured_spots(&measurement.spots);
    if spots.is_empty() {
        return fail(format!(
            "spatial transcriptomics analysis needs a measurement — `measurement.spots`, each spot with finite `x`/`y` coordinates and its per-gene `counts` — and none of the {} spot(s) the input carried could be used{}; `data` (file_path/tissue/species/declared counts) is kept as the source description only — a graph from its words alone is the echo this row closes — so NO analysis was performed and no graph was built",
            measurement.spots.len(),
            if bad_coords > 0 { format!(" ({bad_coords} dropped: non-finite coordinates)") } else { String::new() }));
    }
    let genes = measured_genes(&spots);
    let nb = resolve_neighbourhood(&spots, measurement.neighbourhood.as_ref());
    // the permutation request, as the input states it (None → the output says the normal approximation is all there is)
    let permutations: Option<(u32, u64)> = measurement.permutations.filter(|p| *p >= 1).map(|p| (p, measurement.permutation_seed.unwrap_or(20261211)));
    let permutation_json = match permutations {
        Some((count, seed)) => serde_json::json!({
            "count": count, "seed": seed,
            "seed_source": if measurement.permutation_seed.is_some() { "stated by the input" } else { "method default 20261211" },
            "rule": "two-sided: p = (1 + #{|I* − E[I]| ≥ |I − E[I]|}) / (1 + count), I* from a deterministic seeded SplitMix64 Fisher–Yates shuffle of the gene's count vector",
        }),
        None => serde_json::Value::Null,
    };
    let permutation_absent_reason = if permutations.is_none() {
        Some("the input does not ask for permutations (permutations absent or 0): only the two-sided normal-approximation p-value is stated".to_string())
    } else { None };

    // ── the statistics, for EVERY measured gene (no cut) ──
    let mut gene_rows: Vec<GeneSpatialStats> = Vec::new();
    for g in &genes {
        let x: Vec<f64> = spots.iter().map(|s| spot_count_at(s, g)).collect();
        gene_rows.push(gene_moran(&x, g, &nb.pairs, permutations));
    }

    // ── Getis–Ord Gi* for exactly the genes the input names ──
    let mut getis_rows: Vec<serde_json::Value> = Vec::new();
    let mut getis_absent: Vec<serde_json::Value> = Vec::new();
    let mut named_done: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for gene in &measurement.getis_ord_genes {
        if !named_done.insert(gene.clone()) { continue; } // a gene named twice is computed once
        if !genes.iter().any(|g| g == gene) {
            getis_absent.push(serde_json::json!({ "gene": gene, "reason": "no spot in the measurement carries a count for this gene" }));
            continue;
        }
        let x: Vec<f64> = spots.iter().map(|s| spot_count_at(s, gene)).collect();
        let (z, gene_reason) = getis_ord_star(&x, &nb.pairs);
        let per_spot: Vec<serde_json::Value> = spots.iter().enumerate().map(|(i, s)| {
            let reason = gene_reason.clone().or_else(|| if z[i].is_none() {
                Some("the Gi* denominator is 0 for this spot (its neighbourhood, itself included, covers every spot with equal weight), or the score is not finite".to_string())
            } else { None });
            let zv = z[i];
            serde_json::json!({
                "spot": s.label, "x": s.x, "y": s.y, "count": x[i],
                "gi_star_z": zv,
                "class": match zv { Some(v) if v >= 1.96 => "hot", Some(v) if v <= -1.96 => "cold", Some(_) => "not_significant", None => "undefined" },
                "reason": reason,
            })
        }).collect();
        getis_rows.push(serde_json::json!({ "gene": gene, "spots": per_spot }));
    }
    let getis_note = if measurement.getis_ord_genes.is_empty() { Some("the input names no genes: no Getis–Ord Gi* rows were computed".to_string()) } else { None };

    // ── spatial domains: deterministic k-means over the normalized expression ──
    let profiles = normalized_profiles(&spots, &genes);
    let (clusters, k_requested) = spatial_domain_clusters(&profiles, &spots);
    let domains: Vec<DomainInfo> = clusters.iter().map(|m| domain_info(m, &spots, &genes, &profiles)).collect();

    let graph_id = executor.generate_id();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let organism = (!data.species.is_empty()).then(|| data.species.clone());
    let add_node = |nodes: &mut Vec<BiologyGraphNode>, node_type: BiologyNodeType, content: String, bio_id: String, keywords: Vec<String>, location: Option<[f64; 2]>, gene_count: Option<u32>, expression_level: Option<f64>| -> u64 {
        let id = nodes.len() as u64 + 1;
        nodes.push(BiologyGraphNode {
            node_id: id, node_type, content, biological_id: Some(bio_id), organism: organism.clone(),
            scale: Some("tissue".into()), location, gene_count, expression_level,
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/SpatialTx/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords, hotness_score: 0.0,
            ..Default::default()
        });
        id
    };
    let add_edge = |edges: &mut Vec<BiologyGraphEdge>, from: u64, to: u64, edge_type: BiologyEdgeType, basis: String, extra: Option<(&str, serde_json::Value)>| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!("spatial_tx_measurement"));
        properties.insert("basis".to_string(), serde_json::json!(basis));
        if let Some((k, v)) = extra { properties.insert(k.to_string(), v); }
        edges.push(BiologyGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
    };

    // ── ROOT ──
    let root = add_node(&mut nodes, BiologyNodeType::BiologyScene,
        format!("SpatialTx [{}|{}] spots={} genes={} domains={} — every number from the measurement", data.tissue, data.species, spots.len(), genes.len(), domains.len()),
        "spatial_tx".to_string(),
        vec!["biology".into(), "spatial-transcriptomics".into(), data.tissue.to_lowercase(), data.species.to_lowercase()],
        None, None, None);

    // ── SPOT NODES ── one per measured spot: coordinates, total counts, and EVERY expressed gene with its count (no cut)
    let mut spot_nid: Vec<u64> = Vec::new();
    for s in &spots {
        let mut top: Vec<(String, f64)> = s.counts.iter().filter(|(_, v)| *v != 0.0).cloned().collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let expressed = top.len();
        let detail = top.iter().map(|(g, v)| format!("{g}={v}")).collect::<Vec<_>>().join(",");
        let id = add_node(&mut nodes, BiologyNodeType::SpatialSpotNode,
            format!("Spot {} [{}] x={:.4} y={:.4} total_counts={} genes_expressed={} {}", s.label, data.tissue, s.x, s.y, s.total, expressed, detail),
            s.label.clone(), vec!["spot".into(), s.label.to_lowercase()],
            Some([s.x, s.y]), Some(expressed as u32), if s.total.is_finite() { Some(s.total) } else { None });
        spot_nid.push(id);
        add_edge(&mut edges, root, id, BiologyEdgeType::Contains, "spot of the measured tissue section".into(), None);
    }

    // ── GENE NODES ── one per distinct measured gene
    let mut gene_nid: HashMap<String, u64> = HashMap::new();
    for g in &genes {
        let total: f64 = spots.iter().map(|s| spot_count_at(s, g)).sum();
        let spots_with = spots.iter().filter(|s| spot_count_at(s, g) != 0.0).count();
        let id = add_node(&mut nodes, BiologyNodeType::GeneNode,
            format!("Gene {g} — total counts {total} over {spots_with} spot(s) (measured)"),
            g.clone(), vec!["gene".into(), g.to_lowercase()],
            None, Some(spots_with as u32), if total.is_finite() { Some(total) } else { None });
        gene_nid.insert(g.clone(), id);
        add_edge(&mut edges, root, id, BiologyEdgeType::Contains, "gene measured in the spots".into(), None);
    }

    // ── EXPRESSION EDGES ── gene —ExpressedIn→ spot, one per measured nonzero count
    for (i, s) in spots.iter().enumerate() {
        for (g, v) in &s.counts {
            if *v == 0.0 { continue; }
            if let Some(&gn) = gene_nid.get(g) {
                add_edge(&mut edges, gn, spot_nid[i], BiologyEdgeType::ExpressedIn,
                    format!("the spot's measured count of {g} is {v}"), Some(("count", serde_json::json!(v))));
            }
        }
    }

    // ── NEIGHBOURHOOD EDGES ── the spatial weight matrix as undirected AdjacentTo edges
    for (a, b) in &nb.pairs {
        let d = spot_distance(&spots[*a], &spots[*b]);
        add_edge(&mut edges, spot_nid[*a], spot_nid[*b], BiologyEdgeType::AdjacentTo,
            format!("spatial neighbours per the {} rule ({})", nb.rule, nb.source), Some(("distance", serde_json::json!(d))));
    }

    // ── DOMAIN NODES ── one per cluster the k-means found, with its marker genes and its spots
    // 2026-12-25 (W1.3e): the clusters and their marker genes are what two RULES derive (k-means; a one-vs-rest comparison of means). Each is a nomination: with `judge` it is
    // asked below and the verdict goes beside it; without it the claim says it was not judged. The claims stay whatever the verdict.
    let mut domain_nominations: Vec<judge::Nomination> = Vec::new();
    let mut marker_nominations: Vec<judge::Nomination> = Vec::new();
    for (di, d) in domains.iter().enumerate() {
        let id = add_node(&mut nodes, BiologyNodeType::SpatialDomainNode,
            format!("Spatial domain {} [{}] — spots={} centroid=({:.4}, {:.4}) radius={:.4} markers={}", di, data.tissue, d.members.len(), d.cx, d.cy, d.radius, d.markers.join(",")),
            format!("spatial_domain_{di}"), vec!["spatial-domain".into(), format!("domain_{di}")],
            None, Some(d.expressed_genes.len() as u32), None);
        if let Some(n) = nodes.last_mut() {
            n.properties.insert("basis".to_string(), serde_json::json!(format!("k-means over total-count-normalized expression, k = {k_requested}")));
            if let Some(u) = unjudged { n.properties.insert("judgement".to_string(), serde_json::json!(u)); }
        }
        add_edge(&mut edges, root, id, BiologyEdgeType::Contains, "spatial domain found by clustering the measured expression".into(), None);
        for &m in &d.members {
            add_edge(&mut edges, spot_nid[m], id, BiologyEdgeType::PartOf,
                "k-means domain assignment (total-count-normalized expression, farthest-first seeding, ties by input order)".into(), None);
        }
        for g in &d.expressed_genes {
            if let Some(&gn) = gene_nid.get(g) {
                let mean: f64 = d.members.iter().map(|&i| spot_count_at(&spots[i], g)).sum::<f64>() / d.members.len() as f64;
                add_edge(&mut edges, gn, id, BiologyEdgeType::ExpressedIn,
                    format!("the gene is measured (nonzero) in at least one spot of the domain; mean count {mean:.4}"), Some(("mean_count", serde_json::json!(mean))));
            }
        }
        for g in &d.markers {
            if let Some(&gn) = gene_nid.get(g) {
                // the two means the rule compared, shown to the judge
                let (inside, outside) = genes.iter().position(|x| x == g).map(|gi| {
                    let (mut a, mut b) = (0.0f64, 0.0f64);
                    for (i, p) in profiles.iter().enumerate() { if d.members.contains(&i) { a += p[gi]; } else { b += p[gi]; } }
                    (a / d.members.len().max(1) as f64, b / profiles.len().saturating_sub(d.members.len()).max(1) as f64)
                }).unwrap_or((f64::NAN, f64::NAN));
                add_edge(&mut edges, gn, id, BiologyEdgeType::MarkerOf,
                    "marker: mean normalized expression inside the domain exceeds the mean outside it (one-vs-rest)".into(), unjudged.map(|u| ("judgement", serde_json::json!(u))));
                marker_nominations.push(judge::Nomination { id: edges.len() as u64, site: "biology:spatial_domain_marker", nominated_by: "mean normalized expression inside the domain exceeds the mean outside it (a one-vs-rest rule)".to_string(),
                    question: format!("Spatial transcriptomics of {} ({}): spatial domain {di} has {} spots. Gene {g}: its mean normalized expression is {inside:.4} inside the domain and {outside:.4} outside it. Is {g} a MARKER of this domain (a gene this domain expresses characteristically)?", data.tissue, data.species, d.members.len()) });
            }
        }
        domain_nominations.push(judge::Nomination { id, site: "biology:spatial_domain", nominated_by: "deterministic k-means over the spots' normalized expression (a rule's clustering)".to_string(),
            question: format!("Spatial transcriptomics of {} ({}): {} spots. Deterministic k-means with k = {k_requested} on total-count-normalized expression puts {} spots in one cluster (centroid {:.4}, {:.4}; radius {:.4}); its one-vs-rest marker genes: {}. Is this cluster ONE SPATIAL DOMAIN of the tissue (a coherent region of it), rather than an artefact of the clustering?", data.tissue, data.species, spots.len(), d.members.len(), d.cx, d.cy, d.radius, d.markers.join(", ")) });
    }
    if judge && (!domain_nominations.is_empty() || !marker_nominations.is_empty()) {
        let owned = executor.clone();
        let ask = move |_site: &str, p: String| { let owned = owned.clone(); async move { owned.llm_zero_shot(&p, 20).await } };
        for (id, verdict, yes) in judge::judge_nominations(&domain_nominations, ask.clone()).await {
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == id) {
                n.properties.insert("judged".to_string(), serde_json::json!(yes));
                n.properties.insert("judgement".to_string(), verdict);
            }
        }
        for (id, verdict, yes) in judge::judge_nominations(&marker_nominations, ask).await {
            let asked = marker_nominations.iter().find(|n| n.id == id).map(|n| n.question.as_str()).unwrap_or("");
            if let Some(e) = edges.iter_mut().find(|e| e.edge_id == id) {
                e.properties.insert("judged".to_string(), serde_json::json!(yes));
                e.properties.insert("judgement".to_string(), verdict);
            }
            if !yes { judge::record_unresolved("biology:spatial_domain_marker", &format!("marker edge {id}"), asked); }
        }
    }

    // ── the spatially variable genes: every gene with a computed z, |z| descending, ties by name — no cut ──
    let mut ranked: Vec<&GeneSpatialStats> = gene_rows.iter().filter(|r| r.z.is_some()).collect();
    ranked.sort_by(|a, b| b.z.unwrap_or(0.0).abs().total_cmp(&a.z.unwrap_or(0.0).abs()).then(a.gene.cmp(&b.gene)));
    let ranked_json: Vec<serde_json::Value> = ranked.iter().map(|r| serde_json::json!({
        "gene": r.gene, "abs_z": r.z.map(|z| z.abs()), "morans_i": r.morans_i, "expected": r.expected,
        "variance_normality": r.variance_normality, "z": r.z,
        "p_normal_two_sided": r.p_normal_two_sided, "p_permutation": r.p_permutation,
    })).collect();

    let counts = serde_json::json!({
        "basis": format!("every number here is computed from measurement.spots ({} kept of {} carried; coordinates and per-gene counts) — the description fields of `data` are kept as the graph's source text only and no number comes from them", spots.len(), measurement.spots.len()),
        "source": { "file_path": data.file_path, "tissue": data.tissue, "species": data.species,
            "declared": { "spot_count": data.spot_count, "gene_count": data.gene_count,
                "note": "declared metadata from the caller; read and reported, never used as a number",
                "against_the_measurement": if data.spot_count as usize != measurement.spots.len() {
                    Some(format!("the description declares {} spot(s); the measurement carries {}", data.spot_count, measurement.spots.len()))
                } else { None } } },
        "spots_kept": spots.len(),
        "spots_dropped_nonfinite_coordinates": bad_coords,
        "count_entries_dropped_nonfinite": bad_counts,
        "genes_measured": genes.len(),
        "neighbourhood": { "rule": nb.rule, "k_used": nb.k, "radius_used": nb.radius, "source": nb.source, "notes": nb.notes,
            "symmetrization": "union-symmetrized binary symmetric W, w_ii = 0", "undirected_pairs": nb.pairs.len(), "s0": 2.0 * nb.pairs.len() as f64 },
        "domains": { "method": "deterministic k-means on total-count-normalized expression (Euclidean); farthest-first seeding, ties by input order; Lloyd sweeps stop on a stable assignment or at 50 (a termination parameter, not a result cut)",
            "k_rule": "round(sqrt(N/2)) clamped to [1, N]", "k_requested": k_requested, "k_found": domains.len(),
            "spot_members": domains.iter().map(|d| d.members.len()).collect::<Vec<_>>() },
        "morans_i": { "definition": "I = (N/S0) · ΣiΣj w_ij (x_i − x̄)(x_j − x̄) / Σ(x_i − x̄)² with the binary symmetric neighbourhood W (Cliff & Ord 1973)",
            "expected": "E[I] = −1/(N−1) (analytical)",
            "variance": "analytical variance UNDER THE NORMALITY ASSUMPTION (Cliff & Ord 1973): [N((N²−3N+3)S1 − N·S2 + 3S0²) − b2((N²−N)S1 − 2N·S2 + 6S0²)] / [(N−1)(N−2)(N−3)S0²], S1 = ½ΣΣ(w_ij+w_ji)², S2 = Σi(row_i + col_i)², b2 = N·Σ(x−x̄)⁴/(Σ(x−x̄)²)²",
            "p_value": "two-sided NORMAL APPROXIMATION: p = erfc(|z|/√2), erfc by Abramowitz–Stegun 26.2.17" },
        "genes": gene_rows,
        "spatially_variable_genes": { "ranking": "every gene with a computed z-score, |z| descending, ties by gene name — no cut", "rows": ranked_json },
        "permutation_test": permutation_json,
        "permutation_test_absent_reason": permutation_absent_reason,
        "getis_ord": { "definition": "Gi* per spot: [Σj w_ij x_j − x̄ Σj w_ij] / [s·sqrt((N·Σj w_ij² − (Σj w_ij)²)/(N−1))], s = sqrt(Σ(x−x̄)²/N); the spot ITSELF is in its neighbourhood (the Gi* form; Getis & Ord 1992), weights 1",
            "classification": "hot = z ≥ 1.96, cold = z ≤ −1.96, else not_significant (two-sided 5% critical values)",
            "genes_note": getis_note, "genes": getis_rows, "genes_absent": getis_absent },
        "graph": { "nodes": nodes.len(), "edges": edges.len() },
    });
    let mut graph = BiologyGraph { graph_id, project_id, source_description: format!("SpatialTx {}", data.file_path), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_biology_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    BiologyModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// One measured spot kept for the computation. Non-finite coordinates and non-finite counts are
/// removed — each removal counted, never silent — because a non-finite value cannot enter a
/// mean or a distance. Negative counts are the caller's values and are kept as given.
#[derive(Debug, Clone)]
struct MeasuredSpot { label: String, x: f64, y: f64, /// the spot's per-gene counts, gene-name order
 counts: Vec<(String, f64)>, total: f64 }

/// Keeps the finite part of the measurement: (kept spots, spots dropped for non-finite coordinates, count entries dropped for non-finite values).
fn measured_spots(spots: &[SpatialSpotCounts]) -> (Vec<MeasuredSpot>, usize, usize) {
    let mut kept: Vec<MeasuredSpot> = Vec::new();
    let (mut bad_coords, mut bad_counts) = (0_usize, 0_usize);
    for (i, s) in spots.iter().enumerate() {
        if !s.x.is_finite() || !s.y.is_finite() { bad_coords += 1; continue; }
        let mut counts: Vec<(String, f64)> = Vec::new();
        for (g, c) in &s.counts {
            if c.is_finite() { counts.push((g.clone(), *c)); } else { bad_counts += 1; }
        }
        counts.sort_by(|a, b| a.0.cmp(&b.0)); // gene-name order (f64 has no Ord, so the sort is by name only)
        let total = counts.iter().map(|(_, c)| *c).sum();
        let label = s.barcode.clone().filter(|b| !b.trim().is_empty()).unwrap_or_else(|| format!("spot_{i}"));
        kept.push(MeasuredSpot { label, x: s.x, y: s.y, counts, total });
    }
    (kept, bad_coords, bad_counts)
}

/// The spot's measured count of one gene (0.0 where the gene is absent — a zero is a measurement too).
/// `counts` is gene-name sorted, so this is a binary search.
fn spot_count_at(s: &MeasuredSpot, gene: &str) -> f64 {
    match s.counts.binary_search_by(|(g, _)| g.as_str().cmp(gene)) { Ok(i) => s.counts[i].1, Err(_) => 0.0 }
}

/// Every distinct gene any kept spot carries, in name order — the statistics are computed for ALL of them.
fn measured_genes(spots: &[MeasuredSpot]) -> Vec<String> {
    let mut genes: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for s in spots { for (g, _) in &s.counts { genes.insert(g.clone()); } }
    genes.into_iter().collect()
}

fn spot_distance(a: &MeasuredSpot, b: &MeasuredSpot) -> f64 { ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt() }

/// The neighbourhood rule as resolved: the input's rule (or the method default k = 6, named), any
/// clamp note, and the undirected neighbour pairs it produces (union-symmetrized, w_ii = 0).
struct ResolvedNeighbourhood { rule: String, k: Option<usize>, radius: Option<f64>, source: String, notes: Vec<String>, pairs: Vec<(usize, usize)> }

fn resolve_neighbourhood(spots: &[MeasuredSpot], stated: Option<&SpatialNeighbourhood>) -> ResolvedNeighbourhood {
    let n = spots.len();
    let mut notes: Vec<String> = Vec::new();
    let (rule, k_stated, radius, source): (String, Option<usize>, Option<f64>, String) = match stated {
        Some(SpatialNeighbourhood::Knn { k }) => ("knn".to_string(), Some(*k), None, "stated by the input".to_string()),
        Some(SpatialNeighbourhood::Radius { radius }) if radius.is_finite() && *radius >= 0.0 => ("radius".to_string(), None, Some(*radius), "stated by the input".to_string()),
        Some(SpatialNeighbourhood::Radius { radius }) => {
            notes.push(format!("the stated radius {radius} is not a finite non-negative number; the method default k = 6 is used instead"));
            ("knn".to_string(), Some(6), None, "method default (the stated radius is not a finite non-negative number)".to_string())
        }
        None => ("knn".to_string(), Some(6), None, "method default (the input states no neighbourhood rule)".to_string()),
    };
    let pairs: Vec<(usize, usize)> = match radius {
        Some(r) => neighbourhood_pairs_radius(spots, r),
        None => {
            let max_k = n.saturating_sub(1);
            let k_used = if max_k == 0 { 0 } else { k_stated.unwrap_or(6).clamp(1, max_k) };
            if max_k == 0 { notes.push("a single spot has no other spot to neighbour".to_string()); }
            else if Some(k_used) != k_stated { notes.push(format!("k = {} is outside 1..={max_k}, the range a spot can have among {n} spot(s); k = {k_used} is used", k_stated.unwrap_or(6))); }
            neighbourhood_pairs_knn(spots, k_used)
        }
    };
    ResolvedNeighbourhood { rule, k: if radius.is_none() { Some(if n < 2 { 0 } else { k_stated.unwrap_or(6).clamp(1, n - 1) }) } else { None }, radius, source, notes, pairs }
}

/// k nearest neighbours per spot (ties by input order), union-symmetrized to undirected pairs (a < b), sorted.
fn neighbourhood_pairs_knn(spots: &[MeasuredSpot], k: usize) -> Vec<(usize, usize)> {
    let n = spots.len();
    if k == 0 || n < 2 { return Vec::new(); }
    let mut undirected: std::collections::BTreeSet<(usize, usize)> = std::collections::BTreeSet::new();
    for i in 0..n {
        let mut cand: Vec<usize> = (0..n).filter(|&j| j != i).collect();
        cand.sort_by(|&a, &b| spot_distance(&spots[i], &spots[a]).total_cmp(&spot_distance(&spots[i], &spots[b])).then(a.cmp(&b)));
        for &j in cand.iter().take(k) { undirected.insert((i.min(j), i.max(j))); }
    }
    undirected.into_iter().collect()
}

/// every other spot within `radius` (inclusive), as sorted undirected pairs (a < b).
fn neighbourhood_pairs_radius(spots: &[MeasuredSpot], radius: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for i in 0..spots.len() {
        for j in (i + 1)..spots.len() {
            if spot_distance(&spots[i], &spots[j]) <= radius { out.push((i, j)); }
        }
    }
    out
}

/// Global Moran's I of one gene over the kept spots: I = (N / S0) · Σi Σj w_ij (x_i − x̄)(x_j − x̄) / Σ(x_i − x̄)²
/// with the binary symmetric weight matrix (Cliff & Ord 1973). Callers guard S0 = 0 and Σ(x−x̄)² = 0.
fn morans_i_value(x: &[f64], mean: f64, den: f64, pairs: &[(usize, usize)]) -> f64 {
    let mut num = 0.0;
    for &(a, b) in pairs { num += (x[a] - mean) * (x[b] - mean); }
    let s0 = 2.0 * pairs.len() as f64; // each undirected pair stands for both ordered weights
    (x.len() as f64 / s0) * (2.0 * num) / den
}

/// Everything the output states about one gene's global spatial autocorrelation. Every absent
/// piece carries its reason in `absent` ("field: why").
#[derive(Debug, Clone, Serialize)]
struct GeneSpatialStats {
    gene: String,
    spots: usize,
    total_counts: f64,
    mean: f64,
    morans_i: Option<f64>,
    expected: Option<f64>,
    variance_normality: Option<f64>,
    z: Option<f64>,
    p_normal_two_sided: Option<f64>,
    p_permutation: Option<f64>,
    absent: Vec<String>,
}

/// Moran's I with its analytical expectation E[I] = −1/(N−1), its analytical variance UNDER THE
/// NORMALITY ASSUMPTION (Cliff & Ord 1973), the z-score, the two-sided normal-approximation
/// p-value, and — when the input asks for it — the seeded permutation p-value.
fn gene_moran(x: &[f64], gene: &str, pairs: &[(usize, usize)], permutations: Option<(u32, u64)>) -> GeneSpatialStats {
    let n = x.len();
    let mean = x.iter().sum::<f64>() / n.max(1) as f64;
    let den: f64 = x.iter().map(|v| (v - mean).powi(2)).sum();
    let mut out = GeneSpatialStats {
        gene: gene.to_string(), spots: n, total_counts: x.iter().sum(), mean,
        morans_i: None, expected: None, variance_normality: None,
        z: None, p_normal_two_sided: None, p_permutation: None, absent: Vec::new(),
    };
    if n < 2 {
        out.absent.push("expected: E[I] = −1/(N−1) is undefined at N = 1".to_string());
        out.absent.push("morans_i: one spot carries no spatial information".to_string());
        return out;
    }
    out.expected = Some(-1.0 / (n as f64 - 1.0));
    if den <= 0.0 {
        out.absent.push("morans_i: the gene is constant across the spots (Σ(x−x̄)² = 0): I is 0/0".to_string());
        out.absent.push("z and p: no I to standardize".to_string());
        return out;
    }
    if pairs.is_empty() {
        out.absent.push("morans_i: the neighbourhood graph has no edges (S0 = 0): I is 0/0".to_string());
        out.absent.push("z and p: no I to standardize".to_string());
        return out;
    }
    let i_val = morans_i_value(x, mean, den, pairs);
    if !i_val.is_finite() {
        out.absent.push("morans_i: the computed value is not finite (the counts overflow the arithmetic)".to_string());
        return out;
    }
    out.morans_i = Some(i_val);
    // the permutation p-value first: it needs only I, so it is stated even where the analytical variance is not
    if let Some((count, seed)) = permutations {
        if count >= 1 {
            out.p_permutation = Some(permutation_p_value(x, mean, den, pairs, count, seed, i_val, out.expected.unwrap_or(0.0)));
        }
    }
    // the analytical variance under normality (Cliff & Ord 1973) — its (N−1)(N−2)(N−3) denominator needs N ≥ 4
    if n < 4 {
        out.absent.push("variance_normality: the analytical variance under normality needs N ≥ 4 (its (N−1)(N−2)(N−3) denominator is 0)".to_string());
        out.absent.push("z and p_normal_two_sided: no variance to standardize with".to_string());
        return out;
    }
    let s0 = 2.0 * pairs.len() as f64;
    let s1 = 4.0 * pairs.len() as f64; // ½ΣΣ(w_ij + w_ji)² for the symmetric binary W
    let mut deg = vec![0.0_f64; n];
    for &(a, b) in pairs { deg[a] += 1.0; deg[b] += 1.0; }
    let s2: f64 = deg.iter().map(|k| 4.0 * k * k).sum(); // Σ(row + col)², row sum = col sum = degree
    let b2 = n as f64 * x.iter().map(|v| (v - mean).powi(4)).sum::<f64>() / (den * den);
    let num = n as f64 * (((n * n - 3 * n + 3) as f64) * s1 - n as f64 * s2 + 3.0 * s0 * s0)
        - b2 * (((n * n - n) as f64) * s1 - 2.0 * n as f64 * s2 + 6.0 * s0 * s0);
    let var = num / (((n - 1) * (n - 2) * (n - 3)) as f64 * s0 * s0); // positive denominator for n ≥ 4 with pairs non-empty
    out.variance_normality = if var.is_finite() { Some(var) } else { None };
    if !var.is_finite() {
        out.absent.push("variance_normality: the computed variance is not finite".to_string());
        out.absent.push("z and p_normal_two_sided: no usable variance".to_string());
        return out;
    }
    if var <= 0.0 {
        out.absent.push("z: the analytical variance is not positive (degenerate neighbourhood)".to_string());
        out.absent.push("p_normal_two_sided: no z-score".to_string());
        return out;
    }
    let z = (i_val - out.expected.unwrap_or(0.0)) / var.sqrt();
    if !z.is_finite() {
        out.absent.push("z: the z-score is not finite".to_string());
        out.absent.push("p_normal_two_sided: no z-score".to_string());
        return out;
    }
    out.z = Some(z);
    out.p_normal_two_sided = Some(normal_two_sided_p(z));
    out
}

/// SplitMix64 — a small deterministic PRNG; used only to fix the permutation order (the seed is stated in the output).
fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The seeded permutation p-value: `count` deterministic Fisher–Yates shuffles of the gene's count
/// vector (the neighbourhood W and the mean are permutation-invariant), two-sided
/// p = (1 + #{|I* − E[I]| ≥ |I − E[I]|}) / (1 + count).
fn permutation_p_value(x: &[f64], mean: f64, den: f64, pairs: &[(usize, usize)], count: u32, seed: u64, observed: f64, expected: f64) -> f64 {
    let n = x.len();
    let mut state = seed;
    let mut y: Vec<f64> = x.to_vec();
    let mut extreme = 0_u32;
    let obs = (observed - expected).abs();
    // an arrangement as far from E[I] as the observed one counts. The comparison carries a tolerance
    // relative to that distance, so a tie is decided by the arithmetic and not by a rounding
    // difference in the last digit of I (2026-12-12: two arrangements both at |I − E[I]| = 2/3 were
    // being told apart by 1.6e-16).
    let tol = 1e-12 * obs.abs().max(1.0);
    for _ in 0..count {
        for i in (1..n).rev() {
            let j = (next_random(&mut state) % (i as u64 + 1)) as usize;
            y.swap(i, j);
        }
        let i_star = morans_i_value(&y, mean, den, pairs);
        if i_star.is_finite() && (i_star - expected).abs() >= obs - tol { extreme += 1; }
    }
    (1.0 + extreme as f64) / (1.0 + count as f64)
}

/// erfc(x) for x ≥ 0 — Abramowitz & Stegun 26.2.17 in the complementary form (|error| < 1.5·10⁻⁷).
fn erfc_nonneg(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t * (0.254_829_592 + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    poly * (-x * x).exp()
}

/// the two-sided NORMAL-APPROXIMATION p-value of a z-score: p = erfc(|z|/√2).
fn normal_two_sided_p(z: f64) -> f64 { erfc_nonneg(z.abs() / std::f64::consts::SQRT_2) }

/// Getis–Ord Gi* per spot for one gene: z_i = [Σj w_ij x_j − x̄ Σj w_ij] / [s · sqrt((N·Σj w_ij² − (Σj w_ij)²)/(N−1))],
/// s = sqrt(Σ(x−x̄)²/N) (Getis & Ord 1992). The spot ITSELF is in its neighbourhood with weight 1 —
/// that is what makes it Gi* rather than Gi. Returns (per-spot z, gene-level reason); a spot whose
/// score is 0/0 carries None.
fn getis_ord_star(x: &[f64], pairs: &[(usize, usize)]) -> (Vec<Option<f64>>, Option<String>) {
    let n = x.len();
    if n < 2 { return (vec![None; n], Some("N = 1: the Gi* denominator divides by N − 1 = 0".to_string())); }
    let mean = x.iter().sum::<f64>() / n as f64;
    let den: f64 = x.iter().map(|v| (v - mean).powi(2)).sum();
    if den <= 0.0 { return (vec![None; n], Some("the gene is constant across the spots: Gi* is 0/0".to_string())); }
    let s = (den / n as f64).sqrt();
    let mut nbr: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in pairs { nbr[a].push(b); nbr[b].push(a); }
    let mut out: Vec<Option<f64>> = Vec::with_capacity(n);
    for (i, xi) in x.iter().enumerate() {
        let mut sum_w = 1.0_f64; let mut sum_w2 = 1.0_f64; let mut sum_wx = *xi; // the spot itself, weight 1
        for &j in &nbr[i] { sum_w += 1.0; sum_w2 += 1.0; sum_wx += x[j]; }
        let inner = (n as f64 * sum_w2 - sum_w * sum_w) / (n as f64 - 1.0);
        let denom = s * inner.sqrt();
        if !(inner > 0.0) || !(denom > 0.0) { out.push(None); continue; }
        let z = (sum_wx - mean * sum_w) / denom;
        if z.is_finite() { out.push(Some(z)); } else { out.push(None); }
    }
    (out, None)
}

/// total-count-normalized expression per spot (a spot with total 0 stays the zero vector).
fn normalized_profiles(spots: &[MeasuredSpot], genes: &[String]) -> Vec<Vec<f64>> {
    spots.iter().map(|s| {
        let t = if s.total > 0.0 { s.total } else { 1.0 };
        genes.iter().map(|g| spot_count_at(s, g) / t).collect()
    }).collect()
}

/// one found domain: member spot indices, centroid, radius, expressed genes, marker genes
/// (mean normalized expression inside exceeds the mean outside, one-vs-rest; every marker listed).
#[derive(Debug, Clone)]
struct DomainInfo { members: Vec<usize>, cx: f64, cy: f64, radius: f64, markers: Vec<String>, expressed_genes: Vec<String> }

fn domain_info(members: &[usize], spots: &[MeasuredSpot], genes: &[String], profiles: &[Vec<f64>]) -> DomainInfo {
    let n = members.len() as f64;
    let cx = members.iter().map(|&i| spots[i].x).sum::<f64>() / n;
    let cy = members.iter().map(|&i| spots[i].y).sum::<f64>() / n;
    let radius = members.iter().map(|&i| ((spots[i].x - cx).powi(2) + (spots[i].y - cy).powi(2)).sqrt()).fold(0.0_f64, f64::max);
    let mut markers = Vec::new();
    let mut expressed = Vec::new();
    for (gi, g) in genes.iter().enumerate() {
        let mut inside = 0.0_f64; let mut inside_n = 0.0_f64; let mut outside = 0.0_f64; let mut outside_n = 0.0_f64; let mut any = false;
        for (i, p) in profiles.iter().enumerate() {
            if p[gi] != 0.0 { any = true; }
            if members.contains(&i) { inside += p[gi]; inside_n += 1.0; } else { outside += p[gi]; outside_n += 1.0; }
        }
        if any { expressed.push(g.clone()); }
        let mean_in = if inside_n > 0.0 { inside / inside_n } else { 0.0 };
        let mean_out = if outside_n > 0.0 { outside / outside_n } else { 0.0 };
        if any && mean_in > mean_out { markers.push(g.clone()); }
    }
    DomainInfo { members: members.to_vec(), cx, cy, radius, markers, expressed_genes: expressed }
}

/// Spatial domains: deterministic k-means over the normalized expression (Euclidean), no
/// randomness. k = round(sqrt(N/2)) clamped to [1, N] (the rule is named in the output). Centers
/// are seeded by farthest-first traversal (first center = the spot with the highest total counts;
/// every tie breaks to the lowest input index). Lloyd sweeps stop when the assignment stops
/// changing or after 50 sweeps (a termination parameter, not a result cut); empty clusters are
/// dropped and the output reports the actual count.
fn spatial_domain_clusters(profiles: &[Vec<f64>], spots: &[MeasuredSpot]) -> (Vec<Vec<usize>>, usize) {
    let n = spots.len();
    if n == 0 { return (Vec::new(), 0); }
    let k_req = if n < 2 { 1 } else { ((n as f64 / 2.0).sqrt().round() as usize).clamp(1, n) };
    let first = (1..n).fold(0_usize, |best, i| if spots[i].total > spots[best].total { i } else { best });
    let mut centers: Vec<usize> = vec![first];
    while centers.len() < k_req {
        let mut best = usize::MAX;
        let mut best_d = -1.0_f64;
        for i in 0..n {
            if centers.contains(&i) { continue; }
            let dmin = centers.iter().map(|&c| profiles[i].iter().zip(profiles[c].iter()).map(|(u, v)| (u - v) * (u - v)).sum::<f64>()).fold(f64::INFINITY, f64::min);
            if dmin > best_d { best_d = dmin; best = i; }
        }
        if best == usize::MAX { break; }
        centers.push(best);
    }
    let mut centroids: Vec<Vec<f64>> = centers.iter().map(|&c| profiles[c].clone()).collect();
    let mut assign = vec![0_usize; n];
    for _sweep in 0..50 {
        let mut changed = false;
        for (i, p) in profiles.iter().enumerate() {
            let mut best_ci = 0_usize;
            let mut best_d = f64::INFINITY;
            for (ci, c) in centroids.iter().enumerate() {
                let d: f64 = c.iter().zip(p.iter()).map(|(u, v)| (u - v) * (u - v)).sum();
                if d < best_d { best_d = d; best_ci = ci; }
            }
            if assign[i] != best_ci { assign[i] = best_ci; changed = true; }
        }
        if !changed { break; }
        for (ci, c) in centroids.iter_mut().enumerate() {
            let members: Vec<usize> = (0..n).filter(|&i| assign[i] == ci).collect();
            if members.is_empty() { continue; }
            for v in c.iter_mut() { *v = 0.0; }
            for &i in &members { for (dim, val) in profiles[i].iter().enumerate() { c[dim] += val; } }
            for v in c.iter_mut() { *v /= members.len() as f64; }
        }
    }
    let mut clusters: Vec<Vec<usize>> = vec![Vec::new(); centroids.len()];
    for (i, a) in assign.iter().enumerate() { clusters[*a].push(i); }
    clusters.retain(|c| !c.is_empty());
    (clusters, k_req)
}

async fn persist_biology_graph(graph: &mut BiologyGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("biology".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Biology graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Biology", "created_at": now,
                "updated_at": now, "provenance": "biology-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["biology"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/biology_{}.json", new_id);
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
async fn create_graph(executor: &PipelineExecutor, analysis: BiologyAnalysisResult, project_id: u64, run_judge: bool) -> BiologyModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("biology", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<BiologyModalityOutput, String> {
    let pending = graph_enrich::read_pending("biology", graph_id)?;
    if !judge {
        return Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let BiologyModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<BiologyModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a BiologyModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("biology", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: BiologyAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> BiologyModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the interactions whose type the source does not state, as the analysis arrives (before any judged fill). Their edge is the one the judged pass may type.
    let eco_unstated: std::collections::HashSet<u64> = analysis.ecological_interactions.iter().filter(|ei| matches!(ei.interaction_type, EcologicalInteractionType::Unknown)).map(|ei| ei.interaction_id).collect();
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("biology:metabolite_class_fill", &mut analysis.metabolites, "metabolite_class", &["AminoAcid", "Lipid", "Carbohydrate", "Nucleotide", "Vitamin", "Hormone", "Neurotransmitter", "SecondaryMetabolite", "Xenobiotic"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:functional_state_fill", &mut analysis.cell_types, "functional_state", &["Quiescent", "Activated", "Proliferating", "Apoptotic", "Senescent", "Differentiated", "Stem", "Progenitor", "Transitioning"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:process_type_fill", &mut analysis.cellular_processes, "process_type", &["Proliferation", "Apoptosis", "Differentiation", "Migration", "Metabolism", "Secretion", "Endocytosis", "Transcription", "Translation", "DNARepair", "CellCycle", "Autophagy", "Senescence", "Signaling", "Adhesion", "ImmuneResponse", "InflammatoryResponse"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:tissue_type_fill", &mut analysis.tissues, "tissue_type", &["Epithelial", "Connective", "Muscle", "Nervous", "Lymphoid", "Adipose", "Bone", "Cartilage", "Vascular", "Glandular", "Reproductive"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:vascularity_fill", &mut analysis.tissue_compartments, "vascularity", &["Avascular", "Vascular", "Highly_Vascular"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:feature_class_fill", &mut analysis.histology_features, "feature_class", &["Infiltrate", "Fibrosis", "Necrosis", "Steatosis", "Hyperplasia", "Dysplasia", "Neoplasm", "Inflammation", "VascularChange", "NuclearAbnormality", "CellularAtypia"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:organ_system_fill", &mut analysis.organs, "organ_system", &["Cardiovascular", "Respiratory", "Digestive", "Nervous", "Endocrine", "Immune", "Musculoskeletal", "Reproductive", "Renal", "Integumentary", "Lymphatic"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:system_type_fill", &mut analysis.organ_systems, "system_type", &["Cardiovascular", "Respiratory", "Digestive", "Nervous", "Endocrine", "Immune", "Musculoskeletal", "Reproductive", "Renal", "Integumentary", "Lymphatic"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:phenotype_class_fill", &mut analysis.organism_phenotypes, "phenotype_class", &["Morphological", "Behavioral", "Metabolic", "Immunological", "Neurological", "Cardiovascular", "Reproductive", "Growth", "Lifespan"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:disease_type_fill", &mut analysis.disease_associations, "disease_type", &["Mendelian", "Complex", "Infectious", "Autoimmune", "Neoplastic", "Metabolic", "Neurodegenerative", "Cardiovascular", "Inflammatory"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:interaction_type_fill", &mut analysis.drug_targets, "interaction_type", &["Inhibitor", "Activator", "Antagonist", "Agonist", "Substrate", "Modulator", "Binder"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:interaction_type_fill", &mut analysis.ecological_interactions, "interaction_type", &["Predation", "Parasitism", "Competition", "Mutualism", "Commensalism", "Amensalism", "Herbivory", "Pollination", "Decomposition"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:habitat_type_fill", &mut analysis.habitat_features, "habitat_type", &["TropicalRainforest", "TemperateForest", "Grassland", "Desert", "Wetland", "Coral_Reef", "Open_Ocean", "Freshwater", "Tundra", "Savanna", "MangroveForest", "Estuary", "Urban", "Agricultural"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("biology:interaction_type_fill", &mut analysis.protein_interaction_network, "interaction_type", &["PhysicalInteraction", "FunctionalAssociation", "Coexpression", "TextMining", "Experimental", "Database"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("histology_features", "HistologyFeatureNode")]); // 2026-12-17: the list has a node type of its own
    let supplied = supplied_records::records(&analysis, &["histology_features", "metabolic_reactions", "pathway_interactions", "protein_interaction_network", "regulatory_elements", "spatial_domains", "processing_notes"]);
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<BiologyGraphNode> = Vec::new();
    let mut edges: Vec<BiologyGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;
    // 2026-12-25 (master prompt 0.14, W1.3e): what a RULE derives in this builder and no judge saw. Each claim is asked at its own site with its context; the claim stays
    // whatever the verdict, which is written beside it (a node property, or a property on the edge). The structural pass marks each as waiting.
    let mut node_nominations: Vec<judge::Nomination> = Vec::new();
    let mut edge_nominations: Vec<judge::Nomination> = Vec::new();
    // each stated regulation, drawn between its two genes where the genes are made
    let mut regulations: Vec<(u64, String, String, String, String, Option<String>)> = Vec::new();
    // the regulations whose type the analysis does not state: (edge, regulator, target, effect size, p), asked in the judged pass
    let mut unsigned: Vec<(u64, String, String, String, Option<String>)> = Vec::new();

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(BiologyGraphNode {
        node_id: root_id, node_type: BiologyNodeType::BiologyScene,
        content: format!("Biology [{}|{:?}]: pathways={} celltypes={} tissues={} organs={} species={} diseases={}",
            analysis.organism, analysis.biological_scale,
            analysis.pathways.len(), analysis.cell_types.len(), analysis.tissues.len(),
            analysis.organs.len(), analysis.species_detected.len(), analysis.disease_associations.len()),
        organism: Some(analysis.organism.clone()),
        scale: Some(format!("{:?}", analysis.biological_scale)),
        materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["biology".into(), analysis.organism.to_lowercase(), format!("{:?}", analysis.biological_scale).to_lowercase()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── PATHWAY NODES ──
    let mut pathway_id_to_nid: HashMap<String, u64> = HashMap::new();
    for pw in &analysis.pathways {
        let pid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: pid, node_type: BiologyNodeType::PathwayNode,
            content: format!("Pathway [{}] {}: genes={} cat={:?} enriched={} db={}",
                pw.pathway_id, pw.name, pw.gene_count, pw.category, pw.is_enriched, pw.database),
            biological_id: Some(pw.pathway_id.clone()),
            gene_count: Some(pw.gene_count),
            activity_score: pw.enrichment_pvalue.map(|p| -p.log10()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Pathway/{}", project_id, graph_id, pw.pathway_id.replace(':', "_"))),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["pathway".into(), pw.database.to_lowercase(), format!("{:?}", pw.category).to_lowercase()]; kw.extend(pw.gene_symbols.iter().map(|g| g.to_lowercase())); kw },
            hotness_score: 0.0,
            embedding_hint: Some(format!("pathway {} category: {:?}", pw.name, pw.category)),
            ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
        // pattern as 3D/main.rs's first real producer): best-effort report
        // of this real pathway node as it's connected.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let pid_ = project_id;
            let gid = graph_id;
            let nid = pid;
            let rid = root_id;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": pid_,
                        "modality": "biology",
                        "graph_id": gid,
                        "node_id": nid,
                        "related_node_id": rid,
                        "node_type": "PathwayNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        pathway_id_to_nid.insert(pw.pathway_id.clone(), pid);
        node_id += 1;
    }

    // Pathway hierarchy, AFTER every pathway node exists (2026-12-16: it was built inside the loop above, so a child listed before its parent lost its edge), and the gene membership it implies.
    {
        let ps: Vec<pathway_closure::P> = analysis.pathways.iter().map(|p| pathway_closure::P { id: &p.pathway_id, parent: p.parent_pathway_id.as_deref(), subs: &p.sub_pathway_ids, genes: &p.gene_symbols }).collect();
        for (parent, child) in pathway_closure::edges(&ps) {
            if let (Some(&a), Some(&b)) = (pathway_id_to_nid.get(&parent), pathway_id_to_nid.get(&child)) {
                edges.push(BiologyGraphEdge { edge_id, from_node: a, to_node: b, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        for (id, c) in pathway_closure::closure(&ps) {
            if c.descendants.is_empty() { continue; }
            let Some(&nid) = pathway_id_to_nid.get(&id) else { continue };
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == nid) {
                n.content.push_str(&format!(" | closure: {} pathways below, {} distinct genes stated here or below", c.descendants.len(), c.genes.len()));
                for g in &c.genes { let k = g.to_lowercase(); if !n.keywords.contains(&k) { n.keywords.push(k); } }
            }
        }
    }

    // ── CELLULAR PROCESS NODES ──
    let mut proc_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for proc in &analysis.cellular_processes {
        let pnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: pnid, node_type: BiologyNodeType::CellularProcessNode,
            content: format!("Process {}: {} go={:?} active={:?}", shown_type(&proc.process_type, run_judge), proc.name, proc.go_id, proc.is_active),
            biological_id: proc.go_id.clone(),
            activity_score: proc.activity_score,
            is_pathological: proc.is_active.map(|a| !a),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Process/{}", project_id, graph_id, proc.process_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["cellular-process".into(), proc.name.to_lowercase()]; if not_stated::is_stated(&proc.process_type) { __kw.push(format!("{:?}", proc.process_type).to_lowercase()); } __kw },
            hotness_score: 0.0,
            // 2026-12-25 (W1.3e): "not active, so pathological" is the rule's claim. It waits for its judgement in the structural pass; the judged pass writes the verdict beside it.
            properties: if proc.is_active == Some(false) && !run_judge {
                HashMap::from([("judged".to_string(), serde_json::Value::Null), ("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL))])
            } else { HashMap::new() },
            ..Default::default()
        });
        if proc.is_active == Some(false) {
            node_nominations.push(judge::Nomination { id: pnid, site: "biology:process_pathological", nominated_by: "a cellular process recorded as not active (the rule: not active means pathological)".to_string(),
                question: format!("Cellular process \"{}\"{} in {} is recorded as NOT active (activity score {:?}). Is this process PATHOLOGICAL here: is its inactivity a sign of disease or of damage in this organism?",
                    proc.name, proc.go_id.as_ref().map(|g| format!(" ({g})")).unwrap_or_default(), analysis.organism, proc.activity_score) });
        }
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: pnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Pathway → process
        for pw_id in &proc.associated_pathways {
            if let Some(&pw_nid) = pathway_id_to_nid.get(pw_id) {
                // 2026-12-25 (W1.3e): the analysis lists the pathway among the process's ASSOCIATED pathways; that it REGULATES the process is the rule's claim, asked in the
                // judged pass. The edge stays whatever the verdict.
                let mut properties = HashMap::new();
                properties.insert("basis".to_string(), serde_json::json!("the pathway is listed among the process's associated pathways"));
                if !run_judge { properties.insert("judged".to_string(), serde_json::Value::Null); properties.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
                edges.push(BiologyGraphEdge { edge_id, from_node: pw_nid, to_node: pnid, edge_type: BiologyEdgeType::PathwayRegulatesProcess, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                let pw_name = analysis.pathways.iter().find(|p| p.pathway_id == *pw_id).map(|p| p.name.clone()).unwrap_or_else(|| pw_id.clone());
                edge_nominations.push(judge::Nomination { id: edge_id, site: "biology:pathway_regulates_process", nominated_by: "a pathway listed among the process's associated pathways (the rule: an associated pathway regulates the process)".to_string(),
                    question: format!("Pathway \"{}\" is listed among the pathways associated with the cellular process \"{}\". Does this pathway REGULATE this process (control how it runs), rather than only share genes with it or take part in it?", pw_name, proc.name) });
                edge_id += 1;
            }
        }
        proc_id_to_nid.insert(proc.process_id, pnid);
        node_id += 1;
    }

    // ── CELL TYPE NODES ──
    let mut celltype_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for ct in &analysis.cell_types {
        let ctnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: ctnid, node_type: BiologyNodeType::CellTypeNode,
            content: format!("CellType: {} [{}] state={} markers={:?} frac={:?} tissues={:?}", ct.name, ct.ontology_id.as_deref().unwrap_or("?"), shown_type(&ct.functional_state, run_judge), ct.marker_genes.first().map(|s| s.as_str()).unwrap_or("?"), ct.fraction_of_total.map(|f| format!("{:.1}%", f * 100.0)), ct.tissue_of_origin),
            biological_id: ct.ontology_id.clone(),
            organism: Some(analysis.organism.clone()),
            gene_count: Some(ct.marker_genes.len() as u32),
            scale: Some("cellular".into()),
            // 2026-12-06: the tissues of origin are kept on the node (they were only in the source item)
            tissue: (!ct.tissue_of_origin.is_empty()).then(|| ct.tissue_of_origin.join("; ")),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/CellType/{}", project_id, graph_id, ct.cell_type_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["cell-type".into(), ct.name.to_lowercase()]; kw.extend(ct.marker_genes.iter().map(|g| g.to_lowercase())); kw },
            hotness_score: 0.0,
            embedding_hint: Some(format!("cell type: {} state: {}", ct.name, shown_type(&ct.functional_state, run_judge))),
            ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: ctnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        celltype_id_to_nid.insert(ct.cell_type_id, ctnid);
        node_id += 1;
    }

    // ── CELL CLUSTER NODES ──
    for cluster in &analysis.cell_clusters {
        let clnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: clnid, node_type: BiologyNodeType::CellClusterNode,
            content: format!("Cluster {} [{}]: {} cells assigned={:?} markers={:?}",
                cluster.cluster_id, cluster.cluster_name, cluster.cell_count,
                cluster.cell_type_assignment.as_deref().unwrap_or("?"),
                cluster.marker_genes.first().map(|s| s.as_str()).unwrap_or("?")),
            gene_count: Some(cluster.marker_genes.len() as u32),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Cluster/{}", project_id, graph_id, cluster.cluster_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["cluster".into()]; kw.extend(cluster.marker_genes.iter().map(|g| g.to_lowercase())); kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: clnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Cluster → cell type (if assigned)
        if let Some(ref ct_name) = cluster.cell_type_assignment {
            if let Some(ct) = analysis.cell_types.iter().find(|c| c.name == *ct_name) {
                if let Some(&ct_nid) = celltype_id_to_nid.get(&ct.cell_type_id) {
                    // 2026-12-25 (W1.3e): the cluster's stated cell-type ASSIGNMENT is drawn as what it states (it was `MarkerOf`: a cluster is not a marker of a cell type)
                    edges.push(BiologyGraphEdge { edge_id, from_node: clnid, to_node: ct_nid, edge_type: BiologyEdgeType::InstanceOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: HashMap::from([("basis".to_string(), serde_json::json!("the cluster's cell type assignment"))]), ..Default::default() });
                    edge_id += 1;
                }
            }
        }
        node_id += 1;
    }

    // ── TISSUE NODES ──
    let mut tissue_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for tissue in &analysis.tissues {
        let tnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: tnid, node_type: BiologyNodeType::TissueNode,
            content: format!("Tissue: {} [{}] type={} cell_types={}", tissue.name, tissue.uberon_id.as_deref().unwrap_or("?"), shown_type(&tissue.tissue_type, run_judge), tissue.cell_type_composition.len()),
            biological_id: tissue.uberon_id.clone(),
            scale: Some("tissue".into()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Tissue/{}", project_id, graph_id, tissue.tissue_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["tissue".into(), tissue.name.to_lowercase()]; if not_stated::is_stated(&tissue.tissue_type) { __kw.push(format!("{:?}", tissue.tissue_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: tnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Tissue composed of cell types
        for (ct_name, fraction) in &tissue.cell_type_composition {
            if let Some(ct) = analysis.cell_types.iter().find(|c| c.name == *ct_name) {
                if let Some(&ct_nid) = celltype_id_to_nid.get(&ct.cell_type_id) {
                    edges.push(BiologyGraphEdge { edge_id, from_node: tnid, to_node: ct_nid, edge_type: BiologyEdgeType::ComposedOf, weight: *fraction, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
        }
        tissue_id_to_nid.insert(tissue.tissue_id, tnid);
        node_id += 1;
    }

    // ── ORGAN NODES ──
    let mut organ_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for organ in &analysis.organs {
        let onid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: onid, node_type: BiologyNodeType::OrganNode,
            content: format!("Organ: {} [{}] system={} biomarkers={:?}", organ.name, organ.uberon_id.as_deref().unwrap_or("?"), shown_type(&organ.organ_system, run_judge), organ.biomarkers.first().map(|b| b.as_str()).unwrap_or("?")),
            biological_id: organ.uberon_id.clone(),
            scale: Some("organ".into()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Organ/{}", project_id, graph_id, organ.organ_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["organ".into(), organ.name.to_lowercase()]; if not_stated::is_stated(&organ.organ_system) { __kw.push(format!("{:?}", organ.organ_system).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: onid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Organ contains tissues
        for tid in &organ.tissue_ids {
            if let Some(&t_nid) = tissue_id_to_nid.get(tid) {
                edges.push(BiologyGraphEdge { edge_id, from_node: onid, to_node: t_nid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        organ_id_to_nid.insert(organ.organ_id, onid);
        node_id += 1;
    }

    // ── ORGAN SYSTEM NODES ──
    for os in &analysis.organ_systems {
        let osnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: osnid, node_type: BiologyNodeType::OrganSystemNode,
            content: format!("OrganSystem {}: {} organs={}", shown_type(&os.system_type, run_judge), os.name, os.organ_ids.len()),
            biological_id: (if not_stated::is_stated(&os.system_type) { Some(format!("{:?}", os.system_type)) } else { None }),
            scale: Some("organism".into()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/System/{}", project_id, graph_id, os.system_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["organ-system".into()]; if not_stated::is_stated(&os.system_type) { __kw.push(format!("{:?}", os.system_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: osnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        for oid in &os.organ_ids {
            if let Some(&o_nid) = organ_id_to_nid.get(oid) {
                edges.push(BiologyGraphEdge { edge_id, from_node: osnid, to_node: o_nid, edge_type: BiologyEdgeType::Part_OfSystem, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── DISEASE NODES ──
    let mut disease_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for dis in &analysis.disease_associations {
        let dnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: dnid, node_type: BiologyNodeType::DiseaseNode,
            content: format!("Disease {}: {} [{}] genes={} evidence={}", shown_type(&dis.disease_type, run_judge), dis.disease_name, dis.mondo_id.as_deref().unwrap_or("?"), dis.associated_genes.len(), dis.evidence_type),
            biological_id: dis.mondo_id.clone().or_else(|| dis.omim_id.clone()),
            is_pathological: Some(true),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Disease/{}", project_id, graph_id, dis.association_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["disease".into(), dis.disease_name.to_lowercase()]; if not_stated::is_stated(&dis.disease_type) { kw.push(format!("{:?}",dis.disease_type).to_lowercase()); }; kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: dnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Disease → pathways
        for pw_id in &dis.associated_pathways {
            if let Some(&pw_nid) = pathway_id_to_nid.get(pw_id) {
                edges.push(BiologyGraphEdge { edge_id, from_node: dnid, to_node: pw_nid, edge_type: BiologyEdgeType::AssociatedWithDisease, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        disease_id_to_nid.insert(dis.association_id, dnid);
        node_id += 1;
    }

    // ── DRUG TARGET NODES ──
    for dt in &analysis.drug_targets {
        let dtnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: dtnid, node_type: BiologyNodeType::DrugTargetNode,
            content: format!("DrugTarget: {} drug={:?} interaction={} indication={:?}", dt.gene_symbol, dt.drug_name.as_deref().unwrap_or("?"), shown_type(&dt.interaction_type, run_judge), dt.indication.as_deref().unwrap_or("?")),
            biological_id: Some(dt.gene_symbol.clone()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/DrugTarget/{}", project_id, graph_id, dt.target_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["drug-target".into(), dt.gene_symbol.to_lowercase()]; if let Some(ref d) = dt.drug_name { kw.push(d.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: dtnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── PHENOTYPE NODES ──
    for pheno in &analysis.organism_phenotypes {
        let phnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: phnid, node_type: BiologyNodeType::PhenotypeNode,
            content: format!("Phenotype {}: {} [{}] severity={:?} disease={}", shown_type(&pheno.phenotype_class, run_judge), pheno.name, pheno.hp_id.as_deref().unwrap_or("?"), pheno.severity, pheno.is_disease_related),
            biological_id: pheno.hp_id.clone().or_else(|| pheno.mp_id.clone()),
            is_pathological: Some(pheno.is_disease_related),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Phenotype/{}", project_id, graph_id, pheno.phenotype_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["phenotype".into(), pheno.name.to_lowercase()]; if not_stated::is_stated(&pheno.phenotype_class) { __kw.push(format!("{:?}", pheno.phenotype_class).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: phnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── SPECIES NODES ──
    let mut species_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for sp in &analysis.species_detected {
        let snid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: snid, node_type: BiologyNodeType::SpeciesNode,
            content: format!("Species: {} [{}] obs={} status={} family={} habitat={}", sp.scientific_name, sp.common_name.as_deref().unwrap_or("?"), sp.observation_count, not_stated::shown(&sp.conservation_status), sp.taxonomy.family.as_deref().unwrap_or("?"), sp.habitat.as_deref().unwrap_or("not stated")),
            biological_id: sp.taxonomy.ncbi_taxon_id.map(|id| id.to_string()),
            species_name: Some(sp.scientific_name.clone()),
            // 2026-12-06: the recorded habitat is kept on the node (it was only in the source record)
            habitat: sp.habitat.clone(),
            location: sp.location,
            scale: Some("ecological".into()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Species/{}", project_id, graph_id, sp.species_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["species".into(), sp.scientific_name.to_lowercase()]; if let Some(ref cn) = sp.common_name { kw.push(cn.to_lowercase()); } kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: snid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Cross-modal: species → geospatial (117)
        if sp.location.is_some() {
            edges.push(BiologyGraphEdge {
                edge_id, from_node: snid, to_node: snid,
                edge_type: BiologyEdgeType::GeospatialLocation, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        // Cross-modal: marine/acoustic species → sonar (125)
        if sp.acoustic_signature_id.is_some() {
            edges.push(BiologyGraphEdge {
                edge_id, from_node: snid, to_node: snid,
                edge_type: BiologyEdgeType::AcousticSignatureIn, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("sonar")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        species_id_to_nid.insert(sp.species_id, snid);
        node_id += 1;
    }

    // ── ECOLOGICAL INTERACTION NODES ──
    for ei in &analysis.ecological_interactions {
        let einid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: einid, node_type: BiologyNodeType::EcologicalInteractionNode,
            content: format!("EcoInteraction {}: {} → {} strength={:.2}", not_stated::shown(&ei.interaction_type), ei.species_a, ei.species_b, ei.strength),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/EcoInteraction/{}", project_id, graph_id, ei.interaction_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["ecological-interaction".into()]; if not_stated::is_stated(&ei.interaction_type) { __kw.push(format!("{:?}",ei.interaction_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: einid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Link species A → interaction
        if let Some(sp_a) = analysis.species_detected.iter().find(|s| s.scientific_name == ei.species_a) {
            if let Some(&spa_nid) = species_id_to_nid.get(&sp_a.species_id) {
                let etype = match ei.interaction_type {
                    EcologicalInteractionType::Predation => BiologyEdgeType::Predates,
                    EcologicalInteractionType::Competition => BiologyEdgeType::Competes,
                    EcologicalInteractionType::Mutualism | EcologicalInteractionType::Commensalism => BiologyEdgeType::CoExistsWith,
                    EcologicalInteractionType::Parasitism => BiologyEdgeType::ParasitesOn,
                    EcologicalInteractionType::Pollination => BiologyEdgeType::PolllinatesOrDispurses,   // K17: the analysis' own interaction class
                    // 2026-12-25 (W1.3e): the co-occurrence `AnalyzeCommunity` computes is co-existence. A STATED type with no edge type of its own (herbivory, amensalism,
                    // decomposition, a custom one) is drawn as the association it is, with its stated type on the edge (it was drawn as co-existence). A type the source does not
                    // state keeps the fallback, marked below as waiting for the judged pass.
                    EcologicalInteractionType::Custom(ref c) if c == "CoOccursWith" => BiologyEdgeType::CoExistsWith,
                    EcologicalInteractionType::Unknown => BiologyEdgeType::CoExistsWith,
                    _ => BiologyEdgeType::AssociatedWith,
                };
                // 2026-12-19 (master prompt 0.13 B): when the source states no type for the interaction, the edge is drawn with the fallback type and says that its type
                // waits for the judged pass; the judged pass draws it typed and says the type was judged (the merge hands the waiting edge the typed one, so the
                // fallback does not stay beside it). Judged, with no pick, the type is not stated and the edge says nothing.
                let mut properties = HashMap::new();
                if matches!(etype, BiologyEdgeType::AssociatedWith) { properties.insert("interaction_type".to_string(), serde_json::json!(format!("{:?}", ei.interaction_type))); }
                if matches!(ei.interaction_type, EcologicalInteractionType::Unknown) {
                    if !run_judge { properties.insert(graph_enrich::EDGE_TYPE_PENDING.to_string(), serde_json::json!("biology:interaction_type_fill")); }
                } else if eco_unstated.contains(&ei.interaction_id) {
                    properties.insert(graph_enrich::EDGE_TYPE_JUDGED.to_string(), serde_json::json!("biology:interaction_type_fill"));
                }
                edges.push(BiologyGraphEdge { edge_id, from_node: spa_nid, to_node: einid, edge_type: etype, weight: ei.strength.abs(), provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
        // 2026-12-25 (W1.3e): the interaction's SECOND species, linked to it too (the record named it and it was linked to nothing)
        if let Some(spb) = analysis.species_detected.iter().find(|s| s.scientific_name == ei.species_b) {
            if let Some(&spb_nid) = species_id_to_nid.get(&spb.species_id) {
                edges.push(BiologyGraphEdge { edge_id, from_node: spb_nid, to_node: einid, edge_type: BiologyEdgeType::AssociatedWith, weight: ei.strength.abs(), provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                    properties: HashMap::from([("basis".to_string(), serde_json::json!("the interaction's second species, as the record names it"))]), ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── HABITAT NODES ──
    for hab in &analysis.habitat_features {
        let hnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: hnid, node_type: BiologyNodeType::HabitatNode,
            content: format!("Habitat {}: species_richness={} threats={:?}", shown_type(&hab.habitat_type, run_judge), hab.species_richness, hab.threats.first().map(|t| t.as_str()).unwrap_or("none")),
            location: hab.location,
            scale: Some("ecological".into()),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Habitat/{}", project_id, graph_id, hab.feature_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["habitat".into()]; if not_stated::is_stated(&hab.habitat_type) { __kw.push(format!("{:?}", hab.habitat_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: hnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── BIODIVERSITY NODE ──
    if let Some(ref bd) = analysis.biodiversity_metrics {
        let bdnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: bdnid, node_type: BiologyNodeType::BiodiversityNode,
            content: format!("Biodiversity: Shannon={:.3} Simpson={:.3} richness={} evenness={:.3}",
                bd.shannon_index, bd.simpson_index, bd.species_richness, bd.evenness),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Biodiversity", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["biodiversity".into(), "ecology".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: bdnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── REGULATORY NETWORK NODES ──
    for reg in analysis.gene_regulatory_network.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let rnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: rnid, node_type: BiologyNodeType::RegulatoryEdgeNode,
            content: format!("Regulation {:?}: {} → {} effect={:.3} p={:?}",
                reg.regulation_type, reg.regulator, reg.target, reg.effect_size, reg.pvalue.map(|p| format!("{:.2e}", p))),
            biological_id: Some(format!("{}→{}", reg.regulator, reg.target)),
            activity_score: Some(reg.effect_size),
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Regulation/{}", project_id, graph_id, reg.edge_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["regulation".into(), reg.regulator.to_lowercase(), reg.target.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: rnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // 2026-12-25 (W1.3e): the regulation used to be drawn as an edge from its own node to the scene ROOT (it said "this regulation acts on the whole scene"). The analysis
        // names the regulator and the target: the typed edge is drawn between the two GENE nodes, where the genes are made below.
        regulations.push((rnid, reg.regulator.clone(), reg.target.clone(), format!("{:?}", reg.regulation_type), format!("{:.3}", reg.effect_size), reg.pvalue.map(|p| format!("{:.2e}", p))));
        node_id += 1;
    }

    // ── METABOLITE NODES ──
    for met in analysis.metabolites.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let mnid = node_id;
        nodes.push(BiologyGraphNode {
            node_id: mnid, node_type: BiologyNodeType::MetaboliteNode,
            content: format!("Metabolite {}: {} [{}] lfc={:?}", shown_type(&met.metabolite_class, run_judge), met.name, met.formula.as_deref().unwrap_or("?"), met.log2_fold_change.map(|l| format!("{:.2}", l))),
            biological_id: met.chebi_id.clone().or_else(|| met.hmdb_id.clone()),
            activity_score: met.log2_fold_change,
            materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Metabolite/{}", project_id, graph_id, met.metabolite_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["metabolite".into(), met.name.to_lowercase()]; if not_stated::is_stated(&met.metabolite_class) { __kw.push(format!("{:?}", met.metabolite_class).to_lowercase()); } __kw },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(BiologyGraphEdge { edge_id, from_node: root_id, to_node: mnid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Metabolite → pathways
        for pw_id in &met.pathway_ids {
            if let Some(&pw_nid) = pathway_id_to_nid.get(pw_id) {
                edges.push(BiologyGraphEdge { edge_id, from_node: mnid, to_node: pw_nid, edge_type: BiologyEdgeType::MetabolizeVia, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // Metabolite cross-modal: → chemistry (106)
        edges.push(BiologyGraphEdge { edge_id, from_node: mnid, to_node: mnid, edge_type: BiologyEdgeType::ChemistryOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("chemistry")); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): PRODUCT STEP + exact-name relations. DrugNode per distinct drug named on a drug target (DrugBank id, else the name) and `DrugTargetedBy` target → drug (interaction type on the edge); `AssociatedWith` disease → drug-target node whose gene symbol is listed in the disease's `drug_targets`; `InhabitedBy` habitat → each detected species named in its `keystone_species` (scientific name, exact). Names that match nothing are skipped (never invented).
    {
        let by_path = |nodes: &Vec<BiologyGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        let mut drug_nid: HashMap<String, u64> = HashMap::new(); let mut gene_target: HashMap<String, u64> = HashMap::new();
        for dt in &analysis.drug_targets {
            let Some(tn) = by_path(&nodes, format!("/DrugTarget/{}", dt.target_id)) else { continue };
            gene_target.insert(dt.gene_symbol.clone(), tn);
            let Some(key) = dt.drugbank_id.clone().or_else(|| dt.drug_name.clone()) else { continue };
            let dn = match drug_nid.get(&key) { Some(&d) => d, None => { let id = node_id; node_id += 1; nodes.push(BiologyGraphNode { node_id: id, node_type: BiologyNodeType::DrugNode, content: format!("Drug {} ({})", dt.drug_name.as_deref().unwrap_or("?"), dt.drugbank_id.as_deref().unwrap_or("no DrugBank id")), materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/Drug/{}", project_id, graph_id, key)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["drug".into()], hotness_score: 0.0, ..Default::default() }); drug_nid.insert(key, id); id } };
            edges.push(BiologyGraphEdge { edge_id, from_node: tn, to_node: dn, edge_type: BiologyEdgeType::DrugTargetedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("interaction_type".into(), serde_json::json!(shown_type(&dt.interaction_type, run_judge))); p }, ..Default::default() }); edge_id += 1;
        }
        for dis in &analysis.disease_associations { if let Some(&dnid) = disease_id_to_nid.get(&dis.association_id) { for g in &dis.drug_targets { if let Some(&tn) = gene_target.get(g) {
            edges.push(BiologyGraphEdge { edge_id, from_node: dnid, to_node: tn, edge_type: BiologyEdgeType::AssociatedWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } } } }
        for hab in &analysis.habitat_features { let Some(hn) = by_path(&nodes, format!("/Habitat/{}", hab.feature_id)) else { continue };
            for k in &hab.keystone_species { if let Some(sp) = analysis.species_detected.iter().find(|s| s.scientific_name == *k) { if let Some(&sn) = species_id_to_nid.get(&sp.species_id) {
                edges.push(BiologyGraphEdge { edge_id, from_node: hn, to_node: sn, edge_type: BiologyEdgeType::InhabitedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
            } } }
        }
    }

    // DECLARED FACTS THAT WERE NEVER GRAPHED (2026-12-02, relationship ledger): signalling events, organelles and tissue compartments were in the analysis and dropped. Each edge is a
    // statement the analysis carries; names are matched exactly, an unmatched name gives no edge (genes get a node on first mention). ──
    {
        let by_path = |nodes: &Vec<BiologyGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        let mut gene_nid: HashMap<String, u64> = HashMap::new();
        let new_node = |nodes: &mut Vec<BiologyGraphNode>, node_id: &mut u64, node_type: BiologyNodeType, content: String, keyword: String, path: String| -> u64 {
            let id = *node_id;
            *node_id += 1;
            nodes.push(BiologyGraphNode { node_id: id, node_type, content, materialized_path: Some(format!("/Modalities/Biology/Project_{}/Graph_{}/{}", project_id, graph_id, path)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["biology".into(), keyword], hotness_score: 0.0, ..Default::default() });
            id
        };
        let link = |edges: &mut Vec<BiologyGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: BiologyEdgeType, basis: &str| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(basis));
            edges.push(BiologyGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        let mut gene = |nodes: &mut Vec<BiologyGraphNode>, node_id: &mut u64, edges: &mut Vec<BiologyGraphEdge>, edge_id: &mut u64, name: &str| -> u64 {
            if let Some(&id) = gene_nid.get(name) { return id; }
            let id = new_node(nodes, node_id, BiologyNodeType::GeneNode, format!("Gene {name}"), name.to_lowercase(), format!("Gene/{name}"));
            link(edges, edge_id, root_id, id, BiologyEdgeType::Contains, "gene named by the analysis");
            gene_nid.insert(name.to_string(), id);
            id
        };
        let cell_by_name: HashMap<String, u64> = analysis.cell_types.iter().filter_map(|c| celltype_id_to_nid.get(&c.cell_type_id).map(|&n| (c.name.clone(), n))).collect();
        for ct in &analysis.cell_types {
            let Some(&cn) = celltype_id_to_nid.get(&ct.cell_type_id) else { continue };
            for g in &ct.marker_genes { let gn = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, g); link(&mut edges, &mut edge_id, gn, cn, BiologyEdgeType::ExpressedIn, "listed as a marker gene of the cell type"); }
        }
        // 2026-12-25 (W1.3e): each stated regulation as the edge between its two genes, typed by its stated type. A type the analysis leaves unstated is asked in the judged pass
        // (activation first, then repression: the order of the GRN sign judge); in the structural pass that edge waits, marked as an edge whose type waits.
        for (rnode, regulator, target, rtype, effect, p) in &regulations {
            let from = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, regulator);
            let to = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, target);
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(format!("a regulation the analysis states: effect size {effect}{}", p.as_ref().map(|p| format!(", p {p}")).unwrap_or_default())));
            properties.insert("regulation_node".to_string(), serde_json::json!(rnode));
            let etype = match rtype.as_str() {
                "Activates" => BiologyEdgeType::Activates,
                "Represses" => BiologyEdgeType::Inhibits,
                "Dual" => BiologyEdgeType::Affects,
                _ => {
                    if !run_judge { properties.insert(graph_enrich::EDGE_TYPE_PENDING.to_string(), serde_json::json!("biology:regulation_sign")); properties.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
                    unsigned.push((edge_id, regulator.clone(), target.clone(), effect.clone(), p.clone()));
                    BiologyEdgeType::Affects
                }
            };
            edges.push(BiologyGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
        for ph in &analysis.organism_phenotypes {
            let Some(pn) = by_path(&nodes, format!("/Phenotype/{}", ph.phenotype_id)) else { continue };
            // 2026-12-25 (W1.3e): an ASSOCIATED gene is drawn as the association the analysis states (it was `PhenotypeOf`)
            for g in &ph.associated_genes { let gn = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, g); link(&mut edges, &mut edge_id, gn, pn, BiologyEdgeType::AssociatedWith, "listed among the phenotype's associated genes"); }
        }
        // CorrelatesWith (2026-12-03): a correlation the source states, between physiological states (graphed here on first mention) or cellular processes, matched by exact name
        {
            let mut state_nid: HashMap<String, u64> = HashMap::new();
            let process_nid: HashMap<&str, u64> = analysis.cellular_processes.iter().filter_map(|p| proc_id_to_nid.get(&p.process_id).map(|&n| (p.name.as_str(), n))).collect();
            for c in &analysis.stated_correlations {
                let mut ends = Vec::new();
                for name in [&c.a, &c.b] {
                    if let Some(&n) = state_nid.get(name).or_else(|| process_nid.get(name.as_str())) { ends.push(n); continue; }
                    let Some(state) = analysis.physiological_states.iter().find(|s| &s.name == name) else { continue };
                    let n = new_node(&mut nodes, &mut node_id, BiologyNodeType::PhysiologicalStateNode, format!("State {} pathological={}", state.name, state.is_pathological), state.name.to_lowercase(), format!("State/{}", state.state_id));
                    link(&mut edges, &mut edge_id, root_id, n, BiologyEdgeType::Contains, "physiological state of the analysis");
                    state_nid.insert(name.clone(), n);
                    ends.push(n);
                }
                if let [a, b] = ends[..] {
                    let basis = format!("stated by {}: coefficient {:?}, method {:?}", c.stated_by, c.coefficient, c.method);
                    link(&mut edges, &mut edge_id, a, b, BiologyEdgeType::CorrelatesWith, &basis);
                }
            }
        }
        // Transcribes: a transcription factor → each target gene it lists (the factors were never graphed)
        for tf in &analysis.transcription_factors {
            let tn = new_node(&mut nodes, &mut node_id, BiologyNodeType::TranscriptionFactorNode, format!("Transcription factor {} [{}]", tf.gene_symbol, tf.tf_family), tf.gene_symbol.to_lowercase(), format!("TF/{}", tf.tf_id));
            link(&mut edges, &mut edge_id, root_id, tn, BiologyEdgeType::Contains, "transcription factor of the analysis");
            for target in &tf.target_genes { let g = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, target); link(&mut edges, &mut edge_id, tn, g, BiologyEdgeType::Transcribes, "listed among the factor's target genes"); }
        }
        let mut communicates: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for ev in &analysis.cell_signaling_events {
            // 2026-12-15: every signalling event is a NODE of its own (before, only the ligand -> receptor and sender -> receiver edges were kept, and an event with no ligand or receptor vanished)
            let en = new_node(&mut nodes, &mut node_id, BiologyNodeType::SignalingEventNode,
                format!("Signalling event {}: {} -> {} (sender {:?}, receiver {:?}, downstream effect {}, evidence {:?}{})", ev.event_id, if ev.ligand.is_empty() { "ligand not stated" } else { ev.ligand.as_str() }, if ev.receptor.is_empty() { "receptor not stated" } else { ev.receptor.as_str() }, ev.cell_type_sender, ev.cell_type_receiver, if ev.downstream_effect.is_empty() { "not stated" } else { ev.downstream_effect.as_str() }, ev.evidence_strength, ev.pathway_id.as_ref().map(|p| format!(", pathway {p}")).unwrap_or_default()),
                ev.ligand.to_lowercase(), format!("Signalling/{}", ev.event_id));
            link(&mut edges, &mut edge_id, root_id, en, BiologyEdgeType::Contains, "signalling event of the analysis");
            if ev.ligand.is_empty() || ev.receptor.is_empty() { continue; }
            let l = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, &ev.ligand);
            let r = gene(&mut nodes, &mut node_id, &mut edges, &mut edge_id, &ev.receptor);
            link(&mut edges, &mut edge_id, l, r, BiologyEdgeType::LigandReceptorOf, "signalling event's ligand and receptor");
            link(&mut edges, &mut edge_id, en, l, BiologyEdgeType::AssociatedWith, "the event's ligand");
            link(&mut edges, &mut edge_id, en, r, BiologyEdgeType::AssociatedWith, "the event's receptor");
            let sender = ev.cell_type_sender.as_ref().and_then(|n| cell_by_name.get(n)).copied();
            let receiver = ev.cell_type_receiver.as_ref().and_then(|n| cell_by_name.get(n)).copied();
            if let (Some(a), Some(b)) = (sender, receiver) { if communicates.insert((a, b)) { link(&mut edges, &mut edge_id, a, b, BiologyEdgeType::CommunicatesWith, "signalling event's sender and receiver cell types"); } }
        }
        for o in &analysis.organelles {
            let on = new_node(&mut nodes, &mut node_id, BiologyNodeType::OrganelleNode, format!("Organelle {} go={:?}", o.name, o.go_component_id), o.name.to_lowercase(), format!("Organelle/{}", o.organelle_id));
            link(&mut edges, &mut edge_id, root_id, on, BiologyEdgeType::Contains, "organelle of the analysis");
            for p in analysis.cellular_processes.iter().filter(|p| o.associated_processes.iter().any(|a| *a == p.name || Some(a) == p.go_id.as_ref())) {
                if let Some(&pn) = proc_id_to_nid.get(&p.process_id) { link(&mut edges, &mut edge_id, pn, on, BiologyEdgeType::OccursIn, "listed among the organelle's associated processes"); }
            }
        }
        for c in &analysis.tissue_compartments {
            let cn = new_node(&mut nodes, &mut node_id, BiologyNodeType::TissueCompartmentNode, format!("Compartment {} vascularity={}", c.name, shown_type(&c.vascularity, run_judge)), c.name.to_lowercase(), format!("Compartment/{}", c.compartment_id));
            link(&mut edges, &mut edge_id, root_id, cn, BiologyEdgeType::Contains, "tissue compartment of the analysis");
            for name in &c.cell_types { if let Some(&ct) = cell_by_name.get(name) { link(&mut edges, &mut edge_id, ct, cn, BiologyEdgeType::LocatedIn, "listed among the compartment's cell types"); } }
        }
    }

    // MODEL-PROPOSED RELATIONS (2026-12-16), each already confirmed by a strength-N yes/no inside its labeller. Gated on the judge flag: a graph built with judging off spends no model call.
    // A pathway-pathway type that is not an edge type of this graph, and a name that matches no node, are kept as a note on the root node: nothing is invented, nothing is dropped silently.
    let mut model_notes: Vec<String> = Vec::new();
    if run_judge {
        for (a, b, kind) in executor.infer_pathway_interactions_llm(&analysis.pathways).await {
            let (Some(&from), Some(&to)) = (pathway_id_to_nid.get(&a), pathway_id_to_nid.get(&b)) else { model_notes.push(format!("pathway interaction {a} -{kind}-> {b}: an end is not a pathway of this graph")); continue };
            if from == to { continue; }
            if !matches!(kind.as_str(), "Activates" | "Inhibits" | "UpstreamOf" | "DownstreamOf" | "CorrelatesWith") { model_notes.push(format!("pathway interaction {a} -{kind}-> {b}: {kind} is not an edge type of this graph")); continue; }
            let etype = map_bio_edge_str(&kind);
            if edges.iter().any(|e| e.from_node == from && e.to_node == to && std::mem::discriminant(&e.edge_type) == std::mem::discriminant(&etype)) { continue; }
            let properties = HashMap::from([("model_proposed_and_voted".to_string(), serde_json::json!("biology:pathway_interaction"))]);
            edges.push(BiologyGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
        for (pathway, disease) in executor.infer_disease_pathway_associations_llm(&analysis.pathways, &analysis.disease_associations).await {
            let pw = analysis.pathways.iter().find(|p| p.name.eq_ignore_ascii_case(pathway.trim())).and_then(|p| pathway_id_to_nid.get(&p.pathway_id)).copied();
            let ds = analysis.disease_associations.iter().find(|d| d.disease_name.eq_ignore_ascii_case(disease.trim())).and_then(|d| disease_id_to_nid.get(&d.association_id)).copied();
            let (Some(pw_nid), Some(dn)) = (pw, ds) else { model_notes.push(format!("disease-pathway association \"{pathway}\" / \"{disease}\": no pathway or disease node has that name")); continue };
            if edges.iter().any(|e| e.from_node == dn && e.to_node == pw_nid && matches!(e.edge_type, BiologyEdgeType::AssociatedWithDisease)) { continue; }
            let properties = HashMap::from([("model_proposed_and_voted".to_string(), serde_json::json!("biology:disease_pathway"))]);
            edges.push(BiologyGraphEdge { edge_id, from_node: dn, to_node: pw_nid, edge_type: BiologyEdgeType::AssociatedWithDisease, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
        if !model_notes.is_empty() { if let Some(r) = nodes.iter_mut().find(|n| n.node_id == root_id) { r.content.push_str(&format!(" | model-proposed relations not drawn: {}", model_notes.join("; "))); } }
    }

    // 2026-12-25 (W1.3e): the judged pass asks every nomination at its own site and writes the verdict beside its claim. The claim stays whatever the verdict.
    if run_judge {
        if !node_nominations.is_empty() || !edge_nominations.is_empty() {
            let owned = executor.clone();
            let ask = move |_site: &str, p: String| { let owned = owned.clone(); async move { owned.llm_zero_shot(&p, 20).await } };
            for (id, verdict, yes) in judge::judge_nominations(&node_nominations, ask.clone()).await {
                if let Some(n) = nodes.iter_mut().find(|n| n.node_id == id) {
                    n.properties.insert("judged".to_string(), serde_json::json!(yes));
                    n.properties.insert("judgement".to_string(), verdict);
                }
            }
            for (id, verdict, yes) in judge::judge_nominations(&edge_nominations, ask).await {
                if let Some(e) = edges.iter_mut().find(|e| e.edge_id == id) {
                    e.properties.insert("judged".to_string(), serde_json::json!(yes));
                    e.properties.insert("judgement".to_string(), verdict);
                }
            }
        }
        if !unsigned.is_empty() {
            let ask = move |p: String| async move { executor.llm_zero_shot(&p, 20).await };
            for (eid, regulator, target, effect, p) in &unsigned {
                let tail = p.as_ref().map(|p| format!(", p {p}")).unwrap_or_default();
                let by = "a regulation of the analysis whose type it does not state";
                let qa = format!("A regulation of this analysis: gene {regulator} regulates gene {target} (effect size {effect}{tail}). Does {regulator} ACTIVATE {target}'s expression (positive regulation)?");
                let mut records: Vec<serde_json::Value> = Vec::new();
                let mut settled = false;
                if judge::confirm(ask, &qa, true).await {
                    settled = true;
                    records.push(judge::verdict_record("biology:regulation_sign", by, &qa, true));
                } else {
                    let qr = format!("A regulation of this analysis: gene {regulator} regulates gene {target} (effect size {effect}{tail}). Does {regulator} REPRESS {target}'s expression (negative regulation)?");
                    settled = judge::confirm(ask, &qr, true).await;
                    records.push(judge::verdict_record("biology:regulation_sign", by, &qr, settled));
                    if !settled { judge::record_unresolved("biology:regulation_sign", &format!("{regulator} -> {target}: neither activation nor repression was confirmed"), &qa); }
                }
                if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *eid) {
                    if settled && records.len() == 1 { e.edge_type = BiologyEdgeType::Activates; }
                    else if settled { e.edge_type = BiologyEdgeType::Inhibits; }
                    e.properties.insert(graph_enrich::EDGE_TYPE_JUDGED.to_string(), serde_json::json!("biology:regulation_sign"));
                    e.properties.insert("judged".to_string(), serde_json::json!(settled));
                    e.properties.insert("judgement".to_string(), serde_json::json!(records));
                }
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&BiologyGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("biology save_graph failed: file=assets/pipelines/modalities/biology/main.rs container={graph_id} stage=created error={e}");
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
            edges.push(BiologyGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    // Remove cross-modal self-loops — keep as metadata markers only
    edges.retain(|e| e.from_node != e.to_node || matches!(e.edge_type, BiologyEdgeType::GenomicSequenceIn | BiologyEdgeType::StructureIn112 | BiologyEdgeType::ChemistryOf | BiologyEdgeType::MetabolicHeatIn | BiologyEdgeType::AcousticSignatureIn | BiologyEdgeType::VegetationSignalIn | BiologyEdgeType::GeospatialLocation));

    let mut final_graph = BiologyGraph { graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("biology save_graph failed: file=assets/pipelines/modalities/biology/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under a provisional id, so nothing above touched the stored graph; the rebuilt
    // graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("biology", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => BiologyModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => BiologyModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_biology_graph(&mut final_graph).await {
        eprintln!("biology persist: graph built but ZSEI persistence failed: {e}");
        save_errors.push(format!("persist: {e}"));
    }
    BiologyModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: BiologyModalityAction) -> Result<BiologyModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: BiologyModalityOutput) -> BiologyModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = BiologyAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.enrichment_results.as_ref().filter(|v| !v.is_empty()) { a.pathways.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.biodiversity { a.biodiversity_metrics = Some(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: BiologyModalityAction) -> Result<BiologyModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        BiologyModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(BiologyModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(BiologyModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        BiologyModalityAction::Analyze { data, extract_pathways, extract_cell_types, extract_tissue, extract_organism, extract_ecology } => {
            // pathway files go to their native readers (the whole file becomes its graph, whatever the extract flags say)
            if let BiologyDataSource::PathwayFile { file_path, format, project_id, .. } = &data {
                let fail = |e: &str| BiologyModalityOutput { success: false, error: Some(e.to_string()), ..Default::default() };
                let Some(project_id) = *project_id else { return Ok(fail("a pathway file is read into a project's graph: give project_id")) };
                return Ok(match format {
                    PathwayFileFormat::KGML => kgml_graph(&executor, file_path, project_id, false).await, // `Analyze` carries no judge flag: the documented default (the edges say they were not judged)
                    PathwayFileFormat::SBML => sbml_graph(&executor, file_path, project_id).await,
                    PathwayFileFormat::BioPAX => biopax_graph(&executor, file_path, project_id).await,
                    PathwayFileFormat::GMT => gmt_graph(&executor, file_path, project_id).await,
                    other => fail(&format!("pathway format {other:?} has no native reader (KGML, SBML, BioPAX and GMT do)")),
                });
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let (source_description, ..) = match &data {
                BiologyDataSource::PathwayFile { file_path, organism, .. } =>
                    (format!("PathwayFile: {} organism={}", file_path, organism), organism.clone()),
                BiologyDataSource::ScRNAseqFile { file_path, species, tissue, cell_count, .. } =>
                    (format!("scRNA: {} {} cells tissue={:?}", file_path, cell_count, tissue), species.clone()),
                BiologyDataSource::ExpressionMatrix { file_path, species, .. } =>
                    (format!("ExpressionMatrix: {} species={}", file_path, species), species.clone()),
                BiologyDataSource::SpatialTranscriptomicsFile { file_path, tissue, species, .. } =>
                    (format!("SpatialTx: {} tissue={} species={}", file_path, tissue, species), species.clone()),
                BiologyDataSource::HistologyImage { file_path, tissue, stain, .. } =>
                    (format!("Histology: {} tissue={} stain={:?}", file_path, tissue, stain), "unknown".into()),
                BiologyDataSource::EcologicalSurvey { file_path, survey_area, .. } =>
                    (format!("EcoSurvey: {} area={:?}", file_path, survey_area), "multi-species".into()),
                BiologyDataSource::MetabolomicsFile { file_path, organism, platform, .. } =>
                    (format!("Metabolomics: {} organism={} platform={:?}", file_path, organism, platform), organism.clone()),
                BiologyDataSource::PPI_Network { file_path, organism, .. } =>
                    (format!("PPI: {} organism={}", file_path, organism), organism.clone()),
                BiologyDataSource::LiteratureMining { source_reference, extraction_focus, .. } =>
                    (format!("LiteratureMining: {} focus={:?}", source_reference, extraction_focus), "unknown".into()),
                BiologyDataSource::PhysiologyData { file_path, organism, data_type, .. } =>
                    (format!("Physiology: {} organism={} type={:?}", file_path, organism, data_type), organism.clone()),
                BiologyDataSource::ChromatinAccessibility { file_path, species, .. } =>
                    (format!("ATAC: {} species={}", file_path, species), species.clone()),
                BiologyDataSource::MultiOmics { omics_files, integration_method } =>
                    (format!("MultiOmics: {} files method={:?}", omics_files.len(), integration_method), "multi-omics".into()),
            };
            return Ok(BiologyModalityOutput { success: false, error: Some(format!("{} — received: {}", "biology analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a biology analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        BiologyModalityAction::CreateGraph { analysis, project_id, judge } => {
            Ok(create_graph(&executor, analysis, project_id, judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        BiologyModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        BiologyModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial = graph.nodes.len();
            for update in &updates {
                match update {
                    BiologyUpdate::AddPathway { pathway } => {
                        graph.nodes.push(BiologyGraphNode {
                            node_id: next_nid, node_type: BiologyNodeType::PathwayNode,
                            content: format!("Pathway [{}] {}: genes={}", pathway.pathway_id, pathway.name, pathway.gene_count),
                            biological_id: Some(pathway.pathway_id.clone()),
                            gene_count: Some(pathway.gene_count),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["pathway".into(), pathway.name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(BiologyGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    BiologyUpdate::AddCellType { cell_type } => {
                        graph.nodes.push(BiologyGraphNode {
                            node_id: next_nid, node_type: BiologyNodeType::CellTypeNode,
                            content: format!("CellType: {} state={}", cell_type.name, not_stated::shown(&cell_type.functional_state)),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["cell-type".into(), cell_type.name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(BiologyGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    BiologyUpdate::AddSpeciesRecord { species } => {
                        graph.nodes.push(BiologyGraphNode {
                            node_id: next_nid, node_type: BiologyNodeType::SpeciesNode,
                            content: format!("Species: {} obs={}", species.scientific_name, species.observation_count),
                            species_name: Some(species.scientific_name.clone()),
                            location: species.location,
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["species".into(), species.scientific_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(BiologyGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    BiologyUpdate::UpdatePathwayActivity { pathway_id, activity_score } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.biological_id.as_deref() == Some(pathway_id)) {
                            n.activity_score = Some(*activity_score);
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("Activity updated to {:.3}", activity_score), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        }
                    }
                    BiologyUpdate::UpdateCellTypeCount { cell_type_id, new_count } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| matches!(n.node_type, BiologyNodeType::CellTypeNode) && n.gene_count == Some(*cell_type_id as u32)) {
                            n.gene_count = Some(*new_count);
                            n.version += 1;
                        }
                    }
                    BiologyUpdate::AddDiseaseAssociation { association } => {
                        graph.nodes.push(BiologyGraphNode {
                            node_id: next_nid, node_type: BiologyNodeType::DiseaseNode,
                            content: format!("Disease: {} genes={}", association.disease_name, association.associated_genes.len()),
                            is_pathological: Some(true),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["disease".into(), association.disease_name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(BiologyGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: BiologyEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    BiologyUpdate::UpdatePhysiologicalState { state_id, new_state } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| matches!(n.node_type, BiologyNodeType::PhysiologicalStateNode)) {
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("State updated: {:?}", new_state), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        }
                    }
                }
            }
            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Updated: {} changes, {} new nodes", updates.len(), graph.nodes.len() - initial), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BiologyModalityAction::PathwayEnrichment { graph_id, gene_list, database, significance_threshold } => {
            let graph = executor.load_graph(graph_id)?;
            let pathway_nodes: Vec<BiologicalPathway> = graph.nodes.iter()
                .filter(|n| matches!(n.node_type, BiologyNodeType::PathwayNode))
                .map(|n| BiologicalPathway {
                    pathway_id: n.biological_id.clone().unwrap_or_default(),
                    name: n.content.clone(), // 2026-12-01: the full name (was cut at 50 chars — stored data lost)
                    database: format!("{:?}", database),
                    gene_count: n.gene_count.unwrap_or(0),
                    is_enriched: false,
                    ..Default::default()
                }).collect();

            let scores = executor.compute_pathway_enrichment_llm(&gene_list, &pathway_nodes).await;
            // E9 / doctrine (2026-12-01): is_enriched = the model's YES; no FDR is written from a model reply (it was `1 − model score`, a
            // fabricated statistic). `significance_threshold` applies to a REAL p-value / FDR once the engine computes one (data gap: pathway
            // gene membership is not on these nodes yet).
            // 2026-12-06 (register: an ignored input and a dropped result). The threshold was discarded silently, and a pathway the model did
            // not answer for was returned as not enriched — or, with every not-enriched pathway, left out. Now every JUDGED pathway is
            // returned (yes and no), the unjudged ones are named, and the threshold is said not to apply: it is a p-value / FDR level and
            // none is computed here — the judgement is the model's yes or no, and pathway gene membership is not on these nodes.
            let mut judged: Vec<BiologicalPathway> = Vec::new();
            let mut unjudged: Vec<String> = Vec::new();
            for mut pw in pathway_nodes {
                match scores.iter().find(|(id, _)| *id == pw.pathway_id) {
                    Some((_, yes)) => { pw.is_enriched = *yes; judged.push(pw); }
                    None => unjudged.push(pw.pathway_id.clone()),
                }
            }
            let judged_yes = judged.iter().filter(|pw| pw.is_enriched).count();
            let (judged_no, judged_total) = (judged.len() - judged_yes, judged.len());
            Ok(BiologyModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                enrichment_results: Some(judged),
                query_result: Some(serde_json::json!({
                    "pathways_judged": judged_total,
                    "judged_yes": judged_yes,
                    "judged_no": judged_no,
                    "unjudged": unjudged,
                    "unjudged_reason": "the model gave no yes or no for the pathway (a failed call, or a reply without an answer)",
                    "significance_threshold": significance_threshold,
                    "threshold_applied": false,
                    "threshold_note": "the threshold is a p-value / FDR level; none is computed here — enrichment is the model's yes or no, and pathway gene membership is not on these nodes",
                    "database": format!("{:?}", database),
                })),
                ..Default::default()
            })
        }

        // 2026-12-11 (register: an echo — "a graph is built from the description; the measurement is not read"). The arm formatted
        // `data.file_path`/`tissue`/`species` into a source description and handed it to `create_graph`: a graph of words, with
        // `spot_count`/`gene_count` never read. Now `data` is kept as the graph's source description ONLY, and every node, edge and number
        // is computed from the MEASUREMENT the input carries (`measurement`: spots with coordinates and per-gene counts, the neighbourhood
        // rule, the Gi* gene list, the permutation request) — spatial_tx_graph below holds the algorithm and the formulas. Without a
        // measurement the action does not report a successful analysis built from words: it fails naming exactly what the analysis needs.
        BiologyModalityAction::AnalyzeSpatialTranscriptomics { data, measurement, project_id, judge } => {
            match measurement {
                Some(m) => Ok(spatial_tx_graph(&executor, &data, &m, project_id, judge).await),
                None => Ok(BiologyModalityOutput { success: false, error: Some(
                    "spatial transcriptomics analysis needs the measurement: `measurement.spots` — each spot with finite `x`/`y` coordinates and its per-gene `counts` — plus, stated, the neighbourhood rule (`neighbourhood`: k or radius), the genes for Getis–Ord Gi* (`getis_ord_genes`), and a permutation count/seed if a permutation p-value is wanted; the input carried no `measurement`, so NO analysis was performed and no graph was built (`data` is only the description of a file: tissue/species/declared counts are kept as source text, and a graph from its words alone is the echo this row closes)".to_string()), ..Default::default() }),
            }
        }

        BiologyModalityAction::ClassifyCellTypes { expression_profiles, reference_atlas } => {
            if expression_profiles.is_empty() {
                return Ok(BiologyModalityOutput { success: true, cell_type_assignments: Some(vec![]), ..Default::default() });
            }
            // Build pseudo-clusters from profiles by their cluster_id
            let mut cluster_map: HashMap<u64, Vec<&CellExpressionProfile>> = HashMap::new();
            for p in &expression_profiles {
                if let Some(cid) = p.cluster_id { cluster_map.entry(cid).or_default().push(p); }
            }
            let pseudo_clusters: Vec<CellCluster> = cluster_map.iter().map(|(cid, cells)| {
                let mut top_genes: Vec<String> = cells.iter()
                    .flat_map(|c| c.gene_expression.iter().filter(|(_, &v)| v > 1.0).map(|(g, _)| g.clone()))
                    .collect();
                top_genes.sort(); top_genes.dedup();
                CellCluster { cluster_id: *cid, cluster_name: format!("Cluster_{}", cid), cell_count: cells.len() as u32, marker_genes: top_genes, ..Default::default() }
            }).collect();

            let tissue = reference_atlas.as_deref().unwrap_or("unknown tissue");
            let assignments = executor.classify_cell_types_llm(&pseudo_clusters, tissue).await;
            let result: Vec<(String, String)> = assignments.iter().map(|(id, ct)| (format!("Cluster_{}", id), ct.clone())).collect();
            Ok(BiologyModalityOutput { success: true, cell_type_assignments: Some(result), ..Default::default() })
        }

        BiologyModalityAction::BuildRegulatoryNetwork { graph_id, evidence_types } => {
            // HONESTY (audit item 4/9, R-FAB): this arm used to record "regulatory-network construction" (a version note / a fabricated node) while it did none of that work. It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(BiologyModalityOutput { success: false, error: Some("regulatory-network construction is not implemented: nothing was done (the previous output fabricated a record claiming it had been)".to_string()), ..Default::default() }); }
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            graph.version += 1; graph.updated_at = now.clone();
            graph.version_notes.push(VersionNote { version: graph.version, note: format!("Regulatory network built from evidence: {:?}", evidence_types.iter().map(|e| format!("{:?}", e)).collect::<Vec<_>>().join(", ")), step_index: None, timestamp: now, change_type: ChangeType::Updated });
            executor.save_graph(&graph)?;
            Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BiologyModalityAction::AnalyzeCommunity { species_data, diversity_metrics, network_analysis } => {
            let species_records: Vec<SpeciesRecord> = species_data.iter().enumerate().map(|(i, obs)| {
                SpeciesRecord {
                    species_id: executor.generate_id() + i as u64,
                    scientific_name: obs.species_name.clone(),
                    common_name: None,
                    taxonomy: TaxonomyInfo { species: obs.species_name.clone(), ..Default::default() },
                    observation_count: obs.count,
                    location: obs.location,
                    habitat: None,
                    conservation_status: conservation_status_of(obs.iucn_category.as_deref()),
                    acoustic_signature_id: None,
                    thermal_signature_id: None,
                }
            }).collect();

            let biodiversity = if diversity_metrics && !species_records.is_empty() {
                let n: f64 = species_records.iter().map(|s| s.observation_count as f64).sum();
                let shannon: f64 = species_records.iter().map(|s| {
                    let p = s.observation_count as f64 / n.max(1.0);
                    if p > 0.0 { -p * p.ln() } else { 0.0 }
                }).sum();
                let simpson: f64 = 1.0 - species_records.iter().map(|s| {
                    let p = s.observation_count as f64 / n.max(1.0);
                    p * p
                }).sum::<f64>();
                let richness = species_records.len() as u32;
                let max_shannon = (richness as f64).ln();
                let evenness = if max_shannon > 0.0 { shannon / max_shannon } else { 0.0 };
                Some(BiodiversityMetrics { shannon_index: shannon, simpson_index: simpson, species_richness: richness, evenness, ..Default::default() })
            } else { None };

            // 2026-12-06 (register: an ignored input): `network_analysis` was never read. What this input can carry is co-occurrence — two
            // species recorded in the same place — so that is the network computed: one interaction per species pair that shares a place,
            // typed Custom("CoOccursWith"), its strength the share of the pair's places held in common, its evidence the count. No feeding,
            // competing or mutualistic interaction is inferred from counts.
            let ecological_interactions: Vec<EcologicalInteraction> = if network_analysis {
                let cell = |loc: Option<[f64; 2]>| loc.map(|l| format!("{:.3}:{:.3}", l[0], l[1]));
                let mut places: HashMap<&str, std::collections::BTreeSet<String>> = HashMap::new();
                for obs in &species_data {
                    if let Some(c) = cell(obs.location) { places.entry(obs.species_name.as_str()).or_default().insert(c); }
                }
                let mut names: Vec<&str> = places.keys().copied().collect();
                names.sort_unstable();
                let mut out = Vec::new();
                for i in 0..names.len() {
                    for j in (i + 1)..names.len() {
                        let (a, b) = (&places[names[i]], &places[names[j]]);
                        let shared = a.intersection(b).count();
                        if shared == 0 { continue; }
                        let union = a.union(b).count();
                        out.push(EcologicalInteraction {
                            interaction_id: executor.generate_id(),
                            species_a: names[i].to_string(),
                            species_b: names[j].to_string(),
                            interaction_type: EcologicalInteractionType::Custom("CoOccursWith".into()),
                            strength: shared as f32 / union.max(1) as f32,
                            evidence: format!("recorded together in {shared} place(s) (0.001° cells); strength = the places held in common over all places of the two species; no other interaction is inferred"),
                            ecosystem: None,
                        });
                    }
                }
                out
            } else {
                Vec::new()
            };
            let analysis = BiologyAnalysisResult {
                analysis_id: executor.generate_id(),
                source_description: format!(
                    "EcologicalCommunity: {} species {} observations; network analysis {}",
                    species_records.len(), species_records.iter().map(|s| s.observation_count).sum::<u32>(),
                    if network_analysis { format!("requested: {} co-occurrence interaction(s) computed from shared places", ecological_interactions.len()) } else { "not requested".to_string() }),
                organism: "multi-species".into(),
                biological_scale: BiologicalScale::Ecosystem,
                species_detected: species_records,
                biodiversity_metrics: biodiversity,
                ecological_interactions,
                ..Default::default()
            };
            Ok(create_graph(&executor, analysis, 0, false).await)
        }

        BiologyModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                BiologyGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                BiologyGraphQuery::PathwaysByCategory { category } => {
                    let pws: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::PathwayNode))
                        .filter(|n| n.keywords.iter().any(|k| k.to_lowercase().contains(&category.to_lowercase())))
                        .collect();
                    serde_json::json!({ "pathways": pws })
                }
                BiologyGraphQuery::CellTypesByTissue { tissue_name } => {
                    // 2026-12-06 (register: an ignored input): the tissue was echoed and never read — every cell type was returned. A cell
                    // type is kept when its tissues of origin (kept on the node since 2026-12-06) contain the name; a node built before
                    // that states no tissue and is counted, never taken as in or out of the tissue.
                    let t = tissue_name.to_lowercase();
                    let (cts, _): (Vec<_>, Vec<_>) = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::CellTypeNode))
                        .partition(|n| n.tissue.as_deref().map_or(false, |x| x.to_lowercase().contains(&t)));
                    let not_stated = graph.nodes.iter().filter(|n| matches!(n.node_type, BiologyNodeType::CellTypeNode) && n.tissue.is_none()).count();
                    serde_json::json!({ "cell_types": cts, "tissue": tissue_name, "cell_types_in_tissue": cts.len(), "cell_types_without_stated_tissue": not_stated })
                }
                BiologyGraphQuery::DiseaseAssociations { disease_name } => {
                    let dis: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::DiseaseNode))
                        .filter(|n| n.content.to_lowercase().contains(&disease_name.to_lowercase()))
                        .collect();
                    serde_json::json!({ "diseases": dis })
                }
                BiologyGraphQuery::EnrichedPathways => {
                    let enriched: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::PathwayNode))
                        .filter(|n| n.content.contains("enriched=true")) // the node's OWN attribute (its content records `enriched=`); this query used to read an invented hotness grade that encoded the same flag
                        .collect();
                    serde_json::json!({ "enriched_pathways": enriched })
                }
                BiologyGraphQuery::SpeciesByHabitat { habitat_type } => {
                    // 2026-12-06 (register: an ignored input): the habitat was echoed and never read — every species was returned. A
                    // species is kept when its recorded habitat (kept on the node since 2026-12-06) contains the name; a node built before
                    // that, or from a record with no habitat, states none and is counted.
                    let h = habitat_type.to_lowercase();
                    let (species, _): (Vec<_>, Vec<_>) = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::SpeciesNode))
                        .partition(|n| n.habitat.as_deref().map_or(false, |x| x.to_lowercase().contains(&h)));
                    let not_stated = graph.nodes.iter().filter(|n| matches!(n.node_type, BiologyNodeType::SpeciesNode) && n.habitat.is_none()).count();
                    serde_json::json!({ "species": species, "habitat_filter": habitat_type, "species_in_habitat": species.len(), "species_without_stated_habitat": not_stated })
                }
                BiologyGraphQuery::DrugTargets => {
                    let dts: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::DrugTargetNode))
                        .collect();
                    serde_json::json!({ "drug_targets": dts })
                }
                BiologyGraphQuery::RegulatedBy { gene_symbol } => {
                    let regs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, BiologyNodeType::RegulatoryEdgeNode))
                        .filter(|n| n.biological_id.as_deref().map(|id| id.contains(&gene_symbol)).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "regulatory_edges": regs })
                }
                BiologyGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, BiologyEdgeType::GenomicSequenceIn | BiologyEdgeType::StructureIn112 | BiologyEdgeType::ChemistryOf | BiologyEdgeType::MetabolicHeatIn | BiologyEdgeType::AcousticSignatureIn | BiologyEdgeType::VegetationSignalIn | BiologyEdgeType::GeospatialLocation))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                BiologyGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                BiologyGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                BiologyGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(BiologyModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        BiologyModalityAction::ReadKgml { path, project_id, judge } => Ok(kgml_graph(&executor, &path, project_id, judge).await),
        BiologyModalityAction::ReadSbml { path, project_id } => Ok(sbml_graph(&executor, &path, project_id).await),
        BiologyModalityAction::ReadGmt { path, project_id } => Ok(gmt_graph(&executor, &path, project_id).await),
        BiologyModalityAction::ReadPeaks { path, project_id } => Ok(peaks_graph(&executor, &path, project_id).await),
        BiologyModalityAction::ReadSingleCellMatrix { path, project_id } => Ok(scrna_graph(&executor, &path, project_id).await),
        BiologyModalityAction::ReadMetabolites { path, project_id } => Ok(metabolites_graph(&executor, &path, project_id).await),
        BiologyModalityAction::ReadBioPax { path, project_id } => Ok(biopax_graph(&executor, &path, project_id).await),

        BiologyModalityAction::ReadRegulatoryNetwork { path, judge: run_judge } => {
            let mut r = grn::read_grn(&path)?;
            if run_judge { judge_grn(&executor, &mut r).await; }
            // 2026-12-03: the network's regulators with their targets, as an analysis `CreateGraph` can graph (`Transcribes`). The file states "source regulates target";
            // it does not state that a regulator is a transcription factor by any other measure, which the family field says.
            let transcription_factors: Vec<TranscriptionFactor> = grn::regulators(&r).into_iter().enumerate().map(|(i, (gene, targets))| TranscriptionFactor {
                tf_id: i as u64 + 1, gene_symbol: gene, tf_family: "not stated (a regulator in a regulatory-network file)".to_string(), binding_motif: None,
                target_gene_count: targets.len() as u32, target_genes: targets, expression_level: None, activity_score: None, cell_type_specific: false,
            }).collect();
            let analysis = BiologyAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("regulatory network {path}"), transcription_factors, ..Default::default() };
            Ok(BiologyModalityOutput { success: true, analysis: Some(analysis), query_result: Some(r), ..Default::default() })
        }

        BiologyModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BiologyModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                BiologySemanticHook::OnGraphCreated | BiologySemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    // Keep this run's accepted and rejected records; exact repeats are not appended twice.
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(BiologyGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                BiologySemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                BiologySemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(BiologyModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        BiologyModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-03: formats that are a plain view of the STORED graph are written; the others still fail below
            if matches!(format, BiologyExportFormat::GraphML | BiologyExportFormat::Cytoscape_JSON | BiologyExportFormat::TSV_Network) {
                let graph = executor.load_graph(graph_id)?;
                let nodes: Vec<export::XNode> = graph.nodes.iter().map(|n| export::XNode { id: n.node_id, kind: format!("{:?}", n.node_type), label: n.content.clone() }).collect();
                let edges: Vec<export::XEdge> = graph.edges.iter().map(|e| export::XEdge { from: e.from_node, to: e.to_node, kind: format!("{:?}", e.edge_type), weight: e.weight }).collect();
                let (extension, text) = match format {
                    BiologyExportFormat::GraphML => ("graphml", export::graphml(&nodes, &edges)),
                    BiologyExportFormat::Cytoscape_JSON => ("json", export::cytoscape_json(&nodes, &edges)),
                    _ => ("tsv", export::tsv(&nodes, &edges)),
                };
                let dir = std::path::Path::new(&env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("exports");
                let path = dir.join(format!("biology_{}_{}.{}", graph_id, executor.generate_id(), extension));
                return Ok(match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
                    Ok(()) => BiologyModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path.to_string_lossy().to_string()), ..Default::default() },
                    Err(e) => BiologyModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(BiologyModalityOutput { success: false, error: Some("biology export is not implemented: nothing was written (no file exists at any path this arm used to report)".to_string()), ..Default::default() }); }
            let ext = match &format {
                BiologyExportFormat::SBML => "xml",
                BiologyExportFormat::BioPAX => "owl",
                BiologyExportFormat::GraphML => "graphml",
                BiologyExportFormat::Cytoscape_JSON => "json",
                BiologyExportFormat::GMT => "gmt",
                BiologyExportFormat::TSV_Network => "tsv",
                BiologyExportFormat::KEGG_KGML => "xml",
                BiologyExportFormat::GeoJSON => "geojson",
                BiologyExportFormat::Custom(ext) => ext.as_str(),
            };
            let export_path = format!("/tmp/biology_export_{}_{:?}.{}", graph_id, format, ext);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(BiologyModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        BiologyModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("biology", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(BiologyModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(BiologyModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        BiologyModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    BiologyOperation::RunPathwayEnrichment { gene_list, database } => {
                        // 2026-11-26: the previous body asked the model for an "enrichment score" and added 0.3 x that score to the node's
                        // HOTNESS — a self-reported score (forbidden) written into a value that means OBSERVED USE only. Real enrichment is a
                        // hypergeometric / Fisher test of `gene_list` against each pathway's MEMBER gene set; pathway nodes here carry no member
                        // genes (gene_count only). Needs pathway gene-set DATA (Reactome / KEGG / GO through quarantine). Reported, nothing written.
                        let _ = (&gene_list, &database);
                        not_done.push("RunPathwayEnrichment: not done — needs pathway member gene sets (Reactome / KEGG / GO data) for a hypergeometric test; the previous body wrote a model score into hotness (removed)".to_string());
                    }
                    BiologyOperation::ClusterCellTypes => { not_done.push("ClusterCellTypes: not done — the stored graph holds RESULTS, not the source data / model this needs; run an expression-matrix analysis with the data (the previous body only wrote a version note claiming the work)".to_string()); }
                    BiologyOperation::InferSignalingPaths => { not_done.push("InferSignalingPaths: not done — the stored graph holds RESULTS, not the source data / model this needs; run a pathway analysis with the source data (the previous body only wrote a version note claiming the work)".to_string()); }
                    BiologyOperation::CrossLinkToGenomics { dna_graph_id } => { let _ = (&dna_graph_id,); not_done.push("CrossLinkToGenomics: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                    BiologyOperation::CrossLinkToProteomics { prot_graph_id } => { let _ = (&prot_graph_id,); not_done.push("CrossLinkToProteomics: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                    BiologyOperation::CrossLinkToChemistry { chem_graph_id } => { let _ = (&chem_graph_id,); not_done.push("CrossLinkToChemistry: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                    BiologyOperation::ComputeBiodiversity => {
                        let species_nodes: Vec<&BiologyGraphNode> = graph.nodes.iter().filter(|n| matches!(n.node_type, BiologyNodeType::SpeciesNode)).collect();
                        // 2026-11-26: the previous body reported a "Shannon index" computed with EQUAL abundance for every species — that is just
                        // ln(richness), not Shannon diversity. Species nodes carry no abundance counts, so only RICHNESS (the number of distinct
                        // species nodes) is measured; Shannon / Simpson need per-species counts (reported, not invented).
                        if !species_nodes.is_empty() {
                            let richness = species_nodes.len() as u32;
                            graph.version_notes.push(VersionNote { version: graph.version + 1, note: format!("Species richness = {} (distinct species nodes). Shannon / Simpson not computed: no per-species abundance counts in the graph", richness), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                            graph.version += 1;
                        }
                        not_done.push("ComputeBiodiversity: Shannon / Simpson not computed — the graph has no per-species abundance counts (richness only was measured)".to_string());
                    }
                    BiologyOperation::ExportNetworkFile => { not_done.push("ExportNetworkFile: not implemented (its body was empty; it used to count as success)".to_string()); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(BiologyModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("biology", source_graph::record_starts, judge::confirm_blocking) {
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
    if input_json.is_empty() { eprintln!("Usage: biology --input '<json>'"); std::process::exit(1); }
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
                "error": format!("No raw biology data provided for action '{}' — this call appears to be a text-only mention with no attached data file; real biology analysis requires an actual data file", action_type)
            }));
            std::process::exit(1);
        }
    }
    let input: BiologyModalityAction = match serde_json::from_str(&input_json) {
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

/// E10 §A 59 + 53 (2026-12-01): the GRN JUDGEMENT SITES.
///   59 — an edge whose records carry a free-text label (not a number, not a listed sign word) has sign UNKNOWN; each DISTINCT label is judged
///        "does it mean activation?" then, if not, "does it mean repression?" (strength-N yes/no each). A label judged neither stays unknown
///        (never guessed). Judged signs fill the edges (`sign_judgement` records how) and FFL coherence is recomputed where all three signs are
///        now known.
///   53 — "is this gene a regulatory hub?": the degree rule only NOMINATES (out-degree at or above the distribution's upper quartile and >= 2);
///        each nominee is judged with the whole degree distribution in the question. Every gene keeps its measured degrees; nominees carry
///        `hub_judgement`.
async fn judge_grn(executor: &PipelineExecutor, r: &mut serde_json::Value) {
    let ask = move |p: String| async move { executor.llm_zero_shot(&p, 20).await };
    // ── 59: free-text labels → judged signs (per distinct label)
    let mut labels: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for e in r["edges"].as_array().cloned().unwrap_or_default() {
        if !e["sign"].is_null() || e["sign_conflict"].as_bool() == Some(true) { continue; }
        for rec in e["records"].as_array().cloned().unwrap_or_default() {
            if let Some(l) = rec["label"].as_str().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()) { labels.insert(l); }
        }
    }
    let mut meaning: std::collections::HashMap<String, (Option<i64>, serde_json::Value)> = std::collections::HashMap::new();
    for l in labels {
        let qa = format!("In a gene regulatory network file, edges (regulator → target) are labelled with the word or phrase \"{l}\". Does this label mean ACTIVATION (positive regulation: the regulator increases the target's expression)?");
        if judge::confirm(ask, &qa, true).await {
            meaning.insert(l.clone(), (Some(1), judge::verdict_record("biology:grn_sign", "free-text edge label (no listed sign word)", &qa, true)));
            continue;
        }
        let qr = format!("In a gene regulatory network file, edges (regulator → target) are labelled with the word or phrase \"{l}\". Does this label mean REPRESSION (negative regulation: the regulator decreases the target's expression)?");
        let rep = judge::confirm(ask, &qr, true).await;
        meaning.insert(l.clone(), (if rep { Some(-1) } else { None }, judge::verdict_record("biology:grn_sign", "free-text edge label (no listed sign word)", &qr, rep)));
    }
    if let Some(edges) = r.get_mut("edges").and_then(|e| e.as_array_mut()) {
        for e in edges.iter_mut() {
            if !e["sign"].is_null() || e["sign_conflict"].as_bool() == Some(true) { continue; }
            let judged: std::collections::BTreeSet<i64> = e["records"].as_array().cloned().unwrap_or_default().iter()
                .filter_map(|rec| rec["label"].as_str().map(|x| x.trim().to_string()))
                .filter_map(|l| meaning.get(&l).and_then(|m| m.0)).collect();
            let recs: Vec<serde_json::Value> = e["records"].as_array().cloned().unwrap_or_default().iter()
                .filter_map(|rec| rec["label"].as_str().and_then(|l| meaning.get(l.trim())).map(|m| m.1.clone())).collect();
            if !recs.is_empty() { e["sign_judgement"] = serde_json::json!(recs); }
            match judged.len() {
                1 => { e["sign"] = serde_json::json!(judged.iter().next().copied()); e["sign_basis"] = serde_json::json!("judged from a free-text label"); }
                n if n > 1 => { e["sign_conflict"] = serde_json::json!(true); }
                _ => {}
            }
        }
    }
    // recompute FFL coherence with the judged signs (only where all three are known)
    let sign_of: std::collections::HashMap<(String, String), i64> = r["edges"].as_array().cloned().unwrap_or_default().iter()
        .filter_map(|e| Some(((e["source"].as_str()?.to_string(), e["target"].as_str()?.to_string()), e["sign"].as_i64()?))).collect();
    if let Some(ffls) = r.get_mut("feed_forward_loops").and_then(|f| f.as_array_mut()) {
        for f in ffls.iter_mut() {
            let (x, y, z) = (f["x"].as_str().unwrap_or("").to_string(), f["y"].as_str().unwrap_or("").to_string(), f["z"].as_str().unwrap_or("").to_string());
            let get = |a: &str, b: &str| sign_of.get(&(a.to_string(), b.to_string())).copied();
            if let (Some(a), Some(b), Some(c)) = (get(&x, &y), get(&y, &z), get(&x, &z)) { f["coherent"] = serde_json::json!(c == a * b); }
        }
    }
    // ── 53: hub nominees (upper quartile of out-degree, >= 2) judged with the distribution
    let mut outs: Vec<u64> = r["genes"].as_array().cloned().unwrap_or_default().iter().filter_map(|g| g["out_degree"].as_u64()).collect();
    if outs.is_empty() { return; }
    outs.sort_unstable();
    let q = |p: f64| outs[((outs.len() - 1) as f64 * p).round() as usize];
    let (median, p75, max) = (q(0.5), q(0.75), *outs.last().unwrap_or(&0));
    let n_genes = outs.len();
    let edges_n = r["edges"].as_array().map(|e| e.len()).unwrap_or(0);
    if let Some(genes) = r.get_mut("genes").and_then(|g| g.as_array_mut()) {
        for g in genes.iter_mut() {
            let od = g["out_degree"].as_u64().unwrap_or(0);
            if od < p75.max(2) { continue; }
            let qh = format!(
                "Gene regulatory network of {n_genes} genes and {edges_n} regulatory edges. Out-degree (number of genes each regulates): median {median}, \
                 upper quartile {p75}, maximum {max}. Gene \"{}\" regulates {od} genes and is regulated by {}. Is \"{}\" a REGULATORY HUB of this \
                 network (a regulator controlling an unusually large share of it)?",
                g["name"].as_str().unwrap_or("?"), g["in_degree"], g["name"].as_str().unwrap_or("?"));
            let yes = judge::confirm(ask, &qh, true).await;
            g["hub_judgement"] = judge::verdict_record("biology:grn_hub", "out-degree >= upper quartile and >= 2 (nomination)", &qh, yes);
        }
    }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(BiologyModalityOutput { success: true, enrichment_results: Some(vec![BiologicalPathway::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.pathways.len(), 1);
        assert!(results_as_analysis(BiologyModalityOutput { success: false, enrichment_results: Some(vec![BiologicalPathway::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(BiologyModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

// 2026-12-11: tests for the real spatial-transcriptomics computation (AnalyzeSpatialTranscriptomics),
// every expected value worked by hand in a comment.
#[cfg(test)]
mod spatial_tx_tests {
    use super::*;

    fn row_spots() -> Vec<SpatialSpotCounts> {
        vec![
            // four spots in a row at x = 0,1,2,3 (radius 1.0 → the path 0–1–2–3);
            // CLUSTERED is 10,10,0,0 (two spots hold it), CHECKER is 10,0,10,0
            SpatialSpotCounts { barcode: Some("A".into()), x: 0.0, y: 0.0, counts: HashMap::from([("CLUSTERED".to_string(), 10.0), ("CHECKER".to_string(), 10.0)]) },
            SpatialSpotCounts { barcode: Some("B".into()), x: 1.0, y: 0.0, counts: HashMap::from([("CLUSTERED".to_string(), 10.0), ("CHECKER".to_string(), 0.0)]) },
            SpatialSpotCounts { barcode: Some("C".into()), x: 2.0, y: 0.0, counts: HashMap::from([("CLUSTERED".to_string(), 0.0), ("CHECKER".to_string(), 10.0)]) },
            SpatialSpotCounts { barcode: Some("D".into()), x: 3.0, y: 0.0, counts: HashMap::from([("CLUSTERED".to_string(), 0.0), ("CHECKER".to_string(), 0.0)]) },
        ]
    }

    /// Four spots in a row, radius 1.0 → neighbour pairs (0,1),(1,2),(2,3), S0 = 6.
    /// CLUSTERED = [10,10,0,0]: mean 5, deviations [5,5,−5,−5], Σz² = 100.
    ///   num = 2·(25 − 25 + 25) = 50 → I = (4/6)(50/100) = +1/3 (positively autocorrelated: the gene sits in one block)
    ///   E[I] = −1/3; b2 = 4·(5⁴·4)/100² = 1; S1 = 4·3 = 12; S2 = 4·(1+4+4+1) = 40;
    ///   Var = [4(7·12 − 4·40 + 3·36) − 1(12·12 − 8·40 + 6·36)] / (3·2·1·36) = (128 − 40)/216 = 88/216 = 0.40740…
    ///   z = (2/3)/sqrt(12/11) = sqrt(12/11) ≈ 1.0444661; p = erfc(1.0444661/√2) ≈ 0.29628
    /// CHECKER = [10,0,10,0]: num = 2·(−25−25−25) = −150 → I = (4/6)(−150/100) = −1 (checkerboard)
    /// Gi* of CLUSTERED (self included): spot A: (20 − 5·2)/(5·sqrt((4·2−4)/3)) = 10/(5·sqrt(4/3)) = √3 ≈ +1.7320508;
    ///   B: (20 − 15)/(5·sqrt((12−9)/3)) = +1; C: (10 − 15)/5 = −1; D: (0 − 10)/(5·sqrt(4/3)) = −√3.
    #[test]
    fn four_spots_in_a_row_clustered_vs_checkerboarded() {
        let (kept, bad_coords, bad_counts) = measured_spots(&row_spots());
        assert_eq!((kept.len(), bad_coords, bad_counts), (4, 0, 0));
        let nb = resolve_neighbourhood(&kept, Some(&SpatialNeighbourhood::Radius { radius: 1.0 }));
        assert_eq!(nb.rule.as_str(), "radius");
        assert_eq!(nb.pairs, vec![(0, 1), (1, 2), (2, 3)]);

        let genes = measured_genes(&kept);
        assert_eq!(genes, vec!["CHECKER".to_string(), "CLUSTERED".to_string()]);
        let mut rows: HashMap<String, GeneSpatialStats> = HashMap::new();
        for g in &genes {
            let x: Vec<f64> = kept.iter().map(|s| spot_count_at(s, g)).collect();
            rows.insert(g.clone(), gene_moran(&x, g, &nb.pairs, None));
        }
        let cl = &rows["CLUSTERED"];
        let ck = &rows["CHECKER"];
        assert!((cl.morans_i.unwrap() - 1.0 / 3.0).abs() < 1e-12);
        assert!((ck.morans_i.unwrap() - (-1.0)).abs() < 1e-12); // the checkerboard's I is exactly −1 up to float rounding
        assert!((cl.expected.unwrap() - (-1.0 / 3.0)).abs() < 1e-12);
        assert!((cl.variance_normality.unwrap() - 88.0 / 216.0).abs() < 1e-12);
        // z = sqrt(12/11) ≈ +1.0444661 for the clustered gene, its negative for the checkerboarded one
        assert!((cl.z.unwrap() - 1.0444661).abs() < 1e-4);
        assert!((ck.z.unwrap() - (-1.0444661)).abs() < 1e-4);
        assert!((cl.p_normal_two_sided.unwrap() - 0.29628).abs() < 0.002); // normal approximation
        assert!(cl.p_permutation.is_none() && ck.p_permutation.is_none()); // the input asked for none

        // Gi* of the clustered gene, per spot, hand-worked above
        let x: Vec<f64> = kept.iter().map(|s| spot_count_at(s, "CLUSTERED")).collect();
        let (z, reason) = getis_ord_star(&x, &nb.pairs);
        assert!(reason.is_none());
        let expect = [1.7320508_f64, 1.0, -1.0, -1.7320508];
        for (i, e) in expect.iter().enumerate() { assert!((z[i].unwrap() - e).abs() < 1e-6, "spot {i}: {:?} vs {e}", z[i]); }
        // at N = 4 none of these Gi* scores passes the two-sided 5% critical value
        assert!(z.iter().all(|z| z.map(|v| v.abs() < 1.96).unwrap_or(false)));

        // permutation p-values: seeded, deterministic, two-sided on |I − E[I]|. Of the 6 distinct
        // arrangements of the multiset {10,10,0,0}, FOUR stand as far from E[I] = −1/3 as these two
        // genes do: the two block arrangements at I = +1/3 and the two checkerboards at I = −1
        // (both distances are 2/3); the two arrangements with a count at each end sit at I = −1/3,
        // distance 0. So the expected p is (1 + 999·4/6)/1000 ≈ 0.667 for EITHER gene. (2026-12-12:
        // this test first expected 1/3 for the clustered gene, overlooking that a checkerboard is as
        // far from E[I] as a block is; and without the comparison tolerance the two were being told
        // apart by a rounding difference of 1.6e-16.) 999 seeded shuffles: the band is the expectation
        // ± 4 standard deviations (σ ≈ 0.015).
        let p_cl_1 = gene_moran(&kept.iter().map(|s| spot_count_at(s, "CLUSTERED")).collect::<Vec<_>>(), "CLUSTERED", &nb.pairs, Some((999, 42))).p_permutation.unwrap();
        let p_cl_2 = gene_moran(&kept.iter().map(|s| spot_count_at(s, "CLUSTERED")).collect::<Vec<_>>(), "CLUSTERED", &nb.pairs, Some((999, 42))).p_permutation.unwrap();
        assert_eq!(p_cl_1, p_cl_2, "the same seed must give the same p");
        assert!(p_cl_1 > 0.60 && p_cl_1 < 0.73, "clustered p ≈ 2/3, got {p_cl_1}");
        let p_ck = gene_moran(&kept.iter().map(|s| spot_count_at(s, "CHECKER")).collect::<Vec<_>>(), "CHECKER", &nb.pairs, Some((999, 42))).p_permutation.unwrap();
        assert!(p_ck > 0.60 && p_ck < 0.73, "checkerboard p ≈ 2/3, got {p_ck}");

        // a chain of five spots (x = 0..4, radius 1) with the gene at spots 1 and 3, x = [0,1,0,1,0]:
        // mean 2/5, deviations [−2/5, 3/5, −2/5, 3/5, −2/5], Σ(x−x̄)² = 30/25 = 1.2; each of the
        // four edge products is −6/25, so I = (5/8)·(2·(−24/25))/1.2 = −1, E[I] = −1/4, distance 3/4.
        // Of its 10 arrangements only this one reaches 3/4 (the end pair and its mirror reach 17/24),
        // so only a shuffle that lands on the same arrangement counts: expected p = (1 + 999/10)/1000
        // = 0.101; the band is ± 4 standard deviations (σ ≈ 0.0095).
        let chain: Vec<MeasuredSpot> = (0..5).map(|i| MeasuredSpot {
            label: format!("s{i}"), x: i as f64, y: 0.0,
            counts: vec![("ALT".to_string(), if i == 1 || i == 3 { 1.0 } else { 0.0 })],
            total: if i == 1 || i == 3 { 1.0 } else { 0.0 },
        }).collect();
        let nb5 = resolve_neighbourhood(&chain, Some(&SpatialNeighbourhood::Radius { radius: 1.0 }));
        assert_eq!(nb5.pairs.len(), 4);
        let row5 = gene_moran(&[0.0, 1.0, 0.0, 1.0, 0.0], "ALT", &nb5.pairs, Some((999, 42)));
        assert!((row5.morans_i.unwrap() + 1.0).abs() < 1e-9);
        let p5 = row5.p_permutation.unwrap();
        assert!((p5 - 0.101).abs() < 0.04, "alternating p ≈ 0.101, got {p5}");

        // the ranking is by |z| (equal to within a rounding step here, CHECKER first) — no gene left out
        let mut ranked: Vec<&GeneSpatialStats> = rows.values().filter(|r| r.z.is_some()).collect();
        ranked.sort_by(|a, b| b.z.unwrap_or(0.0).abs().total_cmp(&a.z.unwrap_or(0.0).abs()).then(a.gene.cmp(&b.gene)));
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].gene, "CHECKER");
        assert_eq!(ranked[1].gene, "CLUSTERED");
    }

    /// One measured spot (plus one input spot with a NaN coordinate and one NaN count entry):
    /// nothing spatial is defined, every absence names its reason.
    #[test]
    fn single_spot_has_no_statistics_and_says_why() {
        let spots = vec![
            SpatialSpotCounts { barcode: None, x: 5.0, y: 6.0, counts: HashMap::from([("G".to_string(), 3.0), ("BAD".to_string(), f64::NAN)]) },
            SpatialSpotCounts { barcode: Some("nan".into()), x: f64::NAN, y: 6.0, counts: HashMap::new() },
        ];
        let (kept, bad_coords, bad_counts) = measured_spots(&spots);
        assert_eq!((kept.len(), bad_coords, bad_counts), (1, 1, 1));
        assert_eq!(kept[0].label, "spot_0"); // no barcode → the input index names the spot
        assert_eq!(kept[0].counts, vec![("G".to_string(), 3.0)]); // the NaN count entry is dropped, the gene with it
        let genes = measured_genes(&kept);
        assert_eq!(genes, vec!["G".to_string()]);

        let row = gene_moran(&[3.0], "G", &[], None);
        assert!(row.morans_i.is_none() && row.expected.is_none() && row.z.is_none());
        assert!(row.absent.iter().any(|a| a.contains("N = 1")), "the reason names the single-spot case: {:?}", row.absent);

        let (z, reason) = getis_ord_star(&[3.0], &[]);
        assert!(z.iter().all(|v| v.is_none()));
        assert!(reason.as_deref().unwrap_or("").contains("N − 1 = 0"));

        let nb = resolve_neighbourhood(&kept, Some(&SpatialNeighbourhood::Knn { k: 3 }));
        assert!(nb.pairs.is_empty()); // one spot: no other spot to neighbour
        assert!(nb.notes.iter().any(|n| n.contains("no other spot")));
    }

    /// A 2×2 grid, k = 2: each spot's two nearest are its orthogonal neighbours (distance 1; the
    /// diagonal is √2), so the union-symmetrized graph is the square's 4 edges. The default rule
    /// (nothing stated) is k = 6, clamped to N−1 = 3, and the output names both facts.
    #[test]
    fn tiny_grid_knn_and_default_clamp() {
        let spots = vec![
            SpatialSpotCounts { barcode: None, x: 0.0, y: 0.0, counts: HashMap::from([("G".to_string(), 1.0)]) },
            SpatialSpotCounts { barcode: None, x: 1.0, y: 0.0, counts: HashMap::from([("G".to_string(), 1.0)]) },
            SpatialSpotCounts { barcode: None, x: 0.0, y: 1.0, counts: HashMap::from([("G".to_string(), 1.0)]) },
            SpatialSpotCounts { barcode: None, x: 1.0, y: 1.0, counts: HashMap::from([("G".to_string(), 1.0)]) },
        ];
        let (kept, _, _) = measured_spots(&spots);
        let nb = resolve_neighbourhood(&kept, Some(&SpatialNeighbourhood::Knn { k: 2 }));
        assert_eq!(nb.k, Some(2));
        assert_eq!(nb.pairs, vec![(0, 1), (0, 2), (1, 3), (2, 3)]);
        assert_eq!(nb.pairs.len() * 2, 4 * 2); // S0 = 8, the square

        let nb_default = resolve_neighbourhood(&kept, None);
        assert_eq!(nb_default.k, Some(3)); // the method's k = 6, clamped to N − 1 = 3
        assert_eq!(nb_default.rule.as_str(), "knn");
        assert!(nb_default.source.contains("method default"));
        assert!(nb_default.notes.iter().any(|n| n.contains("3")), "the clamp is named: {:?}", nb_default.notes);
        assert_eq!(nb_default.pairs.len(), 6); // with k = N−1 every spot neighbours every other
    }
}
