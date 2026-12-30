//! Proteomics — Pipeline #112
//!
//! Protein-level analysis: structure, function, interactions, post-translational
//! modifications, expression, and pathway integration. Operates on mass-spec data,
//! FASTA/PDB sequences, interaction databases, and expression matrices.
//!
//! DISTINCT FROM:
//!   - DNA (107): genomic/sequence level; Proteomics works with expressed proteins,
//!     their 3D structure, modifications, abundances, and functional interactions.
//!     The proteome is the functional layer above the genome.
//!   - Chemistry (106): general molecular reactions; Proteomics specializes in
//!     proteins as biological machines — folding, binding sites, post-translational
//!     chemistry, and protein-protein interaction networks.
//!   - Biology (111): organism/pathway/cellular level; Proteomics provides the
//!     protein-resolution detail that feeds upward into biological models.
//!
//! CROSS-LINKS:
//!   107 (DNA)     → coding sequences → proteins, gene expression → protein abundance
//!   106 (Chem)    → enzyme mechanisms, small molecule binding, chemical modifications
//!   111 (Bio)     → pathway membership, cellular compartment, organism context
//!   126 (Hyper)   → hyperspectral tissue imaging identifies protein distributions
//!   105 (Math)    → structural bioinformatics scores, docking energies
//!   101 (Code)    → bioinformatics pipelines, analysis scripts
//!
//! STORAGE: ZSEI containers under /Modalities/Proteomics/

#[path = "../../shared/nan_null.rs"]
mod nan_null;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
mod structure;   // 2026-11-26: WIRED — native PDB / mmCIF / FASTA parsing, chain geometry, every CA–CA contact, secondary structure, mass, pI, global alignment (was written but never declared, so never compiled or used)
mod coverage; // 2026-12-16: residues of a protein covered by its placed peptides
mod shared_peptides; // 2026-12-16: peptides with evidence in more than one protein
mod seqprops;   // 2026-11-25: native protein sequence properties (port of the Biopython ProtParam methods; RDKit/Biopython removed path)
use std::env;

