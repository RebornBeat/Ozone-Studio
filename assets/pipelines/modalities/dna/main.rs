//! OZONE Studio - Pipeline 107: DNA Analysis
//!
//! Modality pipeline for DNA/RNA sequence analysis and structural graph creation.
//! Analyzes sequences to detect genes, features, variants, and annotations.
//! Creates traversable graphs that can be enriched by ZSEI semantic hooks.
//!
//! # Actions
//! - `AnalyzeSequence`: Parse and analyze DNA/RNA/protein sequence
//! - `Annotate`: Annotate genes and features
//! - `Align`: Perform sequence alignment
//! - `FindMotifs`: Search for sequence motifs
//! - `CreateGraph`: Build structural graph from analysis
//! - `QueryGraph`: Query graph for genes, variants, features
//! - `TriggerSemanticHook`: Trigger ZSEI hooks for semantic enrichment
//!
//! # Graph Structure
//! - Nodes: Sequence, Gene, Feature, Exon, Intron, Variant, Motif, Protein
//! - Edges: Contains, TranscribesTo, TranslatesTo, Overlaps, RegulatedBy

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
mod newick;    // 2026-11-27: native Newick reader (replaces the craft-mcp phylo parse for the graph tool)
#[path = "../../shared/xml.rs"]
mod xml;       // the shared native XML reader
mod vcf;       // 2026-12-03: native VCF reader
mod orthoxml;  // 2026-12-03: native OrthoXML reader — stated homology
mod align;     // 2026-12-03: native pairwise global / local alignment
mod gff;       // 2026-12-02: native GFF3 reader — the file's Parent links give gene → transcript (TranscribesTo)
mod genbank;   // 2026-11-25: native GenBank reader + NCBI genetic-code translation (replaces Biopython in dna-mcp)
use std::env;

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/similarity.rs"]
mod similarity;   // 2026-11-26: shared SimilarTo nominator

// ============================================================================
// PIPELINE METADATA
// ============================================================================

pub const PIPELINE_ID: u64 = 107;
pub const PIPELINE_NAME: &str = "dna_analysis";
pub const PIPELINE_VERSION: &str = "0.4.0";
pub const MODALITY: &str = "dna";

// ============================================================================
// INPUT/OUTPUT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct DNAModalityInput {
    pub action: DNAAction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DNAAction {
    /// 2026-11-25 (EDITED, uncompiled/untested): NATIVE GenBank summary — accession, organism, length, topology, GC % (Biopython gc_fraction definition), gene and CDS
    /// counts, every feature key counted. `fasta_path` supplies the sequence of a CON record (as the old worker did).
    GenBankInfo { path: String, #[serde(default)] fasta_path: Option<String> },
    /// every gene / CDS feature whose /gene qualifier equals `gene_name` (case-insensitive): 1-based inclusive spans, strand, locus_tag, product
    FindGene { path: String, gene_name: String },
    /// 2026-11-27 (EDITED, uncompiled/untested): read every tree of a Newick file natively (newick.rs: iterative; annotations kept;
    /// multi-tree files read; unparseable lengths kept raw; genus monophyly incl. single-tip genera).
    ReadNewick { path: String },
    /// 2026-12-02: NATIVE GFF3 → annotation graph. Per sequence id a Sequence node; gene / transcript / exon / CDS / other features as nodes with their spans and strand; the FILE'S
    /// `Parent` links give gene —TranscribesTo→ transcript and Contains (parent → child); nothing is derived from overlaps. Unreadable rows and unknown parents are listed on the root.
    ReadGff { path: String, project_id: u64 },
    /// 2026-12-03: NATIVE OrthoXML → gene graph. `HomologousTo` between two genes of one stated group (property relation: orthologs | paralogs, from the lowest group holding both).
    ReadOrthoXml { path: String, project_id: u64 },
    /// 2026-12-03: NATIVE VCF → variant graph (one node per ALT allele; absent QUAL / DP / AF stay absent). Positions refer to the reference the file names; no sequence is invented.
    ReadVcf { path: String, project_id: u64 },
    /// SimilarTo NOMINATOR (EDITED 2026-11-26, uncompiled/untested): for every (id, nucleotide sequence) its `k` nearest others by Jaccard of CANONICAL k-mers (the lesser
    /// of a k-mer and its reverse complement, so strand does not matter; windows with a letter other than A C G T/U are skipped and counted). `kmer` default 11. All pairs.
    SimilarityNeighbours { items: Vec<(String, String)>, k: usize, #[serde(default)] kmer: Option<usize> },
    /// translate a nucleotide sequence with an NCBI genetic-code table (1, 4 or 11)
    Translate { sequence: String, #[serde(default)] table: Option<u32> },
    /// Analyze DNA/RNA/protein sequence
    AnalyzeSequence {
        sequence: SequenceData,
        #[serde(default)]
        sequence_type: SequenceType,
        #[serde(default)]
        compute_statistics: bool,
        #[serde(default)]
        find_orfs: bool,
    },

    /// Annotate genes and features
    Annotate {
        sequence: SequenceData,
        #[serde(default)]
        reference_db: Option<String>,
        #[serde(default)]
        feature_types: Vec<FeatureType>,
    },

    /// Align multiple sequences
    Align {
        sequences: Vec<SequenceData>,
        #[serde(default)]
        algorithm: AlignmentAlgorithm,
        #[serde(default)]
        gap_open: f32,
        #[serde(default)]
        gap_extend: f32,
    },

    /// Find sequence motifs
    FindMotifs {
        sequence: SequenceData,
        #[serde(default)]
        motif_db: Option<String>,
        #[serde(default)]
        custom_patterns: Vec<String>,
    },

    /// Predict protein structure from sequence
    PredictStructure {
        sequence: SequenceData,
        #[serde(default)]
        method: StructurePredictionMethod,
    },

    /// Translate DNA to protein in ONE reading frame (0..2 forward, -1..-3 reverse; standard code), with start / stop positions.
    /// 2026-11-27 (build pass): renamed from `Translate` — a second `Translate` (NCBI tables 1 / 4 / 11, used by dna-mcp) was added 2026-11-25
    /// and the two collided. Both are real; both are kept.
    TranslateFrame {
        sequence: SequenceData,
        #[serde(default)]
        reading_frame: i32,
        #[serde(default)]
        codon_table: u32,
    },

    /// Find variants compared to reference
    FindVariants {
        query: SequenceData,
        reference: SequenceData,
        #[serde(default)]
        min_quality: f32,
    },

    /// Create graph from analysis
    CreateGraph {
        analysis: DNAAnalysisResult,
        project_id: u64,
        #[serde(default)]
        graph_name: Option<String>,
        /// 2026-12-03: judge Regulates / RegulatedBy / SimilarTo nominations (strength-N yes/no); the host sets it
        #[serde(default)]
        judge: bool,
    },

    /// Update existing graph
    UpdateGraph {
        graph_id: u64,
        updates: DNAGraphUpdate,
    },

    /// Query DNA graph
    QueryGraph {
        graph_id: u64,
        query: DNAQuery,
    },

    /// Get graph
    GetGraph {
        graph_id: u64,
    },

    /// Link to another modality
    LinkToModality {
        dna_graph_id: u64,
        target_graph_id: u64,
        target_modality: String,
        relationship: CrossModalityRelation,
    },

    /// Trigger ZSEI semantic hook
    TriggerSemanticHook {
        graph_id: u64,
        hook_type: ZSEIHookType,
        #[serde(default)]
        options: HookOptions,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DNAModalityOutput {
    pub success: bool,
    pub action: String,
    pub result: DNAResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub metadata: OutputMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DNAResult {
    Analysis(DNAAnalysisResult),
    Annotation(AnnotationResult),
    Alignment(AlignmentResult),
    Motifs(MotifResult),
    Structure(StructurePrediction),
    Translation(TranslationResult),
    Variants(VariantResult),
    Graph(DNAGraph),
    Query(QueryResult),
    Link(LinkResult),
    Hook(HookResult),
    Empty,
    /// 2026-11-25: native GenBank / gene / translation results (LAST: an untagged Value variant would shadow the typed ones if listed first)
    Json(serde_json::Value),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputMetadata {
    pub pipeline_id: u64,
    pub pipeline_version: String,
    pub processing_time_ms: u64,
    pub timestamp: String,
}

// ============================================================================
// CORE DATA TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum SequenceData {
    /// Raw sequence string
    Raw(String),
    /// FASTA format
    FASTA(String),
    /// GenBank format
    GenBank(String),
    /// FASTQ format (with quality scores)
    FASTQ(String),
    /// File path
    FilePath(String),
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, PartialEq)]
pub enum SequenceType {
    #[default]
    DNA,
    RNA,
    Protein,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum AlignmentAlgorithm {
    #[default]
    NeedlemanWunsch,
    SmithWaterman,
    BLAST,
    ClustalW,
    MUSCLE,
    MAFFT,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum StructurePredictionMethod {
    #[default]
    Homology,
    AbInitio,
    Threading,
    AlphaFold,
}

// ============================================================================
// ANALYSIS RESULTS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAAnalysisResult {
    /// Sequence identifier
    pub sequence_id: String,
    /// Sequence name/description
    pub name: Option<String>,
    /// Sequence length
    pub length: usize,
    /// Sequence type
    pub sequence_type: SequenceType,
    /// The actual sequence
    pub sequence: String,
    /// GC content (for DNA/RNA)
    pub gc_content: Option<f64>,
    /// Sequence statistics
    pub statistics: SequenceStatistics,
    /// Detected genes
    pub genes: Vec<Gene>,
    /// Sequence features
    pub features: Vec<SequenceFeature>,
    /// Detected variants
    pub variants: Vec<Variant>,
    /// Open reading frames
    pub orfs: Vec<ORF>,
    /// Quality scores (if available)
    pub quality_scores: Option<Vec<u8>>,
    /// Metadata
    pub metadata: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct SequenceStatistics {
    /// Base/amino acid composition
    pub composition: HashMap<char, usize>,
    /// Percentage composition
    pub composition_percent: HashMap<char, f64>,
    /// GC content (DNA/RNA)
    pub gc_content: Option<f64>,
    /// AT content (DNA)
    pub at_content: Option<f64>,
    /// Molecular weight (estimated)
    pub molecular_weight: Option<f64>,
    /// Melting temperature (DNA)
    pub melting_temp: Option<f64>,
    /// Extinction coefficient (protein)
    pub extinction_coefficient: Option<f64>,
    /// Isoelectric point (protein)
    pub isoelectric_point: Option<f64>,
    /// Average quality score
    pub avg_quality: Option<f64>,
    /// N50 (for assemblies)
    pub n50: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Gene {
    /// Gene identifier
    pub gene_id: String,
    /// Gene name
    pub name: Option<String>,
    /// Gene symbol
    pub symbol: Option<String>,
    /// Start position (1-based)
    pub start: usize,
    /// End position (1-based, inclusive)
    pub end: usize,
    /// Strand (+ or -)
    pub strand: Strand,
    /// Exons
    pub exons: Vec<Exon>,
    /// Introns (computed from exons)
    pub introns: Vec<Intron>,
    /// CDS (coding sequence)
    pub cds: Option<CDS>,
    /// Gene product
    pub product: Option<String>,
    /// Gene function description
    pub function: Option<String>,
    /// Gene biotype
    pub biotype: GeneType,
    /// Cross-references
    pub xrefs: Vec<CrossReference>,
    // Confidence score
    // H-conf2 (EDITED 2026-11-26, uncompiled): legacy confidence removed (no self-reported scores)
}

impl Gene {
    pub fn length(&self) -> usize {
        self.end - self.start + 1
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, PartialEq)]
pub enum Strand {
    #[default]
    Forward,
    Reverse,
    Unknown,
}

impl Strand {
    pub fn as_char(&self) -> char {
        match self {
            Strand::Forward => '+',
            Strand::Reverse => '-',
            Strand::Unknown => '.',
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Exon {
    pub exon_id: String,
    pub exon_number: usize,
    pub start: usize,
    pub end: usize,
    pub phase: Option<u8>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Intron {
    pub intron_id: String,
    pub intron_number: usize,
    pub start: usize,
    pub end: usize,
    pub splice_donor: Option<String>,
    pub splice_acceptor: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CDS {
    pub cds_id: String,
    pub start: usize,
    pub end: usize,
    pub phase: u8,
    pub protein_id: Option<String>,
    pub translation: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum GeneType {
    #[default]
    ProteinCoding,
    MRNA,
    TRNA,
    RRNA,
    MicroRNA,
    LncRNA,
    Pseudogene,
    Other(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CrossReference {
    pub database: String,
    pub accession: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SequenceFeature {
    /// Feature identifier
    pub feature_id: String,
    /// Feature type
    pub feature_type: FeatureType,
    /// Start position
    pub start: usize,
    /// End position
    pub end: usize,
    /// Strand
    pub strand: Strand,
    /// Score
    pub score: Option<f64>,
    /// Feature qualifiers
    pub qualifiers: HashMap<String, String>,
    // Confidence
    // H-conf2 (EDITED 2026-11-26, uncompiled): legacy confidence removed (no self-reported scores)
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum FeatureType {
    Gene,
    CDS,
    MRNA,
    TRNA,
    RRNA,
    Exon,
    Intron,
    Promoter,
    Enhancer,
    Terminator,
    UTR5,
    UTR3,
    PolyA,
    RepeatRegion,
    TransposableElement,
    Regulatory,
    BindingSite,
    Misc,
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Variant {
    /// Variant identifier
    pub variant_id: String,
    /// Position in sequence
    pub position: usize,
    /// Reference allele
    pub reference: String,
    /// Alternate allele
    pub alternate: String,
    /// Variant type
    pub variant_type: VariantType,
    /// Quality score. 2026-12-03: absent when the source states none
    #[serde(default)]
    pub quality: Option<f32>,
    /// Read depth
    pub depth: Option<u32>,
    /// Allele frequency
    pub allele_frequency: Option<f64>,
    /// Functional effect
    pub effect: Option<VariantEffect>,
    /// Clinical significance
    pub clinical_significance: Option<ClinicalSignificance>,
    /// dbSNP ID
    pub dbsnp_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VariantType {
    SNP,
    Insertion,
    Deletion,
    MNP,
    Inversion,
    Duplication,
    CNV,
    Translocation,
    Complex,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VariantEffect {
    pub effect_type: String,
    pub impact: EffectImpact,
    pub gene: Option<String>,
    pub transcript: Option<String>,
    pub amino_acid_change: Option<String>,
    pub codon_change: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum EffectImpact {
    High,
    Moderate,
    Low,
    Modifier,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ClinicalSignificance {
    Pathogenic,
    LikelyPathogenic,
    Uncertain,
    LikelyBenign,
    Benign,
    DrugResponse,
    RiskFactor,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ORF {
    /// ORF identifier
    pub orf_id: String,
    /// Start position
    pub start: usize,
    /// End position
    pub end: usize,
    /// Strand
    pub strand: Strand,
    /// Reading frame (0, 1, or 2)
    pub frame: u8,
    /// Start codon
    pub start_codon: String,
    /// Stop codon
    pub stop_codon: String,
    /// Translated protein sequence
    pub protein_sequence: String,
    /// Length in amino acids
    pub protein_length: usize,
    /// 2026-11-26 (ported from the graph-tool extractor): true for an ORF of a CIRCULAR sequence that crosses the origin — `end` is then the
    /// position past the origin (end < start); see analyze_sequence.
    #[serde(default)]
    pub wraps_origin: bool
}

// ============================================================================
// ADDITIONAL RESULT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AnnotationResult {
    pub sequence_id: String,
    pub genes: Vec<Gene>,
    pub features: Vec<SequenceFeature>,
    pub total_genes: usize,
    pub total_features: usize,
    pub annotation_source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AlignmentResult {
    /// Alignment identifier
    pub alignment_id: String,
    /// Aligned sequences
    pub aligned_sequences: Vec<AlignedSequence>,
    /// Alignment score
    pub score: f64,
    /// Alignment length
    pub length: usize,
    /// Identity percentage
    pub identity: f64,
    /// Similarity percentage. 2026-12-03: absent without a substitution matrix
    #[serde(default)]
    pub similarity: Option<f64>,
    /// Gap percentage
    pub gaps: f64,
    /// Consensus sequence
    pub consensus: Option<String>,
    /// Conservation scores per position
    pub conservation: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AlignedSequence {
    pub sequence_id: String,
    pub name: String,
    pub aligned_sequence: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MotifResult {
    pub sequence_id: String,
    pub motifs: Vec<MotifMatch>,
    pub total_matches: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MotifMatch {
    pub motif_id: String,
    pub motif_name: String,
    pub pattern: String,
    pub start: usize,
    pub end: usize,
    pub strand: Strand,
    pub score: f64,
    pub p_value: Option<f64>,
    pub matched_sequence: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StructurePrediction {
    pub sequence_id: String,
    pub method: StructurePredictionMethod,
    pub secondary_structure: Option<SecondaryStructure>,
    pub domains: Vec<ProteinDomain>,
    // H-conf2 (EDITED 2026-11-26, uncompiled): legacy confidence removed (no self-reported scores)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SecondaryStructure {
    /// Per-residue secondary structure (H=helix, E=sheet, C=coil)
    pub prediction: String,
    // H-conf2 (EDITED 2026-11-26, uncompiled): legacy confidence removed (no self-reported scores)
    /// Helix percentage
    pub helix_percent: f64,
    /// Sheet percentage
    pub sheet_percent: f64,
    /// Coil percentage
    pub coil_percent: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProteinDomain {
    pub domain_id: String,
    pub name: String,
    pub database: String,
    pub start: usize,
    pub end: usize,
    pub e_value: f64,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranslationResult {
    pub input_sequence: String,
    pub protein_sequence: String,
    pub reading_frame: i32,
    pub codon_table: u32,
    pub stop_codons: Vec<usize>,
    pub start_codons: Vec<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VariantResult {
    pub query_id: String,
    pub reference_id: String,
    pub variants: Vec<Variant>,
    pub total_variants: usize,
    pub snp_count: usize,
    pub indel_count: usize,
    pub transition_count: usize,
    pub transversion_count: usize,
    pub ti_tv_ratio: Option<f64>,
}

// ============================================================================
// GRAPH TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAGraph {
    pub graph_id: u64,
    pub name: String,
    pub modality: String,
    pub project_id: u64,
    pub sequence_info: SequenceInfo,
    pub nodes: Vec<DNAGraphNode>,
    pub edges: Vec<DNAGraphEdge>,
    pub metadata: GraphMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SequenceInfo {
    pub sequence_id: String,
    pub length: usize,
    pub sequence_type: SequenceType,
    pub organism: Option<String>,
    pub assembly: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAGraphNode {
    pub node_id: u64,
    pub node_type: DNANodeType,
    pub label: String,
    pub content: String,
    pub position: Option<SequencePosition>,
    pub strand: Option<Strand>,
    // H-conf (EDITED 2026-11-26, uncompiled): the legacy `confidence: f32` field is removed — graph nodes carry measured values or nothing (no self-reported scores); a variant's QUAL is kept as the `qual` property
    pub properties: HashMap<String, Value>,
    pub annotations: Vec<SemanticAnnotation>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SequencePosition {
    pub start: usize,
    pub end: usize,
}

impl SequencePosition {
    pub fn length(&self) -> usize {
        self.end - self.start + 1
    }

    pub fn overlaps(&self, other: &SequencePosition) -> bool {
        self.start <= other.end && self.end >= other.start
    }

    pub fn contains(&self, position: usize) -> bool {
        position >= self.start && position <= self.end
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum DNANodeType {
    Sequence,
    Gene,
    Exon,
    Intron,
    CDS,
    UTR,
    Feature,
    Variant,
    Motif,
    Protein,
    Domain,
    ORF,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    // H-conf2 (EDITED 2026-11-26, uncompiled): legacy confidence removed (no self-reported scores)
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: DNAEdgeType,
    pub weight: f32,
    pub properties: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum DNAEdgeType {
    // Structural
    Contains,
    ContainedBy,
    Overlaps,
    AdjacentTo,
    // Functional
    TranscribesTo,
    TranslatesTo,
    RegulatedBy,
    Regulates,
    // Sequence
    UpstreamOf,
    DownstreamOf,
    SplicedTo,
    // Similarity
    HomologousTo,
    SimilarTo,
    // Cross-modality
    DescribedBy,
    ImplementedBy,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphMetadata {
    pub node_count: usize,
    pub edge_count: usize,
    pub gene_count: usize,
    pub feature_count: usize,
    pub variant_count: usize,
    pub sequence_length: usize,
    pub semantic_enriched: bool,
    pub cross_modal_links: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAGraphUpdate {
    pub add_nodes: Vec<DNAGraphNode>,
    pub update_nodes: Vec<DNAGraphNode>,
    pub remove_nodes: Vec<u64>,
    pub add_edges: Vec<DNAGraphEdge>,
    pub remove_edges: Vec<u64>,
    pub metadata_updates: Option<HashMap<String, Value>>,
}

// ============================================================================
// QUERY TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DNAQuery {
    pub query_type: DNAQueryType,
    pub parameters: HashMap<String, Value>,
    #[serde(default)]
    pub limit: Option<usize>,
    // H-conf2 (EDITED 2026-11-26): `min_confidence` removed — it was never read (nodes carry no confidence)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum DNAQueryType {
    /// Find gene by name or ID
    FindGene { query: String },
    /// Find motif by pattern
    FindMotif { pattern: String },
    /// Get annotations in region
    GetAnnotations { start: usize, end: usize },
    /// Compare sequences
    CompareSequences { other_sequence: String },
    /// Find variants in region
    FindVariants { start: usize, end: usize },
    /// Find features by type
    FindFeatures { feature_type: FeatureType },
    /// Get nodes by type
    GetNodesByType { node_type: DNANodeType },
    /// Get nodes in position range
    GetNodesInRange { start: usize, end: usize },
    /// Custom query
    Custom { query: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QueryResult {
    pub query_type: String,
    pub nodes: Vec<DNAGraphNode>,
    pub edges: Vec<DNAGraphEdge>,
    pub total_matches: usize,
    pub metadata: HashMap<String, Value>,
}

// ============================================================================
// CROSS-MODALITY & HOOKS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CrossModalityRelation {
    DescribedBy,
    EncodesProtein,
    StructureOf,
    AnalyzedIn,
    Custom(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LinkResult {
    pub link_id: u64,
    pub source_graph_id: u64,
    pub target_graph_id: u64,
    pub relationship: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ZSEIHookType {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct HookOptions {
    pub max_nodes: Option<usize>,
    // H-conf2 (EDITED 2026-11-26): `min_confidence` removed — it was never read
    pub async_processing: bool,
    pub parameters: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HookResult {
    pub hook_type: ZSEIHookType,
    pub success: bool,
    pub nodes_processed: usize,
    pub edges_added: usize,
    pub annotations_added: usize,
    pub processing_time_ms: u64,
    pub errors: Vec<String>,
}

// ============================================================================
// EXECUTION
// ============================================================================

pub async fn execute(input: Value) -> Result<Value, String> {
    let start_time = std::time::Instant::now();

    // Honest refusal for a text-only "mention" with no real raw sequence
    // data attached, BEFORE the strict typed deserialization below would
    // reject it with an accidental, low-level parse error. Only the one
    // action that requires raw data (AnalyzeSequence) is checked.
    if input.get("action").and_then(|a| a.get("type")).and_then(|t| t.as_str()) == Some("AnalyzeSequence")
        && input.get("action").and_then(|a| a.get("sequence")).map(|d| d.is_null()).unwrap_or(true)
    {
        return Ok(serde_json::json!({
            "success": false,
            "action": "AnalyzeSequence",
            "result": null,
            "error": "No raw sequence data provided — this call appears to be a text-only mention with no attached data file; real DNA/RNA/protein analysis requires an actual sequence",
            "metadata": {
                "pipeline_id": PIPELINE_ID,
                "pipeline_version": PIPELINE_VERSION,
                "processing_time_ms": start_time.elapsed().as_millis(),
                "timestamp": chrono::Utc::now().to_rfc3339()
            }
        }));
    }

    let input: DNAModalityInput =
        serde_json::from_value(input).map_err(|e| format!("Failed to parse input: {}", e))?;

    let result = match input.action {
        DNAAction::AnalyzeSequence {
            sequence,
            sequence_type,
            compute_statistics,
            find_orfs,
        } => {
            let analysis =
                analyze_sequence(&sequence, sequence_type, compute_statistics, find_orfs).await?;
            ("AnalyzeSequence", DNAResult::Analysis(analysis))
        }

        DNAAction::Annotate {
            sequence,
            reference_db,
            feature_types,
        } => {
            let result = annotate_sequence(&sequence, reference_db, &feature_types).await?;
            ("Annotate", DNAResult::Annotation(result))
        }

        DNAAction::Align {
            sequences,
            algorithm,
            gap_open,
            gap_extend,
        } => {
            let result = align_sequences(&sequences, algorithm, gap_open, gap_extend).await?;
            ("Align", DNAResult::Alignment(result))
        }

        DNAAction::GenBankInfo { path, fasta_path } => {
            let mut r = genbank::parse(&std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?);
            if r.sequence.is_empty() { if let Some(fp) = &fasta_path { r.sequence = std::fs::read_to_string(fp).map_err(|e| format!("{fp}: {e}"))?.lines().filter(|l| !l.starts_with('>')).collect::<String>().to_uppercase(); r.notes.push(format!("sequence taken from {fp}")); } }
            let mut keys: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new(); for f in &r.features { *keys.entry(f.key.clone()).or_insert(0) += 1; }
            ("GenBankInfo", DNAResult::Json(serde_json::json!({"accession": r.accession, "version": r.version, "organism": r.organism, "locus": r.locus, "length_bp": if r.sequence.is_empty() { r.length_bp } else { Some(r.sequence.len()) }, "topology": r.topology, "gc_content_percent": genbank::gc_percent(&r.sequence), "gene_count": keys.get("gene").copied().unwrap_or(0), "cds_count": keys.get("CDS").copied().unwrap_or(0), "feature_keys": keys, "notes": r.notes, "engine": "native GenBank reader"})))
        }
        DNAAction::SimilarityNeighbours { items, k, kmer } => {
            let kk = kmer.unwrap_or(11).max(1); let mut skipped: Vec<serde_json::Value> = Vec::new();
            let sets: Vec<(String, std::collections::BTreeSet<u64>)> = items.iter().map(|(id, seq)| {
                let b: Vec<u8> = seq.bytes().filter(|c| !c.is_ascii_whitespace()).map(|c| match c.to_ascii_uppercase() { b'U' => b'T', x => x }).collect();
                let rc = |w: &[u8]| -> Vec<u8> { w.iter().rev().map(|c| match c { b'A' => b'T', b'T' => b'A', b'C' => b'G', _ => b'C' }).collect() };
                let mut set = std::collections::BTreeSet::new(); let mut bad = 0usize;
                if b.len() >= kk { for w in b.windows(kk) { if w.iter().all(|c| matches!(c, b'A' | b'C' | b'G' | b'T')) { let r = rc(w); set.insert(similarity::fnv(if r.as_slice() < w { &r[..] } else { w })); } else { bad += 1; } } }
                if bad > 0 { skipped.push(serde_json::json!({"id": id, "windows_with_other_letters": bad})); }
                (id.clone(), set) }).collect();
            let mut v = similarity::neighbours(sets, k, &format!("Jaccard of canonical {kk}-mers (strand-independent)"));
            v["skipped_windows"] = serde_json::json!(skipped);
            ("SimilarityNeighbours", DNAResult::Json(v))
        }
        DNAAction::ReadNewick { path } => {
            let r = newick::read_newick(&path)?;
            ("ReadNewick", DNAResult::Json(r))
        }
        DNAAction::FindGene { path, gene_name } => {
            let r = genbank::parse(&std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?);
            let want = gene_name.trim().to_lowercase();
            let m: Vec<serde_json::Value> = r.features.iter().filter(|f| (f.key == "gene" || f.key == "CDS") && f.qualifiers.get("gene").map_or(false, |g| g.iter().any(|x| x.to_lowercase() == want))).map(|f| serde_json::json!({"type": f.key, "gene": f.qualifiers.get("gene").and_then(|g| g.first()), "locus_tag": f.qualifiers.get("locus_tag").and_then(|g| g.first()), "spans": f.spans, "start": f.spans.iter().map(|s| s.0).min(), "end": f.spans.iter().map(|s| s.1).max(), "coords": "1-based inclusive (GenBank convention)", "strand": f.strand, "partial": f.partial, "product": f.qualifiers.get("product").and_then(|g| g.first())})).collect();
            if m.is_empty() { return Err(format!("no gene named '{gene_name}' among this record's {} features", r.features.len())); }
            ("FindGene", DNAResult::Json(serde_json::json!({"gene_name": gene_name, "matches": m})))
        }
        DNAAction::Translate { sequence, table } => {
            let code = table.unwrap_or(1); let (protein, rest) = genbank::translate(sequence.trim(), code)?;
            let internal = protein.len() > 1 && protein[..protein.len() - 1].contains('*');
            ("Translate", DNAResult::Json(serde_json::json!({"input_length_bp": sequence.trim().len(), "genetic_code_table": code, "protein": protein, "protein_length_aa": protein.len(), "trailing_bases_not_translated": rest, "has_internal_stop": internal})))
        }
        DNAAction::FindMotifs {
            sequence,
            motif_db,
            custom_patterns,
        } => {
            let result = find_motifs(&sequence, motif_db, &custom_patterns).await?;
            ("FindMotifs", DNAResult::Motifs(result))
        }

        DNAAction::PredictStructure { sequence, method } => {
            let result = predict_structure(&sequence, method).await?;
            ("PredictStructure", DNAResult::Structure(result))
        }

        DNAAction::TranslateFrame {
            sequence,
            reading_frame,
            codon_table,
        } => {
            let result = translate_sequence(&sequence, reading_frame, codon_table).await?;
            ("TranslateFrame", DNAResult::Translation(result))
        }

        DNAAction::FindVariants {
            query,
            reference,
            min_quality,
        } => {
            let result = find_variants(&query, &reference, min_quality).await?;
            ("FindVariants", DNAResult::Variants(result))
        }

        DNAAction::ReadVcf { path, project_id } => {
            let analysis = vcf_analysis(&path)?;
            let mut graph = create_graph(analysis, project_id, None, false).await?;
            if let Err(e) = persist_dna_graph(&mut graph).await {
                eprintln!("dna ReadVcf: ZSEI persistence failed: {e}");
            }
            ("ReadVcf", DNAResult::Graph(graph))
        }

        DNAAction::ReadOrthoXml { path, project_id } => {
            let mut graph = orthoxml_graph(&path, project_id)?;
            if let Err(e) = persist_dna_graph(&mut graph).await {
                eprintln!("dna ReadOrthoXml: ZSEI persistence failed: {e}");
            }
            ("ReadOrthoXml", DNAResult::Graph(graph))
        }

        DNAAction::ReadGff { path, project_id } => {
            let mut graph = gff_graph(&path, project_id)?;
            if let Err(e) = persist_dna_graph(&mut graph).await {
                eprintln!("dna ReadGff: ZSEI persistence failed: {e}");
            }
            ("ReadGff", DNAResult::Graph(graph))
        }

        DNAAction::CreateGraph {
            analysis,
            project_id,
            graph_name,
            judge: run_judge,
        } => {
            let mut graph = create_graph(analysis, project_id, graph_name, run_judge).await?;
            if let Err(e) = persist_dna_graph(&mut graph).await {
                eprintln!("dna CreateGraph: ZSEI persistence failed: {e}");
            }
            ("CreateGraph", DNAResult::Graph(graph))
        }

        DNAAction::UpdateGraph { graph_id, updates } => {
            let graph = update_graph(graph_id, updates).await?;
            ("UpdateGraph", DNAResult::Graph(graph))
        }

        DNAAction::QueryGraph { graph_id, query } => {
            let result = query_graph(graph_id, query).await?;
            ("QueryGraph", DNAResult::Query(result))
        }

        DNAAction::GetGraph { graph_id } => {
            let graph = get_graph(graph_id).await?;
            ("GetGraph", DNAResult::Graph(graph))
        }

        DNAAction::LinkToModality {
            dna_graph_id,
            target_graph_id,
            target_modality,
            relationship,
        } => {
            let link =
                link_to_modality(dna_graph_id, target_graph_id, &target_modality, relationship)
                    .await?;
            ("LinkToModality", DNAResult::Link(link))
        }

        DNAAction::TriggerSemanticHook {
            graph_id,
            hook_type,
            options,
        } => {
            let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
            ("TriggerSemanticHook", DNAResult::Hook(result))
        }
    };

    let output = DNAModalityOutput {
        success: true,
        action: result.0.to_string(),
        result: result.1,
        error: None,
        metadata: OutputMetadata {
            pipeline_id: PIPELINE_ID,
            pipeline_version: PIPELINE_VERSION.to_string(),
            processing_time_ms: start_time.elapsed().as_millis() as u64,
            timestamp: chrono::Utc::now().to_rfc3339(),
        },
    };

    serde_json::to_value(output).map_err(|e| format!("Failed to serialize output: {}", e))
}

// ============================================================================
// ACTION IMPLEMENTATIONS
// ============================================================================

// ============================================================================
// REAL SEQUENCE HELPERS (doctrine audit 2026-11-04, D1–D9 of docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md): the analysis below used to return canned
// data (a literal "ATGCATGCATGC" for any file source, one invented ORF, an "ExampleGene", "MMMM" translations, an invented SNP, a canned alignment).
// What can be computed correctly from the real input now is (ORF scan, exact motif search, standard-code translation); the rest FAILS honestly.
// ============================================================================

/// 2026-11-26 (same bug class as stress / tokenizer merging): every header was dropped and ALL records of a multi-record FASTA were
/// CONCATENATED into one chimera sequence (GC, ORFs and coordinates computed across record boundaries). One record per call; a file with
/// several records is an error naming the count (the graph-tool extractor splits records and calls once per record).
fn one_record(fasta: &str) -> Result<(), String> {
    let n = fasta.lines().filter(|l| l.starts_with('>')).count();
    if n > 1 { Err(format!("multi-record FASTA ({n} records): send ONE record per call — the records are separate sequences and are never concatenated")) } else { Ok(()) }
}

/// Raw / FASTA text only. Anything else would need a real reader — never a substituted placeholder sequence.
fn sequence_text(sequence: &SequenceData) -> Result<String, String> {
    match sequence {
        SequenceData::Raw(s) => Ok(s.to_uppercase()),
        SequenceData::FASTA(s) => { one_record(s)?; Ok(s.lines().filter(|l| !l.starts_with('>')).collect::<String>().to_uppercase()) }
        _ => Err("this sequence source is not readable here: only Raw and FASTA text are supported — no sequence was read (a placeholder sequence is NOT substituted)".to_string()),
    }
}

/// Standard genetic code (NCBI table 1), codon index = 16*b1 + 4*b2 + b3 with bases ordered T, C, A, G.
const STD_CODONS: &str = "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG";

fn base_idx(c: char) -> Option<usize> {
    match c {
        'T' | 'U' => Some(0),
        'C' => Some(1),
        'A' => Some(2),
        'G' => Some(3),
        _ => None,
    }
}

fn translate_codon(c: &[char]) -> char {
    if c.len() != 3 {
        return 'X';
    }
    match (base_idx(c[0]), base_idx(c[1]), base_idx(c[2])) {
        (Some(a), Some(b), Some(d)) => STD_CODONS.chars().nth(a * 16 + b * 4 + d).unwrap_or('X'),
        _ => 'X',
    }
}

fn reverse_complement(s: &str) -> String {
    s.chars()
        .rev()
        .map(|c| match c {
            'A' => 'T',
            'T' => 'A',
            'U' => 'A',
            'C' => 'G',
            'G' => 'C',
            o => o,
        })
        .collect()
}

/// Real six-frame ORF scan: ATG … first in-frame stop (TAA/TAG/TGA), longest-first per start (no nested ORFs), at least `min_aa` residues.
fn scan_orfs(seq: &str, min_aa: usize) -> Vec<ORF> {
    let len = seq.chars().count();
    let mut out: Vec<ORF> = Vec::new();
    for (strand, text) in [(Strand::Forward, seq.replace('U', "T")), (Strand::Reverse, reverse_complement(&seq.replace('U', "T")))] {
        let chars: Vec<char> = text.chars().collect();
        for frame in 0..3usize {
            let mut i = frame;
            while i + 3 <= chars.len() {
                if chars[i..i + 3] == ['A', 'T', 'G'] {
                    let mut j = i;
                    let mut protein = String::new();
                    let mut stop: Option<String> = None;
                    while j + 3 <= chars.len() {
                        let codon = &chars[j..j + 3];
                        let aa = translate_codon(codon);
                        if aa == '*' {
                            stop = Some(codon.iter().collect());
                            break;
                        }
                        protein.push(aa);
                        j += 3;
                    }
                    if let Some(stop_codon) = stop {
                        if protein.chars().count() >= min_aa {
                            let (start0, end0) = (i, j + 3); // [start0, end0) on this strand's text
                            let (start, end) = match strand {
                                Strand::Reverse => (len - end0 + 1, len - start0),
                                _ => (start0 + 1, end0),
                            };
                            out.push(ORF {
                                orf_id: format!("orf_{}", out.len() + 1),
                                start,
                                end,
                                strand: strand.clone(),
                                frame: frame as u8,
                                start_codon: "ATG".to_string(),
                                stop_codon,
                                protein_length: protein.chars().count(),
                                protein_sequence: protein,
                                wraps_origin: false,
                            });
                        }
                        i = j + 3;
                        continue;
                    }
                    // no in-frame stop before the end of the sequence: not a complete ORF — move past this ATG
                }
                i += 3;
            }
        }
    }
    out
}

async fn analyze_sequence(
    sequence: &SequenceData,
    sequence_type: SequenceType,
    compute_statistics: bool,
    find_orfs: bool,
) -> Result<DNAAnalysisResult, String> {
    if let SequenceData::FASTA(s0) = sequence { one_record(s0)?; }
    // SOFT-MASKING (2026-11-26): lowercase bases in genomic FASTA mark repeat / low-complexity regions (RepeatMasker, Ensembl "dna_sm"); the
    // analysis upper-cases the sequence, which silently ERASED them. The original case is read FIRST: each lowercase run becomes a RepeatRegion
    // feature qualified `source = soft_masked` (1-based closed coordinates), and metadata carries the masked base count + whether the whole
    // sequence was lowercase (then it may be a plain lowercase file, not masking — flagged, not assumed).
    let raw_case: String = match sequence {
        SequenceData::Raw(s) => s.chars().filter(|c| !c.is_whitespace()).collect(),
        SequenceData::FASTA(s) => s.lines().filter(|l| !l.starts_with('>')).flat_map(|l| l.chars()).filter(|c| !c.is_whitespace()).collect(),
        _ => String::new(),
    };
    let (soft_features, soft_bp) = soft_masked_features(&raw_case);
    // Extract raw sequence
    let seq = match sequence {
        SequenceData::Raw(s) => s.to_uppercase(),
        SequenceData::FASTA(s) => {
            s.lines()
                .filter(|l| !l.starts_with('>'))
                .collect::<String>()
                .to_uppercase()
        }
        // D1 (audit): any other source used to be replaced by the literal "ATGCATGCATGC" and "analysed" — fabricated input. It now FAILS.
        _ => return Err("this sequence source is not readable here: only Raw and FASTA text are supported — no sequence was read (a placeholder sequence is NOT substituted)".to_string()),
    };

    let length = seq.len();

    // Compute composition
    let mut composition: HashMap<char, usize> = HashMap::new();
    for c in seq.chars() {
        *composition.entry(c).or_insert(0) += 1;
    }

    let composition_percent: HashMap<char, f64> = composition
        .iter()
        .map(|(k, v)| (*k, (*v as f64 / length as f64) * 100.0))
        .collect();

    let gc_content = if sequence_type == SequenceType::DNA || sequence_type == SequenceType::RNA {
        let g = *composition.get(&'G').unwrap_or(&0) as f64;
        let c = *composition.get(&'C').unwrap_or(&0) as f64;
        Some((g + c) / length as f64 * 100.0)
    } else {
        None
    };

    let statistics = if compute_statistics {
        SequenceStatistics {
            composition,
            composition_percent,
            gc_content,
            at_content: gc_content.map(|gc| 100.0 - gc),
            molecular_weight: Some(length as f64 * 330.0), // Approximate for DNA
            melting_temp: gc_content.map(|gc| 64.9 + 41.0 * (gc - 16.4) / 100.0),
            extinction_coefficient: None,
            isoelectric_point: None,
            avg_quality: None,
            n50: None,
        }
    } else {
        SequenceStatistics::default()
    };

    // D2 (audit): used to return ONE invented ORF (positions 1..300, protein "MXXX...") for any sequence. Now a real six-frame scan (empty = none found).
    let mut orfs = if find_orfs && (sequence_type == SequenceType::DNA || sequence_type == SequenceType::RNA) {
        scan_orfs(&seq, 30)
    } else {
        vec![]
    };
    // PORTED 2026-11-26 from the graph-tool extractor (port-first rule): (1) CIRCULAR genomes — when the FASTA header says "complete genome",
    // "circular", "plasmid" or "chromosome" (the extractor's rule, found on the real phiX174 file: genes A and B cross the origin), the sequence is
    // scanned joined to ITSELF and forward-strand ORFs that start inside it and end past the origin are added with `wraps_origin` (end = position
    // past the origin). Reverse-strand origin-crossing ORFs: not scanned yet (stated in metadata; parity with the extractor). (2) GC per 500 bp
    // WINDOW over every base (a processing granularity, not a cap) in metadata `gc_windows` [[start, end, gc_fraction], …].
    let header = match sequence { SequenceData::FASTA(s0) => s0.lines().find(|l| l.starts_with('>')).unwrap_or("").to_string(), _ => String::new() };
    let hl = header.to_lowercase();
    let circular = ["complete genome", "circular", "plasmid", "chromosome"].iter().any(|k| hl.contains(k));
    if circular && find_orfs && (sequence_type == SequenceType::DNA || sequence_type == SequenceType::RNA) && !seq.is_empty() {
        let l = seq.chars().count();
        let doubled = format!("{seq}{seq}");
        for mut o in scan_orfs(&doubled, 30).into_iter().filter(|o| matches!(o.strand, Strand::Forward) && o.start <= l && o.end > l) {
            o.end -= l; o.wraps_origin = true; o.orf_id = format!("orf_wrap_{}", o.start); orfs.push(o);
        }
        orfs.sort_by_key(|o| o.start);
    }
    let gc_windows: Vec<serde_json::Value> = {
        let b: Vec<char> = seq.chars().collect();
        b.chunks(500).enumerate().map(|(k, w)| {
            let gc = w.iter().filter(|c| matches!(c, 'G' | 'C')).count();
            serde_json::json!([k * 500 + 1, k * 500 + w.len(), (gc as f64 / w.len().max(1) as f64 * 10000.0).round() / 10000.0])
        }).collect()
    };

    Ok(DNAAnalysisResult {
        sequence_id: format!("seq_{}", generate_graph_id()),
        name: Some("Analyzed Sequence".to_string()),
        length,
        sequence_type,
        sequence: seq,
        gc_content,
        statistics,
        genes: vec![],
        features: soft_features,
        variants: vec![],
        orfs,
        quality_scores: None,
        metadata: {
            let mut m = HashMap::new();
            m.insert("soft_masked_bp".to_string(), serde_json::json!(soft_bp));
            m.insert("gc_windows".to_string(), serde_json::json!(gc_windows));
            m.insert("gc_window_bp".to_string(), serde_json::json!(500));
            m.insert("circular_header".to_string(), serde_json::json!(circular));
            if circular { m.insert("origin_wrap_scan".to_string(), serde_json::json!("forward strand only (reverse-strand origin-crossing ORFs not scanned yet)")); }
            m.insert("all_lowercase".to_string(), serde_json::json!(!raw_case.is_empty() && soft_bp == raw_case.chars().filter(|c| c.is_ascii_alphabetic()).count()));
            m
        },
    })
}

/// Lowercase runs of a sequence's ORIGINAL case → RepeatRegion features (1-based, closed), qualified `source = soft_masked`; + masked base count.
fn soft_masked_features(raw: &str) -> (Vec<SequenceFeature>, usize) {
    let (mut out, mut start, mut n, mut pos) = (Vec::new(), None::<usize>, 0usize, 0usize);
    let mut close = |s: usize, e: usize, out: &mut Vec<SequenceFeature>| {
        let mut q = HashMap::new();
        q.insert("source".to_string(), "soft_masked".to_string());
        q.insert("meaning".to_string(), "lowercase in the source FASTA (repeat / low-complexity masking by the producer), not an annotation".to_string());
        out.push(SequenceFeature { feature_id: format!("softmask_{}_{}", s, e), feature_type: FeatureType::RepeatRegion, start: s, end: e, strand: Strand::Unknown, score: None, qualifiers: q });
    };
    for c in raw.chars().filter(|c| c.is_ascii_alphabetic()) {
        pos += 1;
        if c.is_ascii_lowercase() { n += 1; if start.is_none() { start = Some(pos); } }
        else if let Some(s0) = start.take() { close(s0, pos - 1, &mut out); }
    }
    if let Some(s0) = start { close(s0, pos, &mut out); }
    (out, n)
}

#[allow(unused_variables)]
async fn annotate_sequence(
    sequence: &SequenceData,
    reference_db: Option<String>,
    _feature_types: &[FeatureType],
) -> Result<AnnotationResult, String> {
    // HONESTY (audit D3): the original body below returns a canned example; it is kept in place but UNREACHABLE — the arm FAILS instead of presenting canned output as a result.
    // H-conf2 (EDITED 2026-11-26, uncompiled): the unreachable canned example body (fabricated gene / structure with confidence values) is deleted — git history keeps it.
    Err("sequence annotation is not implemented: no annotation database is wired (the previous output was a canned example gene); use the dna-mcp provider".to_string())
}

/// 2026-12-03: NATIVE pairwise alignment of exactly two sequences. NeedlemanWunsch = global, SmithWaterman = local; match +2, mismatch −1 (fixed, stated in the id);
/// `gap_open` / `gap_extend` are the caller's penalties for an affine gap — when neither is stated, a linear gap of 2 is used (stated in the id). BLAST and the multiple
/// aligners are not native and are refused by name.
async fn align_sequences(
    sequences: &[SequenceData],
    algorithm: AlignmentAlgorithm,
    gap_open: f32,
    gap_extend: f32,
) -> Result<AlignmentResult, String> {
    let local = match algorithm {
        AlignmentAlgorithm::NeedlemanWunsch => false,
        AlignmentAlgorithm::SmithWaterman => true,
        other => return Err(format!("{other:?} is not native: only NeedlemanWunsch and SmithWaterman are run here (use the dna-mcp provider)")),
    };
    if sequences.len() != 2 { return Err(format!("pairwise alignment needs exactly 2 sequences, {} were given (multiple alignment is not native)", sequences.len())); }
    if gap_open < 0.0 || gap_extend < 0.0 { return Err("gap penalties are given as positive numbers".to_string()); }
    let (a, b) = (sequence_text(&sequences[0])?, sequence_text(&sequences[1])?);
    let stated = gap_open > 0.0 || gap_extend > 0.0;
    let scoring = align::Scoring { matched: 2.0, mismatch: 1.0, open: if stated { gap_open as f64 } else { 0.0 }, extend: if stated { gap_extend as f64 } else { 2.0 } };
    let r = align::align(&a, &b, scoring, local)?;
    let length = r.a.chars().count();
    let percent = |n: usize| if length > 0 { 100.0 * n as f64 / length as f64 } else { 0.0 };
    Ok(AlignmentResult {
        alignment_id: format!("{} (+2/-1, gap open {} extend {})", if local { "smith-waterman" } else { "needleman-wunsch" }, scoring.open, scoring.extend),
        score: r.score,
        length,
        identity: percent(r.identities),
        similarity: None,
        gaps: percent(r.gap_columns),
        consensus: None,
        conservation: Vec::new(),
        aligned_sequences: vec![
            AlignedSequence { sequence_id: "1".to_string(), name: "sequence 1".to_string(), aligned_sequence: r.a, start: r.a_span.0, end: r.a_span.1 },
            AlignedSequence { sequence_id: "2".to_string(), name: "sequence 2".to_string(), aligned_sequence: r.b, start: r.b_span.0, end: r.b_span.1 },
        ],
    })
}

async fn find_motifs(
    sequence: &SequenceData,
    _motif_db: Option<String>,
    custom_patterns: &[String],
) -> Result<MotifResult, String> {
    // REAL exact-pattern search on both strands (audit D5: used to report every pattern at fixed positions 10..20 with a canned match string).
    let seq = sequence_text(sequence)?;
    let rc = reverse_complement(&seq);
    let len = seq.len();
    let mut motifs: Vec<MotifMatch> = Vec::new();
    for (pi, pattern) in custom_patterns.iter().enumerate() {
        let pat = pattern.trim().to_uppercase();
        if pat.is_empty() {
            continue;
        }
        for (strand, text) in [(Strand::Forward, &seq), (Strand::Reverse, &rc)] {
            let mut from = 0usize;
            while let Some(pos) = text[from..].find(&pat) {
                let p0 = from + pos;
                let (start, end) = match strand {
                    Strand::Reverse => (len - (p0 + pat.len()) + 1, len - p0),
                    _ => (p0 + 1, p0 + pat.len()),
                };
                motifs.push(MotifMatch {
                    motif_id: format!("motif_{}_{}", pi + 1, motifs.len() + 1),
                    motif_name: format!("Pattern {}", pi + 1),
                    pattern: pattern.clone(),
                    start,
                    end,
                    strand: strand.clone(),
                    score: 0.0, // no model score: an exact match is simply present
                    p_value: None,
                    matched_sequence: text[p0..p0 + pat.len()].to_string(),
                });
                from = p0 + 1;
                if from >= text.len() {
                    break;
                }
            }
        }
    }
    Ok(MotifResult {
        sequence_id: format!("seq_{}", generate_graph_id()),
        total_matches: motifs.len(),
        motifs,
    })
}

#[allow(unused_variables)]
async fn predict_structure(
    _sequence: &SequenceData,
    method: StructurePredictionMethod,
) -> Result<StructurePrediction, String> {
    // HONESTY (audit D6): the original body below returns a canned example; it is kept in place but UNREACHABLE — the arm FAILS instead of presenting canned output as a result.
    // H-conf2 (EDITED 2026-11-26, uncompiled): the unreachable canned example body (fabricated gene / structure with confidence values) is deleted — git history keeps it.
    Err("structure prediction is not implemented: no predictor is wired (the previous output was canned); use a protein-structure provider".to_string())
}

async fn translate_sequence(
    sequence: &SequenceData,
    reading_frame: i32,
    codon_table: u32,
) -> Result<TranslationResult, String> {
    // REAL translation with the standard genetic code (audit D7: used to return "MMMM" for everything). Frames 0..2 forward, -1..-3 reverse strand.
    if codon_table != 1 {
        return Err(format!("codon table {codon_table} is not implemented: only the standard genetic code (table 1) is supported — nothing was translated"));
    }
    let seq = sequence_text(sequence)?;
    let (text, offset) = if reading_frame >= 0 {
        (seq.replace('U', "T"), reading_frame as usize)
    } else {
        (reverse_complement(&seq.replace('U', "T")), (-reading_frame - 1) as usize)
    };
    if offset > 2 {
        return Err(format!("reading frame {reading_frame} is invalid: use 0..2 (forward) or -1..-3 (reverse)"));
    }
    let chars: Vec<char> = text.chars().collect();
    let mut protein = String::new();
    let mut stop_codons: Vec<usize> = Vec::new();
    let mut start_codons: Vec<usize> = Vec::new();
    let mut i = offset;
    let mut aa_index = 0usize;
    while i + 3 <= chars.len() {
        let codon = &chars[i..i + 3];
        let aa = translate_codon(codon);
        if aa == '*' {
            stop_codons.push(aa_index);
        }
        if codon == ['A', 'T', 'G'] {
            start_codons.push(aa_index);
        }
        protein.push(aa);
        aa_index += 1;
        i += 3;
    }
    Ok(TranslationResult {
        input_sequence: seq,
        protein_sequence: protein,
        reading_frame,
        codon_table,
        stop_codons,
        start_codons,
    })
}

async fn find_variants(
    _query: &SequenceData,
    _reference: &SequenceData,
    _min_quality: f32,
) -> Result<VariantResult, String> {
    // HONESTY (audit D8): used to return one invented SNP (position 100, A→G, quality 30, depth 50) for ANY pair of sequences.
    Err("variant calling is not implemented: no variant caller is wired (the previous output was a single invented SNP); use the dna-mcp provider".to_string())
}

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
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

/// The annotation graph of one GFF3 file (2026-12-02). See the action's doc.
fn orthoxml_graph(path: &str, project_id: u64) -> Result<DNAGraph, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let parsed = orthoxml::parse(&text).map_err(|e| format!("{path}: {e}"))?;
    let mut nodes: Vec<DNAGraphNode> = Vec::new();
    let mut edges: Vec<DNAGraphEdge> = Vec::new();
    let mut by_id: HashMap<String, u64> = HashMap::new();
    for g in &parsed.genes {
        let id = nodes.len() as u64 + 1;
        let mut properties = HashMap::new();
        properties.insert("species".to_string(), Value::from(g.species.clone()));
        properties.insert("orthoxml_id".to_string(), Value::from(g.id.clone()));
        nodes.push(DNAGraphNode { node_id: id, node_type: DNANodeType::Gene, label: g.label.clone(), content: format!("Gene {} ({})", g.label, g.species), position: None, strand: None, properties, annotations: Vec::new() });
        by_id.insert(g.id.clone(), id);
    }
    for pair in &parsed.pairs {
        let (Some(&a), Some(&b)) = (by_id.get(&pair.a), by_id.get(&pair.b)) else { continue };
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), Value::from("orthoxml"));
        properties.insert("relation".to_string(), Value::from(pair.relation));
        properties.insert("group".to_string(), Value::from(pair.group.clone()));
        edges.push(DNAGraphEdge { edge_id: edges.len() as u64 + 1, from_node: a, to_node: b, edge_type: DNAEdgeType::HomologousTo, weight: 1.0, properties });
    }
    if let Some(first) = nodes.first_mut() { first.properties.insert("unknown_gene_refs".to_string(), serde_json::json!(parsed.unknown_refs)); }
    let now = chrono::Utc::now().to_rfc3339();
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("orthologs").to_string();
    let gene_count = nodes.len();
    Ok(DNAGraph {
        graph_id: generate_graph_id(), name: name.clone(), modality: "dna".to_string(), project_id,
        sequence_info: SequenceInfo { sequence_id: name, length: 0, sequence_type: SequenceType::DNA, organism: None, assembly: None },
        metadata: GraphMetadata { node_count: nodes.len(), edge_count: edges.len(), gene_count, ..Default::default() },
        nodes, edges, created_at: now.clone(), updated_at: now,
    })
}

fn gff_graph(path: &str, project_id: u64) -> Result<DNAGraph, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    // `.gtf` is the GFF2 dialect (`gene_id "…"; transcript_id "…";`): same graph, its own attribute reader
    let gtf = std::path::Path::new(path).extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("gtf")).unwrap_or(false);
    let (features, unread) = if gtf { gff::parse_gtf(&text) } else { gff::parse(&text) };
    if features.is_empty() { return Err(format!("{path}: no GFF3 / GTF feature row could be read ({} unreadable)", unread.len())); }
    let mut nodes: Vec<DNAGraphNode> = Vec::new();
    let mut edges: Vec<DNAGraphEdge> = Vec::new();
    let mut seqs: HashMap<String, u64> = HashMap::new();
    let mut by_id: HashMap<String, (u64, String)> = HashMap::new(); // GFF ID -> (node id, feature type)
    let mut node_of: Vec<u64> = Vec::with_capacity(features.len());
    for f in &features {
        if !seqs.contains_key(&f.seqid) {
            let id = nodes.len() as u64 + 1;
            nodes.push(DNAGraphNode { node_id: id, node_type: DNANodeType::Sequence, label: f.seqid.clone(), content: format!("Sequence {}", f.seqid), position: None, strand: None, properties: HashMap::new(), annotations: Vec::new() });
            seqs.insert(f.seqid.clone(), id);
        }
        let id = nodes.len() as u64 + 1;
        let node_type = match f.ftype.as_str() { "gene" | "pseudogene" => DNANodeType::Gene, "exon" => DNANodeType::Exon, "intron" => DNANodeType::Intron, "CDS" => DNANodeType::CDS, "five_prime_UTR" | "three_prime_UTR" => DNANodeType::UTR, _ => DNANodeType::Feature };
        let label = f.name.clone().or_else(|| f.id.clone()).unwrap_or_else(|| format!("{}:{}-{}", f.ftype, f.start, f.end));
        let mut properties = HashMap::new();
        properties.insert("feature_type".to_string(), Value::from(f.ftype.clone()));
        properties.insert("seqid".to_string(), Value::from(f.seqid.clone()));
        if let Some(i) = &f.id { properties.insert("gff_id".to_string(), Value::from(i.clone())); }
        let strand = match f.strand { '+' => Strand::Forward, '-' => Strand::Reverse, _ => Strand::Unknown };
        nodes.push(DNAGraphNode { node_id: id, node_type, label: label.clone(), content: format!("{} {label} {}:{}-{} ({})", f.ftype, f.seqid, f.start, f.end, f.strand), position: Some(SequencePosition { start: f.start, end: f.end }), strand: Some(strand), properties, annotations: Vec::new() });
        if let Some(i) = &f.id { by_id.entry(i.clone()).or_insert((id, f.ftype.clone())); } // a repeated ID (multi-row feature) keeps its first node as the parent target
        node_of.push(id);
    }
    let mut missing_parents: Vec<Value> = Vec::new();
    let edge = |edges: &mut Vec<DNAGraphEdge>, from: u64, to: u64, edge_type: DNAEdgeType, line: usize| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), Value::from("gff3"));
        properties.insert("line".to_string(), Value::from(line));
        edges.push(DNAGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, properties });
    };
    for (f, &id) in features.iter().zip(node_of.iter()) {
        if f.parents.is_empty() { edge(&mut edges, seqs[&f.seqid], id, DNAEdgeType::Contains, f.line); continue; }
        for p in &f.parents {
            match by_id.get(p) {
                Some((pid, ptype)) => {
                    edge(&mut edges, *pid, id, DNAEdgeType::Contains, f.line);
                    if (ptype == "gene" || ptype == "pseudogene") && gff::is_transcript(&f.ftype) { edge(&mut edges, *pid, id, DNAEdgeType::TranscribesTo, f.line); }
                }
                None => missing_parents.push(serde_json::json!({ "line": f.line, "parent": p })),
            }
        }
    }
    // what could not be read stays visible on the first sequence node
    if let Some(root) = nodes.first_mut() {
        root.properties.insert("unread_rows".to_string(), serde_json::json!(unread.iter().map(|(l, why)| serde_json::json!({ "line": l, "reason": why })).collect::<Vec<_>>()));
        root.properties.insert("missing_parents".to_string(), Value::Array(missing_parents));
    }
    let now = chrono::Utc::now().to_rfc3339();
    let graph_id = generate_graph_id();
    let gene_count = nodes.iter().filter(|n| matches!(n.node_type, DNANodeType::Gene)).count();
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("annotation").to_string();
    let length = features.iter().map(|f| f.end).max().unwrap_or(0);
    Ok(DNAGraph {
        graph_id, name: name.clone(), modality: "dna".to_string(), project_id,
        sequence_info: SequenceInfo { sequence_id: name, length, sequence_type: SequenceType::DNA, organism: None, assembly: None },
        metadata: GraphMetadata { node_count: nodes.len(), edge_count: edges.len(), gene_count, feature_count: features.len(), sequence_length: length, ..Default::default() },
        nodes, edges, created_at: now.clone(), updated_at: now,
    })
}

async fn persist_dna_graph(graph: &mut DNAGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .filter_map(|n| n.label.to_lowercase().split_whitespace().next().map(String::from))
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("dna".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!(
        "DNA graph ({} nodes, {} edges)",
        graph.nodes.len(), graph.edges.len()
    );
    let now = chrono::Utc::now().timestamp() as u64;
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Unknown", "created_at": now,
                "updated_at": now, "provenance": "dna-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["dna"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel = format!("graphs/dna_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    std::fs::write(&abs, serde_json::to_string_pretty(&serde_json::json!({
        "graph_id": new_id, "nodes": graph.nodes, "edges": graph.edges
    })).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

/// VCF rows as a DNA analysis with variants only.
fn vcf_analysis(path: &str) -> Result<DNAAnalysisResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let (rows, unread) = vcf::parse(&text).map_err(|e| format!("{path}: {e}"))?;
    let variants = rows.iter().map(|r| Variant {
        variant_id: r.id.clone().unwrap_or_else(|| format!("{}:{}:{}>{}", r.chrom, r.pos, r.reference, r.alt)),
        position: r.pos,
        reference: r.reference.clone(),
        alternate: r.alt.clone(),
        variant_type: match r.kind { "SNP" => VariantType::SNP, "Insertion" => VariantType::Insertion, "Deletion" => VariantType::Deletion, "MNP" => VariantType::MNP, "Inversion" => VariantType::Inversion, "Duplication" => VariantType::Duplication, "CNV" => VariantType::CNV, "Translocation" => VariantType::Translocation, _ => VariantType::Complex },
        quality: r.qual,
        depth: r.depth,
        allele_frequency: r.allele_frequency,
        effect: None,
        clinical_significance: None,
        dbsnp_id: r.id.clone().filter(|i| i.starts_with("rs")),
    }).collect();
    let mut metadata = HashMap::new();
    metadata.insert("engine".to_string(), Value::from("native VCF reader"));
    metadata.insert("unread_rows".to_string(), serde_json::json!(unread.iter().map(|(l, w)| format!("line {l}: {w}")).collect::<Vec<_>>()));
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("variants").to_string();
    Ok(DNAAnalysisResult { sequence_id: name.clone(), name: Some(name), length: 0, sequence_type: SequenceType::DNA, sequence: String::new(), gc_content: None, statistics: SequenceStatistics::default(), genes: Vec::new(), features: Vec::new(), variants, orfs: Vec::new(), quality_scores: None, metadata })
}

/// One zero-shot reply from the prompt pipeline (`OZONE_PROMPT_PIPELINE_PATH`); an error is a failed vote that the judge asks again.
async fn ask_model(prompt: String) -> Result<String, String> {
    let path = std::env::var("OZONE_PROMPT_PIPELINE_PATH").map_err(|_| "OZONE_PROMPT_PIPELINE_PATH is not set".to_string())?;
    let input = serde_json::json!({ "action": "Prompt", "call_site": "dna:relation_judge", "prompt": prompt, "max_tokens": 20, "temperature": 0.0 }).to_string();
    let id = format!("dna-judge-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let output = tokio::task::spawn_blocking(move || std::process::Command::new(&path).arg("--input").arg(&input).arg("--execution-id").arg(&id).output())
        .await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    if !output.status.success() { return Err("the prompt pipeline failed".to_string()); }
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    value.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string())
}

async fn create_graph(
    analysis: DNAAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
    run_judge: bool,
) -> Result<DNAGraph, String> {
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;

    // Create root sequence node
    let seq_node_id = node_id_counter;
    nodes.push(DNAGraphNode {
        node_id: seq_node_id,
        node_type: DNANodeType::Sequence,
        label: analysis.name.clone().unwrap_or_else(|| "Sequence".to_string()),
        content: format!("{} bp {:?}", analysis.length, analysis.sequence_type),
        position: Some(SequencePosition {
            start: 1,
            end: analysis.length,
        }),
        strand: None,
        properties: {
            let mut props = HashMap::new();
            props.insert("length".to_string(), Value::from(analysis.length));
            if let Some(gc) = analysis.gc_content {
                props.insert("gc_content".to_string(), Value::from(gc));
            }
            props
        },
        annotations: vec![],
    });
    node_id_counter += 1;

    // Create gene nodes
    for gene in &analysis.genes {
        let gene_node_id = node_id_counter;   // 2026-11-30: ids from ONE counter (exons were counter + 1000 → collisions past ~1000 nodes)
        node_id_counter += 1;
        nodes.push(DNAGraphNode {
            node_id: gene_node_id,
            node_type: DNANodeType::Gene,
            label: gene.symbol.clone().unwrap_or_else(|| gene.gene_id.clone()),
            content: gene.name.clone().unwrap_or_else(|| "Gene".to_string()),
            position: Some(SequencePosition {
                start: gene.start,
                end: gene.end,
            }),
            strand: Some(gene.strand),
            properties: {
                let mut props = HashMap::new();
                props.insert("biotype".to_string(), serde_json::to_value(&gene.biotype).unwrap_or(Value::Null));
                props
            },
            annotations: vec![],
        });

        edges.push(DNAGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: seq_node_id,
            to_node: gene_node_id,
            edge_type: DNAEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });
        // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
        // pattern as 3D/main.rs's first real producer): best-effort report
        // of this real gene node as it's connected into the graph.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let pid = project_id;
            let gid = graph_id;
            let nid = gene_node_id;
            let rid = seq_node_id;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": pid,
                        "modality": "dna",
                        "graph_id": gid,
                        "node_id": nid,
                        "related_node_id": rid,
                        "node_type": "Gene",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        // Create exon nodes
        for exon in &gene.exons {
            let exon_node_id = node_id_counter; node_id_counter += 1;
            nodes.push(DNAGraphNode {
                node_id: exon_node_id,
                node_type: DNANodeType::Exon,
                label: format!("Exon {}", exon.exon_number),
                content: format!("{}-{}", exon.start, exon.end),
                position: Some(SequencePosition {
                    start: exon.start,
                    end: exon.end,
                }),
                strand: Some(gene.strand),
                properties: HashMap::new(),
                annotations: vec![],
            });

            edges.push(DNAGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: gene_node_id,
                to_node: exon_node_id,
                edge_type: DNAEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });
        }

        // (the gene's id was taken at the top of the loop)
    }

    // Create feature nodes
    for feature in &analysis.features {
        let feat_node_id = node_id_counter;
        nodes.push(DNAGraphNode {
            node_id: feat_node_id,
            node_type: DNANodeType::Feature,
            label: format!("{:?}", feature.feature_type),
            content: format!("{}-{}", feature.start, feature.end),
            position: Some(SequencePosition {
                start: feature.start,
                end: feature.end,
            }),
            strand: Some(feature.strand),
            properties: HashMap::new(),
            annotations: vec![],
        });

        edges.push(DNAGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: seq_node_id,
            to_node: feat_node_id,
            edge_type: DNAEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });

        node_id_counter += 1;
    }

    // Create variant nodes
    for variant in &analysis.variants {
        let var_node_id = node_id_counter;
        nodes.push(DNAGraphNode {
            node_id: var_node_id,
            node_type: DNANodeType::Variant,
            label: format!("{}{}{}", variant.reference, variant.position, variant.alternate),
            content: format!("{:?}", variant.variant_type),
            position: Some(SequencePosition {
                start: variant.position,
                end: variant.position + variant.alternate.len() - 1,
            }),
            strand: None,
            properties: { let mut p = HashMap::new(); p.insert("qual".to_string(), serde_json::json!(variant.quality)); p },
            annotations: vec![],
        });

        edges.push(DNAGraphEdge {
            edge_id: edges.len() as u64 + 1,
            from_node: seq_node_id,
            to_node: var_node_id,
            edge_type: DNAEdgeType::Contains,
            weight: 1.0,
            properties: HashMap::new(),
        });

        node_id_counter += 1;
    }

    // K17 (EDITED 2026-11-25, uncompiled/untested): ORFs and their TRANSLATIONS — each `analysis.orfs` entry becomes an ORF node (span, strand, frame, codons) and, when its
    // translated sequence is non-empty, a Protein node carrying that sequence, joined by `TranslatesTo` (ORF → Protein: the translation the analysis itself computed).
    // TranscribesTo stays unwritten: there are no transcript (mRNA) nodes — a gene's exons are not a transcript without splice evidence (recorded gap).
    for orf in &analysis.orfs {
        let oid = nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
        nodes.push(DNAGraphNode { node_id: oid, node_type: DNANodeType::ORF, label: orf.orf_id.clone(), content: format!("ORF {}-{} frame {} ({} aa)", orf.start, orf.end, orf.frame, orf.protein_length),
            position: Some(SequencePosition { start: orf.start, end: orf.end }), strand: Some(orf.strand),
            properties: { let mut p = HashMap::new(); p.insert("frame".to_string(), Value::from(orf.frame)); p.insert("start_codon".to_string(), Value::from(orf.start_codon.clone())); p.insert("stop_codon".to_string(), Value::from(orf.stop_codon.clone())); p }, annotations: vec![] });
        edges.push(DNAGraphEdge { edge_id: edges.len() as u64 + 1, from_node: seq_node_id, to_node: oid, edge_type: DNAEdgeType::Contains, weight: 1.0, properties: HashMap::new() });
        if !orf.protein_sequence.is_empty() {
            let pid = oid + 1;
            nodes.push(DNAGraphNode { node_id: pid, node_type: DNANodeType::Protein, label: format!("{} protein", orf.orf_id), content: orf.protein_sequence.clone(), position: None, strand: None,
                properties: { let mut p = HashMap::new(); p.insert("length_aa".to_string(), Value::from(orf.protein_length)); p.insert("sequence".to_string(), Value::from(orf.protein_sequence.clone())); p }, annotations: vec![] });
            edges.push(DNAGraphEdge { edge_id: edges.len() as u64 + 1, from_node: oid, to_node: pid, edge_type: DNAEdgeType::TranslatesTo, weight: 1.0, properties: HashMap::new() });
        }
    }

    // K17 (EDITED 2026-11-25, uncompiled/untested): INTERVAL relationships between positioned nodes (coordinates inclusive, `SequencePosition`), derived only from start/end: `ContainedBy` (A lies inside B, not identical), `Overlaps` (partial overlap, neither contains the other), `AdjacentTo` (A ends at B.start − 1). The Sequence root is excluded. Sweep over start-sorted nodes with an early break, so cost follows the overlaps, not n². Functional relations (TranscribesTo, RegulatedBy, UpstreamOf …) need annotation products and stay in the triage (K16).
    {
        let mut iv: Vec<(usize, usize, u64)> = nodes.iter().filter(|n| n.node_type != DNANodeType::Sequence).filter_map(|n| n.position.as_ref().map(|p| (p.start, p.end, n.node_id))).collect();
        iv.sort();
        let push = |edges: &mut Vec<DNAGraphEdge>, a: u64, b: u64, t: DNAEdgeType| { let id = edges.len() as u64 + 1; edges.push(DNAGraphEdge { edge_id: id, from_node: a, to_node: b, edge_type: t, weight: 1.0, properties: HashMap::new() }); };
        for i in 0..iv.len() {
            for j in (i + 1)..iv.len() {
                if iv[j].0 > iv[i].1 + 1 { break; }                                   // sorted by start: nothing later touches interval i
                let (a, b) = (iv[i], iv[j]);
                if b.0 == a.1 + 1 { push(&mut edges, a.2, b.2, DNAEdgeType::AdjacentTo); continue; }
                if b.0 <= a.1 {
                    if b.1 <= a.1 && !(a.0 == b.0 && a.1 == b.1) { push(&mut edges, b.2, a.2, DNAEdgeType::ContainedBy); }
                    else if a.0 == b.0 && a.1 == b.1 { /* identical interval: neither contains the other; same span, no relation written */ }
                    else if a.0 == b.0 && b.1 > a.1 { push(&mut edges, a.2, b.2, DNAEdgeType::ContainedBy); }
                    else { push(&mut edges, a.2, b.2, DNAEdgeType::Overlaps); }
                }
            }
        }
    }

    // K17 (EDITED 2026-11-25, uncompiled/untested): SEQUENCE-ORDER relations from position + strand. `UpstreamOf` (A → B) / `DownstreamOf` (B → A) between CONSECUTIVE Gene nodes on the same strand, in transcription direction (Forward: lower start is upstream; Reverse: higher start is upstream; Unknown strand: no relation). `SplicedTo` between CONSECUTIVE Exon nodes lying inside the same Gene, in the gene's transcription direction. Positions are the measured intervals; nothing else is inferred (TranscribesTo/TranslatesTo/RegulatedBy need annotation products and stay in the triage).
    {
        let push = |edges: &mut Vec<DNAGraphEdge>, a: u64, b: u64, t: DNAEdgeType| { let id = edges.len() as u64 + 1; edges.push(DNAGraphEdge { edge_id: id, from_node: a, to_node: b, edge_type: t, weight: 1.0, properties: HashMap::new() }); };
        let genes: Vec<(u64, usize, usize, Strand)> = nodes.iter().filter(|n| n.node_type == DNANodeType::Gene).filter_map(|n| n.position.as_ref().map(|p| (n.node_id, p.start, p.end, n.strand.clone().unwrap_or(Strand::Unknown)))).collect();
        for st in [Strand::Forward, Strand::Reverse] {
            let mut g: Vec<&(u64, usize, usize, Strand)> = genes.iter().filter(|x| x.3 == st).collect(); g.sort_by_key(|x| (x.1, x.2));
            if st == Strand::Reverse { g.reverse(); }                                // transcription order: highest start first
            for w in g.windows(2) { push(&mut edges, w[0].0, w[1].0, DNAEdgeType::UpstreamOf); push(&mut edges, w[1].0, w[0].0, DNAEdgeType::DownstreamOf); }
        }
        let exons: Vec<(u64, usize, usize)> = nodes.iter().filter(|n| n.node_type == DNANodeType::Exon).filter_map(|n| n.position.as_ref().map(|p| (n.node_id, p.start, p.end))).collect();
        for ge in &genes {
            let mut ex: Vec<&(u64, usize, usize)> = exons.iter().filter(|x| x.1 >= ge.1 && x.2 <= ge.2).collect(); ex.sort_by_key(|x| (x.1, x.2));
            if ge.3 == Strand::Reverse { ex.reverse(); } else if ge.3 == Strand::Unknown { continue; }
            for w in ex.windows(2) {
                // F12 (EDITED 2026-11-25): SPLICE-SIGNAL CHECK — the intron between two spliced exons is read from the analysed sequence (1-based inclusive coords) and checked for the
                // canonical GT…AG (U2) donor/acceptor (reverse strand: reverse complement). Recorded on the SplicedTo edge as evidence (`splice_signal`: canonical | GC-AG | AT-AC | non-canonical | sequence unavailable) — never used to move a boundary.
                let (a, b) = if ge.3 == Strand::Reverse { (w[1], w[0]) } else { (w[0], w[1]) };
                let (i0, i1) = (a.2 + 1, b.1.saturating_sub(1));   // intron, 1-based inclusive
                let sig = if i1 >= i0 + 3 && i1 <= analysis.sequence.len() {
                    let intr: String = analysis.sequence[i0 - 1..i1].to_uppercase();
                    let intr = if ge.3 == Strand::Reverse { intr.chars().rev().map(|c| match c { 'A' => 'T', 'T' => 'A', 'G' => 'C', 'C' => 'G', x => x }).collect::<String>() } else { intr };
                    match (&intr[..2], &intr[intr.len() - 2..]) { ("GT", "AG") => "canonical GT-AG", ("GC", "AG") => "GC-AG", ("AT", "AC") => "AT-AC (U12)", _ => "non-canonical" }
                } else { "sequence unavailable" };
                let id = edges.len() as u64 + 1; edges.push(DNAGraphEdge { edge_id: id, from_node: w[0].0, to_node: w[1].0, edge_type: DNAEdgeType::SplicedTo, weight: 1.0, properties: { let mut p = HashMap::new(); p.insert("splice_signal".to_string(), Value::from(sig)); p.insert("intron".to_string(), serde_json::json!([i0, i1])); p } });
            }
        }
    }

    let nodes_len = nodes.len();
    let edge_count = edges.len();
    // JUDGED RELATIONS (2026-12-03). Regulates (+ its inverse RegulatedBy): each promoter / enhancer feature is nominated with the nearest gene that starts downstream of it on
    // its strand. SimilarTo: each gene with its strongest 8-mer (Jaccard) partner. Only a strength-N yes writes an edge, with the verdict record.
    if run_judge {
        let nid = |nodes: &Vec<DNAGraphNode>, kind: DNANodeType, start: usize, end: usize| nodes.iter().find(|n| n.node_type == kind && n.position.as_ref().map_or(false, |p| p.start == start && p.end == end)).map(|n| n.node_id);
        let name = |g: &Gene| g.symbol.clone().unwrap_or_else(|| g.gene_id.clone());
        let mut asks: Vec<(u64, u64, bool, &'static str, &'static str, String)> = Vec::new(); // (from, to, regulation?, site, nomination, question)
        for f in analysis.features.iter().filter(|f| matches!(f.feature_type, FeatureType::Promoter | FeatureType::Enhancer)) {
            let downstream = analysis.genes.iter().filter(|g| match f.strand { Strand::Reverse => g.end <= f.start, _ => g.start >= f.end })
                .min_by_key(|g| match f.strand { Strand::Reverse => f.start - g.end, _ => g.start - f.end });
            let Some(g) = downstream else { continue };
            let distance = match f.strand { Strand::Reverse => f.start - g.end, _ => g.start - f.end };
            let (Some(a), Some(b)) = (nid(&nodes, DNANodeType::Feature, f.start, f.end), nid(&nodes, DNANodeType::Gene, g.start, g.end)) else { continue };
            asks.push((a, b, true, "dna:regulates", "nearest downstream gene on the strand", format!(
                "A {:?} annotated at {}-{} ({:?} strand). The nearest gene downstream of it on that strand is {} ({:?}, {}-{}), {} bp away. Product: {:?}.\nDoes this element regulate that gene?",
                f.feature_type, f.start, f.end, f.strand, name(g), g.biotype, g.start, g.end, distance, g.product)));
        }
        let kmers: Vec<(usize, std::collections::HashSet<&[u8]>)> = analysis.genes.iter().enumerate().filter_map(|(k, g)| {
            let seq = analysis.sequence.as_bytes().get(g.start.checked_sub(1)?..g.end)?;
            (seq.len() >= 8).then(|| (k, seq.windows(8).collect()))
        }).collect();
        let mut asked: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        for (a, ka) in &kmers {
            let best = kmers.iter().filter(|(b, _)| b != a).map(|(b, kb)| { let shared = ka.intersection(kb).count(); (shared as f64 / (ka.len() + kb.len() - shared).max(1) as f64, *b) }).max_by(|x, y| x.0.total_cmp(&y.0));
            let Some((score, b)) = best else { continue };
            if score <= 0.0 || !asked.insert(((*a).min(b), (*a).max(b))) { continue; }
            let (x, y) = (&analysis.genes[*a], &analysis.genes[b]);
            let (Some(an), Some(bn)) = (nid(&nodes, DNANodeType::Gene, x.start, x.end), nid(&nodes, DNANodeType::Gene, y.start, y.end)) else { continue };
            asks.push((an, bn, false, "dna:similar", "strongest shared 8-mer fraction", format!(
                "Gene {} (product {:?}, {} bp) and gene {} (product {:?}, {} bp) share {:.1}% of their distinct 8-mers (Jaccard).\nAre these two genes similar sequences (as opposed to sharing only short or repetitive stretches)?",
                name(x), x.product, x.end - x.start + 1, name(y), y.product, y.end - y.start + 1, score * 100.0)));
        }
        let mut next_edge = edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
        for (from, to, regulation, site, nominated_by, q) in asks {
            let yes = judge::confirm(ask_model, &q, true).await;
            let record = judge::verdict_record(site, nominated_by, &q, yes);
            if !yes { continue; }
            let mut properties = HashMap::new();
            properties.insert("judgement".to_string(), record);
            if regulation {
                edges.push(DNAGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type: DNAEdgeType::Regulates, weight: 1.0, properties: properties.clone() });
                edges.push(DNAGraphEdge { edge_id: next_edge + 1, from_node: to, to_node: from, edge_type: DNAEdgeType::RegulatedBy, weight: 1.0, properties });
                next_edge += 2;
            } else {
                edges.push(DNAGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type: DNAEdgeType::SimilarTo, weight: 1.0, properties });
                next_edge += 1;
            }
        }
    }

    Ok(DNAGraph {
        graph_id,
        name: graph_name.unwrap_or_else(|| format!("DNA Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id,
        sequence_info: SequenceInfo {
            sequence_id: analysis.sequence_id,
            length: analysis.length,
            sequence_type: analysis.sequence_type,
            organism: None,
            assembly: None,
        },
        nodes,
        edges,
        metadata: GraphMetadata {
            node_count: nodes_len,
            edge_count: edge_count,
            gene_count: analysis.genes.len(),
            feature_count: analysis.features.len(),
            variant_count: analysis.variants.len(),
            sequence_length: analysis.length,
            semantic_enriched: false,
            cross_modal_links: 0,
        },
        created_at: now.clone(),
        updated_at: now,
    })
}

async fn update_graph(graph_id: u64, updates: DNAGraphUpdate) -> Result<DNAGraph, String> {
    let mut graph = get_graph(graph_id).await?;
    let now = chrono::Utc::now().to_rfc3339();

    for node in updates.add_nodes {
        graph.nodes.push(node);
    }

    for update_node in updates.update_nodes {
        if let Some(existing) = graph.nodes.iter_mut().find(|n| n.node_id == update_node.node_id) {
            *existing = update_node;
        }
    }

    graph.nodes.retain(|n| !updates.remove_nodes.contains(&n.node_id));

    for edge in updates.add_edges {
        graph.edges.push(edge);
    }

    graph.edges.retain(|e| !updates.remove_edges.contains(&e.edge_id));

    graph.metadata.node_count = graph.nodes.len();
    graph.metadata.edge_count = graph.edges.len();
    graph.updated_at = now;

    // 2026-11-27 (G-EDIT, FULL_STATE_CAPTURE §1): the updates were applied IN MEMORY and returned as success but NEVER WRITTEN — every
    // modification was lost. The updated graph is now written back (durable replace) to the registered file get_graph reads and the host indexes.
    {
        let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let abs = std::path::Path::new(&dir).join(format!("graphs/dna_{}.json", graph_id));
        let tmp = abs.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &abs).map_err(|e| format!("graph update NOT saved ({}): {e}", abs.display()))?;
    }
    Ok(graph)
}

async fn query_graph(graph_id: u64, query: DNAQuery) -> Result<QueryResult, String> {
    let graph = get_graph(graph_id).await?;
    let limit = query.limit.unwrap_or(usize::MAX);   // 2026-11-27: no default cap (was 100); a caller states a limit when it wants one

    let (nodes, edges) = match query.query_type.clone() {
        DNAQueryType::GetNodesByType { node_type } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == node_type)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        DNAQueryType::GetNodesInRange { start, end } => {
            let range = SequencePosition { start, end };
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.position
                        .as_ref()
                        .map(|p| p.overlaps(&range))
                        .unwrap_or(false)
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        DNAQueryType::FindGene { query } => {
            let query_lower = query.to_lowercase();
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.node_type == DNANodeType::Gene
                        && (n.label.to_lowercase().contains(&query_lower)
                            || n.content.to_lowercase().contains(&query_lower))
                })
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        // 2026-11-27: an unimplemented query type returned ZERO matches as a success (indistinguishable from "nothing matched"); now an error
        other => return Err(format!("query {:?} is not implemented in this pipeline — no empty result is returned as if nothing matched", other)),
    };

    Ok(QueryResult {
        query_type: format!("{:?}", query.query_type),
        total_matches: nodes.len(),
        nodes,
        edges,
        metadata: HashMap::new(),
    })
}

/// Loads the real persisted graph for `graph_id`: real `nodes`/`edges` from the
/// sidecar file `persist_dna_graph` wrote (`graphs/dna_<id>.json`), plus real
/// `name`/`created_at`/`updated_at`/`project_id` from the container itself via
/// `GetContainer`. `SequenceInfo` is NOT recoverable — `persist_dna_graph` never
/// persisted it anywhere — so it's left as an honest unknown/zero placeholder
/// rather than fabricating specific-looking values (the previous bug's exact
/// failure mode: this function used to ignore `graph_id` entirely and return
/// hardcoded fake nodes/edges/sequence info regardless of what was asked for).
async fn get_graph(graph_id: u64) -> Result<DNAGraph, String> {
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = std::path::Path::new(&dir).join(format!("graphs/dna_{}.json", graph_id));
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("no persisted graph at {}: {}", path.display(), e))?;
    let sidecar: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("corrupt graph sidecar {}: {}", path.display(), e))?;
    let nodes: Vec<DNAGraphNode> = serde_json::from_value(sidecar.get("nodes").cloned().unwrap_or_default())
        .map_err(|e| format!("bad nodes in sidecar: {}", e))?;
    let edges: Vec<DNAGraphEdge> = serde_json::from_value(sidecar.get("edges").cloned().unwrap_or_default())
        .map_err(|e| format!("bad edges in sidecar: {}", e))?;

    let container = zsei_query(serde_json::json!({ "GetContainer": { "container_id": graph_id } }))
        .await
        .ok();
    let local = container.as_ref().and_then(|c| c.get("Container")).and_then(|c| c.get("local_state"));
    let name = local.and_then(|l| l.get("metadata")).and_then(|m| m.get("name")).and_then(|n| n.as_str())
        .map(String::from).unwrap_or_else(|| format!("DNA graph {}", graph_id));
    let created_at = local.and_then(|l| l.get("metadata")).and_then(|m| m.get("created_at"))
        .and_then(|v| v.as_u64()).map(|t| t.to_string()).unwrap_or_default();
    let updated_at = local.and_then(|l| l.get("metadata")).and_then(|m| m.get("updated_at"))
        .and_then(|v| v.as_u64()).map(|t| t.to_string()).unwrap_or_default();
    let project_id = container.as_ref().and_then(|c| c.get("Container")).and_then(|c| c.get("global_state"))
        .and_then(|g| g.get("parent_id")).and_then(|v| v.as_u64()).unwrap_or(0);

    Ok(DNAGraph {
        graph_id,
        name,
        modality: MODALITY.to_string(),
        project_id,
        sequence_info: SequenceInfo {
            sequence_id: "unknown".to_string(),
            length: 0,
            sequence_type: SequenceType::DNA,
            organism: None,
            assembly: None,
        },
        nodes,
        edges,
        metadata: GraphMetadata::default(),
        created_at,
        updated_at,
    })
}

/// Append one real ZSEI Relation (RelatedTo, discovered_via Manual — this is
/// an explicit LinkToModality call, not something inferred) to a container's
/// existing `context.relationships`, preserving every other context field
/// exactly (ContainerUpdate.context is a full replace, not a merge, so the
/// current context has to be read back first). Idempotent: skips the write
/// if an identical relation to target_id already exists (unlike math's
/// equivalent, which lacks this check and produces duplicate edges on
/// repeated calls).
async fn add_relationship(container_id: u64, target_id: u64) -> Result<(), String> {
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

    let already_linked = relationships.iter().any(|r| {
        r.get("target_id").and_then(|v| v.as_u64()) == Some(target_id)
            && r.get("relation_type").and_then(|v| v.as_str()) == Some("RelatedTo")
            && r.get("discovered_via").and_then(|v| v.as_str()) == Some("Manual")
    });
    if already_linked {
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

async fn link_to_modality(
    dna_graph_id: u64,
    target_graph_id: u64,
    _target_modality: &str,
    relationship: CrossModalityRelation,
) -> Result<LinkResult, String> {
    // Real, bidirectional ZSEI relationship — both containers must actually
    // exist; this used to unconditionally fabricate a "success" LinkResult
    // for any graph_id, real or not, with nothing behind it (2026-10-12
    // audit finding). An honest error here (e.g. a target_graph_id that was
    // never persisted) is correct behavior, not a regression.
    add_relationship(dna_graph_id, target_graph_id).await?;
    add_relationship(target_graph_id, dna_graph_id).await?;

    Ok(LinkResult {
        link_id: generate_graph_id(),
        source_graph_id: dna_graph_id,
        target_graph_id,
        relationship: format!("{:?}", relationship),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

async fn trigger_semantic_hook(
    _graph_id: u64,
    hook_type: ZSEIHookType,
    _options: HookOptions,
) -> Result<HookResult, String> {
    let start_time = std::time::Instant::now();

    // Honest zero — no real hook-processing logic exists yet for this
    // modality (2026-10-12 audit finding: previously returned hardcoded
    // non-zero fake metrics — 12/6/18 — regardless of input). Full semantic
    // enrichment is a separate, larger task; this fixes the immediate
    // honesty problem without pretending enrichment exists.
    Ok(HookResult {
        hook_type,
        success: false,
        nodes_processed: 0,
        edges_added: 0,
        annotations_added: 0,
        processing_time_ms: start_time.elapsed().as_millis() as u64,
        errors: vec!["no semantic-hook processing is built for this modality: nothing was done (2026-11-27: this reported success with zero work)".to_string()],
    })
}

fn generate_graph_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    duration.as_nanos() as u64 % 1_000_000_000
}

// ============================================================================
// CLI ENTRY POINT
// ============================================================================

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    let mut input_json = String::new();
    let mut ai = 1usize;
    while ai < args.len() {
        if args[ai] == "--input" && ai + 1 < args.len() { input_json = ozone_input_arg(&args[ai + 1]); ai += 2; } else { ai += 1; }
    }
    if input_json.is_empty() {
        use std::io::Read;
        let _ = std::io::stdin().read_to_string(&mut input_json);
    }
    if input_json.trim().is_empty() {
        eprintln!("Usage: dna --input '<json>' (or JSON on stdin)");
        std::process::exit(1);
    }
    let input: Value = match serde_json::from_str::<Value>(&input_json) {
        Ok(v) => match v.get("data") { Some(d) => d.clone(), None => v },
        Err(e) => {
            eprintln!("Failed to parse input JSON: {}", e);
            std::process::exit(1);
        }
    };

    match execute(input).await {
        Ok(output) => {
            println!("{}", serde_json::to_string_pretty(&output).unwrap());
        }
        Err(e) => {
            let error_output = serde_json::json!({
                "success": false,
                "action": "unknown",
                "result": null,
                "error": e,
                "metadata": {
                    "pipeline_id": PIPELINE_ID,
                    "pipeline_version": PIPELINE_VERSION,
                    "processing_time_ms": 0,
                    "timestamp": chrono::Utc::now().to_rfc3339()
                }
            });
            println!("{}", serde_json::to_string_pretty(&error_output).unwrap());
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_analyze_sequence() {
        let input = serde_json::json!({
            "action": {
                "type": "AnalyzeSequence",
                "sequence": {"Raw": "ATGCATGCATGCATGC"},
                "sequence_type": "DNA",
                "compute_statistics": true,
                "find_orfs": true
            }
        });

        let result = execute(input).await;
        assert!(result.is_ok());
    }

    #[test]
    fn real_orf_scan_and_translation_use_the_input() {
        // 1 start + 30 alanine codons + stop = a 31-aa ORF on the forward strand
        let seq = format!("{}{}{}", "ATG", "GCT".repeat(30), "TAA");
        let orfs = scan_orfs(&seq, 30);
        assert!(orfs.iter().any(|o| matches!(o.strand, Strand::Forward) && o.protein_length == 31 && o.start == 1 && o.end == seq.len()));
        // the canned sequence from the old placeholder has NO 30-aa ORF — and so must report none (it used to report one invented ORF)
        assert!(scan_orfs("ATGCATGCATGCATGC", 30).is_empty());
        assert_eq!(translate_codon(&['A', 'T', 'G']), 'M');
        assert_eq!(translate_codon(&['T', 'A', 'A']), '*');
        assert_eq!(translate_codon(&['G', 'C', 'T']), 'A');
        assert_eq!(reverse_complement("ATGC"), "GCAT");
    }

    #[tokio::test]
    async fn unreadable_source_and_unimplemented_actions_fail_instead_of_fabricating() {
        let alignment = align_sequences(&[], AlignmentAlgorithm::default(), 0.0, 0.0).await;
        assert!(alignment.is_err());
        let motifs = find_motifs(&SequenceData::Raw("ACGTACGT".into()), None, &["CGT".to_string()]).await.unwrap();
        // real positions (2..4 and 6..8 on the forward strand) — not the canned 10..20
        assert!(motifs.motifs.iter().any(|m| m.start == 2 && m.end == 4 && matches!(m.strand, Strand::Forward)));
    }

    #[test]
    fn test_sequence_position() {
        let pos1 = SequencePosition { start: 100, end: 200 };
        let pos2 = SequencePosition { start: 150, end: 250 };
        let pos3 = SequencePosition { start: 300, end: 400 };

        assert!(pos1.overlaps(&pos2));
        assert!(!pos1.overlaps(&pos3));
        assert!(pos1.contains(150));
        assert!(!pos1.contains(250));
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