mod sif; // 2026-12-02: native interaction-list (SIF) reader
mod mgf;      // 2026-12-03: native MGF spectrum reader
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/xml.rs"]
mod xml;      // the shared native XML reader
mod mzml;     // 2026-12-03: native mzML reader (declared spectra; binary arrays not decoded)
mod uniprot;  // 2026-12-03: native UniProtKB flat-file reader
mod maxquant; // 2026-12-03: native MaxQuant proteinGroups.txt reader
mod mzid;
mod pepxml;       // 2026-12-15: pepXML identification reader (fills the same structure as mzIdentML)     // 2026-12-15: native mzIdentML reader (1.0 - 1.3): peptides, evidence, modifications, every spectrum identification
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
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

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ProteomicsModalityAction {
    /// 2026-12-02: NATIVE interaction list (SIF / three columns) → graph. Each distinct name is one protein node; the interaction word decides the edge: inhibits → Inhibits + InhibitedBy,
    /// activates → Activates + ActivatedBy, catalyzes → Catalyzes, substrate_of → SubstrateOf, pp / binding → InteractsWith, encoded_by → DerivedFromGene (to a gene reference node).
    /// Unknown words and unreadable lines are listed in `query_result`, never mapped by guess.
    ReadInteractions { path: String, project_id: u64 },
    /// 2026-12-03: NATIVE UniProtKB flat file (.txt / .dat entries) → protein graph with its stated domains, sites, bonds, signal peptides, modified residues, GO terms and locations.
    ReadUniProt {
        path: String,
        project_id: u64,
        #[serde(default)]
        judge: bool,
    },
    /// 2026-12-03: NATIVE MaxQuant `proteinGroups.txt` → protein and per-sample expression graph. MaxQuant has already applied its FDR, so no Q-value cut is added here.
    ReadProteinGroups {
        path: String,
        project_id: u64,
        /// judge co-expression nominations (strength-N yes/no); the host sets it
        #[serde(default)]
        judge: bool,
    },
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE FASTA sequence properties — every record of the file (no cap): length, molecular weight (average masses),
    /// isoelectric point (charge bisection, Bjellqvist-type pK set as used by EMBOSS/Biopython), GRAVY (Kyte–Doolittle), aromaticity, and Biopython's composition
    /// proxy for helix/turn/sheet fractions (labelled as a composition proxy, NOT a structure prediction). `not_native_yet` lists the instability index (DIWV table).
    SequenceProperties { file_path: String },
    /// 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): native structure study of a PDB / mmCIF file (structure.rs): every model (conformers as chains m<model>:<chain>),
    /// every residue with its CA position and B, chain geometry (radius of gyration, centroid, bounding box), EVERY CA–CA contact (< 8 Å, |i−j| >= 3), declared
    /// helix/sheet ranges and fractions, sequence mass and pI. No caps. The graph-mcp `protein_structure` extractor turns this into the full topology graph.
    AnalyzeStructureFile { path: String },
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze a protein sequence / structure / expression dataset
    Analyze {
        data: ProteomicsDataSource,
        extract_structure: bool,
        extract_interactions: bool,
        extract_modifications: bool,
        extract_expression: bool,
        extract_function: bool,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: ProteomicsAnalysisResult,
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
    /// Update graph with new experimental data
    UpdateGraph {
        graph_id: u64,
        updates: Vec<ProteomicsUpdate>,
        project_id: u64,
    },
    /// Predict protein structure from sequence (AlphaFold-style)
    PredictStructure {
        sequence: String,
        method: StructurePredictionMethod,
        include_confidence: bool,
    },
    /// Dock a ligand to a protein structure
    DockLigand {
        protein_graph_id: u64,
        protein_node_id: u64,
        ligand_smiles: String,
        binding_site_residues: Option<Vec<String>>,
        method: DockingMethod,
    },
    /// Compute protein-protein interaction network
    ComputePPINetwork {
        protein_ids: Vec<String>,
        interaction_db: PPIDatabase,
        confidence_threshold: f32,
        expand_neighbors: bool,
    },
    /// Analyze mass spectrometry output
    AnalyzeMassSpec {
        data: MassSpecData,
        quantification_method: QuantificationMethod,
        fdr_threshold: f32,
    },
    /// Map protein to known pathways
    MapPathways {
        protein_id: String,
        databases: Vec<PathwayDatabase>,
    },
    /// Align two or more protein sequences
    AlignSequences {
        sequences: Vec<ProteinSequenceEntry>,
        method: AlignmentMethod,
    },
    /// Compute structural similarity between two proteins
    StructuralAlignment {
        structure_a_id: u64,
        structure_b_id: u64,
        method: StructuralAlignmentMethod,
    },
    /// Query graph
    QueryGraph {
        graph_id: u64,
        query: ProteomicsGraphQuery,
    },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook {
        graph_id: u64,
        hook: ProteomicsSemanticHook,
    },
    /// Export proteomics products
    ExportProduct {
        graph_id: u64,
        format: ProteomicsExportFormat,
    },
    /// Stream to UI
    StreamToUI {
        graph_id: u64,
        session_id: String,
        display_mode: ProteomicsDisplayMode,
    },
    /// Headless processing (AGI-first)
    HeadlessProcess {
        graph_id: u64,
        operations: Vec<ProteomicsOperation>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsDataSource {
    /// FASTA file — one or more protein sequences
    FASTA {
        file_path: String,
        organism: Option<String>,
    },
    /// Protein Data Bank structure file
    PDB {
        file_path: String,
        pdb_id: Option<String>,
        chain_ids: Option<Vec<String>>,
    },
    /// mmCIF / PDBx structure file
    MMCIF {
        file_path: String,
        entry_id: Option<String>,
    },
    /// AlphaFold predicted structure
    AlphaFold {
        file_path: String,
        uniprot_id: Option<String>,
        include_pae: bool,       // predicted aligned error
    },
    /// Mass spectrometry results file
    MassSpec {
        file_path: String,
        format: MassSpecFormat,
        experiment_type: MassSpecExperimentType,
    },
    /// Proteome expression matrix (proteins × samples)
    ExpressionMatrix {
        file_path: String,
        format: ExpressionFormat,
        sample_metadata: Option<String>,
    },
    /// UniProt flat file or XML
    UniProt {
        file_path: String,
        accession_ids: Option<Vec<String>>,
    },
    /// STRING / BioGRID / IntAct interaction data
    InteractionDB {
        file_path: String,
        database: PPIDatabase,
        /// the project the interaction graph is stored in; without it nothing is stored and `Analyze` says so
        #[serde(default)]
        project_id: Option<u64>,
        species_taxid: Option<u32>,
    },
    /// Protein domain annotation (PFAM, PROSITE, InterPro)
    DomainAnnotation {
        file_path: String,
        database: DomainDatabase,
    },
    /// Live query against UniProt / PDB / STRING API
    RemoteQuery {
        database: RemoteDatabase,
        query: String,
        max_results: u32,
    },
    /// Multiple data sources combined
    MultiSource {
        sources: Vec<ProteomicsDataSource>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MassSpecFormat { #[default] MGF, mzML, mzXML, RAW, MaxQuant_TXT, Proteome_Discoverer_CSV, Skyline_CSV, MzIdentML, PepXML, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum MassSpecExperimentType {
    #[default] DataDependentAcquisition, DataIndependentAcquisition,
    TMT_Quantification, SILAC, iTRAQ, LabelFree, PRM, MRM, SWATH,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExpressionFormat { CSV, TSV, HDF5, AnnData, BioconductorRDS, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PPIDatabase { #[default] STRING, BioGRID, IntAct, DIP, HPRD, MINT, Reactome, HuRI, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DomainDatabase { #[default] Pfam, Prosite, InterPro, SCOP, CATH, SMART, TIGRfam, Panther }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PathwayDatabase { #[default] KEGG, Reactome, WikiPathways, BioCarta, MSigDB_Hallmarks, MSigDB_C2, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RemoteDatabase { #[default] UniProt, PDB, STRING, BioGRID, InterPro, KEGG }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StructurePredictionMethod { #[default] AlphaFold2, RoseTTAFold, ESMFold, OmegaFold, ColabFold, Rosetta, I_TASSER }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DockingMethod { #[default] AutoDock_Vina, GNINA, Glide, Gold, FlexX, rDock, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum QuantificationMethod { #[default] LabelFree_LFQ, TMT, SILAC, iTRAQ, SpectralCounting, Empower }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AlignmentMethod { #[default] ClustalOmega, MUSCLE, MAFFT, T_Coffee, Clustal_W }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StructuralAlignmentMethod { #[default] TM_Align, DALI, CE_Align, FATCAT, MaxSub }

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteomicsAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    pub organism: Option<String>,
    pub taxon_id: Option<u32>,

    // PROTEINS (core entities)
    pub proteins: Vec<Protein>,
    pub protein_isoforms: Vec<ProteinIsoform>,

    // STRUCTURE
    pub structures: Vec<ProteinStructure>,
    pub domains: Vec<ProteinDomain>,
    pub active_sites: Vec<ActiveSite>,
    pub binding_sites: Vec<BindingSite>,
    pub structural_motifs: Vec<StructuralMotif>,
    pub secondary_structure_regions: Vec<SecondaryStructureRegion>,

    // POST-TRANSLATIONAL MODIFICATIONS
    pub ptms: Vec<PostTranslationalModification>,
    pub glycosylation_sites: Vec<GlycosylationSite>,
    pub ubiquitination_sites: Vec<UbiquitinationSite>,
    pub cleavage_sites: Vec<CleavageSite>,
    pub disulfide_bonds: Vec<DisulfideBond>,
    pub signal_peptides: Vec<SignalPeptide>,

    // INTERACTIONS
    pub protein_protein_interactions: Vec<ProteinProteinInteraction>,
    pub protein_dna_interactions: Vec<ProteinDNAInteraction>,
    pub protein_ligand_interactions: Vec<ProteinLigandInteraction>,
    pub complexes: Vec<ProteinComplex>,

    // EXPRESSION
    pub expression_data: Vec<ProteinExpression>,
    pub differential_expression: Vec<DifferentialExpression>,

    // FUNCTIONAL ANNOTATION
    pub go_terms: Vec<GOTermAnnotation>,
    pub pathway_memberships: Vec<PathwayMembership>,
    pub enzyme_activities: Vec<EnzymeActivity>,
    pub subcellular_locations: Vec<SubcellularLocation>,

    // SEQUENCE ANALYSIS
    pub sequence_alignments: Vec<SequenceAlignment>,
    pub orthologs: Vec<OrthologRelation>,
    pub paralog_clusters: Vec<ParalogCluster>,

    // MASS SPEC
    pub ms_identifications: Vec<MSIdentification>,
    pub ms_quantifications: Vec<MSQuantification>,
    pub peptide_evidence: Vec<PeptideEvidence>,

    // METADATA
    pub processing_notes: Vec<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// PROTEIN CORE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Protein {
    pub protein_id: u64,
    pub accession: String,                  // UniProt accession, e.g. "P12345"
    pub entry_name: String,                 // UniProt entry name, e.g. "TP53_HUMAN"
    pub gene_name: Option<String>,
    pub full_name: String,
    pub sequence: String,                   // one-letter amino acid sequence
    pub sequence_length: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub molecular_weight_da: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub isoelectric_point: f32,
    pub organism: String,
    pub taxon_id: u32,
    pub existence_evidence: ProteinExistenceLevel,
    pub reviewed: bool,                     // UniProt reviewed (Swiss-Prot) vs. unreviewed (TrEMBL)
    pub domain_ids: Vec<u64>,
    pub ptm_ids: Vec<u64>,
    pub structure_ids: Vec<u64>,
    pub go_term_ids: Vec<u64>,
    pub pathway_ids: Vec<u64>,
    pub subcellular_location_ids: Vec<u64>,
    pub interaction_partner_ids: Vec<String>, // accessions
    pub disease_associations: Vec<String>,
    pub variants_known: u32,
    pub cross_references: HashMap<String, Vec<String>>,   // db → list of IDs
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProteinExistenceLevel {
    #[default] Uncertain,
    Predicted, InferredFromHomology,
    ExperimentalEvidenceProteinLevel, ExperimentalEvidenceTranscriptLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinIsoform {
    pub isoform_id: u64,
    pub parent_protein_id: u64,
    pub isoform_number: u32,
    pub sequence_changes: Vec<IsoformChange>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IsoformChange {
    pub change_type: IsoformChangeType,
    pub start_pos: u32,
    pub end_pos: u32,
    pub alternative_sequence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IsoformChangeType { #[default] Alternative, VSP_Missing, Extension }

// ─────────────────────────────────────────────────────────────────────────────
// STRUCTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinStructure {
    pub structure_id: u64,
    pub protein_id: u64,
    pub pdb_id: Option<String>,
    pub structure_method: StructureDeterminationMethod,
    pub resolution_angstrom: Option<f32>,
    pub chain_id: String,
    pub residue_count: u32,
    pub coverage_start: u32,              // residue number
    pub coverage_end: u32,
    pub file_path: Option<String>,
    pub tm_score: Option<f32>,            // for predicted structures
    pub plddt_mean: Option<f32>,          // AlphaFold per-residue confidence mean
    pub secondary_structure_summary: SecondaryStructureSummary,
    pub oligomerization_state: OligomerizationState,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum StructureDeterminationMethod {
    #[default] Unknown,
    X_Ray_Crystallography, NMR, CryoEM, CryoET, Neutron_Diffraction,
    AlphaFold2, RoseTTAFold, ESMFold, Homology_Modeling, Ab_Initio,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecondaryStructureSummary {
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub helix_fraction: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sheet_fraction: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub coil_fraction: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub turn_fraction: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum OligomerizationState { #[default] Unknown, Monomer, Dimer, Trimer, Tetramer, Hexamer, Octamer, Oligomer, Polymer }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecondaryStructureRegion {
    pub region_id: u64,
    pub protein_id: u64,
    pub region_type: SecondaryStructureType,
    pub start_residue: u32,
    pub end_residue: u32,
    pub length_aa: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SecondaryStructureType { #[default] AlphaHelix, BetaStrand, Turn, Loop, Coil, Helix310, PiHelix }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinDomain {
    pub domain_id: u64,
    pub protein_id: u64,
    pub domain_name: String,
    pub pfam_id: Option<String>,
    pub interpro_id: Option<String>,
    pub start_residue: u32,
    pub end_residue: u32,
    /// 2026-12-03: absent when the source states none
    #[serde(default)]
    pub e_value: Option<f64>,
    pub domain_function: Option<String>,
    pub is_catalytic: bool,
    pub is_binding: bool,
    pub structural_class: Option<String>,     // SCOP/CATH classification
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActiveSite {
    pub site_id: u64,
    pub protein_id: u64,
    pub residue_positions: Vec<ActiveSiteResidue>,
    pub catalytic_mechanism: Option<String>,
    pub substrate_specificity: Option<String>,
    pub cofactors: Vec<String>,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActiveSiteResidue {
    pub position: u32,
    pub amino_acid: char,
    pub role: ActiveSiteRole,
}

/// 2026-12-16 (READ, not judged): the role UniProt's `ACT_SITE` feature STATES in its note ("Proton acceptor", "Nucleophile", "Proton donor"...). A note that names two roles ("Proton donor/acceptor"), another role, or nothing states no single declared role: Unknown.
fn active_site_role_of_note(note: Option<&str>) -> ActiveSiteRole {
    let n = match note { Some(n) => n.trim().to_lowercase(), None => return ActiveSiteRole::Unknown };
    if n.contains('/') || n.contains(" and ") { return ActiveSiteRole::Unknown; }
    if n.starts_with("proton acceptor") { ActiveSiteRole::ProtonAcceptor }
    else if n.starts_with("proton donor") { ActiveSiteRole::ProtonDonor }
    else if n.starts_with("nucleophile") { ActiveSiteRole::Nucleophile }
    else if n.starts_with("electron donor") { ActiveSiteRole::ElectronDonor }
    else if n.starts_with("electron acceptor") { ActiveSiteRole::ElectronAcceptor }
    else if n.contains("transition state") { ActiveSiteRole::Transition_State }
    else { ActiveSiteRole::Unknown }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ActiveSiteRole {
    #[default] Unknown, Catalytic, Nucleophile, ElectronDonor, ElectronAcceptor,
    ProtonDonor, ProtonAcceptor, Stabilizing, CoordMetal, Transition_State,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BindingSite {
    pub site_id: u64,
    pub protein_id: u64,
    pub site_type: BindingSiteType,
    pub residue_positions: Vec<u32>,
    pub ligand_name: Option<String>,
    pub ligand_chembl: Option<String>,
    pub volume_angstrom3: Option<f32>,
    pub druggability_score: Option<f32>,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BindingSiteType {
    #[default] Unknown, SmallMolecule, Peptide, DNA, RNA, Metal, Cofactor,
    Allosteric, Orthosteric, Cryptic, PPI_Interface,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StructuralMotif {
    pub motif_id: u64,
    pub protein_id: u64,
    pub motif_type: String,          // e.g. "zinc finger", "EF-hand", "leucine zipper"
    pub start_residue: u32,
    pub end_residue: u32,
    pub function: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// POST-TRANSLATIONAL MODIFICATIONS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PostTranslationalModification {
    pub ptm_id: u64,
    pub protein_id: u64,
    pub modification_type: PTMType,
    pub residue_position: u32,
    pub amino_acid: char,
    /// 2026-12-03: absent when the source states none
    #[serde(default)]
    pub mass_shift_da: Option<f64>,
    pub functional_effect: Option<String>,
    pub regulatory_role: Option<PTMRole>,
    pub kinase: Option<String>,          // for phosphorylation
    pub e3_ligase: Option<String>,       // for ubiquitination
    pub evidence: PTMEvidence,
    pub conservation_score: Option<f32>, // across species
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PTMType {
    #[default] Unknown,
    Phosphorylation, Ubiquitination, SUMOylation, Acetylation, Methylation,
    N_Glycosylation, O_Glycosylation, Palmitoylation, Myristoylation, Prenylation,
    GPI_Anchor, Hydroxylation, Nitrosylation, Sulfation, Crotonylation,
    Citrullination, Propionylation, Butyrylation, Malonylation, Succinylation,
    ADP_Ribosylation, Neddylation, Deamidation, Oxidation, Carbamidomethylation,
    Disulfide_Bond, Carbamylation, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PTMRole {
    #[default] Unknown, Activation, Inhibition, DegradationSignal, LocalizationSignal,
    ProteinInteraction, DNABinding, Stability, Solubility,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PTMEvidence {
    #[default] Predicted, ByAnalogy, Experimental_MassSpec, Experimental_MutagenesisFunctional,
    Experimental_XRay, Experimental_NMR, Experimental_Antibody,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlycosylationSite {
    pub site_id: u64,
    pub protein_id: u64,
    pub glycan_type: GlycanType,
    pub residue_position: u32,
    pub amino_acid: char,
    pub glycan_composition: Option<String>,
    pub sequon: Option<String>,    // N-glycosylation: NXS/T sequon
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GlycanType { #[default] Unknown, N_Linked, O_Linked, GPI_Glycan, C_Mannosylation }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UbiquitinationSite {
    pub site_id: u64,
    pub protein_id: u64,
    pub lysine_position: u32,
    pub ubiquitin_chain_type: UbiquitinChainType,
    pub functional_outcome: UbiquitinFunctionalOutcome,
    pub e3_ligase: Option<String>,
    pub deubiquitinase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum UbiquitinChainType { #[default] Unknown, K48_Degradation, K63_DNA_Repair, K11_Cell_Cycle, M1_Linear, Monoubiquitin }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum UbiquitinFunctionalOutcome { #[default] Unknown, Proteasomal_Degradation, Endosomal_Sorting, DNA_Repair, NF_kB_Signaling, Autophagy }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CleavageSite {
    pub site_id: u64,
    pub protein_id: u64,
    pub cleavage_type: CleavageType,
    pub position: u32,
    pub protease: Option<String>,
    pub resulting_fragment_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CleavageType { #[default] Unknown, SignalPeptide, Propeptide, Furin, Caspase, Calpain, Matriptase, MMP, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisulfideBond {
    pub bond_id: u64,
    pub protein_id: u64,
    pub cys_position_a: u32,
    pub cys_position_b: u32,
    pub is_intermolecular: bool,
    pub partner_protein_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SignalPeptide {
    pub sp_id: u64,
    pub protein_id: u64,
    pub start: u32,
    pub end: u32,
    pub signal_type: SignalPeptideType,
    pub cleavage_site: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SignalPeptideType { #[default] Classical, Twin_Arginine, Signal_Anchor }

// ─────────────────────────────────────────────────────────────────────────────
// INTERACTIONS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinProteinInteraction {
    pub interaction_id: u64,
    pub protein_a_id: u64,
    pub protein_b_id: u64,
    pub protein_a_accession: String,
    pub protein_b_accession: String,
    pub interaction_type: PPIType,
    pub experimental_method: Vec<String>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub combined_score: f32,          // STRING combined score 0–1
    pub coexpression_score: Option<f32>,
    pub experimental_score: Option<f32>,
    pub database_score: Option<f32>,
    pub textmining_score: Option<f32>,
    pub interface_residues_a: Vec<u32>,
    pub interface_residues_b: Vec<u32>,
    pub kd_nm: Option<f64>,           // binding affinity
    pub source_db: String,
    pub pubmed_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum PPIType {
    #[default] Unknown, Physical, Genetic, Regulatory, Enzymatic,
    Complex_Member, Colocalization, Phosphorylation, Dephosphorylation,
    Ubiquitination, Deubiquitination, Methylation, Demethylation,
    Acetylation, Deacetylation, Cleavage, Binding,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinDNAInteraction {
    pub interaction_id: u64,
    pub protein_id: u64,
    pub dna_element: String,         // gene name or regulatory element
    pub binding_mode: DNABindingMode,
    pub binding_sequence_motif: Option<String>,
    pub chip_seq_peaks: u32,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DNABindingMode { #[default] Unknown, SequenceSpecific, NonSpecific, Major_Groove, Minor_Groove, Intercalation }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinLigandInteraction {
    pub interaction_id: u64,
    pub protein_id: u64,
    pub ligand_name: String,
    pub ligand_smiles: Option<String>,
    pub ligand_chembl_id: Option<String>,
    pub ligand_pubchem_cid: Option<String>,
    pub binding_site_id: Option<u64>,
    pub binding_affinity: Option<BindingAffinity>,
    pub interaction_type: LigandInteractionType,
    pub docking_score: Option<f64>,
    pub hydrogen_bonds: Option<Vec<HBondContact>>,
    pub hydrophobic_contacts: Vec<String>,    // residue names
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BindingAffinity {
    pub kd_nm: Option<f64>,
    pub ki_nm: Option<f64>,
    pub ic50_nm: Option<f64>,
    pub delta_g_kcal_mol: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LigandInteractionType { #[default] Unknown, Competitive, Noncompetitive, Uncompetitive, Allosteric, Covalent }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HBondContact {
    pub donor_residue: String,
    pub acceptor_residue: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub distance_angstrom: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinComplex {
    pub complex_id: u64,
    pub name: String,
    pub subunit_ids: Vec<u64>,          // protein_ids
    pub subunit_accessions: Vec<String>,
    pub stoichiometry: Vec<(String, u32)>, // (accession, count)
    pub complex_function: String,
    pub pdb_entries: Vec<String>,
    pub complex_type: ComplexType,
    pub stability_kcal_mol: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ComplexType { #[default] Unknown, Homodimer, Heterodimer, RingComplex, FilamentComplex, ScaffoldComplex, SignalosomeSupercomplex }

// ─────────────────────────────────────────────────────────────────────────────
// EXPRESSION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinExpression {
    pub expression_id: u64,
    pub protein_id: u64,
    pub sample_id: String,
    pub tissue: Option<String>,
    pub cell_type: Option<String>,
    pub condition: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub abundance: f64,
    pub abundance_unit: String,          // "iBAQ", "LFQ_intensity", "TPM", "copies_per_cell"
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub log2_abundance: f64,
    pub is_detected: bool,
    pub ms_run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DifferentialExpression {
    pub de_id: u64,
    pub protein_id: u64,
    pub comparison: String,              // "condition_A vs condition_B"
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub log2_fold_change: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub adjusted_p_value: f64,
    pub significant: bool,
    pub regulation: ExpressionRegulation,
    pub test_used: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ExpressionRegulation { #[default] NotSignificant, Up, Down, Unchanged }

// ─────────────────────────────────────────────────────────────────────────────
// FUNCTIONAL ANNOTATION
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GOTermAnnotation {
    pub annotation_id: u64,
    pub protein_id: u64,
    pub go_id: String,                   // e.g. "GO:0005634"
    pub go_name: String,
    pub namespace: GONamespace,
    pub evidence_code: String,           // IDA, IMP, ISS, IEA, etc.
    pub qualifier: Option<String>,       // "is_active_in", "part_of", etc.
    pub source_db: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GONamespace { #[default] BiologicalProcess, MolecularFunction, CellularComponent }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PathwayMembership {
    pub membership_id: u64,
    pub protein_id: u64,
    pub pathway_id: String,              // KEGG: "hsa04010", Reactome: "R-HSA-1234"
    pub pathway_name: String,
    pub database: PathwayDatabase,
    pub role_in_pathway: Option<String>, // "kinase", "substrate", "scaffold", etc.
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EnzymeActivity {
    pub activity_id: u64,
    pub protein_id: u64,
    pub ec_number: String,               // e.g. "3.4.22.1"
    pub reaction_description: String,
    pub substrates: Vec<String>,
    pub products: Vec<String>,
    pub cofactors: Vec<String>,
    pub km_um: Option<f64>,              // Michaelis constant
    pub kcat_per_sec: Option<f64>,       // turnover number
    pub kcat_km: Option<f64>,            // catalytic efficiency
    pub inhibitors: Vec<String>,
    pub activators: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SubcellularLocation {
    pub location_id: u64,
    pub protein_id: u64,
    pub location: String,                // "Nucleus", "Plasma membrane", "Mitochondria", etc.
    pub topology: Option<String>,        // "Single-pass type I membrane protein"
    pub evidence: String,
    pub go_cc_term: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SEQUENCE ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SequenceAlignment {
    pub alignment_id: u64,
    pub query_protein_id: u64,
    pub target_protein_id: u64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub identity_percent: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub similarity_percent: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub coverage_percent: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub e_value: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub bit_score: f64,
    pub method: String,
    pub aligned_region_query: (u32, u32),
    pub aligned_region_target: (u32, u32),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrthologRelation {
    pub ortholog_id: u64,
    pub protein_a_id: u64,
    pub protein_b_id: u64,
    pub organism_a: String,
    pub organism_b: String,
    pub orthology_type: OrthologyType,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sequence_identity: f32,
    pub oma_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum OrthologyType { #[default] OneToOne, OneToMany, ManyToMany, CoOrtholog }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParalogCluster {
    pub cluster_id: u64,
    pub protein_ids: Vec<u64>,
    pub gene_family: String,
    pub duplication_event: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteinSequenceEntry {
    pub id: String,
    pub sequence: String,
    pub description: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// MASS SPECTROMETRY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MassSpecData {
    pub file_path: String,
    pub format: MassSpecFormat,
    pub experiment_type: MassSpecExperimentType,
    pub instrument: Option<String>,
    pub enzyme: String,                 // "Trypsin", "LysC", "GluC"
    pub missed_cleavages: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub precursor_mass_tolerance_ppm: f32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub fragment_mass_tolerance_da: f32,
    pub variable_mods: Vec<String>,
    pub fixed_mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MSIdentification {
    pub identification_id: u64,
    pub protein_id: u64,
    pub gene_name: String,
    pub accession: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub sequence_coverage_percent: f32,
    pub unique_peptides: u32,
    pub total_peptide_count: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub score: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub q_value: f64,
    pub is_contaminant: bool,
    pub ms_run_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MSQuantification {
    pub quant_id: u64,
    pub protein_id: u64,
    pub sample_id: String,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub intensity: f64,
    pub lfq_intensity: Option<f64>,
    pub ibaq: Option<f64>,
    pub tmt_reporter_intensities: Option<Vec<f64>>,
    pub silac_ratio: Option<f64>,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub log2_intensity: f64,
    pub missing_values_imputed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PeptideEvidence {
    pub peptide_id: u64,
    pub protein_id: u64,
    pub sequence: String,
    pub start_residue: u32,
    pub end_residue: u32,
    pub charge: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub mass_da: f64,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub rt_min: f64,                   // chromatographic retention time
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub score: f64,
    pub identified_modifications: Vec<PeptideMod>,
    pub spectrum_count: u32,
    pub is_unique: bool,               // uniquely maps to this protein
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PeptideMod {
    pub mod_type: String,
    pub position_in_peptide: u32,
    #[serde(deserialize_with = "crate::nan_null::one", default)]
    pub delta_mass: f64,
}

// ─────────────────────────────────────────────────────────────────────────────
// UPDATE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsUpdate {
    AddPTM          { ptm: PostTranslationalModification },
    UpdateExpression { expression: ProteinExpression },
    AddInteraction  { interaction: ProteinProteinInteraction },
    AddStructure    { structure: ProteinStructure },
    AddMSResult     { identification: MSIdentification, quantification: Option<MSQuantification> },
    UpdatePathway   { membership: PathwayMembership },
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProteomicsNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] ProteomeRoot,            // root of the proteomics graph
    ProteinNode,                        // a single protein
    ProteinIsoformNode,                 // isoform variant
    StructureNode,                      // 3D structure
    DomainNode,                         // protein domain
    ActiveSiteNode,                     // catalytic/active site
    BindingSiteNode,                    // ligand binding site
    StructuralMotifNode,                // structural motif
    SecondaryStructureNode,             // secondary-structure region (K17)
    PTMNode,                            // post-translational modification
    GlycosylationNode,
    UbiquitinationNode,
    CleavageSiteNode,
    DisulfideBondNode,
    PPINode,                            // protein-protein interaction
    ComplexNode,                        // protein complex
    LigandNode,                         // small molecule ligand
    ExpressionNode,                     // expression measurement
    DifferentialExpressionNode,
    GOTermNode,                         // Gene Ontology term
    PathwayNode,                        // metabolic/signaling pathway
    EnzymeNode,                         // enzyme activity
    SubcellularLocationNode,
    AlignmentNode,                      // sequence alignment
    OrthologNode,
    MSIdentificationNode,
    PeptideNode,                        // peptide evidence
    CrossModalRef,                      // reference to another modality
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteomicsGraphNode {
    pub node_id: u64,
    pub node_type: ProteomicsNodeType,
    pub content: String,

    // PROTEOMICS-SPECIFIC
    pub accession: Option<String>,
    pub gene_name: Option<String>,
    pub sequence_length: Option<u32>,
    pub residue_position: Option<u32>,
    pub molecular_weight_da: Option<f64>,
    pub score: Option<f64>,
    pub abundance: Option<f64>,
    pub go_id: Option<String>,
    pub pathway_id: Option<String>,
    pub ec_number: Option<String>,
    pub pdb_id: Option<String>,
    pub organism: Option<String>,
    // DATA since 2026-12-06: what a node was made from, beyond its typed fields (an `UpdateGraph` node keeps its item here).
    #[serde(default)]
    pub properties: HashMap<String, serde_json::Value>,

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
pub enum ProteomicsEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, PartOf, Precedes,

    // ── PROTEIN STRUCTURE ──
    FoldsInto,               // sequence folds into structure
    HasDomain,               // protein contains domain
    HasActiveSite,           // protein has active site
    HasBindingSite,          // protein has binding site
    HasMotif,                // protein has structural motif
    HasSecondaryStructure,   // protein has SS region

    // ── MODIFICATIONS ──
    ModifiedBy,              // protein modified by PTM
    GlycosylatedAt,          // glycosylation at residue
    UbiquitinatedAt,         // ubiquitination at lysine
    CleavedAt,               // cleavage site
    DisulfideBridged,        // disulfide bond between residues
    HasSignalPeptide,

    // ── INTERACTIONS ──
    InteractsWith,           // generic protein-protein interaction
    BindsTo,                 // directed binding
    Catalyzes,               // enzyme catalyzes reaction
    Phosphorylates,          // kinase phosphorylates substrate
    Dephosphorylates,
    Ubiquitinates,
    Acetylates,
    Methylates,
    Cleaves,                 // protease cleaves target
    Inhibits,                // protein inhibits another
    Activates,               // protein activates another
    ColocalizesWithProtein,  // found in same complex/location
    PartOfComplex,           // member of protein complex

    // ── LIGAND ──
    BindsLigand,             // binding site → ligand
    InhibitedBy,             // protein inhibited by ligand
    ActivatedBy,             // protein activated by ligand
    SubstrateOf,             // ligand is substrate of enzyme

    // ── EXPRESSION ──
    ExpressedIn,             // protein expressed in tissue/condition
    DifferentiallyExpressed, // significant DE event
    CoexpressedWith,         // correlated expression

    // ── FUNCTION ──
    AnnotatedWith,           // GO term annotation
    ParticipatesIn,          // pathway membership
    HasFunction,             // enzyme activity
    LocalizedTo,             // subcellular location

    // ── EVOLUTION ──
    OrthologTo,
    ParalogTo,
    DerivedFromGene,         // protein encoded by this gene (links to DNA 107)

    // ── CROSS-MODAL ──
    /// Coding sequence in DNA graph (107)
    CodingSequenceIn,
    /// Enzyme mechanism in chemistry graph (106)
    MechanismInChemistry,
    /// Protein in pathway in biology graph (111)
    InBiologyPathway,
    /// Tissue distribution from hyperspectral (126)
    TissueMapFrom126,
    /// Structural math (docking scores) from math graph (105)
    ScoredByMath,
    /// Analysis code in code graph (101)
    AnalysisCodeIn,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteomicsGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: ProteomicsEdgeType,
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
pub struct ProteomicsGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<ProteomicsGraphNode>,
    pub edges: Vec<ProteomicsGraphEdge>,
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
pub enum ProteomicsGraphQuery {
    NodeDetail       { node_id: u64 },
    ProteinByAccession { accession: String },
    InteractionNetwork { protein_node_id: u64, depth: u32 },
    PTMsForProtein   { protein_node_id: u64 },
    PathwayProteins  { pathway_id: String },
    DifferentiallyExpressed { log2_fc_threshold: f32 },
    BindingSites     { protein_node_id: u64 },
    ComplexMembers   { complex_node_id: u64 },
    CrossModalLinks  { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsExportFormat {
    FASTA,            // protein sequences
    PDB,              // structure
    TSV_Interactions, // interaction table
    TSV_Expression,   // expression matrix
    GPR,              // gene-protein-reaction mapping
    BioPAX,           // biological pathway exchange
    SIF,              // simple interaction format
    JSON_LD,          // linked data
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsDisplayMode {
    PPINetwork,           // protein-protein interaction graph
    StructureViewer,      // 3D structure viewer
    ExpressionHeatmap,    // sample × protein heatmap
    VolcanoPlot,          // DE volcano plot
    DomainArchitecture,   // domain cartoon
    PathwayMap,           // pathway overlay
    MSSpectrum,           // MS/MS spectrum
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProteomicsOperation {
    RebuildPPINetwork,
    RecomputeDifferentialExpression,
    EnrichPathways { database: PathwayDatabase },
    CrossLinkToDNA { dna_graph_id: u64 },
    CrossLinkToChemistry { chem_graph_id: u64 },
    ExportInteractions,
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProteomicsModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    /// 2026-11-25: native FASTA sequence properties (SequenceProperties action)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence_properties: Option<serde_json::Value>,
    /// 2026-11-26: AnalyzeStructureFile result
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure_study: Option<serde_json::Value>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<ProteomicsGraph>,
    pub analysis: Option<ProteomicsAnalysisResult>,
    pub predicted_structure: Option<ProteinStructure>,
    pub docking_result: Option<ProteinLigandInteraction>,
    pub ppi_network_stats: Option<serde_json::Value>,
    pub pathway_enrichment: Option<Vec<PathwayMembership>>,
    pub alignment_result: Option<Vec<SequenceAlignment>>,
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
        let input = serde_json::json!({"action":"Prompt","call_site":"proteomics:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Proteomics analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = (|| {
            let out = std::process::Command::new(&self.prompt_pipeline_path).arg("--input").arg(input.to_string()).output().map_err(|e| e.to_string())?;
            serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
        })();
        capture::capture_zero_shot_call("proteomics", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }
    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/proteomics_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &ProteomicsGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/proteomics_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/prot_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/proteomics_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<ProteomicsGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/proteomics_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/prot_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }
    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    async fn infer_protein_functions(&self, proteins: &[Protein]) -> Vec<(u64, Vec<String>, Vec<String>)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_protein_functions_proposed(proteins).await;
        crate::judge::vote_labels("proteomics:protein_function", proposed, |x| crate::judge::evidence_for(proteins, "protein_id", x.0).map(|e| (e, format!("functions {:?}; biological processes {:?}", x.1, x.2))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_protein_functions_proposed(&self, proteins: &[Protein]) -> Vec<(u64, Vec<String>, Vec<String>)> {
        if proteins.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = proteins.iter().map(|p| serde_json::json!({
            "protein_id": p.protein_id,
            "accession": &p.accession,
            "entry_name": &p.entry_name,
            "gene_name": &p.gene_name,
            "full_name": &p.full_name,
            "sequence_length": p.sequence_length,
            "reviewed": p.reviewed,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (58 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 88;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Infer molecular functions and biological processes for these proteins.

Proteins:
{list_json}

Return ONLY valid JSON array:
[{{
  "protein_id": N,
  "molecular_functions": ["function1", "function2"],
  "biological_processes": ["process1", "process2"],
  "subcellular_location": "Nucleus|Cytoplasm|Plasma membrane|Mitochondria|ER|Golgi|Secreted|etc.",
  "domain_class": "kinase|phosphatase|transcription_factor|receptor|channel|protease|etc."
}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < proteins.len() {
            let mut out = Box::pin(self.infer_protein_functions_proposed(&proteins[..fit])).await;
            out.extend(Box::pin(self.infer_protein_functions_proposed(&proteins[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || proteins.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if proteins.len() > 1 => {
                            let mid = proteins.len() / 2;
                            let mut both = Box::pin(self.infer_protein_functions_proposed(&proteins[..mid])).await;
                            both.extend(Box::pin(self.infer_protein_functions_proposed(&proteins[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["protein_id"].as_u64()?;
                        let fns: Vec<String> = v["molecular_functions"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                        let procs: Vec<String> = v["biological_processes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                        Some((id, fns, procs))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_ptm_effects(&self, ptms: &[PostTranslationalModification], proteins: &[Protein]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.infer_ptm_effects_proposed(ptms, proteins).await;
        crate::judge::vote_labels("proteomics:ptm_effect", proposed, |x| crate::judge::evidence_for(ptms, "ptm_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn infer_ptm_effects_proposed(&self, ptms: &[PostTranslationalModification], proteins: &[Protein]) -> Vec<(u64, String)> {
        if ptms.is_empty() { return vec![]; }
        let list: Vec<serde_json::Value> = ptms.iter().map(|ptm| {
            let protein_name = proteins.iter().find(|p| p.protein_id == ptm.protein_id).map(|p| p.entry_name.as_str()).unwrap_or("not in this analysis");
            serde_json::json!({
                "ptm_id": ptm.ptm_id,
                "modification_type": not_stated::shown(&ptm.modification_type),
                "protein": protein_name,
                "residue_position": ptm.residue_position,
                "amino_acid": ptm.amino_acid.to_string(),
                "mass_shift_da": ptm.mass_shift_da,
            })
        }).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (21 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 32;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Infer the functional effect of each post-translational modification.

PTMs:
{list_json}

Return ONLY valid JSON array:
[{{"ptm_id": N, "functional_effect": "brief description of regulatory effect"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < ptms.len() {
            let mut out = Box::pin(self.infer_ptm_effects_proposed(&ptms[..fit], proteins)).await;
            out.extend(Box::pin(self.infer_ptm_effects_proposed(&ptms[fit..], proteins)).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || ptms.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if ptms.len() > 1 => {
                            let mid = ptms.len() / 2;
                            let mut both = Box::pin(self.infer_ptm_effects_proposed(&ptms[..mid], proteins)).await;
                            both.extend(Box::pin(self.infer_ptm_effects_proposed(&ptms[mid..], proteins)).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| Some((v["ptm_id"].as_u64()?, v["functional_effect"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_semantic_relationships(&self, nodes: &[ProteomicsGraphNode]) -> Vec<(u64, u64, ProteomicsEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[ProteomicsGraphNode]) -> (Vec<(u64, u64, ProteomicsEdgeType, String)>, semantic_relations::Validated) {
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
        let (legacy_all, refused) = crate::judge::vote_relations("proteomics:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[ProteomicsGraphNode]) -> (Vec<(u64, u64, ProteomicsEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id,
            "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "accession": n.accession,
            "gene": n.gene_name,
            "ec": n.ec_number,
        })).collect();

        let prompt = format!(r#"
Identify semantic relationships between these proteomics graph nodes.

Nodes:
{}

Available types: InteractsWith, Activates, Inhibits, Phosphorylates, Cleaves,
PartOfComplex, CoexpressedWith, ParticipatesIn, CausedBy, Enables, Prevents,
DerivedFrom, FunctionalRole, InstanceOf, SimilarTo, OrthologTo

Also give each item "relation" (one of the types above, exactly as written) and "evidence" (a short reason naming what the two nodes share).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "TypeName", "evidence": "brief"}}]"#,
            serde_json::to_string_pretty(&node_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_node_id"], "to": v["to_node_id"],
                    "relation": v["relation"], "evidence": v["evidence"],
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                    .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                    .collect();
                let legacy: Vec<(u64, u64, ProteomicsEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_prot_edge_str(v["edge_type"].as_str().unwrap_or("InteractsWith"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    async fn predict_interaction_type(&self, ppi: &ProteinProteinInteraction, proteins: &[Protein]) -> PPIType {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.predict_interaction_type_proposed(ppi, proteins).await;
        if matches!(proposed, PPIType::Unknown) { return proposed; }
        let evidence = format!("interaction record: {}; protein A: {}; protein B: {}", serde_json::to_string(ppi).unwrap_or_default(), crate::judge::evidence_for(proteins, "protein_id", ppi.protein_a_id).unwrap_or_default(), crate::judge::evidence_for(proteins, "protein_id", ppi.protein_b_id).unwrap_or_default());
        let kept = crate::judge::vote_labels("proteomics:interaction_type", vec![()], |_| Some((evidence.clone(), format!("{:?}", proposed))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        if kept.is_empty() { PPIType::Unknown } else { proposed }
    }

    async fn predict_interaction_type_proposed(&self, ppi: &ProteinProteinInteraction, proteins: &[Protein]) -> PPIType {
        let prot_a = proteins.iter().find(|p| p.protein_id == ppi.protein_a_id);
        let prot_b = proteins.iter().find(|p| p.protein_id == ppi.protein_b_id);

        let prompt = format!(r#"
Given these two proteins, infer the most likely type of protein-protein interaction.

Protein A: {} ({})
Protein B: {} ({})
Experimental methods: {:?}
Combined score: {:.3}

Interaction types: Physical, Genetic, Regulatory, Enzymatic, Complex_Member, Colocalization,
Phosphorylation, Dephosphorylation, Ubiquitination, Binding, Unknown

Return ONLY the interaction type string, nothing else."#,
            prot_a.map(|p| p.entry_name.as_str()).unwrap_or("not in this analysis"),
            prot_a.map(|p| p.full_name.clone()).unwrap_or_default(),
            prot_b.map(|p| p.entry_name.as_str()).unwrap_or("not in this analysis"),
            prot_b.map(|p| p.full_name.clone()).unwrap_or_default(),
            ppi.experimental_method,
            ppi.combined_score,
        );

        match self.llm_zero_shot(&prompt, 20).await {
            Ok(raw) => match raw.trim() {
                "Physical"         => PPIType::Physical,
                "Genetic"          => PPIType::Genetic,
                "Regulatory"       => PPIType::Regulatory,
                "Enzymatic"        => PPIType::Enzymatic,
                "Complex_Member"   => PPIType::Complex_Member,
                "Phosphorylation"  => PPIType::Phosphorylation,
                "Ubiquitination"   => PPIType::Ubiquitination,
                "Binding"          => PPIType::Binding,
                _                  => PPIType::Unknown,
            },
            Err(_) => PPIType::Unknown,
        }
    }

    fn compute_sequence_properties(sequence: &str) -> (f64, f32) {
        // EDITED 2026-11-25: was a stand-in (length × 111.1 Da; a linear pI guess) — now the published methods (seqprops below): average-mass MW and charge-bisection pI
        let p = seqprops::props(sequence);
        (p.molecular_weight, p.isoelectric_point as f32)
    }
}

fn map_prot_edge_str(s: &str) -> ProteomicsEdgeType {
    match s {
        "FoldsInto"            => ProteomicsEdgeType::FoldsInto,
        "HasDomain"            => ProteomicsEdgeType::HasDomain,
        "HasActiveSite"        => ProteomicsEdgeType::HasActiveSite,
        "HasBindingSite"       => ProteomicsEdgeType::HasBindingSite,
        "ModifiedBy"           => ProteomicsEdgeType::ModifiedBy,
        "InteractsWith"        => ProteomicsEdgeType::InteractsWith,
        "BindsTo"              => ProteomicsEdgeType::BindsTo,
        "Catalyzes"            => ProteomicsEdgeType::Catalyzes,
        "Phosphorylates"       => ProteomicsEdgeType::Phosphorylates,
        "Ubiquitinates"        => ProteomicsEdgeType::Ubiquitinates,
        "Acetylates"           => ProteomicsEdgeType::Acetylates,
        "Methylates"           => ProteomicsEdgeType::Methylates,
        "Cleaves"              => ProteomicsEdgeType::Cleaves,
        "Inhibits"             => ProteomicsEdgeType::Inhibits,
        "Activates"            => ProteomicsEdgeType::Activates,
        "PartOfComplex"        => ProteomicsEdgeType::PartOfComplex,
        "BindsLigand"          => ProteomicsEdgeType::BindsLigand,
        "InhibitedBy"          => ProteomicsEdgeType::InhibitedBy,
        "ExpressedIn"          => ProteomicsEdgeType::ExpressedIn,
        "CoexpressedWith"      => ProteomicsEdgeType::CoexpressedWith,
        "AnnotatedWith"        => ProteomicsEdgeType::AnnotatedWith,
        "ParticipatesIn"       => ProteomicsEdgeType::ParticipatesIn,
        "HasFunction"          => ProteomicsEdgeType::HasFunction,
        "LocalizedTo"          => ProteomicsEdgeType::LocalizedTo,
        "OrthologTo"           => ProteomicsEdgeType::OrthologTo,
        "ParalogTo"            => ProteomicsEdgeType::ParalogTo,
        "CodingSequenceIn"     => ProteomicsEdgeType::CodingSequenceIn,
        "MechanismInChemistry" => ProteomicsEdgeType::MechanismInChemistry,
        "InBiologyPathway"     => ProteomicsEdgeType::InBiologyPathway,
        "Affects"              => ProteomicsEdgeType::Affects,
        "CausedBy"             => ProteomicsEdgeType::CausedBy,
        "Enables"              => ProteomicsEdgeType::Enables,
        "Prevents"             => ProteomicsEdgeType::Prevents,
        "TemporalPrecedes"     => ProteomicsEdgeType::TemporalPrecedes,
        "DerivedFrom"          => ProteomicsEdgeType::DerivedFrom,
        "SimilarTo"            => ProteomicsEdgeType::SimilarTo,
        "FunctionalRole"       => ProteomicsEdgeType::FunctionalRole,
        "PartOf"               => ProteomicsEdgeType::PartOf,
        _                      => ProteomicsEdgeType::InteractsWith,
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
/// Graph of one interaction list (2026-12-02). See the action's doc.
/// UniProtKB entries as an analysis: only what each entry states. Residue letters come from the entry's own sequence.
fn uniprot_analysis(executor: &PipelineExecutor, path: &str) -> Result<ProteomicsAnalysisResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let (entries, unread) = uniprot::parse(&text).map_err(|e| format!("{path}: {e}"))?;
    let mut a = ProteomicsAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("UniProtKB flat file {path}"), ..Default::default() };
    let mut next = 0u64;
    for (i, e) in entries.iter().enumerate() {
        let protein_id = i as u64 + 1;
        let residue = |pos: u32| e.sequence.chars().nth((pos as usize).saturating_sub(1)).unwrap_or('X');
        a.proteins.push(Protein { protein_id, accession: e.accession.clone(), entry_name: e.entry_name.clone(), gene_name: e.gene.clone(), full_name: e.full_name.clone(), sequence: e.sequence.clone(), sequence_length: e.sequence.len() as u32, organism: e.organism.clone(), taxon_id: e.taxon.unwrap_or(0), reviewed: e.reviewed, ..Default::default() });
        for f in &e.features {
            next += 1;
            let evidence = f.evidence.clone().unwrap_or_else(|| "not stated".to_string());
            match f.key.as_str() {
                "DOMAIN" => a.domains.push(ProteinDomain { domain_id: next, protein_id, domain_name: f.note.clone().unwrap_or_default(), start_residue: f.start, end_residue: f.end, ..Default::default() }),
                "MOTIF" => a.structural_motifs.push(StructuralMotif { motif_id: next, protein_id, motif_type: f.note.clone().unwrap_or_default(), start_residue: f.start, end_residue: f.end, function: None }),
                "ACT_SITE" => a.active_sites.push(ActiveSite { site_id: next, protein_id, residue_positions: (f.start..=f.end).map(|p| ActiveSiteResidue { position: p, amino_acid: residue(p), role: active_site_role_of_note(f.note.as_deref()) }).collect(), catalytic_mechanism: f.note.clone(), evidence, ..Default::default() }),
                "BINDING" => a.binding_sites.push(BindingSite { site_id: next, protein_id, residue_positions: (f.start..=f.end).collect(), ligand_name: f.ligand.clone(), evidence, ..Default::default() }),
                "DISULFID" => a.disulfide_bonds.push(DisulfideBond { bond_id: next, protein_id, cys_position_a: f.start, cys_position_b: f.end, is_intermolecular: f.note.as_deref().map_or(false, |n| n.starts_with("Interchain")), partner_protein_id: None }),
                "SIGNAL" => a.signal_peptides.push(SignalPeptide { sp_id: next, protein_id, start: f.start, end: f.end, signal_type: SignalPeptideType::Classical, cleavage_site: f.end }),
                "CARBOHYD" => {
                    let note = f.note.clone().unwrap_or_default();
                    let glycan_type = if note.starts_with("N-linked") { GlycanType::N_Linked } else if note.starts_with("O-linked") { GlycanType::O_Linked } else if note.starts_with("C-linked") { GlycanType::C_Mannosylation } else { GlycanType::Unknown };
                    a.glycosylation_sites.push(GlycosylationSite { site_id: next, protein_id, glycan_type, residue_position: f.start, amino_acid: residue(f.start), glycan_composition: (!note.is_empty()).then(|| note), sequon: None });
                }
                "MOD_RES" => {
                    let note = f.note.clone().unwrap_or_default();
                    let lower = note.to_ascii_lowercase();
                    let modification_type = if lower.starts_with("phospho") { PTMType::Phosphorylation } else if lower.contains("acetyl") { PTMType::Acetylation } else if lower.contains("methyl") { PTMType::Methylation } else { PTMType::Unknown };
                    a.ptms.push(PostTranslationalModification { ptm_id: next, protein_id, modification_type, residue_position: f.start, amino_acid: residue(f.start), functional_effect: Some(note), ..Default::default() });
                }
                _ => {}
            }
        }
        for g in &e.go {
            next += 1;
            let namespace = match g.aspect { 'F' => GONamespace::MolecularFunction, 'C' => GONamespace::CellularComponent, 'P' => GONamespace::BiologicalProcess, _ => continue };
            a.go_terms.push(GOTermAnnotation { annotation_id: next, protein_id, go_id: g.id.clone(), go_name: g.name.clone(), namespace, evidence_code: g.evidence.clone(), qualifier: None, source_db: "UniProtKB".to_string() });
        }
        for location in &e.locations {
            next += 1;
            a.subcellular_locations.push(SubcellularLocation { location_id: next, protein_id, location: location.clone(), topology: None, evidence: "UniProtKB subcellular location comment".to_string(), go_cc_term: None });
        }
    }
    a.processing_notes = vec![format!("engine: native UniProtKB reader; {} entries", entries.len())];
    a.processing_notes.extend(unread.into_iter().map(|(line, why)| format!("not read, line {line}: {why}")));
    Ok(a)
}

/// An mzIdentML file as an analysis: the searched proteins, and one peptide evidence per (peptide, protein) placement with its best identification (charge, mass,
/// best score the file gives, spectrum count) and its modifications. Decoy placements are kept and marked in the notes, not dropped.
fn mzid_analysis(executor: &PipelineExecutor, path: &str) -> Result<ProteomicsAnalysisResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    // pepXML and mzIdentML are both identification results: the root element says which (the format named by the caller does not have to be right)
    let m = if text.contains("msms_pipeline_analysis") { pepxml::parse(&text) } else { mzid::parse(&text) }.map_err(|e| format!("{path}: {e}"))?;
    let protein_index: HashMap<&str, u64> = m.sequences.iter().enumerate().map(|(i, d)| (d.id.as_str(), i as u64 + 1)).collect();
    let proteins: Vec<Protein> = m.sequences.iter().enumerate().map(|(i, d)| Protein { protein_id: i as u64 + 1, accession: d.accession.clone(), full_name: d.name.clone().unwrap_or_default(),
        sequence: d.sequence.clone().unwrap_or_default(), sequence_length: d.length.or(d.sequence.as_ref().map(|s| s.len() as u32)).unwrap_or(0), molecular_weight_da: f64::NAN, ..Default::default() }).collect();
    let pep_by_id: HashMap<&str, &mzid::Peptide> = m.peptides.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut per_peptide: HashMap<&str, Vec<&mzid::Item>> = HashMap::new();
    for it in &m.items { per_peptide.entry(it.peptide.as_str()).or_default().push(it); }
    let mut places_of: HashMap<&str, usize> = HashMap::new();
    for e in &m.evidence { *places_of.entry(e.peptide.as_str()).or_default() += 1; }
    let mut decoys = 0usize;
    let mut peptide_evidence = Vec::new();
    for (k, e) in m.evidence.iter().enumerate() {
        if e.decoy { decoys += 1; }
        let items = per_peptide.get(e.peptide.as_str()).cloned().unwrap_or_default();
        let best = items.iter().min_by_key(|i| i.rank.unwrap_or(u32::MAX));
        let (charge, mass) = match best { Some(i) => (i.charge.unwrap_or(0), match (i.calc_mz, i.charge) { (Some(mz), Some(z)) => mz * z as f64 - z as f64 * 1.007276, _ => f64::NAN }), None => (0, f64::NAN) };
        let score = best.and_then(|i| i.scores.first().map(|s| s.1)).unwrap_or(f64::NAN);
        let pep = pep_by_id.get(e.peptide.as_str());
        peptide_evidence.push(PeptideEvidence { peptide_id: k as u64 + 1, protein_id: protein_index.get(e.dbsequence.as_str()).copied().unwrap_or(0), sequence: pep.map(|p| p.sequence.clone()).unwrap_or_default(),
            start_residue: e.start.unwrap_or(0), end_residue: e.end.unwrap_or(0), charge, mass_da: mass, rt_min: f64::NAN, score, spectrum_count: items.len() as u32, is_unique: places_of.get(e.peptide.as_str()).copied().unwrap_or(0) == 1,
            identified_modifications: pep.map(|p| p.modifications.iter().map(|md| PeptideMod { mod_type: md.name.clone(), position_in_peptide: md.location.unwrap_or(0), delta_mass: md.mono_delta.unwrap_or(f64::NAN) }).collect()).unwrap_or_default() });
    }
    let mut processing_notes = vec![format!("engine: native mzIdentML reader; {} protein sequences, {} peptides, {} evidence placements ({} decoy), {} spectrum identifications", m.sequences.len(), m.peptides.len(), m.evidence.len(), decoys, m.items.len())];
    processing_notes.extend(m.gaps.iter().map(|g| format!("gap kept: {g}")));
    Ok(ProteomicsAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("mzIdentML {path}"), proteins, peptide_evidence, processing_notes, ..Default::default() })
}

/// A MaxQuant proteinGroups table as an analysis: one protein per group, one expression row per quantified sample.
fn protein_groups_analysis(executor: &PipelineExecutor, path: &str, max_q_value: f64) -> Result<ProteomicsAnalysisResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let table = maxquant::protein_groups(&text, max_q_value).map_err(|e| format!("{path}: {e}"))?;
    let mut proteins = Vec::new();
    let mut expression_data = Vec::new();
    for (i, g) in table.groups.iter().enumerate() {
        let protein_id = i as u64 + 1;
        proteins.push(Protein { protein_id, accession: g.accession.clone(), gene_name: g.gene.clone(), full_name: g.name.clone().unwrap_or_default(), sequence_length: g.length.unwrap_or(0), molecular_weight_da: g.mol_weight_kda.map_or(0.0, |k| k * 1000.0), ..Default::default() });
        for (sample, abundance) in &g.abundances {
            expression_data.push(ProteinExpression { expression_id: expression_data.len() as u64 + 1, protein_id, sample_id: sample.clone(), tissue: None, cell_type: None, condition: String::new(), abundance: *abundance, abundance_unit: table.unit.clone(), log2_abundance: abundance.log2(), is_detected: true, ms_run_id: None });
        }
    }
    let mut processing_notes = vec![
        format!("engine: native MaxQuant proteinGroups reader; {} protein groups, {} samples, {} expression values ({})", proteins.len(), table.samples.len(), expression_data.len(), table.unit),
        format!("{} (protein, sample) values were 0 or unreadable (not quantified): no expression row", table.not_quantified),
    ];
    processing_notes.extend(table.excluded.iter().map(|(line, id, why)| format!("excluded line {line} {id}: {why}")));
    Ok(ProteomicsAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("MaxQuant proteinGroups {path}"), proteins, expression_data, processing_notes, ..Default::default() })
}

async fn interaction_graph(executor: &PipelineExecutor, path: &str, project_id: u64) -> ProteomicsModalityOutput {
    let fail = |e: String| ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() };
    let text = match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) };
    let (rows, unread) = sif::parse(&text);
    let graph_id = executor.generate_id();
    let mut nodes: Vec<ProteomicsGraphNode> = Vec::new();
    let mut edges: Vec<ProteomicsGraphEdge> = Vec::new();
    let mut ids: HashMap<(bool, String), u64> = HashMap::new(); // (is a gene reference, name) -> node
    let mut next_node: u64 = 1;
    let mut next_edge: u64 = 1;
    let make = |id: u64, node_type: ProteomicsNodeType, name: &str, gene: bool| ProteomicsGraphNode {
        node_id: id, node_type, content: if gene { format!("Gene {name}") } else { format!("Protein {name}") },
        accession: (!gene).then(|| name.to_string()), gene_name: gene.then(|| name.to_string()), sequence_length: None, residue_position: None, molecular_weight_da: None, score: None, abundance: None,
        go_id: None, pathway_id: None, ec_number: None, pdb_id: None, organism: None, properties: HashMap::new(), provisional: false, provisional_status: ProvisionalStatus::Validated,
        materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Sif/{}", project_id, graph_id, id)), created_by_step: None, updated_by_step: None, version: 1, version_notes: Vec::new(),
        keywords: vec![if gene { "gene".into() } else { "protein".into() }, name.to_lowercase()], embedding_hint: None, hotness_score: 0.0, source_chunk_index: None, source_start_char: None, source_end_char: None,
    };
    let root = next_node;
    next_node += 1;
    let mut root_node = make(root, ProteomicsNodeType::ProteomeRoot, path, false);
    root_node.content = format!("Interaction list {path}");
    root_node.accession = None;
    nodes.push(root_node);
    let mut push_edge = |edges: &mut Vec<ProteomicsGraphEdge>, from: u64, to: u64, edge_type: ProteomicsEdgeType, row: Option<&sif::Row>| {
        let mut properties = HashMap::new();
        if let Some(r) = row { properties.insert("source".to_string(), serde_json::json!("sif")); properties.insert("line".to_string(), serde_json::json!(r.line)); properties.insert("word".to_string(), serde_json::json!(r.word)); }
        edges.push(ProteomicsGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, created_by_step: None, version: 1, version_notes: Vec::new(), properties });
        next_edge += 1;
    };
    let mut unmapped: Vec<serde_json::Value> = Vec::new();
    for r in &rows {
        let Some(m) = sif::meaning(&r.word) else { unmapped.push(serde_json::json!({ "line": r.line, "source": r.source, "word": r.word, "target": r.target })); continue };
        let gene_target = m == sif::Meaning::EncodedBy;
        let mut ends = [0u64; 2];
        for (k, (name, gene)) in [(&r.source, false), (&r.target, gene_target)].into_iter().enumerate() {
            ends[k] = match ids.get(&(gene, name.clone())) {
                Some(&id) => id,
                None => {
                    let id = next_node;
                    next_node += 1;
                    nodes.push(make(id, if gene { ProteomicsNodeType::CrossModalRef } else { ProteomicsNodeType::ProteinNode }, name, gene));
                    ids.insert((gene, name.clone()), id);
                    push_edge(&mut edges, root, id, ProteomicsEdgeType::Contains, None);
                    id
                }
            };
        }
        let (a, b) = (ends[0], ends[1]);
        match m {
            sif::Meaning::Inhibits => { push_edge(&mut edges, a, b, ProteomicsEdgeType::Inhibits, Some(r)); push_edge(&mut edges, b, a, ProteomicsEdgeType::InhibitedBy, Some(r)); }
            sif::Meaning::Activates => { push_edge(&mut edges, a, b, ProteomicsEdgeType::Activates, Some(r)); push_edge(&mut edges, b, a, ProteomicsEdgeType::ActivatedBy, Some(r)); }
            sif::Meaning::Catalyzes => push_edge(&mut edges, a, b, ProteomicsEdgeType::Catalyzes, Some(r)),
            sif::Meaning::SubstrateOf => push_edge(&mut edges, a, b, ProteomicsEdgeType::SubstrateOf, Some(r)),
            sif::Meaning::Interacts => push_edge(&mut edges, a, b, ProteomicsEdgeType::InteractsWith, Some(r)),
            sif::Meaning::EncodedBy => push_edge(&mut edges, a, b, ProteomicsEdgeType::DerivedFromGene, Some(r)),
        }
    }
    if nodes.len() <= 1 { return fail(format!("{path}: no interaction row could be mapped ({} unmapped, {} unreadable lines)", unmapped.len(), unread.len())); }
    let counts = serde_json::json!({ "nodes": nodes.len(), "edges": edges.len(), "unmapped": unmapped, "unreadable_lines": unread.iter().map(|(l, t)| serde_json::json!({ "line": l, "text": t })).collect::<Vec<_>>() });
    let mut graph = ProteomicsGraph { graph_id, project_id, source_description: format!("interaction list {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_proteomics_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    ProteomicsModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

async fn persist_proteomics_graph(graph: &mut ProteomicsGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("proteomics".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Proteomics graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Proteomics", "created_at": now,
                "updated_at": now, "provenance": "proteomics-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["proteomics"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/proteomics_{}.json", new_id);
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
async fn create_graph(
    executor: &PipelineExecutor,
    analysis: ProteomicsAnalysisResult,
    project_id: u64,
    run_judge: bool,
) -> ProteomicsModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("proteomics", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<ProteomicsModalityOutput, String> {
    let pending = graph_enrich::read_pending("proteomics", graph_id)?;
    if !judge {
        return Ok(ProteomicsModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let ProteomicsModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<ProteomicsModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a ProteomicsModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("proteomics", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(
    executor: &PipelineExecutor,
    analysis: ProteomicsAnalysisResult,
    project_id: u64,
    run_judge: bool,
    into_graph_id: Option<u64>,
) -> ProteomicsModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    // 2026-12-19: the interactions whose type the source does not state, as the analysis arrives (before any judged fill). Their edge is the one the judged pass may type.
    let ppi_unstated: std::collections::HashSet<u64> = analysis.protein_protein_interactions.iter().filter(|ppi| matches!(ppi.interaction_type, PPIType::Unknown)).map(|ppi| ppi.interaction_id).collect();
    if run_judge {
        let _ = judge::fill_unknown_field("proteomics:site_type_fill", &mut analysis.binding_sites, "site_type", &["SmallMolecule", "Peptide", "DNA", "RNA", "Metal", "Cofactor", "Allosteric", "Orthosteric", "Cryptic", "PPI_Interface"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:modification_type_fill", &mut analysis.ptms, "modification_type", &["Phosphorylation", "Ubiquitination", "SUMOylation", "Acetylation", "Methylation", "N_Glycosylation", "O_Glycosylation", "Palmitoylation", "Myristoylation", "Prenylation", "GPI_Anchor", "Hydroxylation", "Nitrosylation", "Sulfation", "Crotonylation", "Citrullination", "Propionylation", "Butyrylation", "Malonylation", "Succinylation", "ADP_Ribosylation", "Neddylation", "Deamidation", "Oxidation", "Carbamidomethylation", "Disulfide_Bond", "Carbamylation"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:glycan_type_fill", &mut analysis.glycosylation_sites, "glycan_type", &["N_Linked", "O_Linked", "GPI_Glycan", "C_Mannosylation"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:ubiquitin_chain_type_fill", &mut analysis.ubiquitination_sites, "ubiquitin_chain_type", &["K48_Degradation", "K63_DNA_Repair", "K11_Cell_Cycle", "M1_Linear", "Monoubiquitin"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:functional_outcome_fill", &mut analysis.ubiquitination_sites, "functional_outcome", &["Proteasomal_Degradation", "Endosomal_Sorting", "DNA_Repair", "NF_kB_Signaling", "Autophagy"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:cleavage_type_fill", &mut analysis.cleavage_sites, "cleavage_type", &["SignalPeptide", "Propeptide", "Furin", "Caspase", "Calpain", "Matriptase", "MMP"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:interaction_type_fill", &mut analysis.protein_protein_interactions, "interaction_type", &["Physical", "Genetic", "Regulatory", "Enzymatic", "Complex_Member", "Colocalization", "Phosphorylation", "Dephosphorylation", "Ubiquitination", "Deubiquitination", "Methylation", "Demethylation", "Acetylation", "Deacetylation", "Cleavage", "Binding"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:binding_mode_fill", &mut analysis.protein_dna_interactions, "binding_mode", &["SequenceSpecific", "NonSpecific", "Major_Groove", "Minor_Groove", "Intercalation"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:interaction_type_fill", &mut analysis.protein_ligand_interactions, "interaction_type", &["Competitive", "Noncompetitive", "Uncompetitive", "Allosteric", "Covalent"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("proteomics:complex_type_fill", &mut analysis.complexes, "complex_type", &["Homodimer", "Heterodimer", "RingComplex", "FilamentComplex", "ScaffoldComplex", "SignalosomeSupercomplex"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("sequence_alignments", "AlignmentNode")]);
    let supplied = supplied_records::records(&analysis, &["processing_notes", "ms_quantifications", "protein_dna_interactions", "sequence_alignments", "taxon_id"]);
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<ProteomicsGraphNode> = Vec::new();
    let mut edges: Vec<ProteomicsGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(ProteomicsGraphNode {
        node_id: root_id, node_type: ProteomicsNodeType::ProteomeRoot,
        content: format!("Proteomics: {}proteins {}interactions {}PTMs {}structures {}GO-terms{}",
            analysis.proteins.len(), analysis.protein_protein_interactions.len(),
            analysis.ptms.len(), analysis.structures.len(),
            analysis.go_terms.len(), analysis.organism.as_deref().filter(|o| !not_stated::is_unknown_label(o)).map(|o| format!(" organism={o:?}")).unwrap_or_default()),   // 2026-12-16: an organism the source does not state is left out, not written as "unknown"
        organism: analysis.organism.clone(),
        materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["proteomics".into(), "proteome".into(), analysis.organism.as_deref().unwrap_or("").to_lowercase()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // Build lookup maps
    let mut prot_nid: HashMap<u64, u64> = HashMap::new();
    let mut struct_nid: HashMap<u64, u64> = HashMap::new();
    let mut domain_nid: HashMap<u64, u64> = HashMap::new();
    let mut binding_nid: HashMap<u64, u64> = HashMap::new();
    let mut ptm_nid: HashMap<u64, u64> = HashMap::new();
    let mut go_nid: HashMap<String, u64> = HashMap::new();
    let mut pathway_nid: HashMap<String, u64> = HashMap::new();
    let mut complex_nid: HashMap<u64, u64> = HashMap::new();
    let mut enzyme_nid: HashMap<u64, u64> = HashMap::new();

    // LLM: infer functions
    // 2026-12-18 (master prompt 0.13 B): protein functions are model inferences; the structural pass asks for none (each protein then keeps the functions the source states)
    let protein_functions = if run_judge { executor.infer_protein_functions(&analysis.proteins).await } else { Vec::new() };
    let func_map: HashMap<u64, (Vec<String>, Vec<String>)> = protein_functions.into_iter()
        .map(|(id, fns, procs)| (id, (fns, procs))).collect();

    // ── PROTEIN NODES ──
    for prot in &analysis.proteins {
        let pid = node_id;
        let (mw, pI) = PipelineExecutor::compute_sequence_properties(&prot.sequence);
        let kws: Vec<String> = {
            let mut kw = vec!["protein".into(), prot.accession.to_lowercase(), prot.entry_name.to_lowercase()];
            if let Some(ref g) = prot.gene_name { kw.push(g.to_lowercase()); }
            if let Some((ref fns, _)) = func_map.get(&prot.protein_id) { kw.extend(fns.iter().map(|f| f.to_lowercase())); }
            kw
        };
        nodes.push(ProteomicsGraphNode {
            node_id: pid, node_type: ProteomicsNodeType::ProteinNode,
            content: format!("{} | {} | len={}aa | mw={:.0}Da | pI={:.1} | reviewed={}",
                prot.accession, prot.entry_name, prot.sequence_length,
                prot.molecular_weight_da.max(mw), prot.isoelectric_point.max(pI as f32), prot.reviewed),
            accession: Some(prot.accession.clone()),
            gene_name: prot.gene_name.clone(),
            sequence_length: Some(prot.sequence_length),
            molecular_weight_da: Some(prot.molecular_weight_da),
            organism: Some(prot.organism.clone()),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Protein/{}", project_id, graph_id, prot.protein_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: kws,
            hotness_score: 0.0,
            embedding_hint: Some(format!("protein {} gene:{:?} org:{}", prot.full_name, prot.gene_name, prot.organism)),
            ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer, see orchestration_events::OrchestrationNodeEvent's
        // doc comment): best-effort, fire-and-forget report of this real
        // protein node as it's added. Detached tokio::spawn, never awaited
        // inline, so a slow/unreachable host can never slow down or fail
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
                        "modality": "proteomics",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "ProteinNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        prot_nid.insert(prot.protein_id, pid);
        edges.push(ProteomicsGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: ProteomicsEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── PEPTIDE NODES (2026-12-15; they were loose records): a peptide placed in a protein, its modifications as nodes of their own ──
    let by_sequence = shared_peptides::proteins_by_sequence(analysis.peptide_evidence.iter().map(|p| (p.sequence.as_str(), p.protein_id)));   // 2026-12-16
    for pe in &analysis.peptide_evidence {
        let nid = node_id;
        let mut peptide_props: HashMap<String, serde_json::Value> = HashMap::new();
        if let Some(ps) = by_sequence.get(&pe.sequence.to_ascii_uppercase()).filter(|ps| ps.len() > 1) {
            peptide_props.insert("shared_between_proteins".to_string(), serde_json::json!(ps.iter().filter_map(|p| prot_nid.get(p)).collect::<Vec<_>>()));
            peptide_props.insert("proteins_with_this_sequence".to_string(), serde_json::json!(ps.len()));
            if pe.is_unique { peptide_props.insert("uniqueness_conflict".to_string(), serde_json::json!("the source marks this peptide unique; this evidence list places the same sequence in more than one protein")); }
        }
        let mods: Vec<String> = pe.identified_modifications.iter().map(|m| format!("{}@{} ({:+.4})", m.mod_type, m.position_in_peptide, m.delta_mass)).collect();
        nodes.push(ProteomicsGraphNode {
            node_id: nid, node_type: ProteomicsNodeType::PeptideNode,
            content: format!("Peptide {} residues {}-{} charge {} mass {:.4} Da score {} spectra {}{}{}", pe.sequence, pe.start_residue, pe.end_residue, pe.charge, pe.mass_da, pe.score, pe.spectrum_count, if pe.is_unique { " unique" } else { " shared" }, if mods.is_empty() { String::new() } else { format!(" mods [{}]", mods.join(", ")) }),
            accession: None, gene_name: None, sequence_length: Some(pe.sequence.len() as u32), residue_position: Some(pe.start_residue), molecular_weight_da: Some(pe.mass_da), score: Some(pe.score), abundance: None,
            go_id: None, pathway_id: None, ec_number: None, pdb_id: None, organism: None, properties: peptide_props, provisional: false, provisional_status: ProvisionalStatus::Validated,
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Peptide/{}", project_id, graph_id, pe.peptide_id)), created_by_step: None, updated_by_step: None, version: 1, version_notes: Vec::new(),
            keywords: vec!["peptide".into(), pe.sequence.to_lowercase()], embedding_hint: None, hotness_score: 0.0, source_chunk_index: None, source_start_char: None, source_end_char: None,
        });
        edges.push(ProteomicsGraphEdge { edge_id: edges.len() as u64 + 1, from_node: root_id, to_node: nid, edge_type: ProteomicsEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, created_by_step: None, version: 1, version_notes: Vec::new(), properties: HashMap::new() });
        if let Some(&pn) = prot_nid.get(&pe.protein_id) { edges.push(ProteomicsGraphEdge { edge_id: edges.len() as u64 + 1, from_node: nid, to_node: pn, edge_type: ProteomicsEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, created_by_step: None, version: 1, version_notes: Vec::new(), properties: HashMap::new() }); }
        node_id += 1;
    }

    // SEQUENCE COVERAGE (2026-12-16): computed from the placed peptides above, on the protein's own node. A source-stated coverage percentage, where there is one, is a separate value and is not touched.
    for prot in &analysis.proteins {
        let Some(c) = coverage::of(prot.sequence_length, analysis.peptide_evidence.iter().filter(|p| p.protein_id == prot.protein_id).map(|p| (p.start_residue, p.end_residue))) else { continue };
        let Some(&pn) = prot_nid.get(&prot.protein_id) else { continue };
        if let Some(n) = nodes.iter_mut().find(|n| n.node_id == pn) {
            n.properties.insert("peptide_coverage".to_string(), serde_json::json!({ "covered_residues": c.covered, "sequence_length": c.length, "percent": 100.0 * c.covered as f64 / c.length as f64, "spans": c.spans, "placements_outside_the_sequence": c.unusable }));
        }
    }

    // ── STRUCTURE NODES ──
    for struc in &analysis.structures {
        let sid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: sid, node_type: ProteomicsNodeType::StructureNode,
            content: format!("Structure {}: pdb={:?} res={:?}Å chain={} residues={} plddt={:?}", not_stated::shown(&struc.structure_method), struc.pdb_id.as_deref().unwrap_or("?"), struc.resolution_angstrom, struc.chain_id, struc.residue_count, struc.plddt_mean),
            pdb_id: struc.pdb_id.clone(),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Structure/{}", project_id, graph_id, struc.structure_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["structure".into()]; if not_stated::is_stated(&struc.structure_method) { kw.push(format!("{:?}",struc.structure_method).to_lowercase()); }; if let Some(ref p) = struc.pdb_id { kw.push(p.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        struct_nid.insert(struc.structure_id, sid);
        if let Some(&prot_n) = prot_nid.get(&struc.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: sid, edge_type: ProteomicsEdgeType::FoldsInto, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── DOMAIN NODES ──
    for dom in &analysis.domains {
        let did = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: did, node_type: ProteomicsNodeType::DomainNode,
            content: format!("Domain: {} pfam={:?} res={}-{} catalytic={} binding={}",
                dom.domain_name, dom.pfam_id.as_deref().unwrap_or("?"),
                dom.start_residue, dom.end_residue, dom.is_catalytic, dom.is_binding),
            residue_position: Some(dom.start_residue),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Domain/{}", project_id, graph_id, dom.domain_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw = vec!["domain".into(), dom.domain_name.to_lowercase()]; if let Some(ref p) = dom.pfam_id { kw.push(p.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        domain_nid.insert(dom.domain_id, did);
        if let Some(&prot_n) = prot_nid.get(&dom.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: did, edge_type: ProteomicsEdgeType::HasDomain, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── ACTIVE SITE NODES ──
    for site in &analysis.active_sites {
        let sid = node_id;
        let residue_str = site.residue_positions.iter().map(|r| format!("{}:{}", r.amino_acid, r.position)).collect::<Vec<_>>().join(",");
        nodes.push(ProteomicsGraphNode {
            node_id: sid, node_type: ProteomicsNodeType::ActiveSiteNode,
            content: format!("ActiveSite: residues=[{}] mech={:?} substrate={:?}",
                residue_str, site.catalytic_mechanism.as_deref().unwrap_or("?"), site.substrate_specificity.as_deref().unwrap_or("?")),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/ActiveSite/{}", project_id, graph_id, site.site_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["active-site".into(), "catalytic".into()],
            hotness_score: 0.0, ..Default::default()
        });
        if let Some(&prot_n) = prot_nid.get(&site.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: sid, edge_type: ProteomicsEdgeType::HasActiveSite, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── BINDING SITE NODES ──
    for site in &analysis.binding_sites {
        let sid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: sid, node_type: ProteomicsNodeType::BindingSiteNode,
            content: format!("BindingSite {}: ligand={:?} vol={:?}Å³ drug={:?}", shown_type(&site.site_type, run_judge), site.ligand_name.as_deref().unwrap_or("?"), site.volume_angstrom3, site.druggability_score),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/BindingSite/{}", project_id, graph_id, site.site_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["binding-site".into()]; if not_stated::is_stated(&site.site_type) { __kw.push(format!("{:?}", site.site_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        binding_nid.insert(site.site_id, sid);
        if let Some(&prot_n) = prot_nid.get(&site.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: sid, edge_type: ProteomicsEdgeType::HasBindingSite, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── PTM NODES (LLM-enriched with functional effects) ──
    // 2026-12-18 (master prompt 0.13 B): the effect of a modification is a model inference; the structural pass asks for none (each modification then keeps the effect the source states)
    let ptm_effects: HashMap<u64, String> = (if run_judge { executor.infer_ptm_effects(&analysis.ptms, &analysis.proteins).await } else { Vec::new() }).into_iter().collect();
    for ptm in &analysis.ptms {
        let pid = node_id;
        let effect: Option<&str> = ptm_effects.get(&ptm.ptm_id).map(|s| s.as_str()).or(ptm.functional_effect.as_deref()).filter(|e| !not_stated::is_unknown_label(e));   // 2026-12-16: no effect stated and none confirmed = no effect fragment (was the word "unknown")
        nodes.push(ProteomicsGraphNode {
            node_id: pid, node_type: ProteomicsNodeType::PTMNode,
            content: format!("PTM {}: pos={}{} Δmass={:?}Da role={:?}{}", shown_type(&ptm.modification_type, run_judge), ptm.amino_acid, ptm.residue_position, ptm.mass_shift_da, ptm.regulatory_role, effect.map(|e| format!(" effect={e}")).unwrap_or_default()),
            residue_position: Some(ptm.residue_position),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/PTM/{}", project_id, graph_id, ptm.ptm_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["ptm".into()]; if not_stated::is_stated(&ptm.modification_type) { __kw.push(format!("{:?}", ptm.modification_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        ptm_nid.insert(ptm.ptm_id, pid);
        if let Some(&prot_n) = prot_nid.get(&ptm.protein_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: prot_n, to_node: pid,
                edge_type: ProteomicsEdgeType::ModifiedBy, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: {
                    let mut p = HashMap::new();
                    p.insert("modification_type".into(), serde_json::json!(shown_type(&ptm.modification_type, run_judge)));
                    p.insert("residue_position".into(), serde_json::json!(ptm.residue_position));
                    p.insert("mass_shift_da".into(), serde_json::json!(ptm.mass_shift_da));
                    p
                },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── PPI NODES ──
    for ppi in &analysis.protein_protein_interactions {
        let iid = node_id;
        let edge_label = match ppi.interaction_type {
            PPIType::Phosphorylation => "phosphorylates",
            PPIType::Binding => "binds",
            PPIType::Complex_Member => "complex-with",
            PPIType::Regulatory => "regulates",
            PPIType::Enzymatic => "enzyme-substrate",
            _ => "interacts",
        };
        nodes.push(ProteomicsGraphNode {
            node_id: iid, node_type: ProteomicsNodeType::PPINode,
            content: format!("PPI: {} ↔ {} type={} score={:.3} kd={:?}nM", ppi.protein_a_accession, ppi.protein_b_accession, shown_type(&ppi.interaction_type, run_judge), ppi.combined_score, ppi.kd_nm),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/PPI/{}", project_id, graph_id, ppi.interaction_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["ppi".into(), "interaction".into(), ppi.protein_a_accession.to_lowercase(), ppi.protein_b_accession.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        // 2026-12-16: the model's interaction type (predict_interaction_type: proposed, then voted strength-N) goes BESIDE the stated one, never over it; only with judging on. The edge type below stays the stated one.
        if run_judge {
            let judged = executor.predict_interaction_type(ppi, &analysis.proteins).await;
            if !matches!(judged, PPIType::Unknown) {
                if let Some(n) = nodes.last_mut() {
                    n.properties.insert("judged_interaction_type".to_string(), serde_json::json!(format!("{:?}", judged)));
                    n.properties.insert("judged_interaction_type_basis".to_string(), serde_json::json!(format!("model-proposed and confirmed by the strength-N yes/no (site proteomics:interaction_type); the stated type is {}", shown_type(&ppi.interaction_type, run_judge))));
                }
            }
        }

        let directed_edge_type = match ppi.interaction_type {
            PPIType::Phosphorylation   => ProteomicsEdgeType::Phosphorylates,
            PPIType::Dephosphorylation => ProteomicsEdgeType::Dephosphorylates,
            PPIType::Ubiquitination    => ProteomicsEdgeType::Ubiquitinates,
            PPIType::Acetylation       => ProteomicsEdgeType::Acetylates,
            PPIType::Methylation       => ProteomicsEdgeType::Methylates,
            PPIType::Cleavage          => ProteomicsEdgeType::Cleaves,
            PPIType::Regulatory        => ProteomicsEdgeType::Activates,
            _                          => ProteomicsEdgeType::InteractsWith,
        };

        if let Some(&a_nid) = prot_nid.get(&ppi.protein_a_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: a_nid, to_node: iid, edge_type: directed_edge_type.clone(),
                weight: ppi.combined_score, provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: {
                    let mut p = HashMap::new(); p.insert("db".into(), serde_json::json!(&ppi.source_db)); if let Some(kd) = ppi.kd_nm { p.insert("kd_nm".into(), serde_json::json!(kd)); }
                    // 2026-12-19 (master prompt 0.13 B): when the source states no type for the interaction, the edge is drawn with the fallback type and says that its type
                    // waits for the judged pass; the judged pass draws it typed and says the type was judged (the merge hands the waiting edge the typed one, so the
                    // fallback does not stay beside it). Judged, with no pick, the type is not stated and the edge says nothing.
                    if matches!(ppi.interaction_type, PPIType::Unknown) {
                        if !run_judge { p.insert(graph_enrich::EDGE_TYPE_PENDING.to_string(), serde_json::json!("proteomics:interaction_type_fill")); }
                    } else if ppi_unstated.contains(&ppi.interaction_id) {
                        p.insert(graph_enrich::EDGE_TYPE_JUDGED.to_string(), serde_json::json!("proteomics:interaction_type_fill"));
                    }
                    p
                },
                ..Default::default()
            });
            edge_id += 1;
        }
        if let Some(&b_nid) = prot_nid.get(&ppi.protein_b_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: iid, to_node: b_nid, edge_type: ProteomicsEdgeType::BindsTo,
                weight: ppi.combined_score, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── COMPLEX NODES ──
    for cx in &analysis.complexes {
        let cid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: cid, node_type: ProteomicsNodeType::ComplexNode,
            content: format!("Complex: {} [{}] subunits={} function={}", cx.name, shown_type(&cx.complex_type, run_judge), cx.subunit_ids.len(), cx.complex_function),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Complex/{}", project_id, graph_id, cx.complex_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["complex".into(), cx.name.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        complex_nid.insert(cx.complex_id, cid);
        edges.push(ProteomicsGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: ProteomicsEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        for &sub_prot_id in &cx.subunit_ids {
            if let Some(&sub_nid) = prot_nid.get(&sub_prot_id) {
                edges.push(ProteomicsGraphEdge { edge_id, from_node: sub_nid, to_node: cid, edge_type: ProteomicsEdgeType::PartOfComplex, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── GO TERM NODES ──
    for ann in &analysis.go_terms {
        let existing_nid = go_nid.get(&ann.go_id).copied();
        let gid = existing_nid.unwrap_or_else(|| {
            let new_nid = node_id;
            nodes.push(ProteomicsGraphNode {
                node_id: new_nid, node_type: ProteomicsNodeType::GOTermNode,
                content: format!("GO {} [{:?}]: {}", ann.go_id, ann.namespace, ann.go_name),
                go_id: Some(ann.go_id.clone()),
                materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/GO/{}", project_id, graph_id, ann.go_id)),
                provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["go-term".into(), format!("{:?}", ann.namespace).to_lowercase(), ann.go_name.to_lowercase()],
                hotness_score: 0.0, ..Default::default()
            });
            go_nid.insert(ann.go_id.clone(), new_nid);
            node_id += 1;
            new_nid
        });

        if let Some(&prot_n) = prot_nid.get(&ann.protein_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: prot_n, to_node: gid,
                edge_type: ProteomicsEdgeType::AnnotatedWith, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("evidence".into(), serde_json::json!(&ann.evidence_code)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── PATHWAY NODES ──
    for path in &analysis.pathway_memberships {
        let existing_nid = pathway_nid.get(&path.pathway_id).copied();
        let pw_nid_val = existing_nid.unwrap_or_else(|| {
            let new_nid = node_id;
            nodes.push(ProteomicsGraphNode {
                node_id: new_nid, node_type: ProteomicsNodeType::PathwayNode,
                content: format!("Pathway {} [{:?}]: {}", path.pathway_id, path.database, path.pathway_name),
                pathway_id: Some(path.pathway_id.clone()),
                materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Pathway/{}", project_id, graph_id, path.pathway_id)),
                provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["pathway".into(), format!("{:?}", path.database).to_lowercase(), path.pathway_name.to_lowercase()],
                hotness_score: 0.0, ..Default::default()
            });
            pathway_nid.insert(path.pathway_id.clone(), new_nid);
            node_id += 1;
            new_nid
        });

        if let Some(&prot_n) = prot_nid.get(&path.protein_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: prot_n, to_node: pw_nid_val,
                edge_type: ProteomicsEdgeType::ParticipatesIn, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: { let mut p = HashMap::new(); if let Some(ref role) = path.role_in_pathway { p.insert("role".into(), serde_json::json!(role)); } p },
                ..Default::default()
            });
            edge_id += 1;

            // Cross-modal: pathway → biology graph (111)
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: pw_nid_val, to_node: pw_nid_val,
                edge_type: ProteomicsEdgeType::InBiologyPathway, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("biology")); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── ENZYME ACTIVITY NODES ──
    for enz in &analysis.enzyme_activities {
        let eid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: eid, node_type: ProteomicsNodeType::EnzymeNode,
            content: format!("Enzyme EC{}: {} Km={:?}µM kcat={:?}/s",
                enz.ec_number, enz.reaction_description,
                enz.km_um, enz.kcat_per_sec),
            ec_number: Some(enz.ec_number.clone()),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Enzyme/{}", project_id, graph_id, enz.activity_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["enzyme".into(), enz.ec_number.clone()],
            hotness_score: 0.0, ..Default::default()
        });
        enzyme_nid.insert(enz.activity_id, eid);
        if let Some(&prot_n) = prot_nid.get(&enz.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: eid, edge_type: ProteomicsEdgeType::HasFunction, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;

            // Cross-modal: enzyme mechanism → chemistry (106)
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: eid, to_node: eid,
                edge_type: ProteomicsEdgeType::MechanismInChemistry, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("chemistry")); p.insert("ec_number".into(), serde_json::json!(&enz.ec_number)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── EXPRESSION NODES ──
    for expr in analysis.expression_data.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let eid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: eid, node_type: ProteomicsNodeType::ExpressionNode,
            content: format!("Expression: sample={} tissue={:?} cond={} abund={:.2} ({}) detected={}",
                expr.sample_id, expr.tissue.as_deref().unwrap_or("?"),
                expr.condition, expr.log2_abundance, expr.abundance_unit, expr.is_detected),
            abundance: Some(expr.abundance),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Expression/{}", project_id, graph_id, expr.expression_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["expression".into(), expr.condition.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        if let Some(&prot_n) = prot_nid.get(&expr.protein_id) {
            edges.push(ProteomicsGraphEdge {
                edge_id, from_node: prot_n, to_node: eid,
                edge_type: ProteomicsEdgeType::ExpressedIn, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: { let mut p = HashMap::new(); if let Some(ref t) = expr.tissue { p.insert("tissue".into(), serde_json::json!(t)); } p.insert("condition".into(), serde_json::json!(&expr.condition)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── DIFFERENTIAL EXPRESSION NODES ──
    for de in &analysis.differential_expression {
        if !de.significant { continue; }
        let deid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: deid, node_type: ProteomicsNodeType::DifferentialExpressionNode,
            content: format!("DE: {} log2FC={:.2} padj={:.4} reg={:?}",
                de.comparison, de.log2_fold_change, de.adjusted_p_value, de.regulation),
            score: Some(de.log2_fold_change.abs()),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/DE/{}", project_id, graph_id, de.de_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["differential-expression".into(), format!("{:?}", de.regulation).to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        if let Some(&prot_n) = prot_nid.get(&de.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: deid, edge_type: ProteomicsEdgeType::DifferentiallyExpressed, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── SUBCELLULAR LOCATION NODES ──
    let mut loc_nid_map: HashMap<String, u64> = HashMap::new();
    for loc in &analysis.subcellular_locations {
        let existing = loc_nid_map.get(&loc.location).copied();
        let lnid = existing.unwrap_or_else(|| {
            let new_nid = node_id;
            nodes.push(ProteomicsGraphNode {
                node_id: new_nid, node_type: ProteomicsNodeType::SubcellularLocationNode,
                content: format!("Location: {} topology={:?}", loc.location, loc.topology.as_deref().unwrap_or("?")),
                materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/Location/{}", project_id, graph_id, new_nid)),
                provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                keywords: vec!["subcellular".into(), loc.location.to_lowercase()],
                hotness_score: 0.0, ..Default::default()
            });
            loc_nid_map.insert(loc.location.clone(), new_nid);
            node_id += 1;
            new_nid
        });
        if let Some(&prot_n) = prot_nid.get(&loc.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: lnid, edge_type: ProteomicsEdgeType::LocalizedTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── MS IDENTIFICATION NODES ──
    for ms_id in analysis.ms_identifications.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let mid = node_id;
        nodes.push(ProteomicsGraphNode {
            node_id: mid, node_type: ProteomicsNodeType::MSIdentificationNode,
            content: format!("MSId: {} cov={:.1}% peptides={} q={:.4} run={}",
                ms_id.accession, ms_id.sequence_coverage_percent, ms_id.unique_peptides, ms_id.q_value, ms_id.ms_run_id),
            accession: Some(ms_id.accession.clone()),
            score: Some(ms_id.score),
            materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/MSId/{}", project_id, graph_id, ms_id.identification_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["mass-spec".into(), "identification".into(), ms_id.accession.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        if let Some(&prot_n) = prot_nid.get(&ms_id.protein_id) {
            edges.push(ProteomicsGraphEdge { edge_id, from_node: prot_n, to_node: mid, edge_type: ProteomicsEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        node_id += 1;
    }

    // ── CROSS-MODAL: proteins → DNA (107) ──
    for (&prot_data_id, &prot_n) in &prot_nid {
        edges.push(ProteomicsGraphEdge {
            edge_id, from_node: prot_n, to_node: prot_n,
            edge_type: ProteomicsEdgeType::CodingSequenceIn, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("dna")); p },
            ..Default::default()
        });
        edge_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): annotations the analysis carries but the builder never graphed, each as a node plus its relation, all by exact protein ids: StructuralMotifNode (`HasMotif`), SecondaryStructureNode (`HasSecondaryStructure`), DisulfideBondNode (`DisulfideBridged` protein → bond, and bond → partner protein for an intermolecular bond), CleavageSiteNode for each signal peptide (`HasSignalPeptide`, `CleavedAt`; residue = cleavage site), LigandNode per distinct ligand (`BindsLigand` protein → ligand with the interaction type on the edge), and between proteins `OrthologTo` (a → b, identity + type on the edge) and `ParalogTo` (every pair in a cluster, gene family on the edge). Ids that match no protein are skipped (never invented).
    {
        macro_rules! pnode { ($ty:expr, $content:expr, $path:expr, $kw:expr, $res:expr) => {{ let id = node_id; nodes.push(ProteomicsGraphNode { node_id: id, node_type: $ty, content: $content, residue_position: $res, materialized_path: Some(format!("/Modalities/Proteomics/Project_{}/Graph_{}/{}", project_id, graph_id, $path)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec![$kw.into()], hotness_score: 0.0, ..Default::default() }); node_id += 1; id }}; }
        macro_rules! plink { ($a:expr, $b:expr, $t:expr, $props:expr) => {{ edges.push(ProteomicsGraphEdge { edge_id, from_node: $a, to_node: $b, edge_type: $t, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: $props, ..Default::default() }); edge_id += 1; }}; }
        let none = || HashMap::<String, serde_json::Value>::new();
        // 2026-12-15: NOTHING VANISHES. Each annotation loop below joins its item to its protein with `if let Some(&pn) = prot_nid.get(..)` and no else, so an annotation whose protein the analysis does
        // not record was skipped without a trace. A protein an annotation NAMES but the analysis does not record gets a stub node that states only that: the id, and that no protein record exists
        // (no accession, no sequence, nothing invented), joined to the root. The loops then work unchanged for every item.
        {
            let mut named: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
            for x in &analysis.structural_motifs { named.insert(x.protein_id); }
            for x in &analysis.secondary_structure_regions { named.insert(x.protein_id); }
            for x in &analysis.disulfide_bonds { named.insert(x.protein_id); if let Some(q) = x.partner_protein_id { named.insert(q); } }
            for x in &analysis.signal_peptides { named.insert(x.protein_id); }
            for x in &analysis.glycosylation_sites { named.insert(x.protein_id); }
            for x in &analysis.ubiquitination_sites { named.insert(x.protein_id); }
            for x in &analysis.cleavage_sites { named.insert(x.protein_id); }
            for x in &analysis.protein_isoforms { named.insert(x.parent_protein_id); }
            for x in &analysis.protein_ligand_interactions { named.insert(x.protein_id); }
            let missing: Vec<_> = named.into_iter().filter(|q| !prot_nid.contains_key(q)).collect();   // collected first: the lazy filter would hold a borrow of prot_nid while the loop inserts into it
            for pid_missing in missing {
                let id = pnode!(ProteomicsNodeType::ProteinNode, format!("Protein {pid_missing}: named by an annotation of this analysis; the analysis holds no protein record with this id (no accession, sequence or organism is known)"), format!("Protein/{pid_missing}"), "unrecorded-protein", None);
                plink!(root_id, id, ProteomicsEdgeType::Contains, none());
                prot_nid.insert(pid_missing, id);
            }
        }
        for m in &analysis.structural_motifs { if let Some(&pn) = prot_nid.get(&m.protein_id) { let id = pnode!(ProteomicsNodeType::StructuralMotifNode, format!("Motif {} residues {}-{}", m.motif_type, m.start_residue, m.end_residue), format!("Motif/{}", m.motif_id), "motif", Some(m.start_residue)); plink!(pn, id, ProteomicsEdgeType::HasMotif, none()); } }
        for r in &analysis.secondary_structure_regions { if let Some(&pn) = prot_nid.get(&r.protein_id) { let id = pnode!(ProteomicsNodeType::SecondaryStructureNode, format!("SecondaryStructure region {} residues {}-{}", r.region_id, r.start_residue, r.end_residue), format!("SecondaryStructure/{}", r.region_id), "secondary-structure", Some(r.start_residue)); plink!(pn, id, ProteomicsEdgeType::HasSecondaryStructure, none()); } }
        for d in &analysis.disulfide_bonds { if let Some(&pn) = prot_nid.get(&d.protein_id) {
            let id = pnode!(ProteomicsNodeType::DisulfideBondNode, format!("Disulfide Cys{}-Cys{} intermolecular={}", d.cys_position_a, d.cys_position_b, d.is_intermolecular), format!("Disulfide/{}", d.bond_id), "disulfide", Some(d.cys_position_a)); plink!(pn, id, ProteomicsEdgeType::DisulfideBridged, none());
            if let Some(pp) = d.partner_protein_id { if let Some(&qn) = prot_nid.get(&pp) { plink!(id, qn, ProteomicsEdgeType::DisulfideBridged, none()); } }
        } }
        for sp in &analysis.signal_peptides { if let Some(&pn) = prot_nid.get(&sp.protein_id) { let id = pnode!(ProteomicsNodeType::CleavageSiteNode, format!("SignalPeptide {:?} residues {}-{} cleaved after {}", sp.signal_type, sp.start, sp.end, sp.cleavage_site), format!("SignalPeptide/{}", sp.sp_id), "signal-peptide", Some(sp.cleavage_site)); plink!(pn, id, ProteomicsEdgeType::HasSignalPeptide, none()); plink!(pn, id, ProteomicsEdgeType::CleavedAt, none()); } }
        // 2026-12-15 (EDITED, not compiled): the modification and isoform lists the analysis carries, each as a node joined to its protein by the relation the edge type states
        // (they were loose records): glycosylation (`GlycosylatedAt`), ubiquitination (`UbiquitinatedAt`), cleavage (`CleavedAt`), isoform (`Contains`, the isoform node holds its changes)
        for g in &analysis.glycosylation_sites { if let Some(&pn) = prot_nid.get(&g.protein_id) { let id = pnode!(ProteomicsNodeType::GlycosylationNode, format!("Glycosylation {} at {}{}{}{}", shown_type(&g.glycan_type, run_judge), g.amino_acid, g.residue_position, g.glycan_composition.as_ref().map(|c| format!(" composition {c}")).unwrap_or_default(), g.sequon.as_ref().map(|q| format!(" sequon {q}")).unwrap_or_default()), format!("Glycosylation/{}", g.site_id), "glycosylation", Some(g.residue_position)); plink!(pn, id, ProteomicsEdgeType::GlycosylatedAt, none()); } }
        for u in &analysis.ubiquitination_sites { if let Some(&pn) = prot_nid.get(&u.protein_id) { let id = pnode!(ProteomicsNodeType::UbiquitinationNode, format!("Ubiquitination at K{} chain {} outcome {}{}", u.lysine_position, shown_type(&u.ubiquitin_chain_type, run_judge), shown_type(&u.functional_outcome, run_judge), u.e3_ligase.as_ref().map(|e| format!(" E3 {e}")).unwrap_or_default()), format!("Ubiquitination/{}", u.site_id), "ubiquitination", Some(u.lysine_position)); plink!(pn, id, ProteomicsEdgeType::UbiquitinatedAt, none()); } }
        for c in &analysis.cleavage_sites { if let Some(&pn) = prot_nid.get(&c.protein_id) { let id = pnode!(ProteomicsNodeType::CleavageSiteNode, format!("Cleavage {} after residue {}{}{}", shown_type(&c.cleavage_type, run_judge), c.position, c.protease.as_ref().map(|p| format!(" by {p}")).unwrap_or_default(), if c.resulting_fragment_names.is_empty() { String::new() } else { format!(" giving {}", c.resulting_fragment_names.join(", ")) }), format!("Cleavage/{}", c.site_id), "cleavage", Some(c.position)); plink!(pn, id, ProteomicsEdgeType::CleavedAt, none()); } }
        for iso in &analysis.protein_isoforms { if let Some(&pn) = prot_nid.get(&iso.parent_protein_id) { let changes: Vec<String> = iso.sequence_changes.iter().map(|c| format!("{:?} {}-{}{}", c.change_type, c.start_pos, c.end_pos, c.alternative_sequence.as_ref().map(|a| format!(" -> {a}")).unwrap_or_default())).collect(); let id = pnode!(ProteomicsNodeType::ProteinIsoformNode, format!("Isoform {} of the protein: {}{}", iso.isoform_number, if changes.is_empty() { "no sequence change stated".to_string() } else { changes.join("; ") }, if iso.note.is_empty() { String::new() } else { format!(" ({})", iso.note) }), format!("Isoform/{}", iso.isoform_id), "isoform", None); plink!(pn, id, ProteomicsEdgeType::Contains, none()); } }
        let mut lig_nid: HashMap<String, u64> = HashMap::new();
        for li in &analysis.protein_ligand_interactions { if let Some(&pn) = prot_nid.get(&li.protein_id) {
            let key = li.ligand_chembl_id.clone().or_else(|| li.ligand_pubchem_cid.clone()).unwrap_or_else(|| li.ligand_name.to_lowercase());
            let ln = match lig_nid.get(&key) { Some(&n) => n, None => { let id = pnode!(ProteomicsNodeType::LigandNode, format!("Ligand {}", li.ligand_name), format!("Ligand/{}", key), "ligand", None); lig_nid.insert(key, id); id } };
            let mut pr = none(); pr.insert("interaction_type".into(), serde_json::json!(shown_type(&li.interaction_type, run_judge))); plink!(pn, ln, ProteomicsEdgeType::BindsLigand, pr);
        } }
        // F13 (EDITED 2026-11-25): ANNOTATION TRANSFER CANDIDATES — for each ortholog pair, the motif types annotated on one protein and absent on the other are listed on the edge (`transfer_candidates_a_to_b` / `_b_to_a`) with the measured identity, for REVIEW (yes/no) — never written as annotations
        let motifs_of = |pid: u64| -> std::collections::BTreeSet<String> { analysis.structural_motifs.iter().filter(|m| m.protein_id == pid).map(|m| m.motif_type.clone()).collect() };
        for o in &analysis.orthologs {
            // 2026-12-15: an ortholog relation whose two proteins are not both nodes of this graph used to VANISH (no else). It is kept as an OrthologNode with what the analysis states, and the edge now also
            // carries ortholog_id, both organisms and the OMA group (they were never written).
            if !(prot_nid.contains_key(&o.protein_a_id) && prot_nid.contains_key(&o.protein_b_id)) {
                let id = pnode!(ProteomicsNodeType::OrthologNode, format!("Ortholog {}: protein {} ({}) <-> protein {} ({}), {:?}, sequence identity {}, OMA group {:?}; at least one of the two proteins is not a node of this graph", o.ortholog_id, o.protein_a_id, o.organism_a, o.protein_b_id, o.organism_b, o.orthology_type, o.sequence_identity, o.oma_group), format!("Ortholog/{}", o.ortholog_id), "ortholog", None);
                plink!(root_id, id, ProteomicsEdgeType::Contains, none());
                continue;
            }
            if let (Some(&a), Some(&b)) = (prot_nid.get(&o.protein_a_id), prot_nid.get(&o.protein_b_id)) { let mut pr = none(); pr.insert("sequence_identity".into(), serde_json::json!(o.sequence_identity)); pr.insert("orthology_type".into(), serde_json::json!(format!("{:?}", o.orthology_type))); pr.insert("ortholog_id".into(), serde_json::json!(o.ortholog_id)); pr.insert("organism_a".into(), serde_json::json!(o.organism_a)); pr.insert("organism_b".into(), serde_json::json!(o.organism_b)); pr.insert("oma_group".into(), serde_json::json!(o.oma_group));
            let (ma, mb) = (motifs_of(o.protein_a_id), motifs_of(o.protein_b_id)); pr.insert("transfer_candidates_a_to_b".into(), serde_json::json!(ma.difference(&mb).collect::<Vec<_>>())); pr.insert("transfer_candidates_b_to_a".into(), serde_json::json!(mb.difference(&ma).collect::<Vec<_>>())); pr.insert("transfer_status".into(), serde_json::json!("candidates for review — not annotations"));
            plink!(a, b, ProteomicsEdgeType::OrthologTo, pr); } }
        for c in &analysis.paralog_clusters { let ids: Vec<u64> = c.protein_ids.iter().filter_map(|p| prot_nid.get(p).copied()).collect(); for i in 0..ids.len() { for j in (i + 1)..ids.len() { let mut pr = none(); pr.insert("gene_family".into(), serde_json::json!(c.gene_family)); plink!(ids[i], ids[j], ProteomicsEdgeType::ParalogTo, pr); } } }
    }

    // ColocalizesWithProtein (2026-12-03, JUDGED): two proteins the analysis places in the SAME stated compartment are nominated; the yes/no sees both localisations and their evidence
    if run_judge {
        let mut by_place: std::collections::BTreeMap<String, Vec<&SubcellularLocation>> = std::collections::BTreeMap::new();
        for l in &analysis.subcellular_locations { by_place.entry(l.location.trim().to_lowercase()).or_default().push(l); }
        let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for members in by_place.values() {
            for (i, a) in members.iter().enumerate() {
                for b in members.iter().skip(i + 1) {
                    if a.protein_id == b.protein_id || !asked.insert((a.protein_id.min(b.protein_id), a.protein_id.max(b.protein_id))) { continue; }
                    let (Some(&an), Some(&bn)) = (prot_nid.get(&a.protein_id), prot_nid.get(&b.protein_id)) else { continue };
                    let label = |id: u64| nodes.iter().find(|x| prot_nid.get(&id) == Some(&x.node_id)).map(|x| x.content.clone()).unwrap_or_default();
                    let q = format!(
                        "Protein A: {}. Annotated location: {} (evidence: {}, topology: {:?}). Protein B: {}. Annotated location: {} (evidence: {}, topology: {:?}). \
                         Does this show that the two proteins colocalise (can be found in the same place in the cell), rather than merely sharing a broad compartment name?",
                        label(a.protein_id), a.location, a.evidence, a.topology, label(b.protein_id), b.location, b.evidence, b.topology);
                    let ex = executor;
                    let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
                    let record = judge::verdict_record("proteomics:colocalizes", "same stated compartment", &q, yes);
                    if yes {
                        let mut properties = HashMap::new();
                        properties.insert("location".to_string(), serde_json::json!(a.location));
                        properties.insert("judgement".to_string(), record);
                        edges.push(ProteomicsGraphEdge { edge_id, from_node: an, to_node: bn, edge_type: ProteomicsEdgeType::ColocalizesWithProtein, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
        }
    }

    // CoexpressedWith (2026-12-03, JUDGED): per protein, the protein whose log2 abundance correlates most strongly across the shared (sample, condition) pairs is nominated.
    // Pearson r needs at least 3 shared pairs (with 2 it is always ±1).
    if run_judge {
        let mut series: std::collections::BTreeMap<u64, std::collections::BTreeMap<(String, String), f64>> = std::collections::BTreeMap::new();
        for e in analysis.expression_data.iter().filter(|e| e.is_detected && e.log2_abundance.is_finite()) {
            series.entry(e.protein_id).or_default().insert((e.sample_id.clone(), e.condition.clone()), e.log2_abundance);
        }
        let pearson = |a: &std::collections::BTreeMap<(String, String), f64>, b: &std::collections::BTreeMap<(String, String), f64>| -> Option<(f64, usize)> {
            let pairs: Vec<(f64, f64)> = a.iter().filter_map(|(k, x)| b.get(k).map(|y| (*x, *y))).collect();
            let n = pairs.len();
            if n < 3 { return None; }
            let (mx, my) = (pairs.iter().map(|p| p.0).sum::<f64>() / n as f64, pairs.iter().map(|p| p.1).sum::<f64>() / n as f64);
            let (sxy, sxx, syy) = pairs.iter().fold((0.0, 0.0, 0.0), |acc, p| (acc.0 + (p.0 - mx) * (p.1 - my), acc.1 + (p.0 - mx).powi(2), acc.2 + (p.1 - my).powi(2)));
            (sxx > 0.0 && syy > 0.0).then(|| (sxy / (sxx * syy).sqrt(), n))
        };
        let mut asked: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for (&a, sa) in &series {
            let best = series.iter().filter(|(b, _)| **b != a).filter_map(|(&b, sb)| pearson(sa, sb).map(|(r, n)| (r, n, b))).max_by(|x, y| x.0.total_cmp(&y.0));
            let Some((r, n, b)) = best else { continue };
            if r <= 0.0 || !asked.insert((a.min(b), a.max(b))) { continue; }
            let (Some(&an), Some(&bn)) = (prot_nid.get(&a), prot_nid.get(&b)) else { continue };
            let label = |id: u64| nodes.iter().find(|x| prot_nid.get(&id) == Some(&x.node_id)).map(|x| x.content.clone()).unwrap_or_default();
            let q = format!(
                "Protein A: {}. Protein B: {}. Across {} shared samples their log2 abundances have Pearson correlation r = {:.4} (B is the strongest positive correlate of A). \
                 Is this evidence that the two proteins are co-expressed?",
                label(a), label(b), n, r);
            let ex = executor;
            let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
            let record = judge::verdict_record("proteomics:coexpressed", "strongest positive Pearson correlate", &q, yes);
            if yes {
                let mut properties = HashMap::new();
                properties.insert("pearson_r".to_string(), serde_json::json!(r));
                properties.insert("shared_samples".to_string(), serde_json::json!(n));
                properties.insert("judgement".to_string(), record);
                edges.push(ProteomicsGraphEdge { edge_id, from_node: an, to_node: bn, edge_type: ProteomicsEdgeType::CoexpressedWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&ProteomicsGraph { zero_shot_relations: vec![], zero_shot_rejected: vec![], graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }] });
    if let Err(e) = created_save {
        eprintln!("proteomics create_graph: initial save_graph failed for graph {}: {e}", graph_id);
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
            edges.push(ProteomicsGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }


    // ── HOOK 3: OnEdgeCompletion → hotness ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    // Remove self-loop cross-modal placeholders from the real edge list — only keep ones with target_modality property
    // (they are intentional cross-modal markers, not errors)

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = ProteomicsGraph { zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected, graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }] };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("proteomics create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("proteomics", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => ProteomicsModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => ProteomicsModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_proteomics_graph(&mut final_graph).await {
        eprintln!("proteomics persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }
    ProteomicsModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error, ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: ProteomicsModalityAction) -> Result<ProteomicsModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: ProteomicsModalityOutput) -> ProteomicsModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = ProteomicsAnalysisResult::default();
    let mut any = false;
    if let Some(v) = &out.predicted_structure { a.structures.push(v.clone()); any = true; }
    if let Some(v) = &out.docking_result { a.protein_ligand_interactions.push(v.clone()); any = true; }
    if let Some(v) = out.pathway_enrichment.as_ref().filter(|v| !v.is_empty()) { a.pathway_memberships.extend(v.iter().cloned()); any = true; }
    if let Some(v) = out.alignment_result.as_ref().filter(|v| !v.is_empty()) { a.sequence_alignments.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: ProteomicsModalityAction) -> Result<ProteomicsModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        ProteomicsModalityAction::ReadInteractions { path, project_id } => Ok(interaction_graph(&executor, &path, project_id).await),

        ProteomicsModalityAction::ReadUniProt { path, project_id, judge: run_judge } => {
            match uniprot_analysis(&executor, &path) {
                Ok(analysis) => Ok(create_graph(&executor, analysis, project_id, run_judge).await),
                Err(e) => Ok(ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }

        ProteomicsModalityAction::ReadProteinGroups { path, project_id, judge: run_judge } => {
            match protein_groups_analysis(&executor, &path, f64::INFINITY) {
                Ok(analysis) => Ok(create_graph(&executor, analysis, project_id, run_judge).await),
                Err(e) => Ok(ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }

        ProteomicsModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(ProteomicsModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        ProteomicsModalityAction::SequenceProperties { file_path } => {
            let text = std::fs::read_to_string(&file_path).map_err(|e| format!("{file_path}: {e}"))?;
            let recs = seqprops::parse_fasta(&text);
            let rows: Vec<serde_json::Value> = recs.iter().map(|(id, seq)| { let p = seqprops::props(seq); let mut v = serde_json::json!({"id": id, "length": p.length, "unknown_residues": p.unknown, "molecular_weight": p.molecular_weight, "isoelectric_point": p.isoelectric_point, "gravy": p.gravy, "aromaticity": p.aromaticity, "helix_fraction": p.helix, "turn_fraction": p.turn, "sheet_fraction": p.sheet, "fractions_basis": "composition proxy (Biopython definition), not a structure prediction", "not_native_yet": ["instability_index (Guruprasad DIWV table)"]}) ;
                // PORTED 2026-11-26 (port-first, from the graph-tool extractor): GRAVY per 50-residue window + the tryptic digest with monoisotopic masses
                v["gravy_windows_50"] = serde_json::json!(seqprops::gravy_windows(seq, 50).into_iter().map(|(a, b, g, u)| serde_json::json!({"start": a, "end": b, "gravy": g, "unknown_residues": u})).collect::<Vec<_>>());
                v["tryptic_peptides"] = serde_json::json!(seqprops::tryptic(seq).into_iter().map(|(a, b, pep, m)| serde_json::json!({"start": a, "end": b, "peptide": pep, "monoisotopic_mass": m})).collect::<Vec<_>>());
                v["sequence"] = serde_json::json!(seq);
                v }).collect();
            Ok(ProteomicsModalityOutput { success: true, sequence_properties: Some(serde_json::json!({"proteins": rows, "records": recs.len(), "engine": "native proteomics pipeline (seqprops)"})), ..Default::default() })
        }
        ProteomicsModalityAction::Analyze { data, extract_structure, extract_interactions, extract_modifications, extract_expression, extract_function } => {
            // UniProt flat files and interaction tables go to their native readers
            match &data {
                ProteomicsDataSource::UniProt { file_path, accession_ids } => {
                    return Ok(match uniprot_analysis(&executor, file_path) {
                        Ok(mut analysis) => {
                            if let Some(wanted) = accession_ids.as_ref().filter(|w| !w.is_empty()) {
                                let all = analysis.proteins.len();
                                analysis.proteins.retain(|p| wanted.iter().any(|w| *w == p.accession));
                                analysis.source_description.push_str(&format!("; {} of {all} entries are the asked accessions (the rest are in the file, not listed)", analysis.proteins.len()));
                            }
                            ProteomicsModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
                        }
                        Err(e) => ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() },
                    });
                }
                ProteomicsDataSource::InteractionDB { file_path, project_id, .. } => {
                    return Ok(match project_id {
                        Some(p) => interaction_graph(&executor, file_path, *p).await,
                        None => ProteomicsModalityOutput { success: false, error: Some("an interaction table is read into a project's graph: give project_id".into()), ..Default::default() },
                    });
                }
                _ => {}
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): WORKSPACE LINK PATH — the host links a file with `Analyze` then `CreateGraph(analysis)`. Files the native engine
            // can read now return a REAL ProteomicsAnalysisResult (so linking them builds a graph instead of failing): PDB / mmCIF / AlphaFold coordinates → one Protein +
            // one ProteinStructure per chain (every model's conformers included) + every declared secondary-structure range; FASTA → one Protein per record. Values
            // the file does not state stay absent (NaN / empty / Unknown), never invented. The full residue / contact topology is the protein_structure graph (graph-mcp).
            let _ = (extract_structure, extract_interactions, extract_modifications, extract_expression, extract_function);
            let structure_path = match &data { ProteomicsDataSource::PDB { file_path, .. } | ProteomicsDataSource::MMCIF { file_path, .. } | ProteomicsDataSource::AlphaFold { file_path, .. } => Some(file_path.clone()), _ => None };
            if let Some(fp) = structure_path {
                let text = match std::fs::read_to_string(&fp) { Ok(t) => t, Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{fp}: {e}")), ..Default::default() }) };
                let fid = std::path::Path::new(&fp).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let low = fp.to_lowercase();
                let st = match (if low.ends_with(".cif") || low.ends_with(".mmcif") { structure::parse_mmcif(&text, &fid) } else { structure::parse_pdb(&text, &fid) }) { Ok(st) => st, Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{fp}: {e}")), ..Default::default() }) };
                let method = match st.method.as_deref().map(|m| m.to_uppercase()) { Some(m) if m.contains("X-RAY") => StructureDeterminationMethod::X_Ray_Crystallography, Some(m) if m.contains("NMR") => StructureDeterminationMethod::NMR,
                    Some(m) if m.contains("ELECTRON MICROSCOPY") || m.contains("CRYO") => StructureDeterminationMethod::CryoEM, Some(m) if m.contains("NEUTRON") => StructureDeterminationMethod::Neutron_Diffraction, _ => StructureDeterminationMethod::Unknown };
                // READ (2026-12-16): the assembly the entry states, as the declared state. "n-meric" words not in the list (pentameric, heptameric...) are an Oligomer; nothing stated = Unknown.
                let oligomer = match st.oligomeric_details.as_deref().map(|d| d.trim().to_lowercase()) {
                    Some(d) if d == "monomeric" => OligomerizationState::Monomer, Some(d) if d == "dimeric" => OligomerizationState::Dimer, Some(d) if d == "trimeric" => OligomerizationState::Trimer,
                    Some(d) if d == "tetrameric" => OligomerizationState::Tetramer, Some(d) if d == "hexameric" => OligomerizationState::Hexamer, Some(d) if d == "octameric" => OligomerizationState::Octamer,
                    Some(d) if d == "polymeric" => OligomerizationState::Polymer, Some(d) if d.ends_with("meric") => OligomerizationState::Oligomer, _ => OligomerizationState::Unknown };
                let mut res = ProteomicsAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("native structure read of {fp} ({}; {} chains)", st.format, st.chains.len()), ..Default::default() };
                for c in &st.chains {
                    let seq: String = c.residues.iter().map(|r| r.one).collect(); let pid = executor.generate_id(); let sid = executor.generate_id();
                    let base = c.id.rsplit(':').next().unwrap_or(&c.id).to_string(); let nums: Vec<i32> = c.residues.iter().map(|r| r.number).collect();
                    let (hf, ef) = structure::ss_fractions(c, &st.ss).unwrap_or((f32::NAN, f32::NAN));
                    res.proteins.push(Protein { protein_id: pid, accession: st.uniprot.get(&base).cloned().unwrap_or_default(), entry_name: format!("{}:{}", st.id, c.id), full_name: format!("{} chain {}", st.id, c.id),
                        sequence_length: seq.len() as u32, molecular_weight_da: structure::protein_mass(&seq).unwrap_or(f64::NAN), isoelectric_point: structure::isoelectric_point(&seq).map(|x| x as f32).unwrap_or(f32::NAN),
                        sequence: seq, structure_ids: vec![sid], ..Default::default() });
                    res.structures.push(ProteinStructure { structure_id: sid, protein_id: pid, pdb_id: Some(st.id.clone()), structure_method: method.clone(), oligomerization_state: oligomer.clone(), resolution_angstrom: st.resolution, chain_id: c.id.clone(),
                        residue_count: c.residues.len() as u32, coverage_start: nums.iter().min().copied().unwrap_or(0).max(0) as u32, coverage_end: nums.iter().max().copied().unwrap_or(0).max(0) as u32, file_path: Some(fp.clone()),
                        secondary_structure_summary: SecondaryStructureSummary { helix_fraction: hf, sheet_fraction: ef, coil_fraction: if hf.is_finite() && ef.is_finite() { 1.0 - hf - ef } else { f32::NAN }, turn_fraction: f32::NAN }, ..Default::default() });
                    for r in st.ss.iter().filter(|r| r.chain == base) {
                        res.secondary_structure_regions.push(SecondaryStructureRegion { region_id: executor.generate_id(), protein_id: pid, region_type: match r.kind { structure::SsKind::Helix => SecondaryStructureType::AlphaHelix, structure::SsKind::Sheet => SecondaryStructureType::BetaStrand },
                            start_residue: r.start.max(0) as u32, end_residue: r.end.max(0) as u32, length_aa: (r.end - r.start + 1).max(0) as u32, ..Default::default() });
                    }
                }
                return Ok(ProteomicsModalityOutput { success: true, analysis: Some(res), ..Default::default() });
            }
            if let ProteomicsDataSource::FASTA { file_path, organism } = &data {
                let text = match std::fs::read_to_string(file_path) { Ok(t) => t, Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{file_path}: {e}")), ..Default::default() }) };
                let mut res = ProteomicsAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("native FASTA read of {file_path}"), organism: organism.clone(), ..Default::default() };
                let headers = seqprops::headers(&text);
                for (id, seq) in seqprops::parse_fasta(&text) {
                    let (acc, entry) = structure::split_uniprot_id(&id);
                    let head = headers.get(&id);
                    let stated_organism = head.and_then(|h| h.organism.clone()).or_else(|| organism.clone());
                    res.proteins.push(Protein { protein_id: executor.generate_id(), accession: acc, entry_name: entry, full_name: head.and_then(|h| h.description.clone()).unwrap_or_else(|| id.clone()),
                        gene_name: head.and_then(|h| h.gene.clone()), taxon_id: head.and_then(|h| h.taxon).unwrap_or(0), sequence_length: seq.len() as u32,
                        molecular_weight_da: structure::protein_mass(&seq).unwrap_or(f64::NAN), isoelectric_point: structure::isoelectric_point(&seq).map(|x| x as f32).unwrap_or(f32::NAN), organism: stated_organism.unwrap_or_default(), sequence: seq, ..Default::default() });
                }
                // the result-level organism / taxon only when every record states the same one
                if let Some(first) = res.proteins.first().map(|p| (p.organism.clone(), p.taxon_id)) {
                    if res.organism.is_none() && !first.0.is_empty() && res.proteins.iter().all(|p| p.organism == first.0) { res.organism = Some(first.0.clone()); }
                    if first.1 != 0 && res.proteins.iter().all(|p| p.taxon_id == first.1) { res.taxon_id = Some(first.1); }
                }
                return Ok(ProteomicsModalityOutput { success: true, analysis: Some(res), ..Default::default() });
            }
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                ProteomicsDataSource::FASTA { file_path, organism } => format!("FASTA: {} org={:?}", file_path, organism),
                ProteomicsDataSource::PDB { file_path, pdb_id, .. } => format!("PDB: {} id={:?}", file_path, pdb_id),
                ProteomicsDataSource::MMCIF { file_path, entry_id } => format!("mmCIF: {} id={:?}", file_path, entry_id),
                ProteomicsDataSource::AlphaFold { file_path, uniprot_id, .. } => format!("AlphaFold: {} uniprot={:?}", file_path, uniprot_id),
                ProteomicsDataSource::MassSpec { file_path, experiment_type, .. } => format!("MassSpec: {} {:?}", file_path, experiment_type),
                ProteomicsDataSource::ExpressionMatrix { file_path, .. } => format!("ExprMatrix: {}", file_path),
                ProteomicsDataSource::UniProt { file_path, accession_ids } => format!("UniProt: {} ids={:?}", file_path, accession_ids.as_ref().map(|v| v.len())),
                ProteomicsDataSource::InteractionDB { file_path, database, .. } => format!("InteractionDB: {} {:?}", file_path, database),
                ProteomicsDataSource::DomainAnnotation { file_path, database } => format!("DomainAnnotation: {} {:?}", file_path, database),
                ProteomicsDataSource::RemoteQuery { database, query, .. } => format!("RemoteQuery: {:?} {}", database, query),
                ProteomicsDataSource::MultiSource { sources } => format!("MultiSource: {} sources", sources.len()),
            };
            return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{} — received: {}", "proteomics analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a proteomics analysis provider (proteomics-mcp) to enable it", source_description)), ..Default::default() });
        }

        ProteomicsModalityAction::CreateGraph { analysis, project_id, judge: run_judge } => {
            Ok(create_graph(&executor, analysis, project_id, run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        ProteomicsModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        ProteomicsModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            // 2026-12-06 (register: an echo). The batch's note said "N changes": two kinds of update added a bare node under the root
            // and the other four (`UpdateExpression`, `AddStructure`, `AddMSResult`, `UpdatePathway`) did nothing at all. Now every
            // update is built as a built graph builds the same thing — the node, its path and its data, and the edge to its protein —
            // and is checked against the stored graph first: a batch is applied whole or not at all, an update that cannot be
            // applied is an error in the output naming its index and the reason, the graph is not saved, and nothing is counted.
            // The item a node was made from is kept on the node as data (a `properties` field the node gained). `project_id` gives a
            // path to an added node when the root of the graph has none.
            fn kind(u: &ProteomicsUpdate) -> &'static str {
                match u {
                    ProteomicsUpdate::AddPTM { .. } => "AddPTM",
                    ProteomicsUpdate::UpdateExpression { .. } => "UpdateExpression",
                    ProteomicsUpdate::AddInteraction { .. } => "AddInteraction",
                    ProteomicsUpdate::AddStructure { .. } => "AddStructure",
                    ProteomicsUpdate::AddMSResult { .. } => "AddMSResult",
                    ProteomicsUpdate::UpdatePathway { .. } => "UpdatePathway",
                }
            }
            fn record(applied: &mut Vec<serde_json::Value>, i: usize, update: &str, node_id: u64, detail: String) {
                applied.push(serde_json::json!({ "index": i, "update": update, "node_id": node_id, "detail": detail }));
            }
            // a node's version moves up by one and the note says what changed
            fn bumped(n: &mut ProteomicsGraphNode, text: String, now: &str) {
                n.version += 1;
                n.version_notes.push(VersionNote {
                    version: n.version, note: text, step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                });
            }
            // The protein node an update names: the protein whose own id stands in its path, else one of the accession given.
            fn protein_node<'a>(nodes: &'a [ProteomicsGraphNode], protein_id: u64, accession: Option<&str>) -> Option<&'a ProteomicsGraphNode> {
                let is_protein = |n: &ProteomicsGraphNode| matches!(n.node_type, ProteomicsNodeType::ProteinNode);
                nodes.iter().find(|n| is_protein(n) && n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Protein/{protein_id}"))))
                    .or_else(|| accession.and_then(|acc| nodes.iter().find(|n| is_protein(n) && n.accession.as_deref() == Some(acc))))
            }
            // whether the graph already holds an item of a kind, by the item's own id in a node's path (`/PTM/12`, `/MSId/7`, …)
            fn has_item(nodes: &[ProteomicsGraphNode], kind: &str, id: u64) -> bool {
                nodes.iter().any(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/{kind}/{id}"))))
            }
            // The pathway node of a pathway id (KEGG "hsa04010", a Reactome id, …).
            fn pathway_node<'a>(nodes: &'a [ProteomicsGraphNode], pathway_id: &str) -> Option<&'a ProteomicsGraphNode> {
                nodes.iter().find(|n| matches!(n.node_type, ProteomicsNodeType::PathwayNode) && n.pathway_id.as_deref() == Some(pathway_id))
            }
            fn protein_missing(id: u64) -> String {
                format!("protein {id} is not in the graph, so nothing can be attached to it")
            }

            if updates.is_empty() {
                return Ok(ProteomicsModalityOutput {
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
                let nodes: &[ProteomicsGraphNode] = &stored.nodes;
                let checked: Result<(), String> = (|| match update {
                    ProteomicsUpdate::AddPTM { ptm } => {
                        if protein_node(nodes, ptm.protein_id, None).is_none() {
                            return Err(protein_missing(ptm.protein_id));
                        }
                        if has_item(nodes, "PTM", ptm.ptm_id) {
                            return Err(format!("the graph already holds modification {} (looked up by the id in a node's path)", ptm.ptm_id));
                        }
                        Ok(())
                    }
                    ProteomicsUpdate::UpdateExpression { expression } => {
                        if protein_node(nodes, expression.protein_id, None).is_none() {
                            return Err(protein_missing(expression.protein_id));
                        }
                        Ok(())
                    }
                    ProteomicsUpdate::AddInteraction { interaction } => {
                        if protein_node(nodes, interaction.protein_a_id, Some(&interaction.protein_a_accession)).is_none() {
                            return Err(format!("protein {} ({}) is not in the graph", interaction.protein_a_id, interaction.protein_a_accession));
                        }
                        if protein_node(nodes, interaction.protein_b_id, Some(&interaction.protein_b_accession)).is_none() {
                            return Err(format!("protein {} ({}) is not in the graph", interaction.protein_b_id, interaction.protein_b_accession));
                        }
                        if has_item(nodes, "PPI", interaction.interaction_id) {
                            return Err(format!("the graph already holds interaction {} (looked up by the id in a node's path)", interaction.interaction_id));
                        }
                        Ok(())
                    }
                    ProteomicsUpdate::AddStructure { structure } => {
                        if protein_node(nodes, structure.protein_id, None).is_none() {
                            return Err(protein_missing(structure.protein_id));
                        }
                        if has_item(nodes, "Structure", structure.structure_id) {
                            return Err(format!("the graph already holds structure {} (looked up by the id in a node's path)", structure.structure_id));
                        }
                        Ok(())
                    }
                    ProteomicsUpdate::AddMSResult { identification, .. } => {
                        if protein_node(nodes, identification.protein_id, Some(&identification.accession)).is_none() {
                            return Err(format!("protein {} ({}) is not in the graph", identification.protein_id, identification.accession));
                        }
                        if has_item(nodes, "MSId", identification.identification_id) {
                            return Err(format!("the graph already holds identification {} (looked up by the id in a node's path)", identification.identification_id));
                        }
                        Ok(())
                    }
                    ProteomicsUpdate::UpdatePathway { membership } => {
                        if protein_node(nodes, membership.protein_id, None).is_none() {
                            return Err(protein_missing(membership.protein_id));
                        }
                        Ok(())
                    }
                })();
                if let Err(reason) = checked {
                    errors.push(serde_json::json!({ "index": i, "update": kind(update), "reason": reason }));
                }
            }
            if !errors.is_empty() {
                return Ok(ProteomicsModalityOutput {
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
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            // the path a built graph gives a node: the root's path, else the path the project and graph ids make
            let prefix = graph.nodes.iter().find(|n| n.node_id == graph.root_node_id).and_then(|n| n.materialized_path.clone())
                .unwrap_or_else(|| format!("/Modalities/Proteomics/Project_{project_id}/Graph_{graph_id}"));
            let mut applied: Vec<serde_json::Value> = Vec::new();

            for (i, update) in updates.iter().enumerate() {
                match update {
                    ProteomicsUpdate::AddPTM { ptm } => {
                        let prot = protein_node(&graph.nodes, ptm.protein_id, None).map(|n| n.node_id);
                        let effect: Option<String> = ptm.functional_effect.clone().filter(|e| !not_stated::is_unknown_label(e));   // 2026-12-16: not stated = no fragment
                        let nid = next_nid;
                        next_nid += 1;
                        graph.nodes.push(ProteomicsGraphNode {
                            node_id: nid, node_type: ProteomicsNodeType::PTMNode,
                            content: format!("PTM {}: pos={}{} Δmass={:?}Da role={:?}{}", not_stated::shown(&ptm.modification_type), ptm.amino_acid, ptm.residue_position, ptm.mass_shift_da, ptm.regulatory_role, effect.as_ref().map(|e| format!(" effect={e}")).unwrap_or_default()),
                            residue_position: Some(ptm.residue_position),
                            materialized_path: Some(format!("{prefix}/PTM/{}", ptm.ptm_id)),
                            properties: HashMap::from([("ptm".to_string(), serde_json::json!(ptm))]),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: { let mut __kw: Vec<String> = vec!["ptm".into()]; if not_stated::is_stated(&ptm.modification_type) { __kw.push(format!("{:?}", ptm.modification_type).to_lowercase()); } __kw },
                            hotness_score: 0.0, ..Default::default()
                        });
                        // the protein is modified by it, with the modification stated on the edge as a built graph states it
                        let mut linked = "not linked".to_string();
                        if let Some(prot) = prot {
                            graph.edges.push(ProteomicsGraphEdge {
                                edge_id: next_eid, from_node: prot, to_node: nid,
                                edge_type: ProteomicsEdgeType::ModifiedBy, weight: 1.0,
                                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                                properties: HashMap::from([
                                    ("modification_type".to_string(), serde_json::json!(not_stated::shown(&ptm.modification_type))),
                                    ("residue_position".to_string(), serde_json::json!(ptm.residue_position)),
                                    ("mass_shift_da".to_string(), serde_json::json!(ptm.mass_shift_da)),
                                ]),
                                ..Default::default()
                            });
                            next_eid += 1;
                            linked = format!("linked to its protein node {prot} by a ModifiedBy edge");
                        }
                        record(&mut applied, i, kind(update), nid, format!("modification {} added as node {nid}; {linked}", ptm.ptm_id));
                    }
                    ProteomicsUpdate::UpdateExpression { expression } => {
                        let prot = protein_node(&graph.nodes, expression.protein_id, None).map(|n| n.node_id);
                        // a measurement the graph already holds is replaced where it is; a new one is added
                        let existing = graph.nodes.iter()
                            .find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Expression/{}", expression.expression_id))))
                            .map(|n| n.node_id);
                        let content = format!("Expression: sample={} tissue={} cond={} abund={:.2} ({}) detected={}",
                            expression.sample_id, expression.tissue.as_deref().unwrap_or("?"),
                            expression.condition, expression.log2_abundance, expression.abundance_unit, expression.is_detected);
                        let (nid, what) = match existing {
                            Some(nid) => {
                                if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == nid) {
                                    n.content = content;
                                    n.abundance = Some(expression.abundance);
                                    n.properties.insert("expression".to_string(), serde_json::json!(expression));
                                    bumped(n, format!("Expression {} replaced", expression.expression_id), &now);
                                }
                                (nid, "replaced where it was")
                            }
                            None => {
                                let nid = next_nid;
                                next_nid += 1;
                                graph.nodes.push(ProteomicsGraphNode {
                                    node_id: nid, node_type: ProteomicsNodeType::ExpressionNode,
                                    content,
                                    abundance: Some(expression.abundance),
                                    materialized_path: Some(format!("{prefix}/Expression/{}", expression.expression_id)),
                                    properties: HashMap::from([("expression".to_string(), serde_json::json!(expression))]),
                                    provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                                    keywords: vec!["expression".into(), expression.condition.to_lowercase()],
                                    hotness_score: 0.0, ..Default::default()
                                });
                                (nid, "added")
                            }
                        };
                        // the protein is expressed in it: the edge is made when it is not there yet
                        let mut linked = "not linked".to_string();
                        if let Some(prot) = prot {
                            if graph.edges.iter().any(|e| e.from_node == prot && e.to_node == nid && matches!(e.edge_type, ProteomicsEdgeType::ExpressedIn)) {
                                linked = "already linked to its protein".to_string();
                            } else {
                                let mut properties = HashMap::new();
                                if let Some(t) = &expression.tissue {
                                    properties.insert("tissue".to_string(), serde_json::json!(t));
                                }
                                properties.insert("condition".to_string(), serde_json::json!(&expression.condition));
                                graph.edges.push(ProteomicsGraphEdge {
                                    edge_id: next_eid, from_node: prot, to_node: nid,
                                    edge_type: ProteomicsEdgeType::ExpressedIn, weight: 1.0,
                                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default()
                                });
                                next_eid += 1;
                                linked = format!("linked to its protein node {prot} by an ExpressedIn edge");
                            }
                        }
                        record(&mut applied, i, kind(update), nid, format!(
                            "expression measurement {} of sample '{}' {what} as node {nid}; abundance = {} {}; {linked}",
                            expression.expression_id, expression.sample_id, expression.abundance, expression.abundance_unit
                        ));
                    }
                    ProteomicsUpdate::AddInteraction { interaction } => {
                        let a = protein_node(&graph.nodes, interaction.protein_a_id, Some(&interaction.protein_a_accession)).map(|n| n.node_id);
                        let b = protein_node(&graph.nodes, interaction.protein_b_id, Some(&interaction.protein_b_accession)).map(|n| n.node_id);
                        let iid = next_nid;
                        next_nid += 1;
                        graph.nodes.push(ProteomicsGraphNode {
                            node_id: iid, node_type: ProteomicsNodeType::PPINode,
                            content: format!("PPI: {} ↔ {} type={} score={:.3} kd={:?}nM", interaction.protein_a_accession, interaction.protein_b_accession, not_stated::shown(&interaction.interaction_type), interaction.combined_score, interaction.kd_nm),
                            materialized_path: Some(format!("{prefix}/PPI/{}", interaction.interaction_id)),
                            properties: HashMap::from([("interaction".to_string(), serde_json::json!(interaction))]),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["ppi".into(), "interaction".into(), interaction.protein_a_accession.to_lowercase(), interaction.protein_b_accession.to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        // the edge from the first protein carries the interaction's kind, as a built graph gives it
                        let directed_edge_type = match interaction.interaction_type {
                            PPIType::Phosphorylation   => ProteomicsEdgeType::Phosphorylates,
                            PPIType::Dephosphorylation => ProteomicsEdgeType::Dephosphorylates,
                            PPIType::Ubiquitination    => ProteomicsEdgeType::Ubiquitinates,
                            PPIType::Acetylation       => ProteomicsEdgeType::Acetylates,
                            PPIType::Methylation       => ProteomicsEdgeType::Methylates,
                            PPIType::Cleavage          => ProteomicsEdgeType::Cleaves,
                            PPIType::Regulatory        => ProteomicsEdgeType::Activates,
                            _                          => ProteomicsEdgeType::InteractsWith,
                        };
                        if let Some(a) = a {
                            let mut properties = HashMap::new();
                            properties.insert("db".to_string(), serde_json::json!(&interaction.source_db));
                            if let Some(kd) = interaction.kd_nm {
                                properties.insert("kd_nm".to_string(), serde_json::json!(kd));
                            }
                            graph.edges.push(ProteomicsGraphEdge {
                                edge_id: next_eid, from_node: a, to_node: iid, edge_type: directed_edge_type.clone(),
                                weight: interaction.combined_score, provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                                properties, ..Default::default()
                            });
                            next_eid += 1;
                        }
                        if let Some(b) = b {
                            graph.edges.push(ProteomicsGraphEdge {
                                edge_id: next_eid, from_node: iid, to_node: b, edge_type: ProteomicsEdgeType::BindsTo,
                                weight: interaction.combined_score, provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                                ..Default::default()
                            });
                            next_eid += 1;
                        }
                        record(&mut applied, i, kind(update), iid, format!(
                            "interaction {} added as node {iid} ({}, score {:.3}) between protein nodes {:?} and {:?}",
                            interaction.interaction_id, not_stated::shown(&interaction.interaction_type), interaction.combined_score, a, b
                        ));
                    }
                    ProteomicsUpdate::AddStructure { structure } => {
                        let prot = protein_node(&graph.nodes, structure.protein_id, None).map(|n| n.node_id);
                        let sid = next_nid;
                        next_nid += 1;
                        graph.nodes.push(ProteomicsGraphNode {
                            node_id: sid, node_type: ProteomicsNodeType::StructureNode,
                            content: format!("Structure {}: pdb={:?} res={:?}Å chain={} residues={} plddt={:?}", not_stated::shown(&structure.structure_method), structure.pdb_id.as_deref().unwrap_or("?"), structure.resolution_angstrom, structure.chain_id, structure.residue_count, structure.plddt_mean),
                            pdb_id: structure.pdb_id.clone(),
                            materialized_path: Some(format!("{prefix}/Structure/{}", structure.structure_id)),
                            properties: HashMap::from([("structure".to_string(), serde_json::json!(structure))]),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: {
                                let mut kw: Vec<String> = vec!["structure".into()]; if not_stated::is_stated(&structure.structure_method) { kw.push(format!("{:?}",structure.structure_method).to_lowercase()); };
                                if let Some(p) = &structure.pdb_id { kw.push(p.to_lowercase()); }
                                kw
                            },
                            hotness_score: 0.0, ..Default::default()
                        });
                        let mut linked = "not linked".to_string();
                        if let Some(prot) = prot {
                            graph.edges.push(ProteomicsGraphEdge {
                                edge_id: next_eid, from_node: prot, to_node: sid, edge_type: ProteomicsEdgeType::FoldsInto,
                                weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                            });
                            next_eid += 1;
                            linked = format!("linked to its protein node {prot} by a FoldsInto edge");
                        }
                        record(&mut applied, i, kind(update), sid, format!(
                            "structure {} ({}) added as node {sid}; {linked}", structure.structure_id, not_stated::shown(&structure.structure_method)
                        ));
                    }
                    ProteomicsUpdate::AddMSResult { identification, quantification } => {
                        let prot = protein_node(&graph.nodes, identification.protein_id, Some(&identification.accession)).map(|n| n.node_id);
                        let mid = next_nid;
                        next_nid += 1;
                        let mut properties = HashMap::new();
                        properties.insert("identification".to_string(), serde_json::json!(identification));
                        if let Some(q) = quantification {
                            properties.insert("quantification".to_string(), serde_json::json!(q));
                        }
                        graph.nodes.push(ProteomicsGraphNode {
                            node_id: mid, node_type: ProteomicsNodeType::MSIdentificationNode,
                            content: format!("MSId: {} cov={:.1}% peptides={} q={:.4} run={}",
                                identification.accession, identification.sequence_coverage_percent, identification.unique_peptides,
                                identification.q_value, identification.ms_run_id),
                            accession: Some(identification.accession.clone()),
                            score: Some(identification.score),
                            // the quantification's intensity, when one is given, is the node's abundance
                            abundance: quantification.as_ref().map(|q| q.intensity),
                            materialized_path: Some(format!("{prefix}/MSId/{}", identification.identification_id)),
                            properties,
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["mass-spec".into(), "identification".into(), identification.accession.to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        let mut linked = "not linked".to_string();
                        if let Some(prot) = prot {
                            graph.edges.push(ProteomicsGraphEdge {
                                edge_id: next_eid, from_node: prot, to_node: mid, edge_type: ProteomicsEdgeType::Contains,
                                weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                            });
                            next_eid += 1;
                            linked = format!("linked to its protein node {prot}");
                        }
                        let quant = match quantification {
                            Some(q) => format!("; its quantification (sample '{}', intensity {}) is kept on the node", q.sample_id, q.intensity),
                            None => String::new(),
                        };
                        record(&mut applied, i, kind(update), mid, format!(
                            "identification {} of run '{}' added as node {mid}; {linked}{}", identification.identification_id, identification.ms_run_id, quant
                        ));
                    }
                    ProteomicsUpdate::UpdatePathway { membership } => {
                        let prot = protein_node(&graph.nodes, membership.protein_id, None).map(|n| n.node_id);
                        // the pathway's node: the one the graph holds, else one made as a built graph makes it
                        let (pw, pathway) = match pathway_node(&graph.nodes, &membership.pathway_id) {
                            Some(p) => (p.node_id, "the pathway's node was already in the graph".to_string()),
                            None => {
                                let nid = next_nid;
                                next_nid += 1;
                                graph.nodes.push(ProteomicsGraphNode {
                                    node_id: nid, node_type: ProteomicsNodeType::PathwayNode,
                                    content: format!("Pathway {} [{:?}]: {}", membership.pathway_id, membership.database, membership.pathway_name),
                                    pathway_id: Some(membership.pathway_id.clone()),
                                    materialized_path: Some(format!("{prefix}/Pathway/{}", membership.pathway_id)),
                                    properties: HashMap::from([("membership".to_string(), serde_json::json!(membership))]),
                                    provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
                                    keywords: vec!["pathway".into(), format!("{:?}", membership.database).to_lowercase(), membership.pathway_name.to_lowercase()],
                                    hotness_score: 0.0, ..Default::default()
                                });
                                (nid, format!("the pathway had no node: one was added as node {nid}"))
                            }
                        };
                        // the protein takes part in the pathway: the edge is made, or the role on it is replaced
                        let mut link = "not linked".to_string();
                        if let Some(prot) = prot {
                            if let Some(e) = graph.edges.iter_mut().find(|e| e.from_node == prot && e.to_node == pw && matches!(e.edge_type, ProteomicsEdgeType::ParticipatesIn)) {
                                e.properties.insert("role".to_string(), serde_json::json!(membership.role_in_pathway));
                                e.version += 1;
                                link = "the role on its existing ParticipatesIn edge was replaced".to_string();
                            } else {
                                let mut properties = HashMap::new();
                                if let Some(role) = &membership.role_in_pathway {
                                    properties.insert("role".to_string(), serde_json::json!(role));
                                }
                                graph.edges.push(ProteomicsGraphEdge {
                                    edge_id: next_eid, from_node: prot, to_node: pw,
                                    edge_type: ProteomicsEdgeType::ParticipatesIn, weight: 1.0,
                                    provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default()
                                });
                                next_eid += 1;
                                link = format!("linked to it by a ParticipatesIn edge from protein node {prot}");
                            }
                        }
                        record(&mut applied, i, kind(update), pw, format!(
                            "pathway '{}' ({}): {}; {}", membership.pathway_name, membership.pathway_id, pathway, link
                        ));
                    }
                }
            }

            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("{} proteomics updates applied", updates.len()),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(ProteomicsModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({
                    "updates": updates.len(), "applied": updates.len(), "not_applied": 0, "saved": true, "each": applied,
                })),
                ..Default::default()
            })
        }

        ProteomicsModalityAction::PredictStructure { sequence, method: _, include_confidence: _ } => {
            let _ = PipelineExecutor::compute_sequence_properties(&sequence);
            // Real structure prediction requires AlphaFold2/RoseTTAFold/ESMFold
            // integration (API or local model) — not yet implemented. Returning
            // an honest failure rather than fabricated plddt/structure values.
            Ok(ProteomicsModalityOutput {
                success: false,
                error: Some("real structure prediction requires AlphaFold2/RoseTTAFold/ESMFold integration, not yet implemented".into()),
                ..Default::default()
            })
        }

        ProteomicsModalityAction::DockLigand { protein_graph_id: _, protein_node_id: _, ligand_smiles: _, binding_site_residues: _, method: _ } => {
            // Real docking requires an AutoDock Vina/GNINA/Glide backend — not
            // yet implemented. Returning an honest failure rather than a
            // fabricated docking score/binding affinity.
            Ok(ProteomicsModalityOutput {
                success: false,
                error: Some("real docking requires AutoDock Vina/GNINA/Glide integration, not yet implemented".into()),
                ..Default::default()
            })
        }

        // 2026-12-03: reported "interactions_found: 0" with success although no database was queried
        ProteomicsModalityAction::ComputePPINetwork { protein_ids, interaction_db, confidence_threshold: _, expand_neighbors: _ } => {
            Ok(ProteomicsModalityOutput { success: false, error: Some(format!("a protein interaction network is not computed: {interaction_db:?} is not queried ({} proteins given). A SIF interaction list can be read with ReadInteractions", protein_ids.len())), ..Default::default() })
        }

        // 2026-12-03: these returned `success: true` with nothing computed (an empty mass-spec analysis; made-up `PATH_0001` pathway ids). Only a MaxQuant proteinGroups table is
        // read; everything else fails and says so. `fdr_threshold` is the largest Q-value kept.
        ProteomicsModalityAction::AnalyzeMassSpec { data, quantification_method, fdr_threshold } => {
            // MGF: the spectra are read and measured; nothing is identified (no analysis, so no graph is made from them)
            if matches!(data.format, MassSpecFormat::MGF) {
                let fail = |e: String| ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() };
                let text = match std::fs::read_to_string(&data.file_path) { Ok(t) => t, Err(e) => return Ok(fail(format!("cannot read {}: {e}", data.file_path))) };
                let (spectra, unread) = mgf::parse(&text);
                if spectra.is_empty() { return Ok(fail(format!("{}: no MGF spectrum could be read", data.file_path))); }
                return Ok(ProteomicsModalityOutput { success: true, query_result: Some(mgf::summary(&spectra, &unread)), ..Default::default() });
            }
            // mzML (2026-12-03): the declared spectra are measured; nothing is identified
            if matches!(data.format, MassSpecFormat::mzML) {
                let fail = |e: String| ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() };
                let text = match std::fs::read_to_string(&data.file_path) { Ok(t) => t, Err(e) => return Ok(fail(format!("cannot read {}: {e}", data.file_path))) };
                let spectra = match mzml::parse(&text) { Ok(s) => s, Err(e) => return Ok(fail(format!("{}: {e}", data.file_path))) };
                if spectra.is_empty() { return Ok(fail(format!("{}: no mzML spectrum was found", data.file_path))); }
                return Ok(ProteomicsModalityOutput { success: true, query_result: Some(mzml::summary(&spectra)), ..Default::default() });
            }
            if matches!(data.format, MassSpecFormat::MzIdentML | MassSpecFormat::PepXML) {
                return Ok(match mzid_analysis(&executor, &data.file_path) {
                    Ok(analysis) => ProteomicsModalityOutput { success: true, analysis: Some(analysis), ..Default::default() },
                    Err(e) => ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            if !matches!(data.format, MassSpecFormat::MaxQuant_TXT) {
                return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("mass-spec analysis of {:?} data is not implemented ({:?}): only a MaxQuant proteinGroups.txt and MGF spectra are read", data.format, quantification_method)), ..Default::default() });
            }
            match protein_groups_analysis(&executor, &data.file_path, fdr_threshold as f64) {
                Ok(analysis) => Ok(ProteomicsModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }),
                Err(e) => Ok(ProteomicsModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }

        ProteomicsModalityAction::MapPathways { protein_id, databases } => {
            let _ = protein_id;
            Ok(ProteomicsModalityOutput { success: false, error: Some(format!("pathway mapping is not implemented: none of {databases:?} is queried")), ..Default::default() })
        }

        ProteomicsModalityAction::AlignSequences { sequences, method } => {
            // SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): the arm's input check and output assembly are kept; the length-ratio "identity", +5 "similarity", 95 %
            // coverage, 1e-50 e-value and 500 bit score were invented and are gone. Every PAIR (all i < j, not only neighbours) is aligned by the native global aligner
            // (structure::align_global, Needleman–Wunsch +2/−1/−2, any length). The requested MSA tool is NOT what ran — `method` says so; similarity (needs a
            // substitution matrix), e-value and bit score (need search statistics) are absent (NaN → null), never invented.
            if sequences.len() < 2 {
                return Ok(ProteomicsModalityOutput { success: false, error: Some("Need ≥2 sequences".into()), ..Default::default() });
            }
            let mut alignments: Vec<SequenceAlignment> = Vec::new();
            for i in 0..sequences.len() { for j in (i + 1)..sequences.len() {
                let (a, b) = (&sequences[i], &sequences[j]);
                match structure::align_global(&a.sequence, &b.sequence) {
                    Ok(al) => alignments.push(SequenceAlignment {
                        alignment_id: executor.generate_id(), query_protein_id: i as u64, target_protein_id: j as u64,
                        identity_percent: if al.columns > 0 { 100.0 * al.identities as f32 / al.columns as f32 } else { f32::NAN },
                        similarity_percent: f32::NAN,
                        coverage_percent: 100.0 * (al.columns - al.gaps) as f32 / a.sequence.len().max(b.sequence.len()).max(1) as f32,
                        e_value: f64::NAN, bit_score: f64::NAN,
                        method: format!("native pairwise Needleman–Wunsch (+2/−1/−2; score {}, {} columns, {} gaps) — NOT {:?} (that MSA tool is not native)", al.score, al.columns, al.gaps, method),
                        aligned_region_query: (1, a.sequence.len() as u32), aligned_region_target: (1, b.sequence.len() as u32),
                    }),
                    Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("alignment of {} and {}: {e}", a.id, b.id)), ..Default::default() }),
                }
            } }
            Ok(ProteomicsModalityOutput { success: true, alignment_result: Some(alignments), ..Default::default() })
        }
        ProteomicsModalityAction::AnalyzeStructureFile { path } => {
            let text = match std::fs::read_to_string(&path) { Ok(t) => t, Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() }) };
            let lower = path.to_lowercase(); let fid = std::path::Path::new(&path).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let parsed = if lower.ends_with(".cif") || lower.ends_with(".mmcif") { structure::parse_mmcif(&text, &fid) } else { structure::parse_pdb(&text, &fid) };
            let st = match parsed { Ok(st) => st, Err(e) => return Ok(ProteomicsModalityOutput { success: false, error: Some(format!("{path}: {e}")), ..Default::default() }) };
            let chains: Vec<serde_json::Value> = st.chains.iter().map(|c| {
                let seq: String = c.residues.iter().map(|r| r.one).collect();
                let geom = structure::chain_geometry(c);
                let ss: Vec<&structure::SsRange> = st.ss.iter().filter(|r| r.chain == c.id || c.id.ends_with(&format!(":{}", r.chain))).collect();
                serde_json::json!({
                    "chain": c.id, "sequence": seq, "seqres": st.seqres.get(c.id.rsplit(':').next().unwrap_or(&c.id)), "uniprot": st.uniprot.get(c.id.rsplit(':').next().unwrap_or(&c.id)),
                    "residues": c.residues.iter().enumerate().map(|(i, r)| serde_json::json!({"index": i, "number": r.number, "icode": r.icode.to_string(), "name": r.name, "one": r.one.to_string(), "ca": r.ca, "b": r.ca_b, "atoms": r.atom_count})).collect::<Vec<_>>(),
                    "geometry": geom.as_ref().map(|g| serde_json::json!({"radius_of_gyration_a": g.radius_of_gyration, "centroid": g.centroid, "bbox_min": g.bbox_min, "bbox_max": g.bbox_max, "residues_without_ca": g.residues_without_ca, "notes": g.notes,
                        "contacts": g.contacts.iter().map(|(a, b, d)| serde_json::json!([g.ca[*a].0, g.ca[*b].0, d])).collect::<Vec<_>>(), "contacts_total": g.contacts_total,
                        "contact_definition": format!("CA–CA < {} Å, sequence separation >= {}; residue indices into `residues`", structure::CONTACT_CUTOFF, structure::MIN_SEQ_SEP)})),
                    "secondary_structure": ss.iter().map(|r| serde_json::json!({"kind": format!("{:?}", r.kind), "start": r.start, "end": r.end})).collect::<Vec<_>>(),
                    "helix_sheet_fractions": structure::ss_fractions(c, &st.ss).map(|(h, e)| serde_json::json!({"helix": h, "sheet": e})),
                    "mass_da": structure::protein_mass(&seq), "isoelectric_point": structure::isoelectric_point(&seq),
                })
            }).collect();
            Ok(ProteomicsModalityOutput { success: true, structure_study: Some(serde_json::json!({"engine": "native structure.rs", "file": path, "id": st.id, "format": st.format, "method": st.method, "resolution_a": st.resolution, "hetero_atoms": st.hetero_atoms, "notes": st.notes, "chains": chains})), ..Default::default() })
        }

        ProteomicsModalityAction::StructuralAlignment { structure_a_id, structure_b_id, method } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB — docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md): this arm used to return invented numbers/records for structural alignment (TM-score 0.85 / RMSD 1.4 / e-value literals). It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(ProteomicsModalityOutput { success: false, error: Some("structural alignment (TM-score 0.85 / RMSD 1.4 / e-value literals) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a result)".to_string()), ..Default::default() }); }
            // In production: run TM-align / DALI
            Ok(ProteomicsModalityOutput {
                success: true,
                ppi_network_stats: Some(serde_json::json!({
                    "structure_a": structure_a_id,
                    "structure_b": structure_b_id,
                    "method": format!("{:?}", method),
                    "tm_score": 0.85,
                    "rmsd_angstrom": 1.4,
                    "aligned_residues": 200,
                })),
                ..Default::default()
            })
        }

        ProteomicsModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                ProteomicsGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                ProteomicsGraphQuery::ProteinByAccession { accession } => {
                    let proteins: Vec<_> = graph.nodes.iter().filter(|n| n.accession.as_deref() == Some(&accession)).collect();
                    serde_json::json!({ "proteins": proteins })
                }
                ProteomicsGraphQuery::InteractionNetwork { protein_node_id, depth } => {
                    let mut visited = std::collections::HashSet::new();
                    let mut frontier = vec![protein_node_id];
                    let mut all_edges = Vec::new();
                    for _ in 0..depth {
                        let mut next_frontier = Vec::new();
                        for &nid in &frontier {
                            visited.insert(nid);
                            for e in graph.edges.iter()
                                .filter(|e| (e.from_node == nid || e.to_node == nid) && matches!(e.edge_type, ProteomicsEdgeType::InteractsWith | ProteomicsEdgeType::Phosphorylates | ProteomicsEdgeType::BindsTo | ProteomicsEdgeType::PartOfComplex))
                            {
                                all_edges.push(e);
                                let other = if e.from_node == nid { e.to_node } else { e.from_node };
                                if !visited.contains(&other) { next_frontier.push(other); }
                            }
                        }
                        frontier = next_frontier;
                        if frontier.is_empty() { break; }
                    }
                    serde_json::json!({ "edges": all_edges, "node_count": visited.len() })
                }
                ProteomicsGraphQuery::PTMsForProtein { protein_node_id } => {
                    let ptms: Vec<_> = graph.edges.iter()
                        .filter(|e| e.from_node == protein_node_id && matches!(e.edge_type, ProteomicsEdgeType::ModifiedBy | ProteomicsEdgeType::GlycosylatedAt | ProteomicsEdgeType::UbiquitinatedAt))
                        .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.to_node))
                        .collect();
                    serde_json::json!({ "ptms": ptms })
                }
                ProteomicsGraphQuery::PathwayProteins { pathway_id } => {
                    let pw_node = graph.nodes.iter().find(|n| n.pathway_id.as_deref() == Some(&pathway_id));
                    let proteins: Vec<_> = pw_node.map(|pw| {
                        graph.edges.iter()
                            .filter(|e| e.to_node == pw.node_id && matches!(e.edge_type, ProteomicsEdgeType::ParticipatesIn))
                            .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.from_node))
                            .collect::<Vec<_>>()
                    }).unwrap_or_default();
                    serde_json::json!({ "pathway_proteins": proteins })
                }
                ProteomicsGraphQuery::DifferentiallyExpressed { log2_fc_threshold } => {
                    let de_nodes: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, ProteomicsNodeType::DifferentialExpressionNode))
                        .filter(|n| n.score.map(|s| s >= log2_fc_threshold as f64).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "de_proteins": de_nodes })
                }
                ProteomicsGraphQuery::BindingSites { protein_node_id } => {
                    let sites: Vec<_> = graph.edges.iter()
                        .filter(|e| e.from_node == protein_node_id && matches!(e.edge_type, ProteomicsEdgeType::HasBindingSite | ProteomicsEdgeType::HasActiveSite))
                        .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.to_node))
                        .collect();
                    serde_json::json!({ "binding_sites": sites })
                }
                ProteomicsGraphQuery::ComplexMembers { complex_node_id } => {
                    let members: Vec<_> = graph.edges.iter()
                        .filter(|e| e.to_node == complex_node_id && matches!(e.edge_type, ProteomicsEdgeType::PartOfComplex))
                        .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.from_node))
                        .collect();
                    serde_json::json!({ "complex_members": members })
                }
                ProteomicsGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id)
                            && matches!(e.edge_type, ProteomicsEdgeType::CodingSequenceIn | ProteomicsEdgeType::MechanismInChemistry | ProteomicsEdgeType::InBiologyPathway | ProteomicsEdgeType::TissueMapFrom126 | ProteomicsEdgeType::ScoredByMath | ProteomicsEdgeType::AnalysisCodeIn))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                ProteomicsGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                ProteomicsGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                ProteomicsGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(ProteomicsModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        ProteomicsModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(ProteomicsModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ProteomicsModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                ProteomicsSemanticHook::OnGraphCreated | ProteomicsSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(ProteomicsGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                ProteomicsSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                ProteomicsSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(ProteomicsModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ProteomicsModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        ProteomicsModalityAction::ExportProduct { graph_id, format } => {
            // 2026-12-03: interaction lists are a plain view of the STORED graph (edges between two protein nodes); the other formats still fail below
            if matches!(format, ProteomicsExportFormat::SIF | ProteomicsExportFormat::TSV_Interactions) {
                let graph = executor.load_graph(graph_id)?;
                let name: HashMap<u64, String> = graph.nodes.iter().filter(|n| matches!(n.node_type, ProteomicsNodeType::ProteinNode))
                    .map(|n| (n.node_id, n.gene_name.clone().or_else(|| n.accession.clone()).unwrap_or_else(|| n.content.clone()).replace(['\t', '\n', '\r'], " "))).collect();
                let sif = matches!(format, ProteomicsExportFormat::SIF);
                let rows: Vec<String> = graph.edges.iter().filter_map(|e| {
                    let (a, b) = (name.get(&e.from_node)?, name.get(&e.to_node)?);
                    Some(if sif { format!("{a}\t{:?}\t{b}", e.edge_type) } else { format!("{a}\t{b}\t{:?}\t{}", e.edge_type, e.weight) })
                }).collect();
                if rows.is_empty() { return Ok(ProteomicsModalityOutput { success: false, error: Some("the graph holds no relationship between two proteins: nothing to export".to_string()), ..Default::default() }); }
                let header = if sif { "" } else { "protein_a\tprotein_b\trelation\tweight\n" };
                let dir = std::path::Path::new(&env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("exports");
                let path = dir.join(format!("proteomics_{}_{}.{}", graph_id, executor.generate_id(), if sif { "sif" } else { "tsv" }));
                return Ok(match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, format!("{header}{}\n", rows.join("\n")))) {
                    Ok(()) => ProteomicsModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(path.to_string_lossy().to_string()), ..Default::default() },
                    Err(e) => ProteomicsModalityOutput { success: false, error: Some(format!("export could not be written: {e}")), ..Default::default() },
                });
            }
            // HONESTY (audit X1): this arm used to return a `/tmp/..` path with `success: true` WITHOUT writing anything. Nothing is written, so it FAILS.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(ProteomicsModalityOutput { success: false, error: Some("proteomics export is not implemented: nothing was written (no file exists at any path this arm used to report)".to_string()), ..Default::default() }); }
            let ext = match &format {
                ProteomicsExportFormat::FASTA => "fasta",
                ProteomicsExportFormat::PDB => "pdb",
                ProteomicsExportFormat::TSV_Interactions => "tsv",
                ProteomicsExportFormat::TSV_Expression => "tsv",
                ProteomicsExportFormat::BioPAX => "owl",
                ProteomicsExportFormat::SIF => "sif",
                ProteomicsExportFormat::JSON_LD => "jsonld",
                _ => "tsv",
            };
            let export_path = format!("/tmp/proteomics_export_{}.{}", graph_id, ext);
            // 2026-11-27: was a FAKE SUCCESS (reported this path; no file was ever written). The writer for this format is not built: refused honestly.
            Ok(ProteomicsModalityOutput { success: false, error: Some(format!("export is not built for this format in this pipeline — no file was written (the old arm reported {export_path} without writing it)")), ..Default::default() })
        }

        ProteomicsModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("proteomics", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(ProteomicsModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(ProteomicsModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        ProteomicsModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    ProteomicsOperation::RebuildPPINetwork => { not_done.push("RebuildPPINetwork: not implemented (its body was empty; it used to count as success)".to_string()); }
                    ProteomicsOperation::RecomputeDifferentialExpression => { not_done.push("RecomputeDifferentialExpression: not implemented (its body was empty; it used to count as success)".to_string()); }
                    ProteomicsOperation::EnrichPathways { database } => { let _ = (&database,); not_done.push("EnrichPathways: not implemented (its body was empty; it used to count as success)".to_string()); }
                    ProteomicsOperation::CrossLinkToDNA { dna_graph_id } => { let _ = (&dna_graph_id,); not_done.push("CrossLinkToDNA: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                    ProteomicsOperation::CrossLinkToChemistry { chem_graph_id } => { let _ = (&chem_graph_id,); not_done.push("CrossLinkToChemistry: not done — a cross-modal link needs a real matching key between the two graphs (shared identifiers); the previous body linked each node to ITSELF (a fabricated relationship) and was removed 2026-11-26".to_string()); }
                    ProteomicsOperation::ExportInteractions => { not_done.push("ExportInteractions: not implemented (its body was empty; it used to count as success)".to_string()); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(ProteomicsModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("proteomics", source_graph::record_starts, judge::confirm_blocking) {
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
    if input_json.is_empty() { eprintln!("Usage: proteomics --input '<json>'"); std::process::exit(1); }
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
        // 2026-11-26: an action that names a FILE (`path` / `file_path`, e.g. AnalyzeStructureFile) carries its data — it is not a text-only mention
        let names_file = ["path", "file_path"].iter().any(|k| action_probe.get(*k).and_then(|v| v.as_str()).map_or(false, |s| !s.is_empty()));
        if action_type.starts_with("Analyze") && !names_file && action_probe.get("data").map_or(true, |d| d.is_null()) {
            println!("{}", serde_json::json!({
                "success": false,
                "error": format!("No raw proteomics data provided for action '{}' — this call appears to be a text-only mention with no attached data file; real proteomics analysis requires an actual data file", action_type)
            }));
            std::process::exit(1);
        }
    }
    let input: ProteomicsModalityAction = match serde_json::from_str(&input_json) {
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
        let a = results_as_analysis(ProteomicsModalityOutput { success: true, predicted_structure: Some(ProteinStructure::default()), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.structures.len(), 1);
        assert!(results_as_analysis(ProteomicsModalityOutput { success: false, predicted_structure: Some(ProteinStructure::default()), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(ProteomicsModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod active_site_role_tests {
    use super::*;
    #[test] fn a_stated_role_is_read_and_an_ambiguous_note_is_not() {
        assert!(matches!(active_site_role_of_note(Some("Proton acceptor")), ActiveSiteRole::ProtonAcceptor));
        assert!(matches!(active_site_role_of_note(Some("Nucleophile; by similarity")), ActiveSiteRole::Nucleophile));
        assert!(matches!(active_site_role_of_note(Some("Proton donor/acceptor")), ActiveSiteRole::Unknown));
        assert!(matches!(active_site_role_of_note(None), ActiveSiteRole::Unknown));
    }
}
