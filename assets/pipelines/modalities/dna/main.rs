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

#[path = "../../shared/supplied_records.rs"]
mod supplied_records;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
mod fastq;     // 2026-12-14: native FASTQ reader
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
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations; // 2026-12-19: the whole graph's semantic relations, proposed, validated, voted (what every executor-template crate has as HOOK 2; this crate never had)
#[path = "../../shared/llm_review.rs"]
mod llm_review; // 2026-11-27: a model reply that cannot be read is captured for review (the JSON extractor of the relation proposals)
#[path = "../../shared/stored_edges.rs"]
mod stored_edges; // 2026-12-30 (C2): the semantic hook appends its confirmed edges to the stored graph file as JSON (read again at the write; every other key kept)
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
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
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE GenBank summary — accession, organism, length, topology, GC % (Biopython gc_fraction definition), gene and CDS
    /// counts, every feature key counted. `fasta_path` supplies the sequence of a CON record (as the old worker did).
    GenBankInfo { path: String, #[serde(default)] fasta_path: Option<String> },
    /// every gene / CDS feature whose /gene qualifier equals `gene_name` (case-insensitive): 1-based inclusive spans, strand, locus_tag, product
    FindGene { path: String, gene_name: String },
    /// 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): read every tree of a Newick file natively (newick.rs: iterative; annotations kept;
    /// multi-tree files read; unparseable lengths kept raw; genus monophyly incl. single-tip genera).
    /// every read of a FASTQ file: length, G + C, N, mean quality (absent when the offset cannot be told)
    ReadFastq { path: String },
    ReadNewick { path: String },
    /// 2026-12-02: NATIVE GFF3 → annotation graph. Per sequence id a Sequence node; gene / transcript / exon / CDS / other features as nodes with their spans and strand; the FILE'S
    /// `Parent` links give gene —TranscribesTo→ transcript and Contains (parent → child); nothing is derived from overlaps. Unreadable rows and unknown parents are listed on the root.
    ReadGff { path: String, project_id: u64 },
    /// 2026-12-03: NATIVE OrthoXML → gene graph. `HomologousTo` between two genes of one stated group (property relation: orthologs | paralogs, from the lowest group holding both).
    ReadOrthoXml { path: String, project_id: u64 },
    /// 2026-12-03: NATIVE VCF → variant graph (one node per ALT allele; absent QUAL / DP / AF stay absent). Positions refer to the reference the file names; no sequence is invented.
    ReadVcf { path: String, project_id: u64 },
    /// SimilarTo NOMINATOR (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): for every (id, nucleotide sequence) its `k` nearest others by Jaccard of CANONICAL k-mers (the lesser
    /// of a k-mer and its reverse complement, so strand does not matter; windows with a letter other than A C G T/U are skipped and counted). `kmer` default 11. All pairs.
    SimilarityNeighbours { items: Vec<(String, String)>, k: usize, #[serde(default)] kmer: Option<usize> },
    /// translate a nucleotide sequence with an NCBI genetic-code table (1, 4 or 11)
    Translate { sequence: String, #[serde(default)] table: Option<u32> },
    /// Analyze DNA/RNA/protein sequence
    /// 2026-12-11: three OPTIONAL analysis inputs added (all read when stated; each names its default in the output when not):
    /// `gc_skew_window_bp` (GC-skew windows), `kmer_k` (k-mer counts), `salt_molar` ([Na+] for the nearest-neighbour melting temperature).
    AnalyzeSequence {
        sequence: SequenceData,
        #[serde(default)]
        sequence_type: SequenceType,
        #[serde(default)]
        compute_statistics: bool,
        #[serde(default)]
        find_orfs: bool,
        #[serde(default)]
        gc_skew_window_bp: Option<usize>,
        #[serde(default)]
        kmer_k: Option<usize>,
        #[serde(default)]
        salt_molar: Option<f64>,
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
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass builds the graph again
    /// with the judge on and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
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
    /// 2026-12-11: molecular weight of the DOUBLE-stranded form of a DNA sequence (both strands' actual composition), PER MOLECULE in Da; absent for RNA / protein / Unknown
    #[serde(default)]
    pub molecular_weight_ds_molecule: Option<f64>,
    /// 2026-12-11: the dsDNA mass above DIVIDED BY THE BASE-PAIR COUNT of the actual sequence (not the 650 Da rule of thumb); absent when there is no base pair
    #[serde(default)]
    pub molecular_weight_ds_per_bp: Option<f64>,
    /// Melting temperature (DNA). 2026-12-11: computed by the SantaLucia 1998 nearest-neighbour method (see analyze_sequence); how is in `melting_temp_method`
    pub melting_temp: Option<f64>,
    /// 2026-12-11: the table, salt correction and the named defaults ([Na+], C_T) behind `melting_temp`; None when melting_temp is absent (the reason is then in metadata `statistic_notes`)
    #[serde(default)]
    pub melting_temp_method: Option<String>,
    /// 2026-12-11: GC skew (G−C)/(G+C) over the whole sequence (DNA/RNA); None when the sequence has no G and no C (division guarded)
    #[serde(default)]
    pub gc_skew: Option<f64>,
    /// 2026-12-11: GC skew per window when the input states a window (`gc_skew_window_bp`); None = no window stated (skew over the whole sequence instead)
    #[serde(default)]
    pub gc_skew_windows: Option<Vec<GcSkewWindow>>,
    /// 2026-12-11: Shannon entropy of the observed composition in bits: −Σ p·log2 p over every letter present (ambiguity codes included)
    #[serde(default)]
    pub shannon_entropy_bits: Option<f64>,
    /// 2026-12-11: counts of every codon (T-normalized) of every ORF the six-frame scan found, incl. the stop; None with the reason when there is no coding region
    #[serde(default)]
    pub codon_usage: Option<HashMap<String, usize>>,
    /// 2026-12-11: counts of every k-mer of the sequence as read, for the k the input states (`kmer_k`); None with the reason when no k was stated
    #[serde(default)]
    pub kmer_counts: Option<HashMap<String, usize>>,
    /// 2026-12-11: letters outside the strict alphabet of the stated molecule type (A C G T / A C G U / the 20 standard amino acids),
    /// each with its count — counted and named, never silently skipped; IUPAC ambiguity codes land here too and are named as such in metadata validation
    #[serde(default)]
    pub non_alphabet_letters: HashMap<char, usize>,
    /// Extinction coefficient (protein)
    pub extinction_coefficient: Option<f64>,
    /// Isoelectric point (protein)
    pub isoelectric_point: Option<f64>,
    /// Average quality score
    pub avg_quality: Option<f64>,
    /// N50 (for assemblies)
    pub n50: Option<usize>,
}

/// 2026-12-11: one GC-skew window (1-based inclusive span over the sequence as read). `gc_skew` is None (null) for a window with no G and no C —
/// (G−C)/(G+C) would divide by zero, and the absence is the stated fact, not a zero.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GcSkewWindow {
    pub start: usize,
    pub end: usize,
    pub gc_skew: Option<f64>,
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
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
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
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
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
    /// 1-based positions of later in-frame ATGs that share this stop (other possible start sites)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_starts: Vec<usize>,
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
    /// 2026-12-11: what was searched and how — which database forms were consulted, the PWM background and threshold rules, and the
    /// coordinate convention (1-based inclusive on the forward strand — the file's own convention, the one its ORF positions use;
    /// matched_sequence reads 5'→3' on the match's own strand)
    #[serde(default)]
    pub basis: String,
    /// 2026-12-11: letters outside the IUPAC nucleocode found in the sequence (U is read as T), counted and named — never silently skipped
    #[serde(default)]
    pub unknown_letters: HashMap<char, usize>,
    /// 2026-12-11: windows skipped because they contain such a letter — a match is never asserted over an undefined letter
    #[serde(default)]
    pub windows_skipped: usize,
    /// 2026-12-11: motifs of the database that could not be used, each with its reason
    #[serde(default)]
    pub skipped_motifs: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MotifMatch {
    pub motif_id: String,
    pub motif_name: String,
    pub pattern: String,
    /// 1-based INCLUSIVE on the FORWARD strand — the convention this pipeline has always reported for a motif and the one its
    /// ORF positions use (2026-12-12: the first version of the 2026-12-11 rewrite switched it to 0-based half-open, a change
    /// to what callers already read; reverted). A reverse-strand match reports the forward window it covers.
    pub start: usize,
    pub end: usize,
    pub strand: Strand,
    pub score: f64,
    pub p_value: Option<f64>,
    pub matched_sequence: String,
    /// 2026-12-11: consensus matches — mismatches against the IUPAC consensus within the stated allowance (0 for an exact match);
    /// None for matrix matches, which have no mismatch count
    #[serde(default)]
    pub mismatches: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StructurePrediction {
    pub sequence_id: String,
    pub method: StructurePredictionMethod,
    pub secondary_structure: Option<SecondaryStructure>,
    pub domains: Vec<ProteinDomain>,
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SecondaryStructure {
    /// Per-residue secondary structure (H=helix, E=sheet, C=coil)
    pub prediction: String,
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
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
    // H-conf (EDITED 2026-11-26, compiles 2026-12-14): the legacy `confidence: f32` field is removed — graph nodes carry measured values or nothing (no self-reported scores); a variant's QUAL is kept as the `qual` property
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
    /// One supplied analysis item with no typed node of its own (shared/supplied_records.rs).
    SuppliedRecord,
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
    /// (2026-12-19) one transcribed unit of a gene: its exons spliced in transcription order. A JUDGED node: the rule nominates a gene with two or more
    /// exons on a known strand (the introns' splice signals are the evidence), the judge confirms, and only then is the node made.
    Transcript,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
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
    /// 2026-12-19 (master prompt 0.14, no fake success): a creation whose ZSEI persistence failed. The graph still returns, and the failure is recorded here (it was only printed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persist_error: Option<String>,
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
            gc_skew_window_bp,
            kmer_k,
            salt_molar,
        } => {
            let analysis = analyze_sequence(
                &sequence,
                sequence_type,
                compute_statistics,
                find_orfs,
                gc_skew_window_bp,
                kmer_k,
                salt_molar,
            )
            .await?;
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
        DNAAction::ReadFastq { path } => {
            ("ReadFastq", DNAResult::Json(fastq::read(&path)?))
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
            let stored = persist_dna_graph(&mut graph).await;
            if let Err(e) = stored.as_ref() {
                eprintln!("dna CreateGraph: ZSEI persistence failed: {e}");
                // 2026-12-19 (master prompt 0.14, no fake success): the failure is recorded on the graph that still returns (it was only printed, so the creation reported none)
                graph.metadata.persist_error = Some(format!("ZSEI persistence failed: {e}"));
            }
            // 2026-12-18 (master prompt 0.13 B): a structural creation (the judge off) keeps its own input beside the stored graph for its judged pass (`EnrichGraph`)
            if stored.is_ok() {
                let _ = graph_enrich::after_creation("dna", true, Some(graph.graph_id), run_judge);
            }
            ("CreateGraph", DNAResult::Graph(graph))
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        DNAAction::EnrichGraph { graph_id, judge } => enrich_graph(graph_id, judge).await?,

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

/// A GenBank record as FASTA: the ORIGIN letters (upper-cased: GenBank writes lower case, which is not soft-masking) under a header carrying
/// the accession and the LOCUS topology. One record per call. Annotated features are not read.
fn genbank_as_fasta(text: &str) -> Result<String, String> {
    let records = text.lines().filter(|l| l.starts_with("LOCUS")).count();
    if records != 1 { return Err(format!("GenBank text with {records} LOCUS records: send exactly one")); }
    // the one GenBank reader (genbank.rs: locus, topology, features, ORIGIN) reads the record; this only hands its sequence on
    let r = genbank::parse(text);
    if r.sequence.is_empty() { return Err(format!("GenBank record has no ORIGIN sequence{}", r.notes.first().map(|n| format!(" ({n})")).unwrap_or_default())); }
    let name = if r.locus.is_empty() { "unnamed".to_string() } else { r.locus };
    let topology = if r.topology.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("circular")) { "circular" } else { "linear" };
    let seq = r.sequence;
    Ok(format!(">{name} {topology}\n{seq}"))
}

/// A file or a FASTQ record as one of the text forms read below. A file is told apart by its first line; the one-record rule still applies.
fn readable(sequence: &SequenceData) -> Result<SequenceData, String> {
    let fastq = |t: &str| -> Result<SequenceData, String> {
        let lines: Vec<&str> = t.lines().filter(|l| !l.is_empty()).collect();
        let header = lines.first().and_then(|l| l.strip_prefix('@')).ok_or("not a FASTQ record")?;
        let plus = lines.iter().position(|l| l.starts_with('+')).ok_or("a FASTQ record needs a '+' line")?;
        let seq: String = lines[1..plus].concat();
        let mut quality = 0;
        let mut at = plus + 1;
        while at < lines.len() && quality < seq.len() { quality += lines[at].len(); at += 1; }
        if quality != seq.len() { return Err("FASTQ sequence and quality lengths differ".into()); }
        if at < lines.len() { return Err("several FASTQ records: send one, or use ReadFastq for the whole file".into()); }
        Ok(SequenceData::FASTA(format!(">{header}\n{seq}")))
    };
    Ok(match sequence {
        SequenceData::FASTQ(t) => fastq(t)?,
        SequenceData::FilePath(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"))?;
            match text.trim_start().chars().next() {
                Some('>') => SequenceData::FASTA(text),
                Some('@') => fastq(&text)?,
                _ if text.trim_start().starts_with("LOCUS") => SequenceData::GenBank(text),
                _ => SequenceData::Raw(text.chars().filter(|c| !c.is_whitespace()).collect()),
            }
        }
        other => other.clone(),
    })
}

/// Raw / FASTA text only. Anything else would need a real reader — never a substituted placeholder sequence.
fn sequence_text(sequence: &SequenceData) -> Result<String, String> {
    match &readable(sequence)? {
        SequenceData::GenBank(s) => sequence_text(&SequenceData::FASTA(genbank_as_fasta(s)?)),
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
                                alternative_starts: (i + 3..j).step_by(3).filter(|&k| chars[k..k + 3] == ['A', 'T', 'G']).map(|k| if matches!(strand, Strand::Reverse) { len - k } else { k + 1 }).collect(),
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

// ============================================================================
// ANALYSIS CONSTANTS AND ALPHABETS (2026-12-11) — sources named at each table
// ============================================================================

/// The strict alphabet of a stated molecule type (2026-12-11); Unknown states none, so nothing is validated against it.
fn alphabet_for(sequence_type: SequenceType) -> Option<&'static [char]> {
    match sequence_type {
        SequenceType::DNA => Some(&['A', 'C', 'G', 'T']),
        SequenceType::RNA => Some(&['A', 'C', 'G', 'U']),
        SequenceType::Protein => Some(&['A', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'K', 'L', 'M', 'N', 'P', 'Q', 'R', 'S', 'T', 'V', 'W', 'Y']),
        SequenceType::Unknown => None,
    }
}

/// Ambiguity / extended codes of a molecule type — counted and named as such in validation, never silently skipped (2026-12-11).
fn ambiguity_codes_for(sequence_type: SequenceType) -> &'static [char] {
    match sequence_type {
        SequenceType::DNA | SequenceType::RNA => &['R', 'Y', 'S', 'W', 'K', 'M', 'B', 'D', 'H', 'V', 'N'],
        SequenceType::Protein => &['B', 'X', 'Z', 'J', 'U', 'O'],
        SequenceType::Unknown => &[],
    }
}

/// Average residue masses (Da), 2026-12-11; the sources are named here and are the constants the molecular weight sums over:
/// - ssDNA: the common published average nucleotide-residue masses (nucleoside monophosphate − H2O, as used by oligo-supplier
///   calculators and Biopython's average DNA weights): dAMP 313.2, dCMP 289.2, dGMP 329.2, dTMP 304.2. At this one-decimal
///   precision the per-nucleotide value already accounts for the phosphodiester backbone and the terminal groups; a strand's
///   mass is the plain sum over its letters.
/// - RNA (same convention, ribonucleotide residues): AMP 329.2, CMP 305.2, GMP 345.2, UMP 306.2.
/// - protein: ExPASy ProtParam average amino-acid residue masses (free amino acid − H2O). The intact polypeptide adds one
///   terminal water back (+18.015 Da), which the caller adds after the sum.
fn dna_residue_mw(c: char) -> Option<f64> {
    match c {
        'A' => Some(313.2),
        'C' => Some(289.2),
        'G' => Some(329.2),
        'T' => Some(304.2),
        _ => None,
    }
}

fn rna_residue_mw(c: char) -> Option<f64> {
    match c {
        'A' => Some(329.2),
        'C' => Some(305.2),
        'G' => Some(345.2),
        'U' => Some(306.2),
        _ => None,
    }
}

fn protein_residue_mw(c: char) -> Option<f64> {
    match c {
        'A' => Some(71.0788),
        'R' => Some(156.1875),
        'N' => Some(114.1038),
        'D' => Some(115.0886),
        'C' => Some(103.1388),
        'E' => Some(129.1155),
        'Q' => Some(128.1307),
        'G' => Some(57.0519),
        'H' => Some(137.1411),
        'I' => Some(113.1594),
        'L' => Some(113.1594),
        'K' => Some(128.1741),
        'M' => Some(131.1926),
        'F' => Some(147.1766),
        'P' => Some(97.1167),
        'S' => Some(87.0782),
        'T' => Some(101.1051),
        'W' => Some(186.2132),
        'Y' => Some(163.1760),
        'V' => Some(99.1326),
        _ => None,
    }
}

/// SantaLucia 1998 (PNAS 95:1460–1465), Table 1 — the unified nearest-neighbour thermodynamic parameters at 1 M NaCl:
/// (ΔH kcal/mol, ΔS cal mol⁻¹ K⁻¹) per dinucleotide step. A step and its reverse complement share a line
/// (AA≡TT, AC≡GT, CA≡TG, CT≡AG, GA≡TC, GG≡CC; AT and TA are each self-reverse-complement). The initiation terms
/// (terminal A·T: +2.3 ΔH / +4.9 ΔS; terminal G·C: +0.1 / −2.8) and the self-complementarity symmetry correction
/// (−1.4 ΔS) are applied by the caller. The salt correction is the paper's ΔS += 0.368·(N−1)·ln[Na⁺]
/// (N = nucleotides of the scored backbone); R = 1.987 cal mol⁻¹ K⁻¹.
fn nn_step_params(step: [char; 2]) -> Option<(f64, f64)> {
    match step {
        ['A', 'A'] | ['T', 'T'] => Some((-7.6, -21.3)),
        ['A', 'T'] => Some((-7.2, -20.4)),
        ['T', 'A'] => Some((-7.2, -21.3)),
        ['C', 'A'] | ['T', 'G'] => Some((-8.5, -22.7)),
        ['G', 'T'] | ['A', 'C'] => Some((-8.4, -22.4)),
        ['C', 'T'] | ['A', 'G'] => Some((-7.8, -21.0)),
        ['G', 'A'] | ['T', 'C'] => Some((-8.2, -22.2)),
        ['C', 'G'] => Some((-10.6, -27.2)),
        ['G', 'C'] => Some((-9.8, -24.4)),
        ['G', 'G'] | ['C', 'C'] => Some((-8.0, -19.9)),
        _ => None,
    }
}

// 2026-12-12: superseded (kept, not removed) by the residue-mass sums in analyze_sequence — the first molecular
// weight this pipeline reported was the length times 330 Da, for every molecule type. Not called.
#[allow(dead_code)]
fn molecular_weight_length_rule(length: usize) -> f64 { length as f64 * 330.0 }

// 2026-12-12: superseded (kept, not removed) by `scan_consensus` in find_motifs — the exact substring search on both
// strands that answered every pattern before 2026-12-11 (audit D5 had made it real). A plain A C G T pattern gives
// the same matches through the IUPAC scan, in the same 1-based inclusive forward-strand coordinates; this stays as the
// record of the earlier algorithm and is not called. Returns (start, end, strand, matched text), 1-based inclusive on
// the forward strand.
#[allow(dead_code)]
fn exact_pattern_search(seq: &str, rc: &str, pattern: &str) -> Vec<(usize, usize, Strand, String)> {
    let len = seq.len();
    let pat = pattern.trim().to_uppercase();
    let mut out = Vec::new();
    if pat.is_empty() {
        return out;
    }
    for (strand, text) in [(Strand::Forward, seq), (Strand::Reverse, rc)] {
        let mut from = 0usize;
        while let Some(pos) = text[from..].find(&pat) {
            let p0 = from + pos;
            let (start, end) = match strand {
                Strand::Reverse => (len - (p0 + pat.len()) + 1, len - p0),
                _ => (p0 + 1, p0 + pat.len()),
            };
            out.push((start, end, strand, text[p0..p0 + pat.len()].to_string()));
            from = p0 + 1;
            if from >= text.len() {
                break;
            }
        }
    }
    out
}

// 2026-12-11 (register: an invented constant and silently skipped letters). The statistics block multiplied the length by 330.0 and
// called the result a molecular weight for EVERY molecule type (protein included), and the melting temperature came from an inline
// GC-percent approximation (64.9 + 41·(GC−16.4)/100 — superseded, kept, not removed: the length rule as
// `molecular_weight_length_rule`, the GC rule in its published form as the long-duplex estimate; the first code fed it the GC
// percentage where the formula takes the G+C count); letters outside the molecule's alphabet
// (N, IUPAC codes, whitespace, other scripts) were counted into the composition but never named. Now every value is computed from
// published constants for the type the input states: ssDNA / dsDNA / RNA / protein residue masses (tables above, sources named),
// the SantaLucia 1998 nearest-neighbour melting temperature for oligomers of up to 60 nt (2026-12-12: the first version reported
// a longer sequence absent; it now gets the GC-content rule for a long duplex, Biopython Tm_GC, named in the method), GC skew
// (whole sequence, or per window when the input states one — the optional
// field `gc_skew_window_bp`), codon usage over the codons of the ORFs the existing six-frame scan found, k-mer counts when the
// input states a k (optional field `kmer_k`), and Shannon entropy in bits. Unknown letters are counted and named (validation
// metadata + statistics.non_alphabet_letters), and a datum the input does not carry is absent WITH the reason (metadata
// `statistic_notes`), or uses a default the output NAMES ([Na+] 0.05 M; strand concentrations 25 nM and 25 nM).
async fn analyze_sequence(
    sequence: &SequenceData,
    sequence_type: SequenceType,
    compute_statistics: bool,
    find_orfs: bool,
    gc_skew_window_bp: Option<usize>,
    kmer_k: Option<usize>,
    salt_molar: Option<f64>,
) -> Result<DNAAnalysisResult, String> {
    // files and FASTQ first become a text form; GenBank is read into the same FASTA path (topology from its LOCUS line)
    let read;
    let sequence = { read = readable(sequence)?; &read };
    let converted;
    let sequence = match sequence { SequenceData::GenBank(s) => { converted = SequenceData::FASTA(genbank_as_fasta(s)?); &converted } other => other };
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
    let chars: Vec<char> = seq.chars().collect();

    // 2026-12-11: VALIDATION — the letters are checked against the alphabet of the type the input states (case-insensitively:
    // the sequence was upper-cased above). Letters outside it — whitespace, IUPAC ambiguity codes, other scripts, digits — are
    // counted and named below; ambiguity codes are additionally named as such. Nothing is silently skipped: the composition
    // and the entropy below include every letter.
    let alphabet = alphabet_for(sequence_type);
    let ambiguity = ambiguity_codes_for(sequence_type);
    let (non_alphabet, ambiguity_present) = match alphabet {
        Some(al) => {
            let mut na: HashMap<char, usize> = HashMap::new();
            let mut ambp: HashMap<char, usize> = HashMap::new();
            for &c in &chars {
                if al.contains(&c) {
                    continue;
                }
                *na.entry(c).or_insert(0) += 1;
                if ambiguity.contains(&c) {
                    *ambp.entry(c).or_insert(0) += 1;
                }
            }
            (na, ambp)
        }
        None => (HashMap::new(), HashMap::new()),
    };

    // Compute composition
    let mut composition: HashMap<char, usize> = HashMap::new();
    for c in seq.chars() {
        *composition.entry(c).or_insert(0) += 1;
    }

    let composition_percent: HashMap<char, f64> = composition
        .iter()
        .map(|(k, v)| (*k, (*v as f64 / length as f64) * 100.0))
        .collect();

    let g_count = composition.get(&'G').copied().unwrap_or(0);
    let c_count = composition.get(&'C').copied().unwrap_or(0);
    let a_count = composition.get(&'A').copied().unwrap_or(0);
    let t_count = composition.get(&'T').copied().unwrap_or(0);
    let u_count = composition.get(&'U').copied().unwrap_or(0);

    let gc_content = if (sequence_type == SequenceType::DNA || sequence_type == SequenceType::RNA) && length > 0 {
        // 2026-12-11: the empty sequence used to produce 0/0 = NaN here — GC is absent, not NaN (division guarded)
        Some((g_count + c_count) as f64 / length as f64 * 100.0)
    } else {
        None
    };

    // D2 (audit): used to return ONE invented ORF (positions 1..300, protein "MXXX...") for any sequence. Now a real six-frame scan (empty = none found).
    // (2026-12-11: moved above the statistics block so codon usage can count the ORFs' codons.)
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
            for p in &mut o.alternative_starts { if *p > l { *p -= l; } }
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

    // 2026-12-11: one line per absent statistic (with its reason) and per named default — reported in metadata `statistic_notes`.
    let mut notes: Vec<String> = Vec::new();
    if !compute_statistics {
        notes.push("compute_statistics = false: statistics were not computed — the statistics object carries only defaults".to_string());
    }

    let statistics = if compute_statistics {
        // ---- GC skew: (G−C)/(G+C) over the whole sequence, or per window when the input states one (gc_skew_window_bp) ----
        let gc_skew = if matches!(sequence_type, SequenceType::DNA | SequenceType::RNA) {
            if g_count + c_count > 0 {
                Some((g_count - c_count) as f64 / (g_count + c_count) as f64)
            } else {
                notes.push("gc_skew absent: the sequence has no G and no C — (G−C)/(G+C) would divide by zero (guarded)".to_string());
                None
            }
        } else {
            notes.push("gc_skew absent: GC skew is a nucleic-acid quantity and the stated type is not DNA/RNA".to_string());
            None
        };
        let gc_skew_windows = if matches!(sequence_type, SequenceType::DNA | SequenceType::RNA) {
            match gc_skew_window_bp {
                Some(w) if w >= 1 => {
                    let mut out = Vec::new();
                    for (k, chunk) in chars.chunks(w).enumerate() {
                        let g = chunk.iter().filter(|&&c| c == 'G').count();
                        let c = chunk.iter().filter(|&&c| c == 'C').count();
                        // 2026-12-12: was (g - c) as f64 on usize — underflows (panic in debug, a huge wrong skew in release) whenever C > G
                        let skew = if g + c > 0 { Some((g as f64 - c as f64) / (g + c) as f64) } else { None };
                        out.push(GcSkewWindow { start: k * w + 1, end: k * w + chunk.len(), gc_skew: skew });
                    }
                    Some(out)
                }
                Some(_) => {
                    notes.push("gc_skew_windows absent: the stated window size must be at least 1 bp".to_string());
                    None
                }
                None => {
                    notes.push("gc_skew_windows absent: the action carries no window size (field gc_skew_window_bp) — gc_skew was computed over the whole sequence instead".to_string());
                    None
                }
            }
        } else {
            if gc_skew_window_bp.is_some() {
                notes.push("gc_skew_windows absent: GC-skew windows are a nucleic-acid quantity and the stated type is not DNA/RNA".to_string());
            }
            None
        };

        // ---- molecular weight (constants and their sources: the residue-mass functions above) ----
        let mass_fn: Option<fn(char) -> Option<f64>> = match sequence_type {
            SequenceType::DNA => Some(dna_residue_mw),
            SequenceType::RNA => Some(rna_residue_mw),
            SequenceType::Protein => Some(protein_residue_mw),
            SequenceType::Unknown => None,
        };
        let mass_counted = match mass_fn {
            Some(f) => chars.iter().filter(|&&c| f(c).is_some()).count(),
            None => 0,
        };
        if mass_counted < chars.len() {
            notes.push(format!(
                "molecular weight covers the {} letter(s) that have a published residue mass; {} letter(s) without one were left out of the sum and are named in validation/letters_outside_alphabet",
                mass_counted,
                chars.len() - mass_counted
            ));
        }
        let (molecular_weight, mw_ds_molecule, mw_ds_per_bp) = match (mass_fn, sequence_type) {
            (Some(_), SequenceType::DNA) => {
                // ssDNA: 313.2·A + 289.2·C + 329.2·G + 304.2·T — the published approximation, at one decimal (sources above).
                // dsDNA: the top strand PLUS its ACTUAL complement (A↔T, C↔G, from this sequence's own counts):
                // 617.4·A + 618.4·C + 618.4·G + 617.4·T per molecule; per base pair = that mass / the base-pair count.
                let ss = 313.2 * a_count as f64 + 289.2 * c_count as f64 + 329.2 * g_count as f64 + 304.2 * t_count as f64;
                let ds = 617.4 * a_count as f64 + 618.4 * c_count as f64 + 618.4 * g_count as f64 + 617.4 * t_count as f64;
                let bp = a_count + c_count + g_count + t_count;
                notes.push("molecular_weight = single-strand mass of the sequence as read; molecular_weight_ds_molecule = both strands' actual composition, PER MOLECULE; molecular_weight_ds_per_bp = that mass divided by the base-pair count".to_string());
                (
                    if bp > 0 { Some(ss) } else { None },
                    if bp > 0 { Some(ds) } else { None },
                    if bp > 0 { Some(ds / bp as f64) } else { None },
                )
            }
            (Some(_), SequenceType::RNA) => {
                // RNA: 329.2·A + 305.2·C + 345.2·G + 306.2·U. A double-stranded RNA mass needs a complement the input does not
                // state — absent rather than assumed.
                let mw = 329.2 * a_count as f64 + 305.2 * c_count as f64 + 345.2 * g_count as f64 + 306.2 * u_count as f64;
                let counted = a_count + c_count + g_count + u_count;
                (if counted > 0 { Some(mw) } else { None }, None, None)
            }
            (Some(f), SequenceType::Protein) => {
                // ExPASy ProtParam average residue masses; the intact polypeptide adds one terminal water back (+18.015 Da)
                let mut mw = 0.0f64;
                for &c in &chars {
                    if let Some(m) = f(c) {
                        mw += m;
                    }
                }
                (if mass_counted > 0 { Some(mw + 18.015) } else { None }, None, None)
            }
            _ => {
                notes.push("molecular_weight absent: sequence_type is Unknown — there is no residue set to sum masses over".to_string());
                (None, None, None)
            }
        };

        // ---- melting temperature: SantaLucia 1998 nearest-neighbour (table: nn_step_params above) ----
        let (melting_temp, melting_temp_method) = if !matches!(sequence_type, SequenceType::DNA | SequenceType::RNA) {
            notes.push("melting_temp absent: the nearest-neighbour melting temperature is a nucleic-acid property and the stated type is not DNA/RNA".to_string());
            (None, None)
        } else {
            let t_chars: Vec<char> = chars.iter().map(|&c| if c == 'U' { 'T' } else { c }).collect();
            let mut dh = 0.0f64;
            let mut ds = 0.0f64;
            let mut steps = 0usize;
            let mut steps_skipped = 0usize;
            for w in t_chars.windows(2) {
                match nn_step_params([w[0], w[1]]) {
                    Some((h, s)) => {
                        dh += h;
                        ds += s;
                        steps += 1;
                    }
                    None => steps_skipped += 1,
                }
            }
            let mut ends: Vec<char> = Vec::new();
            if let Some(&f0) = t_chars.first() {
                ends.push(f0);
            }
            if let Some(&l0) = t_chars.last() {
                ends.push(l0);
            }
            let mut init_skipped = 0usize;
            for term in ends {
                match term {
                    'A' | 'T' => {
                        dh += 2.3;
                        ds += 4.9;
                    } // initiation w/ terminal A·T (Table 1)
                    'G' | 'C' => {
                        dh += 0.1;
                        ds += -2.8;
                    } // initiation w/ terminal G·C (Table 1)
                    _ => init_skipped += 1,
                }
            }
            let self_comp = !t_chars.is_empty() && {
                let rcv: Vec<char> = t_chars.iter().rev().map(|&c| match c {
                    'A' => 'T',
                    'T' => 'A',
                    'C' => 'G',
                    'G' => 'C',
                    o => o,
                }).collect();
                rcv == t_chars
            };
            if self_comp {
                ds -= 1.4; // symmetry correction (Table 1)
            }
            if steps == 0 {
                notes.push("melting_temp absent: no dinucleotide step with a known SantaLucia parameter was scoreable (shorter than 2 known bases, or every step contains a letter outside A C G T)".to_string());
                (None, None)
            } else if salt_molar.map_or(false, |s| s <= 0.0) {
                notes.push("melting_temp absent: a stated salt concentration must be > 0 M".to_string());
                (None, None)
            } else if chars.len() > 60 {
                // Longer than an oligo: the nearest-neighbour two-state model does not describe a long duplex, so the
                // GC-content rule for long DNA is the estimate given — Biopython Tm_GC, its default valueset 7 (the
                // Primer3Plus form), read in Bio/SeqUtils/MeltingTemp.py on 2026-12-12:
                // Tm = 81.5 + 0.41·(%GC) − 600/N + 16.6·log10[Na+], N = the sequence's length, %GC as `gc_content` has it.
                // (2026-12-12: this branch first reported the value absent. The rule is the published form of the
                // GC-percent formula the first statistics block misapplied — kept as a real method, not removed.)
                let na = salt_molar.unwrap_or(0.05);
                let tm = 81.5 + 0.41 * gc_content.unwrap_or(0.0) - 600.0 / chars.len() as f64 + 16.6 * na.log10();
                if tm.is_finite() {
                    let method = format!(
                        "GC-content rule for a long duplex (Biopython Tm_GC, default valueset 7): Tm = 81.5 + 0.41*(%GC) - 600/N + 16.6*log10[Na+]; N = {} letter(s) — longer than the 60 nt up to which the nearest-neighbour oligo model is used; %GC = {} as `gc_content` has it; [Na+] = {} M ({})",
                        chars.len(),
                        gc_content.unwrap_or(0.0),
                        na,
                        if salt_molar.is_some() { "stated by the input" } else { "DEFAULT 0.05 M — the action carries no salt concentration" }
                    );
                    (Some(tm), Some(method))
                } else {
                    notes.push("melting_temp absent: the computation produced a non-finite value — reported absent, never NaN".to_string());
                    (None, None)
                }
            } else {
                let na = salt_molar.unwrap_or(0.05); // [Na+] — default 0.05 M NAMED in melting_temp_method (the action carries no salt concentration)
                // salt correction (SantaLucia 1998): ΔS += 0.368·(N−1)·ln[Na⁺], N = nucleotides of the scored backbone (steps + 1)
                let salt_term = 0.368 * steps as f64 * na.ln();
                // The strand-concentration term as Biopython's Tm_NN computes it (Bio/SeqUtils/MeltingTemp.py, read
                // 2026-12-12): k = (dnac1 − dnac2/2) for a duplex that is not self-complementary, k = dnac1 for a
                // self-complementary one, with that function's defaults dnac1 = 25 nM and dnac2 = 25 nM — 12.5 nM and
                // 25 nM. (2026-12-12: the first version entered 5e-5 M — 50 µM, a thousand times the 50 nM its own
                // comment named, which put every melting temperature about 10 °C high — and always divided by 4.)
                let k: f64 = if self_comp { 25.0e-9 } else { 12.5e-9 };
                let denom = ds + salt_term + 1.987 * k.ln();
                if denom >= -1e-9 {
                    notes.push("melting_temp absent: the entropy denominator was not negative — no physical melting temperature exists for these parameters (division guarded)".to_string());
                    (None, None)
                } else {
                    let tm = 1000.0 * dh / denom - 273.15;
                    if tm.is_finite() {
                        let method = format!(
                            "SantaLucia 1998 unified nearest-neighbour (PNAS 95:1460-1465 Table 1); Tm = 1000*DH/(DS + 0.368*(N-1)*ln[Na+] + R*ln(k)) - 273.15; {} dinucleotide step(s) scored, {} skipped (letters outside A C G T), {} terminal initiation term(s) skipped; [Na+] = {} M ({}); strand concentration k = 25 nM (dnac1) for a self-complementary sequence, else dnac1 - dnac2/2 = 12.5 nM — Biopython Tm_NN's defaults of 25 nM and 25 nM; R = 1.987 cal/(mol K); self-complementary = {} (symmetry correction -1.4 cal/(mol K) {})",
                            steps,
                            steps_skipped,
                            init_skipped,
                            na,
                            if salt_molar.is_some() { "stated by the input" } else { "DEFAULT 0.05 M — the action carries no salt concentration" },
                            self_comp,
                            if self_comp { "applied" } else { "not applied" }
                        );
                        (Some(tm), Some(method))
                    } else {
                        notes.push("melting_temp absent: the computation produced a non-finite value — reported absent, never NaN".to_string());
                        (None, None)
                    }
                }
            }
        };

        // ---- codon usage: every codon (T-normalized) of every ORF the six-frame scan found, incl. the stop codon ----
        let codon_usage = if !matches!(sequence_type, SequenceType::DNA | SequenceType::RNA) {
            notes.push("codon_usage absent: codons are a nucleic-acid quantity and the stated type is not DNA/RNA".to_string());
            None
        } else if !find_orfs {
            notes.push("codon_usage absent: find_orfs was false — no ORF scan ran, so there is no coding region to count codons in".to_string());
            None
        } else if orfs.is_empty() {
            notes.push("codon_usage absent: the six-frame scan (ATG…stop, ≥ 30 aa) found no complete ORF to count codons in".to_string());
            None
        } else {
            let mut usage: HashMap<String, usize> = HashMap::new();
            let mut wrapped_excluded = 0usize;
            for orf in &orfs {
                // origin-wrapping ORFs have end < start (their span crosses the sequence origin) and are not sliced here
                if orf.start < 1 || orf.start > orf.end || orf.end > chars.len() || (orf.end - orf.start + 1) % 3 != 0 {
                    wrapped_excluded += 1;
                    continue;
                }
                let span: String = chars[orf.start - 1..orf.end].iter().collect();
                let text = if matches!(orf.strand, Strand::Reverse) { reverse_complement(&span) } else { span };
                let codons: Vec<char> = text.replace('U', "T").chars().collect();
                for trio in codons.chunks_exact(3) {
                    *usage.entry(trio.iter().collect()).or_insert(0) += 1;
                }
            }
            if wrapped_excluded > 0 {
                notes.push(format!("codon_usage: {} origin-wrapping ORF(s) excluded (their codon span crosses the sequence origin and was not re-joined)", wrapped_excluded));
            }
            Some(usage)
        };

        // ---- k-mer counts for the k the input states (field kmer_k) ----
        let kmer_counts = match kmer_k {
            None => {
                notes.push("kmer_counts absent: the action carries no k (field kmer_k) — state one to get k-mer counts".to_string());
                None
            }
            Some(0) => {
                notes.push("kmer_counts absent: the stated k must be at least 1".to_string());
                None
            }
            Some(k) if chars.len() < k => {
                notes.push(format!("kmer_counts absent: k = {} exceeds the sequence length of {} letter(s)", k, chars.len()));
                None
            }
            Some(k) => {
                // every k-mer of the sequence as read (ambiguity codes included — they are real letters of the composition)
                let mut m: HashMap<String, usize> = HashMap::new();
                for w in chars.windows(k) {
                    *m.entry(w.iter().collect()).or_insert(0) += 1;
                }
                Some(m)
            }
        };

        // ---- Shannon entropy of the observed composition, in bits: −Σ p·log2 p over every letter present ----
        let shannon_entropy_bits = if chars.is_empty() {
            notes.push("shannon_entropy absent: the sequence is empty".to_string());
            None
        } else {
            let n = chars.len() as f64;
            let h: f64 = composition.values().map(|&cnt| {
                let p = cnt as f64 / n;
                -p * p.log2()
            }).sum();
            if h.is_finite() {
                Some(h)
            } else {
                notes.push("shannon_entropy absent: the computation produced a non-finite value — reported absent, never NaN".to_string());
                None
            }
        };

        SequenceStatistics {
            composition,
            composition_percent,
            gc_content,
            at_content: gc_content.map(|gc| 100.0 - gc),
            molecular_weight,
            molecular_weight_ds_molecule: mw_ds_molecule,
            molecular_weight_ds_per_bp: mw_ds_per_bp,
            melting_temp,
            melting_temp_method,
            gc_skew,
            gc_skew_windows,
            shannon_entropy_bits,
            codon_usage,
            kmer_counts,
            non_alphabet_letters: non_alphabet.clone(),
            extinction_coefficient: None,
            isoelectric_point: None,
            avg_quality: None,
            n50: None,
        }
    } else {
        SequenceStatistics::default()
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
            // 2026-12-11: validation runs ALWAYS (not only with statistics) — every letter outside the alphabet is counted and named
            m.insert("validation".to_string(), serde_json::json!({
                "length": length,
                "length_chars": chars.len(),
                "sequence_type": format!("{:?}", sequence_type),
                "alphabet": match alphabet {
                    Some(a) => format!("{} — letters outside it are counted and named in letters_outside_alphabet", a.iter().collect::<String>()),
                    None => "undefined: sequence_type is Unknown — only the length is validated".to_string(),
                },
                "letters_outside_alphabet": non_alphabet,
                "ambiguity_codes_present": ambiguity_present,
                "ambiguity_meaning": if matches!(sequence_type, SequenceType::DNA | SequenceType::RNA) {
                    "IUPAC nucleotide ambiguity codes (R Y S W K M B D H V N) — counted as such, never skipped"
                } else {
                    "extended protein codes (B X Z J U O)"
                },
                "case": "the sequence was upper-cased first, so validation is case-insensitive"
            }));
            m.insert("statistic_notes".to_string(), serde_json::json!(notes));
            if compute_statistics {
                m.insert("statistics_basis".to_string(), serde_json::json!("composition from the letters as read (upper-cased); GC% = (G+C)/length*100; GC skew = (G-C)/(G+C), whole sequence or per stated window; molecular weight = sum of published average residue masses (ssDNA 313.2*A + 289.2*C + 329.2*G + 304.2*T Da; RNA 329.2*A + 305.2*C + 345.2*G + 306.2*U Da; protein ExPASy ProtParam average residue masses + 18.015 Da terminal water; dsDNA per molecule = both strands' actual composition, per bp = that mass / bp); melting temperature = SantaLucia 1998 unified nearest-neighbour (Table 1), salt correction 0.368*(N-1)*ln[Na+], for sequences of up to 60 nt, with the named defaults [Na+] 0.05 M and strand concentrations 25 nM and 25 nM; a longer sequence = the GC-content rule for a long duplex (81.5 + 0.41*%GC - 600/N + 16.6*log10[Na+], Biopython Tm_GC); entropy = -sum(p*log2 p) bits over the observed composition; codon usage over the codons of every ORF the six-frame scan found; k-mer counts for the stated k"));
            }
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
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): the unreachable canned example body (fabricated gene / structure with confidence values) is deleted — git history keeps it.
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

// ============================================================================
// MOTIF SEARCH HELPERS (2026-12-11) — the IUPAC code, the database reader and the PWM scorer
// ============================================================================

/// The letters each IUPAC nucleocode stands for (upper case; U is read as T). None for a letter outside the code.
fn iupac_bases(c: char) -> Option<&'static [char]> {
    match c {
        'A' => Some(&['A']),
        'C' => Some(&['C']),
        'G' => Some(&['G']),
        'T' | 'U' => Some(&['T']),
        'R' => Some(&['A', 'G']),
        'Y' => Some(&['C', 'T']),
        'S' => Some(&['C', 'G']),
        'W' => Some(&['A', 'T']),
        'K' => Some(&['G', 'T']),
        'M' => Some(&['A', 'C']),
        'B' => Some(&['C', 'G', 'T']),
        'D' => Some(&['A', 'G', 'T']),
        'H' => Some(&['A', 'C', 'T']),
        'V' => Some(&['A', 'C', 'G']),
        'N' => Some(&['A', 'C', 'G', 'T']),
        _ => None,
    }
}

/// The IUPAC complement — what each code pairs with on the other strand.
fn iupac_complement(c: char) -> Option<char> {
    match c {
        'A' => Some('T'),
        'T' | 'U' => Some('A'),
        'C' => Some('G'),
        'G' => Some('C'),
        'R' => Some('Y'),
        'Y' => Some('R'),
        'S' => Some('S'),
        'W' => Some('W'),
        'K' => Some('M'),
        'M' => Some('K'),
        'B' => Some('V'),
        'V' => Some('B'),
        'D' => Some('H'),
        'H' => Some('D'),
        'N' => Some('N'),
        _ => None,
    }
}

/// Every window of `text` matching the IUPAC consensus `cons` with at most `max_mm` mismatches. Returns
/// ((window start 0-based half-open on this strand's text, matched text as read 5'→3' on this strand, mismatch count) …,
/// windows skipped because they contain a letter outside the nucleocode — a match is never asserted over an undefined letter).
fn scan_consensus(text: &[char], cons: &[char], max_mm: usize) -> (Vec<(usize, String, usize)>, usize) {
    let mut hits: Vec<(usize, String, usize)> = Vec::new();
    let mut skipped = 0usize;
    let w = cons.len();
    if w == 0 || text.len() < w {
        return (hits, skipped);
    }
    let sets: Vec<&'static [char]> = cons.iter().map(|&c| iupac_bases(c).unwrap_or(&[])).collect();
    for i in 0..=(text.len() - w) {
        let win = &text[i..i + w];
        let mut mm = 0usize;
        let mut poisoned = false;
        for (j, &wc) in win.iter().enumerate() {
            match iupac_bases(wc) {
                Some(_) => {
                    if !sets[j].contains(&wc) {
                        mm += 1;
                    }
                }
                None => {
                    poisoned = true;
                    break;
                }
            }
        }
        if poisoned {
            skipped += 1;
            continue;
        }
        if mm <= max_mm {
            hits.push((i, win.iter().collect(), mm));
        }
    }
    (hits, skipped)
}

/// One motif definition accepted from the `motif_db` string (2026-12-11).
enum DbMotif {
    /// an IUPAC consensus (a plain A C G T string is the exact-match special case)
    Consensus { name: String, consensus: String, max_mismatches: Option<usize> },
    /// a position weight / frequency matrix, with its optional score threshold
    Pwm { name: String, matrix: Value, threshold: Option<f64> },
}

/// Read the `motif_db` string by what it is (2026-12-11). JSON first: an object with optional global "max_mismatches",
/// "threshold" and "background" {"A":..,"C":..,"G":..,"T":..} plus a "motifs" array — or a single motif object, a bare array
/// of motifs, or a bare JSON string (one consensus). A motif item is {"name", "consensus"} (optional per-motif
/// "max_mismatches") or {"name", "matrix"|"pwm"|"pfm", "threshold"?}. Then a readable file path (the same JSON, or lines of
/// "name consensus" with '#' / '>' comment lines; a comma-separated line is a bare consensus list). Otherwise: bare IUPAC
/// consensus strings separated by commas / semicolons / whitespace.
/// Returns (motifs, global mismatch allowance, global threshold, background, warnings for unusable items).
fn parse_motif_db(raw: &str) -> Result<(Vec<DbMotif>, Option<usize>, Option<f64>, Option<[f64; 4]>, Vec<String>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("the motif database string is empty — there is no motif definition to consult".to_string());
    }
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return db_from_json(&v);
    }
    let path = std::path::Path::new(trimmed);
    if path.is_file() {
        let text = std::fs::read_to_string(path).map_err(|e| format!("motif_db file {}: {}", trimmed, e))?;
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            return db_from_json(&v);
        }
        return db_from_lines(&text);
    }
    db_from_lines(trimmed)
}

fn db_from_json(v: &Value) -> Result<(Vec<DbMotif>, Option<usize>, Option<f64>, Option<[f64; 4]>, Vec<String>), String> {
    let mut motifs: Vec<DbMotif> = Vec::new();
    let mut global_mm: Option<usize> = None;
    let mut global_threshold: Option<f64> = None;
    let mut background: Option<[f64; 4]> = None;
    let mut warnings: Vec<String> = Vec::new();
    match v {
        Value::String(s) => motifs.push(DbMotif::Consensus { name: "db_1".to_string(), consensus: s.trim().to_uppercase(), max_mismatches: None }),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                push_db_motif(item, i + 1, global_mm, &mut motifs, &mut warnings);
            }
        }
        Value::Object(obj) => {
            global_mm = obj.get("max_mismatches").and_then(|m| m.as_u64()).map(|m| m as usize);
            global_threshold = obj.get("threshold").and_then(|t| t.as_f64());
            background = parse_background(obj.get("background"))?;
            match obj.get("motifs") {
                Some(Value::Array(items)) => {
                    for (i, item) in items.iter().enumerate() {
                        push_db_motif(item, i + 1, global_mm, &mut motifs, &mut warnings);
                    }
                }
                Some(other) => warnings.push(format!("the database's \"motifs\" holds {} instead of an array — ignored", json_kind(other))),
                None => push_db_motif(v, 1, global_mm, &mut motifs, &mut warnings), // a single motif object
            }
        }
        _ => return Err("the motif database JSON is neither an object, an array, nor a string".to_string()),
    }
    Ok((motifs, global_mm, global_threshold, background, warnings))
}

fn db_from_lines(text: &str) -> Result<(Vec<DbMotif>, Option<usize>, Option<f64>, Option<[f64; 4]>, Vec<String>), String> {
    let mut motifs: Vec<DbMotif> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('>') {
            continue;
        }
        let tokens: Vec<&str> = line
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        // a comma / semicolon separated line is a bare consensus LIST; otherwise exactly two whitespace-separated
        // tokens are read as "name consensus" (the common two-column motif file line)
        let comma_separated = line.contains(',') || line.contains(';');
        if !comma_separated && tokens.len() == 2 {
            motifs.push(DbMotif::Consensus { name: tokens[0].to_uppercase(), consensus: tokens[1].to_uppercase(), max_mismatches: None });
        } else {
            for t in tokens {
                motifs.push(DbMotif::Consensus { name: format!("db_{}", motifs.len() + 1), consensus: t.to_uppercase(), max_mismatches: None });
            }
        }
    }
    Ok((motifs, None, None, None, Vec::new()))
}

fn push_db_motif(item: &Value, idx: usize, global_mm: Option<usize>, motifs: &mut Vec<DbMotif>, warnings: &mut Vec<String>) {
    match motif_from_value(item, idx, global_mm) {
        Ok(m) => motifs.push(m),
        Err(reason) => warnings.push(format!("database item {}: {}", idx, reason)),
    }
}

fn motif_from_value(v: &Value, idx: usize, global_mm: Option<usize>) -> Result<DbMotif, String> {
    if let Some(s) = v.as_str() {
        return Ok(DbMotif::Consensus { name: format!("db_{}", idx), consensus: s.trim().to_uppercase(), max_mismatches: global_mm });
    }
    let obj = v.as_object().ok_or_else(|| format!("a motif item must be a string or an object, found {}", json_kind(v)))?;
    let name = obj.get("name").or_else(|| obj.get("id")).and_then(|n| n.as_str()).map(String::from).unwrap_or_else(|| format!("db_{}", idx));
    if let Some(cons) = obj.get("consensus").and_then(|c| c.as_str()) {
        let mm = obj.get("max_mismatches").and_then(|m| m.as_u64()).map(|m| m as usize).or(global_mm);
        return Ok(DbMotif::Consensus { name, consensus: cons.trim().to_uppercase(), max_mismatches: mm });
    }
    let matrix = obj.get("matrix").or_else(|| obj.get("pwm")).or_else(|| obj.get("pfm"));
    if let Some(mx) = matrix {
        let threshold = obj.get("threshold").and_then(|t| t.as_f64());
        return Ok(DbMotif::Pwm { name, matrix: mx.clone(), threshold });
    }
    Err(format!("motif '{}': neither a \"consensus\" string nor a \"matrix\" was found", name))
}

fn json_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// The input's background base frequencies {"A":..,"C":..,"G":..,"T":..} (U folded into T); normalized to sum 1 when they do not.
fn parse_background(v: Option<&Value>) -> Result<Option<[f64; 4]>, String> {
    let Some(bv) = v else { return Ok(None) };
    let obj = bv.as_object().ok_or_else(|| format!("\"background\" must be an object with A C G T keys, found {}", json_kind(bv)))?;
    let mut bg = [0.0f64; 4];
    let mut provided = [false; 4];
    for (k, val) in obj {
        let p = val.as_f64().ok_or_else(|| format!("\"background\".{} is not a number", k))?;
        let slot = match k.as_str() {
            "A" => 0,
            "C" => 1,
            "G" => 2,
            "T" | "U" => 3,
            other => return Err(format!("\"background\" key '{}' is not a base (A C G T)", other)),
        };
        bg[slot] = p;
        provided[slot] = true;
    }
    if provided.iter().any(|p| !p) {
        return Err("\"background\" must provide all four bases A C G T".to_string());
    }
    if bg.iter().any(|p| !p.is_finite() || *p <= 0.0) {
        return Err("\"background\" probabilities must all be finite numbers > 0 — a zero background makes log2(p/q) undefined".to_string());
    }
    let sum: f64 = bg.iter().sum();
    if (sum - 1.0).abs() > 1e-6 {
        for p in &mut bg {
            *p /= sum;
        }
    }
    Ok(Some(bg))
}

/// Build a PWM motif's log-odds columns: score(base) = log2(p(base)/q(base)) per position, q = the background (all > 0 —
/// the caller guarantees it). A column that does not sum to ~1 is normalized to frequencies first (named in the note).
/// A zero entry p = 0 gives −∞: a window observing that base can never reach a finite threshold. The matrix is given as an
/// object keyed A/C/G/T (U folded into T), or as an array of 4 rows (JASPAR PFM convention: rows A, C, G, T, columns =
/// positions), or as an array of per-position rows of 4 numbers (A, C, G, T).
/// Returns (columns per position as [A, C, G, T], the matrix's own maximum score, a note).
fn build_pwm(name: &str, matrix: &Value, background: [f64; 4]) -> Result<(Vec<[f64; 4]>, f64, String), String> {
    let labels = ["A", "C", "G", "T"];
    let mut rows: [Vec<f64>; 4] = match matrix {
        Value::Object(obj) => {
            let mut r: [Option<Vec<f64>>; 4] = [None, None, None, None];
            for (k, val) in obj {
                let slot = match k.as_str() {
                    "A" => 0,
                    "C" => 1,
                    "G" => 2,
                    "T" | "U" => 3,
                    other => return Err(format!("motif '{}': matrix key '{}' is not a base row (A C G T)", name, other)),
                };
                r[slot] = Some(number_row(name, k, val)?);
            }
            for (bi, slot) in r.iter().enumerate() {
                if slot.is_none() {
                    return Err(format!("motif '{}': the matrix object has no '{}' row", name, labels[bi]));
                }
            }
            [
                r[0].take().unwrap_or_default(),
                r[1].take().unwrap_or_default(),
                r[2].take().unwrap_or_default(),
                r[3].take().unwrap_or_default(),
            ]
        }
        Value::Array(arr) if arr.len() == 4 => {
            // JASPAR PFM convention, named: 4 rows are A, C, G, T (columns = positions)
            let mut out: [Vec<f64>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for i in 0..4 {
                out[i] = number_row(name, labels[i], &arr[i])?;
            }
            out
        }
        Value::Array(arr) => {
            // otherwise: one row per position with 4 numbers (columns A, C, G, T) — transposed into base rows here
            if arr.is_empty() {
                return Err(format!("motif '{}': the matrix has no rows", name));
            }
            let mut cols: [Vec<f64>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for (pi, row) in arr.iter().enumerate() {
                let nums = number_row(name, &format!("row {}", pi + 1), row)?;
                if nums.len() != 4 {
                    return Err(format!("motif '{}': matrix row {} has {} number(s), expected 4 (A C G T)", name, pi + 1, nums.len()));
                }
                for b in 0..4 {
                    cols[b].push(nums[b]);
                }
            }
            cols
        }
        _ => return Err(format!("motif '{}': the matrix must be an object with A C G T rows or an array", name)),
    };
    let width = rows[0].len();
    if width == 0 {
        return Err(format!("motif '{}': the matrix has no positions", name));
    }
    for (bi, row) in rows.iter().enumerate() {
        if row.len() != width {
            return Err(format!("motif '{}': the '{}' row has {} position(s), the first has {}", name, labels[bi], row.len(), width));
        }
    }
    let mut columns: Vec<[f64; 4]> = Vec::with_capacity(width);
    let mut normalized = false;
    for j in 0..width {
        let mut p = [rows[0][j], rows[1][j], rows[2][j], rows[3][j]];
        if p.iter().any(|&x| x < 0.0) {
            return Err(format!("motif '{}': position {} has a negative entry", name, j + 1));
        }
        let sum: f64 = p.iter().sum();
        if sum <= 0.0 {
            return Err(format!("motif '{}': position {} sums to {} — there is no probability there to score with", name, j + 1, sum));
        }
        if (sum - 1.0).abs() > 1e-6 {
            for x in &mut p {
                *x /= sum;
            }
            normalized = true;
        }
        let mut col = [0.0f64; 4];
        for b in 0..4 {
            col[b] = (p[b] / background[b]).log2(); // p = 0 → −∞: that base can never be part of a reported match
        }
        columns.push(col);
    }
    let max_score: f64 = columns.iter().map(|col| col.iter().copied().fold(f64::NEG_INFINITY, f64::max)).sum();
    if !max_score.is_finite() {
        return Err(format!("motif '{}': the matrix's maximum log-odds is not finite (a zero background entry with a positive matrix entry makes log2 undefined)", name));
    }
    let note = if normalized {
        "columns did not sum to 1 and were normalized to frequencies before the log-odds".to_string()
    } else {
        "columns sum to 1 and were used as given".to_string()
    };
    Ok((columns, max_score, note))
}

fn number_row(name: &str, label: &str, val: &Value) -> Result<Vec<f64>, String> {
    let arr = val.as_array().ok_or_else(|| format!("motif '{}': the '{}' row is not an array of numbers", name, label))?;
    let mut out = Vec::with_capacity(arr.len());
    for (i, x) in arr.iter().enumerate() {
        let n = x.as_f64().ok_or_else(|| format!("motif '{}': the '{}' row has a non-number at position {}", name, label, i + 1))?;
        out.push(n);
    }
    Ok(out)
}

// 2026-12-11 (register: an echo). `motif_db` was never read — only the caller's `custom_patterns` were searched (exact substring,
// both strands; audit D5 had already replaced the canned positions with a real exact search), so a call carrying only a motif
// database succeeded with ZERO matches and no database was ever consulted. Now the database string is consulted by what it is:
// JSON (object with optional global "max_mismatches" / "threshold" / "background" and a "motifs" array; or one motif object, a
// bare array, a bare JSON string), or a readable file path (the same JSON, or "name consensus" lines), or bare IUPAC consensus
// strings separated by commas / semicolons / whitespace. Consensus motifs scan BOTH strands through the IUPAC code — every
// occurrence, exact, or up to the stated mismatch allowance, the count reported per match; position/frequency matrices score
// every window on both strands as Σ log2(p/background) with the matrix's own numbers (columns not summing to 1 are normalized
// to frequencies — stated in `basis`), matching the stated threshold or — when none is stated — the NAMED default rule "the
// matrix's own maximum minus 1.0 bit" (never a silent zero because no threshold was defined). `custom_patterns` are scanned by
// the same IUPAC definition (a plain A C G T pattern behaves exactly as the old exact search did). An empty database or an empty
// sequence is an ERROR naming what is missing — not a success with zero matches; letters outside the nucleocode (U read as T)
// are named in `unknown_letters`, and windows containing one are skipped and counted (a match is never asserted over an
// undefined letter). Coordinates are 1-based INCLUSIVE on the forward strand for both strands' matches — the convention
// the exact search always reported. Every character outside the nucleocode after whitespace is removed is named in
// `unknown_letters`.
async fn find_motifs(
    sequence: &SequenceData,
    motif_db: Option<String>,
    custom_patterns: &[String],
) -> Result<MotifResult, String> {
    let seq = sequence_text(sequence)?;
    let chars: Vec<char> = seq.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.is_empty() {
        return Err("empty sequence: after removing whitespace no letters remain to search (a zero-match success would hide the missing input)".to_string());
    }
    let mut unknown_letters: HashMap<char, usize> = HashMap::new();
    for &c in &chars {
        // every character outside the nucleocode is named (2026-12-12: the first version named alphabetic ones only, so
        // a digit or a punctuation mark in the sequence poisoned its windows without being named anywhere)
        if iupac_bases(c).is_none() {
            *unknown_letters.entry(c).or_insert(0) += 1;
        }
    }
    let (db_motifs, _global_mm, global_threshold, background, db_warnings) = match &motif_db {
        Some(db) => parse_motif_db(db)?,
        None => (Vec::new(), None, None, None, Vec::new()),
    };
    let custom: Vec<DbMotif> = custom_patterns
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.trim().is_empty())
        .map(|(i, p)| DbMotif::Consensus { name: format!("Pattern {}", i + 1), consensus: p.trim().to_uppercase(), max_mismatches: None })
        .collect();
    if db_motifs.is_empty() && custom.is_empty() {
        return Err(match &motif_db {
            Some(db) => format!("no motif was searched: the motif database {:?} yielded 0 usable motif definitions and custom_patterns was empty — reporting success with zero matches would hide the missing input", db),
            None => "no motif was searched: motif_db is absent and custom_patterns is empty".to_string(),
        });
    }
    let rc_chars: Vec<char> = chars.iter().rev().map(|&c| iupac_complement(c).unwrap_or(c)).collect();
    let len = chars.len();
    let mut motifs: Vec<MotifMatch> = Vec::new();
    let mut skipped_motifs: Vec<String> = db_warnings;
    if db_motifs.is_empty() {
        // a non-empty database string that yielded nothing, with the custom patterns carrying the search — said, not silent
        if let Some(db) = &motif_db {
            skipped_motifs.push(format!("the motif database {:?} yielded 0 usable motif definitions — only the custom patterns were searched", db));
        }
    }
    let mut pwm_notes: Vec<String> = Vec::new();
    let mut windows_skipped = 0usize;
    let all: Vec<&DbMotif> = db_motifs.iter().chain(custom.iter()).collect();
    for (mi, m) in all.iter().enumerate() {
        let motif_no = mi + 1;
        match m {
            DbMotif::Consensus { name, consensus, max_mismatches } => {
                let cons: Vec<char> = consensus.chars().collect();
                if cons.is_empty() || cons.iter().any(|&c| iupac_bases(c).is_none()) {
                    skipped_motifs.push(format!("motif '{}' ({}): consensus '{}' is empty or has letters outside the IUPAC nucleocode — not searched", name, motif_no, consensus));
                    continue;
                }
                let mm_allowed = max_mismatches.unwrap_or(0);
                for (strand, text) in [(Strand::Forward, &chars), (Strand::Reverse, &rc_chars)] {
                    let (hits, skipped) = scan_consensus(text, &cons, mm_allowed);
                    windows_skipped += skipped;
                    for (i, matched, mism) in hits {
                        let (start, end) = match strand {
                            Strand::Reverse => (len - i - cons.len() + 1, len - i),
                            _ => (i + 1, i + cons.len()),
                        };
                        motifs.push(MotifMatch {
                            motif_id: format!("motif_{}_{}", motif_no, motifs.len() + 1),
                            motif_name: name.clone(),
                            pattern: consensus.clone(),
                            start,
                            end,
                            strand,
                            score: 0.0, // no model score: a consensus match is present — its mismatch count is in `mismatches`
                            p_value: None,
                            matched_sequence: matched,
                            mismatches: Some(mism),
                        });
                    }
                }
            }
            DbMotif::Pwm { name, matrix, threshold } => {
                let bg = background.unwrap_or([0.25; 4]); // uniform 0.25 when the input states none — named in the notes and basis
                let effective_threshold = (*threshold).or(global_threshold);
                match build_pwm(name, matrix, bg) {
                    Err(reason) => skipped_motifs.push(format!("motif '{}' ({}): {}", name, motif_no, reason)),
                    Ok((columns, max_score, norm_note)) => {
                        let (threshold_used, rule) = match effective_threshold {
                            Some(t) => (t, format!("threshold {} stated by the input", t)),
                            None => (max_score - 1.0, "no threshold stated: the matrix's own maximum minus 1.0 bit".to_string()),
                        };
                        pwm_notes.push(format!(
                            "motif '{}': {} position(s), {}; background {}; {}",
                            name,
                            columns.len(),
                            norm_note,
                            if background.is_some() { "from the input" } else { "uniform 0.25 (default — the input states none)" },
                            rule
                        ));
                        let width = columns.len();
                        for (strand, text) in [(Strand::Forward, &chars), (Strand::Reverse, &rc_chars)] {
                            if text.len() < width {
                                continue;
                            }
                            for i in 0..=(text.len() - width) {
                                let win = &text[i..i + width];
                                let mut score = 0.0f64;
                                let mut poisoned = false;
                                for (j, &wc) in win.iter().enumerate() {
                                    let b = match wc {
                                        'A' => 0,
                                        'C' => 1,
                                        'G' => 2,
                                        'T' | 'U' => 3,
                                        _ => {
                                            poisoned = true;
                                            break;
                                        }
                                    };
                                    score += columns[j][b];
                                }
                                if poisoned {
                                    windows_skipped += 1;
                                    continue;
                                }
                                if score >= threshold_used && score.is_finite() {
                                    let (start, end) = match strand {
                                        Strand::Reverse => (len - i - width + 1, len - i),
                                        _ => (i + 1, i + width),
                                    };
                                    motifs.push(MotifMatch {
                                        motif_id: format!("motif_{}_{}", motif_no, motifs.len() + 1),
                                        motif_name: name.clone(),
                                        pattern: format!("PWM ({} position(s))", width),
                                        start,
                                        end,
                                        strand,
                                        score,
                                        p_value: None,
                                        matched_sequence: win.iter().collect(),
                                        mismatches: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let basis = format!(
        "both strands searched; coordinates 1-based INCLUSIVE on the FORWARD strand, counted in the sequence after whitespace was removed (a reverse-strand match reports the forward window it covers; matched_sequence reads 5'->3' on the match's own strand); consensus motifs scan every window through the IUPAC code (U read as T) and report their mismatch count — a letter of the sequence that is itself an ambiguity code counts as a mismatch at that position, never as a match; matrix motifs score log2(p/background) per column; matrix background {}; thresholds {}; matrix windows holding a letter outside A C G T were skipped and counted on both strands ({}, never asserted over); {}",
        if background.is_some() { "from the input" } else { "uniform 0.25 (default — the input states none)" },
        if pwm_notes.is_empty() { "n/a (no matrix motifs)".to_string() } else { pwm_notes.join("; ") },
        if windows_skipped > 0 { format!("{} window(s)", windows_skipped) } else { "none skipped".to_string() },
        if unknown_letters.is_empty() { "every letter of the sequence is inside the nucleocode".to_string() } else { format!("letters outside the nucleocode, counted: {:?}", unknown_letters) },
    );
    Ok(MotifResult {
        sequence_id: format!("seq_{}", generate_graph_id()),
        total_matches: motifs.len(),
        motifs,
        basis,
        unknown_letters,
        windows_skipped,
        skipped_motifs,
    })
}

#[allow(unused_variables)]
async fn predict_structure(
    _sequence: &SequenceData,
    method: StructurePredictionMethod,
) -> Result<StructurePrediction, String> {
    // HONESTY (audit D6): the original body below returns a canned example; it is kept in place but UNREACHABLE — the arm FAILS instead of presenting canned output as a result.
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): the unreachable canned example body (fabricated gene / structure with confidence values) is deleted — git history keeps it.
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
            "metadata": {"container_type": "ModalityGraph", "modality": "Dna", "created_at": now,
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
        "graph_id": new_id, "sequence_info": graph.sequence_info, "metadata": graph.metadata, "nodes": graph.nodes, "edges": graph.edges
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
/// `site` names the judge site in the capture row (2026-12-19: every site was logged under the one name `dna:relation_judge`, so the sites could not be told
/// apart) and `max_tokens` is the reply's room (a vote needs a few; a relation proposal needs its budget).
async fn ask_model(site: &str, prompt: String, max_tokens: usize) -> Result<String, String> {
    let path = std::env::var("OZONE_PROMPT_PIPELINE_PATH").map_err(|_| "OZONE_PROMPT_PIPELINE_PATH is not set".to_string())?;
    let input = serde_json::json!({ "action": "Prompt", "call_site": site, "prompt": prompt, "max_tokens": max_tokens, "temperature": 0.0 }).to_string();
    let id = format!("dna-judge-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let output = tokio::task::spawn_blocking(move || std::process::Command::new(&path).arg("--input").arg(&input).arg("--execution-id").arg(&id).output())
        .await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    if !output.status.success() { return Err("the prompt pipeline failed".to_string()); }
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    value.get("response").and_then(|x| x.as_str()).map(String::from).ok_or_else(|| "no response".to_string())
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored DNA graph. The structural `CreateGraph` committed the graph without its judged relations and kept its
/// own input beside the graph (shared/graph_enrich.rs). This pass reads that input, builds the graph again with the judge on, and merges it into the stored one under the
/// same id. Nothing is committed on the way; the kept input leaves only when the pass was written. With `judge: false` the stored graph is returned as it is.
async fn enrich_graph(graph_id: u64, judge: bool) -> Result<(&'static str, DNAResult), String> {
    let pending = graph_enrich::read_pending("dna", graph_id)?;
    if !judge {
        return Ok(("EnrichGraph", DNAResult::Graph(get_graph(graph_id).await?)));
    }
    let DNAAction::CreateGraph { analysis, project_id, graph_name, .. } = serde_json::from_value::<DNAAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a DNAAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let built = create_graph(analysis, project_id, graph_name, true).await;
    graph_enrich::set_replaying(false);
    let graph = built?;
    let rebuilt = serde_json::to_value(&graph).map_err(|e| e.to_string())?;
    // 2026-12-19: this build writes no file of its own, so there is no provisional file to remove. (`finish` would remove `graphs/dna_<the build's fresh id>.json` when one exists,
    // and this crate's ids fall in the same range as container ids: another graph's stored file.) The nodes carry no path, so they line up by id under any build id.
    graph_enrich::finish_at(&graph_enrich::graph_path("dna", graph_id), graph_id, None, &rebuilt, |q| async move { zsei_query(q).await }).await?;
    if let Err(e) = graph_enrich::drop_pending("dna", graph_id) {
        eprintln!("graph_enrich: {e}");
    }
    Ok(("EnrichGraph", DNAResult::Graph(get_graph(graph_id).await?)))
}

/// (2026-12-19) The nomination's reach for regulation: a promoter / enhancer is nominated with the nearest gene downstream of it on its strand whatever the distance, and
/// with every further gene downstream within this many bp. It is how far a RULE looks for candidates, not a claim: the judge decides each one with the distance shown.
const REGULATION_REACH_BP: usize = 50_000;

async fn create_graph(
    analysis: DNAAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
    run_judge: bool,
) -> Result<DNAGraph, String> {
    // every supplied item with no typed node is kept in the graph (2026-12-14: these stayed only in the analysis)
    supplied_records::typed(&[("motifs", "Motif"), ("domains", "Domain")]);
    let supplied = supplied_records::records(&analysis, &["statistics", "metadata", "sequence", "sequence_id", "motifs", "domains", "quality_scores"]);
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;
    // ── NOMINATIONS (2026-12-19; operator: the judge is not for one relation, and nothing a rule derived is written as settled without saying whether it was judged) ──
    // A rule NOMINATES; a strength-N yes/no that sees the evidence decides. Each nomination is collected in BOTH passes, so the two builds line up: the structural pass
    // writes it on the node it comes from as pending (`pending_judgements`), the judged pass asks it and writes the verdict. A YES on a relation the rules do not
    // write makes the edge (or, for a transcript, the node); a NO keeps what the rule wrote, with the verdict beside it, and a row in the review store.
    struct Nom { from: u64, to: u64, site: &'static str, nominated_by: String, question: String, kind: u8, edges: Vec<u64> }
    // kind: 1 = regulation (from regulates to; the inverse edge is written with it) · 2 = similar (from, to) · 3 = a transcript of gene `from` over the exon nodes in `edges`
    //       · 4 = a verdict on the structural edges listed in `edges` (the rule wrote them; they stay whatever the verdict)
    let mut nominations: Vec<Nom> = Vec::new();
    let nid = |nodes: &Vec<DNAGraphNode>, kind: DNANodeType, start: usize, end: usize| nodes.iter().find(|n| n.node_type == kind && n.position.as_ref().map_or(false, |p| p.start == start && p.end == end)).map(|n| n.node_id);
    let gene_name = |g: &Gene| g.symbol.clone().unwrap_or_else(|| g.gene_id.clone());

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
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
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
                // positions are on the REFERENCE: a variant covers its REF letters, whatever its alternate is (was the alternate's length:
                // a long insertion then "contained" its neighbours)
                end: variant.position + variant.reference.len().max(1) - 1,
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

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): ORFs and their TRANSLATIONS — each `analysis.orfs` entry becomes an ORF node (span, strand, frame, codons) and, when its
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

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): INTERVAL relationships between positioned nodes (coordinates inclusive, `SequencePosition`), derived only from start/end: `ContainedBy` (A lies inside B, not identical), `Overlaps` (partial overlap, neither contains the other), `AdjacentTo` (A ends at B.start − 1). The Sequence root is excluded. Sweep over start-sorted nodes with an early break, so cost follows the overlaps, not n². Functional relations (TranscribesTo, RegulatedBy, UpstreamOf …) need annotation products and stay in the triage (K16).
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

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): SEQUENCE-ORDER relations from position + strand. `UpstreamOf` (A → B) / `DownstreamOf` (B → A) between CONSECUTIVE Gene nodes on the same strand, in transcription direction (Forward: lower start is upstream; Reverse: higher start is upstream; Unknown strand: no relation). `SplicedTo` between CONSECUTIVE Exon nodes lying inside the same Gene, in the gene's transcription direction. Positions are the measured intervals; nothing else is inferred (TranscribesTo/TranslatesTo/RegulatedBy need annotation products and stay in the triage).
    {
        let push = |edges: &mut Vec<DNAGraphEdge>, a: u64, b: u64, t: DNAEdgeType| { let id = edges.len() as u64 + 1; edges.push(DNAGraphEdge { edge_id: id, from_node: a, to_node: b, edge_type: t, weight: 1.0, properties: HashMap::new() }); };
        // (2026-12-19: the tuple carries the gene's place in `analysis.genes`, so a nomination can quote the gene itself)
        let genes: Vec<(u64, usize, usize, Strand, usize)> = nodes.iter().filter(|n| n.node_type == DNANodeType::Gene).filter_map(|n| n.position.as_ref().map(|p| (n.node_id, p.start, p.end, n.strand.clone().unwrap_or(Strand::Unknown), analysis.genes.iter().position(|g| g.start == p.start && g.end == p.end).unwrap_or(usize::MAX)))).collect();
        for st in [Strand::Forward, Strand::Reverse] {
            let mut g: Vec<&(u64, usize, usize, Strand, usize)> = genes.iter().filter(|x| x.3 == st).collect(); g.sort_by_key(|x| (x.1, x.2));
            if st == Strand::Reverse { g.reverse(); }                                // transcription order: highest start first
            for w in g.windows(2) {
                let up = edges.len() as u64 + 1; push(&mut edges, w[0].0, w[1].0, DNAEdgeType::UpstreamOf);
                let down = edges.len() as u64 + 1; push(&mut edges, w[1].0, w[0].0, DNAEdgeType::DownstreamOf);
                // (2026-12-19) "upstream" is the rule's reading of "consecutive genes in transcription direction": a claim, so it is judged
                if let (Some(ga), Some(gb)) = (analysis.genes.get(w[0].4), analysis.genes.get(w[1].4)) {
                    nominations.push(Nom { from: w[0].0, to: w[1].0, site: "dna:upstream_of", nominated_by: "consecutive genes on one strand, read in transcription direction".to_string(), question: format!("On the {:?} strand of sequence {} ({} bp), gene {} ({}-{}, product {:?}) and gene {} ({}-{}, product {:?}) are consecutive genes: no other annotated gene lies between them, and they are {} bp apart.\nIs the first gene UPSTREAM of the second (before it, in transcription direction on that strand)?", st, analysis.sequence_id, analysis.length, gene_name(ga), ga.start, ga.end, ga.product, gene_name(gb), gb.start, gb.end, gb.product, if st == Strand::Reverse { ga.start.saturating_sub(gb.end) } else { gb.start.saturating_sub(ga.end) }), kind: 4, edges: vec![up, down] });
                }
            }
        }
        let exons: Vec<(u64, usize, usize)> = nodes.iter().filter(|n| n.node_type == DNANodeType::Exon).filter_map(|n| n.position.as_ref().map(|p| (n.node_id, p.start, p.end))).collect();
        for ge in &genes {
            let mut ex: Vec<&(u64, usize, usize)> = exons.iter().filter(|x| x.1 >= ge.1 && x.2 <= ge.2).collect(); ex.sort_by_key(|x| (x.1, x.2));
            if ge.3 == Strand::Reverse { ex.reverse(); } else if ge.3 == Strand::Unknown { continue; }
            let mut signals: Vec<(&str, usize, usize)> = Vec::new();   // (2026-12-19) what each intron between two consecutive exons shows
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
                // (2026-12-19) "spliced" is the rule's reading of "consecutive exons of one gene": a claim, so it is judged, with the intron's own splice signals as evidence
                if let Some(gene) = analysis.genes.get(ge.4) {
                    let label = |nid: u64| nodes.iter().find(|n| n.node_id == nid).map(|n| n.label.clone()).unwrap_or_default();
                    nominations.push(Nom { from: w[0].0, to: w[1].0, site: "dna:spliced_to", nominated_by: "consecutive exons of one gene, read in transcription direction".to_string(), question: format!("Two exons of the gene {} ({}, {:?} strand), consecutive in transcription order: {} ({}-{}) then {} ({}-{}). The intron between them ({}-{}) has the splice signals: {}.\nAre these two exons SPLICED TOGETHER in this gene's transcript (the intron between them is removed)?", gene_name(gene), gene.gene_id, ge.3, label(a.0), a.1, a.2, label(b.0), b.1, b.2, i0, i1, sig), kind: 4, edges: vec![id] });
                }
                signals.push((sig, i0, i1));
            }
            // (2026-12-19, the gap this build recorded: "TranscribesTo stays unwritten: there are no transcript nodes without splice evidence"): a gene with two or more exons on a known
            // strand is nominated as ONE transcript over its exons in transcription order, with the introns' splice signals as evidence. A judged YES makes the Transcript node.
            if ex.len() >= 2 {
                if let Some(gene) = analysis.genes.get(ge.4) {
                    let label = |nid: u64| nodes.iter().find(|n| n.node_id == nid).map(|n| n.label.clone()).unwrap_or_default();
                    let listed: Vec<String> = ex.iter().map(|x| format!("{} ({}-{})", label(x.0), x.1, x.2)).collect();
                    let said: Vec<String> = signals.iter().map(|(s, i0, i1)| format!("{s} (intron {i0}-{i1})")).collect();
                    nominations.push(Nom { from: ge.0, to: ge.0, site: "dna:transcript", nominated_by: "a gene with two or more exons on a known strand, in transcription order".to_string(), question: format!("The gene {} ({}-{}, {:?} strand, product {:?}) has {} exons, in transcription order: {}. The introns between consecutive exons carry the splice signals: {}.\nIs this gene's exon set ONE transcript (one RNA made by splicing these exons in this order)?", gene_name(gene), gene.start, gene.end, ge.3, gene.product, listed.len(), listed.join(", "), said.join("; ")), kind: 3, edges: ex.iter().map(|x| x.0).collect() });
                }
            }
        }
    }

    if let Err(e) = supplied_records::draw(&mut nodes, &mut edges, None, &supplied) {
        eprintln!("create_graph: supplied records not drawn: {e}");
    }
    let nodes_len = nodes.len();
    let edge_count = edges.len();
    // JUDGED RELATIONS (2026-12-03; widened 2026-12-19). Regulates (+ its inverse RegulatedBy): a promoter / enhancer is nominated with the nearest gene that starts downstream
    // of it on its strand, AND with every further gene downstream within REGULATION_REACH_BP (until now it was the nearest one only: an element acting on the second-nearest
    // gene could not be found). SimilarTo: a gene with every other gene whose shared 8-mer fraction (Jaccard) is at least half of its best partner's (until now: the best
    // partner only, so a gene with several paralogs was asked about one). Both go through the nominations list; nothing is written here.
    for f in analysis.features.iter().filter(|f| matches!(f.feature_type, FeatureType::Promoter | FeatureType::Enhancer)) {
        let Some(a) = nid(&nodes, DNANodeType::Feature, f.start, f.end) else { continue };
        let mut downstream: Vec<(usize, usize)> = analysis.genes.iter().enumerate().filter(|(_, g)| match f.strand { Strand::Reverse => g.end <= f.start, _ => g.start >= f.end })
            .map(|(k, g)| (match f.strand { Strand::Reverse => f.start - g.end, _ => g.start - f.end }, k)).collect();
        downstream.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| analysis.genes[x.1].gene_id.cmp(&analysis.genes[y.1].gene_id)));
        for (rank, (distance, k)) in downstream.iter().enumerate() {
            if rank > 0 && *distance > REGULATION_REACH_BP { break; }   // sorted by distance: every one further is beyond the reach
            let g = &analysis.genes[*k];
            let Some(b) = nid(&nodes, DNANodeType::Gene, g.start, g.end) else { continue };
            let (site, by, which) = if rank == 0 { ("dna:regulates", "the nearest gene downstream on the strand", "The nearest gene downstream of it on that strand is") } else { ("dna:regulates_within_reach", "a gene downstream on the strand within 50,000 bp (the nomination's reach)", "A gene downstream of it on that strand, within 50,000 bp, is") };
            nominations.push(Nom { from: a, to: b, site, nominated_by: by.to_string(), question: format!(
                "A {:?} annotated at {}-{} ({:?} strand) on sequence {} ({} bp). {} {} ({:?}, {}-{}), {} bp away. Product: {:?}.\nDoes this element regulate that gene?",
                f.feature_type, f.start, f.end, f.strand, analysis.sequence_id, analysis.length, which, gene_name(g), g.biotype, g.start, g.end, distance, g.product), kind: 1, edges: vec![] });
        }
    }
    let kmers: Vec<(usize, std::collections::HashSet<&[u8]>)> = analysis.genes.iter().enumerate().filter_map(|(k, g)| {
        let seq = analysis.sequence.as_bytes().get(g.start.checked_sub(1)?..g.end)?;
        (seq.len() >= 8).then(|| (k, seq.windows(8).collect()))
    }).collect();
    let mut asked: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    for (a, ka) in &kmers {
        let shares: Vec<(f64, usize)> = kmers.iter().filter(|(b, _)| b != a).map(|(b, kb)| { let shared = ka.intersection(kb).count(); (shared as f64 / (ka.len() + kb.len() - shared).max(1) as f64, *b) }).collect();
        let Some((best, _)) = shares.iter().max_by(|x, y| x.0.total_cmp(&y.0)) else { continue };
        for (score, b) in shares.iter().filter(|(s, _)| *s > 0.0 && *s >= best / 2.0) {
            if !asked.insert(((*a).min(*b), (*a).max(*b))) { continue; }
            let (x, y) = (&analysis.genes[*a], &analysis.genes[*b]);
            let (Some(an), Some(bn)) = (nid(&nodes, DNANodeType::Gene, x.start, x.end), nid(&nodes, DNANodeType::Gene, y.start, y.end)) else { continue };
            nominations.push(Nom { from: an, to: bn, site: "dna:similar", nominated_by: "a shared 8-mer fraction (Jaccard) of at least half of the gene's best partner's".to_string(), question: format!(
                "Gene {} (product {:?}, {} bp) and gene {} (product {:?}, {} bp) share {:.1}% of their distinct 8-mers (Jaccard).\nAre these two genes similar sequences (as opposed to sharing only short or repetitive stretches)?",
                gene_name(x), x.product, x.end - x.start + 1, gene_name(y), y.product, y.end - y.start + 1, score * 100.0), kind: 2, edges: vec![] });
        }
    }
    // (2026-12-19) What becomes of each nomination. The structural pass lists every one on the node it comes from as pending. The judged pass asks every one (independent votes
    // wait side by side, shared/judge.rs) and writes the verdict: a YES makes the relation the rules do not write; a NO keeps what the rule wrote, with the verdict beside it.
    let asks: Vec<judge::Nomination> = nominations.iter().enumerate().map(|(i, n)| judge::Nomination { id: i as u64, site: n.site, nominated_by: n.nominated_by.clone(), question: n.question.clone() }).collect();
    let mut next_node = nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
    let mut next_edge = edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
    if !run_judge {
        for n in &nominations {
            let Some(node) = nodes.iter_mut().find(|x| x.node_id == n.from) else { continue };
            let list = node.properties.entry("pending_judgements".to_string()).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(items) = list { items.push(serde_json::json!({ "judgement_site": n.site, "nominated_by": n.nominated_by, "question": n.question })); }
        }
    } else {
        let ask = |site: &str, p: String| { let site = site.to_string(); async move { ask_model(&site, p, 20).await } };
        let mut refused: HashMap<u64, Vec<Value>> = HashMap::new();
        for (i, record, yes) in judge::judge_nominations(&asks, ask).await {
            let Some(n) = nominations.get(i as usize) else { continue };
            if !yes {
                judge::record_unresolved(n.site, &format!("{} -> {} ({})", n.from, n.to, n.nominated_by), &n.question);
                refused.entry(n.from).or_default().push(record.clone());
                if n.kind == 4 { for id in &n.edges { if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *id) { e.properties.insert("judged".to_string(), Value::from(false)); e.properties.insert("judgement".to_string(), record.clone()); } } }
                continue;
            }
            let marked = |record: &Value| { let mut p = HashMap::new(); p.insert("judged".to_string(), Value::from(true)); p.insert("judgement".to_string(), record.clone()); p };
            match n.kind {
                1 => {
                    edges.push(DNAGraphEdge { edge_id: next_edge, from_node: n.from, to_node: n.to, edge_type: DNAEdgeType::Regulates, weight: 1.0, properties: marked(&record) });
                    edges.push(DNAGraphEdge { edge_id: next_edge + 1, from_node: n.to, to_node: n.from, edge_type: DNAEdgeType::RegulatedBy, weight: 1.0, properties: marked(&record) });
                    next_edge += 2;
                }
                2 => { edges.push(DNAGraphEdge { edge_id: next_edge, from_node: n.from, to_node: n.to, edge_type: DNAEdgeType::SimilarTo, weight: 1.0, properties: marked(&record) }); next_edge += 1; }
                3 => {
                    // a judged transcript: numbered after every structural node (the structural build is complete before this block), so the two builds line up
                    let Some(gene) = nodes.iter().find(|x| x.node_id == n.from) else { continue };
                    let (label, position, strand) = (gene.label.clone(), gene.position.clone(), gene.strand.clone());
                    let exons: Vec<String> = n.edges.iter().filter_map(|id| nodes.iter().find(|x| x.node_id == *id).map(|x| x.label.clone())).collect();
                    let tid = next_node; next_node += 1;
                    nodes.push(DNAGraphNode { node_id: tid, node_type: DNANodeType::Transcript, label: format!("transcript of {label}"), content: format!("{} exons spliced in transcription order: {}", exons.len(), exons.join(", ")), position, strand, properties: { let mut p = marked(&record); p.insert("exons".to_string(), serde_json::json!(n.edges)); p }, annotations: vec![] });
                    edges.push(DNAGraphEdge { edge_id: next_edge, from_node: n.from, to_node: tid, edge_type: DNAEdgeType::TranscribesTo, weight: 1.0, properties: marked(&record) }); next_edge += 1;
                    for x in &n.edges { edges.push(DNAGraphEdge { edge_id: next_edge, from_node: tid, to_node: *x, edge_type: DNAEdgeType::Contains, weight: 1.0, properties: { let mut p = HashMap::new(); p.insert("basis".to_string(), Value::from("an exon of the judged transcript")); p } }); next_edge += 1; }
                }
                _ => { for id in &n.edges { if let Some(e) = edges.iter_mut().find(|e| e.edge_id == *id) { e.properties.insert("judged".to_string(), Value::from(true)); e.properties.insert("judgement".to_string(), record.clone()); } } }
            }
        }
        for (from, list) in refused { if let Some(node) = nodes.iter_mut().find(|x| x.node_id == from) { node.properties.insert("refused_judgements".to_string(), Value::Array(list)); } }
    }

    // 2026-12-19: THE WHOLE GRAPH'S SEMANTIC RELATIONS. Every executor-template crate asks the model for typed relations over its nodes and votes each one (HOOK 2).
    // This crate never had it: no model ever saw this graph whole, and only the relations the rules write existed. Now every node is shown (in windows sized to
    // the reading model), each proposal is checked against the node ids and voted, a refused or untypable one is kept for review, and a confirmed one is an
    // edge with its evidence. Structural pass: none are asked.
    let mut proposed: Vec<(u64, u64, DNAEdgeType, String)> = Vec::new();
    if run_judge { proposed = infer_semantic_relationships_validated(&nodes).await; }
    for (from, to, edge_type, evidence) in proposed {
        if edges.iter().any(|e| e.from_node == from && e.to_node == to && e.edge_type == edge_type) {
            judge::record_unresolved("dna:proposed_relation", &format!("{from} -> {to} {edge_type:?} (a rule already wrote it)"), &evidence);
            continue;
        }
        let mut properties = HashMap::new();
        properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (dna:proposed_relation)"));
        properties.insert("judged".to_string(), Value::from(true));
        properties.insert("evidence".to_string(), Value::from(evidence));
        edges.push(DNAGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type, weight: 1.0, properties });
        next_edge += 1;
    }

    // the counts say what the graph holds after the additions above
    let nodes_len = nodes.len();
    let edge_count = edges.len();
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
            // 2026-12-19 (master prompt 0.13 B): true only of a build that judged (the structural pass says of itself that no judgement was asked; the judged pass's merge writes its value)
            semantic_enriched: run_judge,
            cross_modal_links: 0,
            persist_error: None,
        },
        created_at: now.clone(),
        updated_at: now,
    })
}

/// The edge types the model may name for a proposed relation, by the names the graph stores; any other name is no edge (the proposal is kept for review).
fn map_dna_edge_str(s: &str) -> Option<DNAEdgeType> {
    Some(match s.trim() {
        "Contains" => DNAEdgeType::Contains,
        "ContainedBy" => DNAEdgeType::ContainedBy,
        "Overlaps" => DNAEdgeType::Overlaps,
        "AdjacentTo" => DNAEdgeType::AdjacentTo,
        "TranscribesTo" => DNAEdgeType::TranscribesTo,
        "TranslatesTo" => DNAEdgeType::TranslatesTo,
        "RegulatedBy" => DNAEdgeType::RegulatedBy,
        "Regulates" => DNAEdgeType::Regulates,
        "UpstreamOf" => DNAEdgeType::UpstreamOf,
        "DownstreamOf" => DNAEdgeType::DownstreamOf,
        "SplicedTo" => DNAEdgeType::SplicedTo,
        "HomologousTo" => DNAEdgeType::HomologousTo,
        "SimilarTo" => DNAEdgeType::SimilarTo,
        "DescribedBy" => DNAEdgeType::DescribedBy,
        "ImplementedBy" => DNAEdgeType::ImplementedBy,
        _ => return None,
    })
}

/// (2026-12-19) One window of the graph: the model proposes typed relations among the nodes shown; each is checked against the ids of THAT window (`from`, `to` must be
/// ids shown, never invented), the relation against the ZSEI names and the edge type against this graph's. Every proposal is either an edge to vote on or a row for review.
async fn infer_semantic_relationships_window(nodes: &[DNAGraphNode]) -> Vec<(u64, u64, DNAEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({ "node_id": n.node_id, "type": format!("{:?}", n.node_type), "label": n.label, "content": n.content, "position": n.position.as_ref().map(|p| format!("{}-{}", p.start, p.end)), "strand": n.strand.as_ref().map(|s| format!("{s:?}")) })).collect();
    let prompt = format!(r#"Identify the semantic relationships between these nodes of a DNA graph (a sequence with its genes, exons, features, variants, ORFs, proteins, transcripts, and supplied records kept as nodes).

Nodes: {}

Edge types this graph holds: Contains, ContainedBy, Overlaps, AdjacentTo, TranscribesTo, TranslatesTo, RegulatedBy, Regulates, UpstreamOf, DownstreamOf, SplicedTo, HomologousTo, SimilarTo, DescribedBy, ImplementedBy

Give each item "edge_type" (one of those names), "relation" (one of: {}), "reason" (a short reason) and "evidence" (what in the two nodes' own content states it). Propose a relationship only where the nodes' own content supports it. A relation the coordinates alone give (Contains, ContainedBy, Overlaps, AdjacentTo, UpstreamOf, DownstreamOf, SplicedTo) is already written by the rules and is of no interest; one the coordinates cannot give is: a variant that lies in a gene and changes what it encodes, a feature inside a gene's range that acts on it, genes of one family, a protein and the gene that encodes it.

Return ONLY a valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "short reason"}}]"#,
        serde_json::to_string_pretty(&node_list).unwrap_or_default(),
        semantic_relations::ZSEI_RELATIONS.join(", "));
    let raw = match ask_model("dna:proposed_relation", prompt, semantic_relations::reply_budget_tokens()).await {
        Ok(raw) => raw,
        Err(e) => { eprintln!("dna semantic relations: the proposal call failed, so this window proposed nothing: {e}"); return vec![]; }
    };
    let items: Vec<serde_json::Value> = serde_json::from_str(&llm_review::extract_reviewed(&raw, '[', ']', "[]", env!("CARGO_PKG_NAME"))).unwrap_or_default();
    let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
    let proposal = serde_json::json!({ "relations": items.iter().map(|v| serde_json::json!({
        "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
        "relation": v["relation"].as_str().unwrap_or(""),
        "evidence": v["evidence"].as_str().unwrap_or(""),
    })).collect::<Vec<_>>() });
    let validated = semantic_relations::validate_structural(&proposal, &ids);
    let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter().map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone()))).collect();
    let mut edges: Vec<(u64, u64, DNAEdgeType, String)> = Vec::new();
    for v in &items {
        let shown = v.to_string();
        let (Some(from), Some(to)) = (v["from_node_id"].as_u64(), v["to_node_id"].as_u64()) else {
            judge::record_unresolved("dna:proposed_relation", &shown, "a node id that is not a number, so no node of this window");
            continue;
        };
        let label = v["relation"].as_str().unwrap_or("").trim().to_string();
        if !accepted.contains(&(from.to_string(), to.to_string(), label)) {
            judge::record_unresolved("dna:proposed_relation", &shown, "not accepted by the structural check: a node id not shown in this window, a pair of one node with itself, or a relation name with no ZSEI mapping");
            continue;
        }
        match map_dna_edge_str(v["edge_type"].as_str().unwrap_or("")) {
            Some(edge_type) => edges.push((from, to, edge_type, v["reason"].as_str().unwrap_or("").to_string())),
            None => judge::record_unresolved("dna:proposed_relation", &shown, "an edge_type this graph does not hold"),
        }
    }
    edges
}

/// (2026-12-19) The whole graph, in windows that each fit the reading model (every node is in at least one); each proposal is then voted, and a refused one is kept for
/// review in the store the host's meta loop reads. Returns the confirmed ones `(from, to, edge type, reason)`.
async fn infer_semantic_relationships_validated(nodes: &[DNAGraphNode]) -> Vec<(u64, u64, DNAEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let mut all: Vec<(u64, u64, DNAEdgeType, String)> = Vec::new();
    for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
        for e in infer_semantic_relationships_window(&nodes[a..b]).await {
            if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1 && x.2 == e.2) { all.push(e); }
        }
    }
    let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {} ({})", n.node_type, n.label, n.content));
    let (kept, refused) = judge::vote_relations("dna:proposed_relation", all, describe, |p: String| async move { ask_model("dna:proposed_relation", p, 20).await }).await;
    for (what, why) in refused { judge::record_unresolved("dna:proposed_relation", &what, &why); }
    kept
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
        name: name.clone(), // cloned: `sequence_info` below still reads `name`
        modality: MODALITY.to_string(),
        project_id,
        // read back what the sidecar stored; a graph persisted before the sequence info was stored keeps what can be READ (its name, the furthest
        // node end) and an unstated type — never an invented "unknown"/DNA/0
        sequence_info: sidecar.get("sequence_info").and_then(|v| serde_json::from_value::<SequenceInfo>(v.clone()).ok()).unwrap_or_else(|| SequenceInfo {
            sequence_id: name.clone(),
            length: nodes.iter().filter_map(|n| n.position.as_ref().map(|p| p.end)).max().unwrap_or(0),
            sequence_type: SequenceType::Unknown,
            organism: None,
            assembly: None,
        }),
        metadata: sidecar.get("metadata").and_then(|v| serde_json::from_value::<GraphMetadata>(v.clone()).ok()).unwrap_or_else(|| GraphMetadata { node_count: nodes.len(), edge_count: edges.len(), ..Default::default() }),
        nodes,
        edges,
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

/// 2026-12-30 (C2, ZCode's plan of 2026-12-12 "7 gen-1 honest zeros made real"): the semantic hook, built. It had answered "not built" since 2026-11-27 (and before the 2026-10-12
/// audit it returned invented counts). `OnGraphCreated` and `OnInferRelationships` run the voted inference this crate's graph build already has (`infer_semantic_relationships_validated`:
/// every node, in windows sized to the reading model, each proposal checked against the node ids and voted, a refused one kept for review) over the STORED graph and append the
/// confirmed edges to the file; a repeat adds nothing twice. `OnEdgeCompletion` drops the edges whose ends are no nodes. `OnCrossModalityLink` carries no target graph in this crate's
/// hook, so there is nothing for it to write (`LinkToModality`, which names both graphs, writes the link): it says so and succeeds at nothing. Never a success with no work.
async fn trigger_semantic_hook(
    graph_id: u64,
    hook_type: ZSEIHookType,
    _options: HookOptions,
) -> Result<HookResult, String> {
    let start_time = std::time::Instant::now();

    let graph = get_graph(graph_id).await?;
    let nodes_processed = graph.nodes.len();
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let path = std::path::Path::new(&dir).join(format!("graphs/dna_{}.json", graph_id));
    let mut edges_added = 0usize;
    let mut errors: Vec<String> = Vec::new();
    match hook_type {
        ZSEIHookType::OnGraphCreated | ZSEIHookType::OnInferRelationships => {
            // the long step (every node, in windows, each proposal voted): nothing is written while it runs
            let confirmed = infer_semantic_relationships_validated(&graph.nodes).await;
            let new_edges: Vec<stored_edges::NewEdge> = confirmed
                .into_iter()
                .map(|(from, to, edge_type, evidence)| {
                    let mut properties = serde_json::Map::new();
                    properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (dna:proposed_relation), by the hook OnInferRelationships"));
                    properties.insert("judged".to_string(), Value::from(true));
                    properties.insert("evidence".to_string(), Value::from(evidence));
                    stored_edges::NewEdge { from, to, edge_type: serde_json::to_value(&edge_type).unwrap_or(Value::Null), properties }
                })
                .collect();
            // the file is read again at the write: a judged pass or an update that wrote it while the votes ran is kept
            match stored_edges::append_edges(&path, new_edges, true) {
                Ok(n) => edges_added = n,
                Err(e) => errors.push(e),
            }
        }
        ZSEIHookType::OnEdgeCompletion => {
            if let Err(e) = stored_edges::drop_dangling_edges(&path) {
                errors.push(e);
            }
        }
        ZSEIHookType::OnCrossModalityLink => {
            errors.push("OnCrossModalityLink names no target graph in this crate's hook: the link is written by LinkToModality, which names both graphs (nothing was done here)".to_string());
        }
    }

    Ok(HookResult {
        hook_type,
        success: errors.is_empty(),
        nodes_processed,
        edges_added,
        annotations_added: 0,
        processing_time_ms: start_time.elapsed().as_millis() as u64,
        errors,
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
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("dna", source_graph::record_starts, judge::confirm_blocking) {
        return;
    }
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
    graph_enrich::remember_input(&input_json); // 2026-12-18: the creation's own input is kept for the judged pass of its graph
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
        // real positions (2..4 and 6..8 on the forward strand, 1-based inclusive — the file's convention, restored
        // 2026-12-12) — not the canned 10..20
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

    // ---- 2026-12-11: tests for the real FindMotifs database consultation and the AnalyzeSequence statistics ----
    // Every expected number below is derived by hand in the comments.

    #[tokio::test]
    async fn iupac_consensus_searched_on_both_strands_with_positions() {
        // "GATTAAC" (len 7): its reverse complement is "GTTAATC" (G←C, T←A, T←A, A←T, A←T, T←A, C←G). The consensus
        // "AAT" occurs only on the reverse strand — in "GTTAATC" at rc offset 3, i.e. forward 2..4, 1-based inclusive
        // (start = 7−3−3+1, end = 7−3); the consensus "GAT" occurs only on the forward strand at 1..3 (the rc text has
        // no GAT, and the forward text no exact AAT).
        let db = r#"{"motifs":[{"name":"aat","consensus":"AAT"},{"name":"gat","consensus":"GAT"}]}"#.to_string();
        let r = find_motifs(&SequenceData::Raw("GATTAAC".into()), Some(db), &[]).await.unwrap();
        assert_eq!(r.total_matches, 2);
        let rev = r.motifs.iter().find(|m| m.motif_name == "aat").unwrap();
        assert_eq!((rev.start, rev.end), (2, 4)); // 1-based inclusive on the forward strand
        assert!(matches!(rev.strand, Strand::Reverse));
        assert_eq!(rev.matched_sequence, "AAT"); // as read 5'→3' on the reverse strand
        assert_eq!(rev.mismatches, Some(0));
        assert_eq!(rev.pattern, "AAT");
        let fwd = r.motifs.iter().find(|m| m.motif_name == "gat").unwrap();
        assert_eq!((fwd.start, fwd.end), (1, 3));
        assert!(matches!(fwd.strand, Strand::Forward));
        assert_eq!(fwd.matched_sequence, "GAT");
        assert!(r.unknown_letters.is_empty());
        assert_eq!(r.windows_skipped, 0);
        // custom_patterns are scanned by the same IUPAC definition (no allowance stated → exact):
        // "GTY" (G, T, {C,T}) matches "GTT" at 2..4 of "CGTT", 1-based inclusive (rc "AACG" has no GTY)
        let rc = find_motifs(&SequenceData::Raw("CGTT".into()), None, &["GTY".to_string()]).await.unwrap();
        let m = rc.motifs.iter().find(|m| m.motif_name == "Pattern 1").unwrap();
        assert_eq!((m.start, m.end), (2, 4));
        assert_eq!(m.matched_sequence, "GTT");
        assert_eq!(m.mismatches, Some(0));
    }

    #[tokio::test]
    async fn mismatch_allowance_reports_each_matchs_mismatch_count() {
        // Consensus "AAT" on "ATTC" (len 4; its reverse complement is "GAAT"):
        // forward windows: "ATT" (A✓ T≠A T✓ → 1 mismatch) and "TTC" (3 mismatches); rc windows: "GAA" (2) and "AAT" (0).
        // allowance 0 (none stated): only the exact reverse-strand "AAT" matches — rc offset 1 → forward 1..3, 1-based inclusive.
        let db0 = r#"{"motifs":[{"name":"aat","consensus":"AAT"}]}"#.to_string();
        let r0 = find_motifs(&SequenceData::Raw("ATTC".into()), Some(db0), &[]).await.unwrap();
        assert_eq!(r0.total_matches, 1);
        assert!(matches!(r0.motifs[0].strand, Strand::Reverse));
        assert_eq!((r0.motifs[0].start, r0.motifs[0].end), (1, 3));
        assert_eq!(r0.motifs[0].mismatches, Some(0));
        // global allowance 1: the forward window "ATT" also matches, with ONE mismatch reported
        // (both matches cover forward 1..3, one per strand — the forward one is scanned first)
        let db1 = r#"{"max_mismatches":1,"motifs":[{"name":"aat","consensus":"AAT"}]}"#.to_string();
        let r1 = find_motifs(&SequenceData::Raw("ATTC".into()), Some(db1), &[]).await.unwrap();
        assert_eq!(r1.total_matches, 2);
        let att = r1.motifs.iter().find(|m| matches!(m.strand, Strand::Forward)).unwrap();
        assert_eq!(att.mismatches, Some(1));
        assert_eq!((att.start, att.end), (1, 3));
        assert_eq!(att.matched_sequence, "ATT");
        // a per-motif allowance overrides a global 0
        let db2 = r#"{"max_mismatches":0,"motifs":[{"name":"aat","consensus":"AAT","max_mismatches":1}]}"#.to_string();
        let r2 = find_motifs(&SequenceData::Raw("ATTC".into()), Some(db2), &[]).await.unwrap();
        assert_eq!(r2.total_matches, 2);
    }

    #[tokio::test]
    async fn pwm_log_odds_scored_by_hand_and_threshold_rules_stated() {
        // Width-1 matrix, columns sum to 1 → used as given; background uniform 0.25 (default, named in the basis).
        // score(A) = log2(0.8/0.25) = log2(3.2) ≈ 1.6781 bit; score(C) = log2(0.4) ≈ −1.3219; score(G) = score(T) = log2(0.2) ≈ −2.3219.
        // No threshold stated → the stated default rule "the matrix's own maximum minus 1.0 bit" → threshold ≈ 0.6781.
        // On "AC": the A window (1.6781 ≥ 0.6781) matches at 1..1, 1-based inclusive; C and the reverse strand (rc "GT") score below it.
        let db = r#"{"motifs":[{"name":"a-rich","matrix":{"A":[0.8],"C":[0.1],"G":[0.05],"T":[0.05]}}]}"#.to_string();
        let r = find_motifs(&SequenceData::Raw("AC".into()), Some(db), &[]).await.unwrap();
        assert_eq!(r.total_matches, 1);
        let m = &r.motifs[0];
        assert_eq!((m.start, m.end), (1, 1));
        assert!(matches!(m.strand, Strand::Forward));
        assert!(m.mismatches.is_none());
        assert!((m.score - 1.678072).abs() < 1e-4, "score was {}", m.score);
        assert!(r.basis.contains("0.25"));
        // a stated threshold of 2.0 beats every real score here — a TRUE zero: the threshold was defined,
        // so this is not the old "0 matches because nothing was consulted" echo
        let db2 = r#"{"motifs":[{"name":"a-rich","matrix":{"A":[0.8],"C":[0.1],"G":[0.05],"T":[0.05]},"threshold":2.0}]}"#.to_string();
        let r2 = find_motifs(&SequenceData::Raw("AC".into()), Some(db2), &[]).await.unwrap();
        assert_eq!(r2.total_matches, 0);
        assert!(r2.basis.contains("stated by the input"));
        // a COUNT matrix (columns not summing to 1) is normalized to frequencies first — stated in the basis:
        // p(A) = 8/11 → score = log2((8/11)/0.25) = log2(2.9091) ≈ 1.5411 ≥ max−1 ≈ 0.5411 → the "A" window matches
        let db3 = r#"{"motifs":[{"name":"counts","matrix":{"A":[8],"C":[1],"G":[1],"T":[1]}}]}"#.to_string();
        let r3 = find_motifs(&SequenceData::Raw("A".into()), Some(db3), &[]).await.unwrap();
        assert_eq!(r3.total_matches, 1);
        assert!(r3.basis.contains("normalized"));
        let s = (8.0f64 / 11.0 / 0.25).log2();
        assert!((r3.motifs[0].score - s).abs() < 1e-9);
    }

    #[tokio::test]
    async fn empty_database_or_empty_sequence_fails_instead_of_zero_matches() {
        // no database and no patterns → an error, not a success with zero matches
        assert!(find_motifs(&SequenceData::Raw("ACGT".into()), None, &[]).await.is_err());
        // empty sequence → an error naming it
        assert!(find_motifs(&SequenceData::Raw("".into()), Some("TATAAT".into()), &[]).await.is_err());
        // empty database string → an error naming it
        assert!(find_motifs(&SequenceData::Raw("ACGT".into()), Some("".into()), &[]).await.is_err());
        // a database whose only motif is unusable is consulted, named, and reported — not fabricated into matches
        let r = find_motifs(&SequenceData::Raw("ACGT".into()), Some("no-such-motif-db-anywhere.json".into()), &[]).await.unwrap();
        assert_eq!(r.total_matches, 0);
        assert!(r.skipped_motifs.iter().any(|s| s.contains("IUPAC")));
    }

    #[tokio::test]
    async fn unknown_sequence_letters_are_named_and_their_windows_skipped() {
        // "ACXGT": X is outside the nucleocode — named once; all three width-3 windows contain X and are skipped on
        // EACH strand (both strands are searched, so 6 windows in all — 2026-12-12: this first expected 3), so
        // "CGT" (which would match 2..4 of "ACGT") has NO match here — reported, not fabricated.
        let r = find_motifs(&SequenceData::Raw("ACXGT".into()), None, &["CGT".to_string()]).await.unwrap();
        assert_eq!(r.unknown_letters.get(&'X'), Some(&1));
        assert_eq!(r.windows_skipped, 6);
        assert_eq!(r.total_matches, 0);
        assert!(r.basis.contains("skipped"));
    }

    #[tokio::test]
    async fn analyze_sequence_acgt_statistics_by_hand() {
        // "ACGT": ssDNA MW = 313.2 + 289.2 + 329.2 + 304.2 = 1235.8 Da (hand-summed);
        // dsDNA per molecule = 617.4 + 618.4 + 618.4 + 617.4 = 2471.6 Da; per base pair = 2471.6 / 4 = 617.9 Da;
        // GC content = 2/4 = 50%; GC skew = (1−1)/(1+1) = 0.0; entropy = 4 uniform letters → −4·(0.25·log2 0.25) = 2.0 bits;
        // skew windows of 2: [1..2] "AC" → (0−1)/1 = −1.0, [3..4] "GT" → (1−0)/1 = +1.0;
        // k-mer k=2: AC, CG, GT — each once;
        // Tm by SantaLucia 1998 NN, worked by hand below.
        let r = analyze_sequence(&SequenceData::Raw("ACGT".into()), SequenceType::DNA, true, true, Some(2), Some(2), None).await.unwrap();
        assert_eq!(r.length, 4);
        assert!((r.statistics.molecular_weight.unwrap() - 1235.8).abs() < 1e-9);
        assert!((r.statistics.molecular_weight_ds_molecule.unwrap() - 2471.6).abs() < 1e-9);
        assert!((r.statistics.molecular_weight_ds_per_bp.unwrap() - 617.9).abs() < 1e-9);
        assert!((r.gc_content.unwrap() - 50.0).abs() < 1e-9);
        assert!(r.statistics.gc_skew.unwrap().abs() < 1e-9);
        assert!((r.statistics.shannon_entropy_bits.unwrap() - 2.0).abs() < 1e-9);
        let wins = r.statistics.gc_skew_windows.unwrap();
        assert_eq!(wins.len(), 2);
        assert_eq!((wins[0].start, wins[0].end), (1, 2));
        assert!((wins[0].gc_skew.unwrap() + 1.0).abs() < 1e-9);
        assert!((wins[1].gc_skew.unwrap() - 1.0).abs() < 1e-9);
        let kc = r.statistics.kmer_counts.unwrap();
        assert_eq!(kc.get("AC"), Some(&1));
        assert_eq!(kc.get("CG"), Some(&1));
        assert_eq!(kc.get("GT"), Some(&1));
        assert_eq!(kc.len(), 3);
        // Tm by hand: steps AC≡GT (−8.4, −22.4), CG (−10.6, −27.2), GT (−8.4, −22.4) → Σ ΔH = −27.4, Σ ΔS = −72.0;
        // terminals A and T are both A·T → +2·(2.3, 4.9) → ΔH = −22.8, ΔS = −62.2; "ACGT" equals its reverse complement
        // → symmetry −1.4 → ΔS = −63.6; salt: 0.368·3·ln(0.05) = −3.3071 → ΔS_eff = −66.9071;
        // concentration (2026-12-12, corrected): "ACGT" is its own reverse complement, so k = dnac1 = 25 nM
        // (Biopython Tm_NN: k = dnac1 for a self-complementary duplex, else dnac1 − dnac2/2; its defaults are
        // 25 nM and 25 nM): 1.987·ln(2.5e-8) = −34.7812 → denominator = −63.6 − 3.3073 − 34.7812 = −101.6885;
        // Tm = 1000·(−22.8)/(−101.6885) − 273.15 = 224.214 − 273.15 = −48.94 °C.
        // (The first version of this test expected −17.95 °C, from a k entered as 5e-5 M — 50 µM, a thousand
        // times the 50 nM its own comment named — and divided by 4 for a self-complementary sequence.)
        let tm = r.statistics.melting_temp.unwrap();
        assert!((tm + 48.94).abs() < 0.2, "tm was {}", tm);
        assert!(r.statistics.melting_temp_method.unwrap().contains("DEFAULT 0.05 M")); // the default is NAMED
        // no complete ORF (≥ 30 aa) in 4 bp → codon usage absent (the reason is in metadata statistic_notes)
        assert!(r.orfs.is_empty());
        assert!(r.statistics.codon_usage.is_none());
    }

    #[tokio::test]
    async fn rna_and_protein_molecular_weights_from_published_residue_masses() {
        // RNA "ACGU": 329.2 + 305.2 + 345.2 + 306.2 = 1285.8 Da (hand-summed); no ds mass (the complement is not carried by the input)
        let rna = analyze_sequence(&SequenceData::Raw("ACGU".into()), SequenceType::RNA, true, false, None, None, None).await.unwrap();
        assert!((rna.statistics.molecular_weight.unwrap() - 1285.8).abs() < 1e-9);
        assert!(rna.statistics.molecular_weight_ds_molecule.is_none());
        // Protein "AGPX": A 71.0788 + G 57.0519 + P 97.1167 = 225.2474, + 18.015 terminal water = 243.2624 Da;
        // X has no residue mass — it is excluded from the sum and NAMED
        let prot = analyze_sequence(&SequenceData::Raw("AGPX".into()), SequenceType::Protein, true, false, None, None, None).await.unwrap();
        assert!((prot.statistics.molecular_weight.unwrap() - 243.2624).abs() < 1e-6);
        assert_eq!(prot.statistics.non_alphabet_letters.get(&'X'), Some(&1));
    }

    #[tokio::test]
    async fn unknown_letters_are_named_and_entropy_includes_them() {
        // "acgtN" → upper-cased ACGTN: N is an IUPAC ambiguity code — counted, named, never skipped.
        // The composition is uniform over 5 letters → entropy = −5·(0.2·log2 0.2) = log2 5 ≈ 2.3219 bits.
        // GC content = 2/5 = 40%.
        let r = analyze_sequence(&SequenceData::Raw("acgtN".into()), SequenceType::DNA, true, false, None, None, None).await.unwrap();
        assert_eq!(r.length, 5);
        assert_eq!(r.statistics.non_alphabet_letters.get(&'N'), Some(&1));
        assert_eq!(r.statistics.composition.get(&'N'), Some(&1));
        let h = r.statistics.shannon_entropy_bits.unwrap();
        assert!((h - 2.321928).abs() < 1e-4, "entropy was {h}");
        assert!((r.gc_content.unwrap() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn six_frame_orf_scan_on_a_single_start_stop_pair() {
        // "ATGTAA" (len 6): forward frame 0 holds ATG (1-based 1..3) and TAA (4..6) — one ORF of 1 aa ("M").
        // The reverse strand reads TTACAT: its ATG (rc offset 3) runs off the end with no stop → not a complete ORF.
        let orfs = scan_orfs("ATGTAA", 1);
        assert_eq!(orfs.len(), 1);
        let o = &orfs[0];
        assert!(matches!(o.strand, Strand::Forward));
        assert_eq!(o.frame, 0);
        assert_eq!((o.start, o.end), (1, 6)); // the scan's own convention: 1-based inclusive
        assert_eq!(o.start_codon, "ATG");
        assert_eq!(o.stop_codon, "TAA");
        assert_eq!(o.protein_sequence, "M");
        assert_eq!(o.protein_length, 1);
    }

    #[tokio::test]
    async fn codon_usage_counts_every_codon_of_every_found_orf() {
        // 1 start + 30 alanine codons + stop: the six-frame scan (min 30 aa) finds exactly the forward ORF 1..96;
        // codon usage over its 32 codons: ATG ×1, GCT ×30, TAA ×1 (the stop codon is counted too — it is real usage).
        // 96 nt: past the 60 nt up to which the nearest-neighbour oligo model is used, so the long-duplex GC-content
        // rule answers (81.5 + 0.41·%GC − 600/N + 16.6·log10[Na+]; G 31 + C 30 of 96 → %GC = 63.5417; [Na+] the named
        // default 0.05 M): 81.5 + 26.0521 − 6.25 − 21.5971 = 79.70 °C (hand-derived 2026-12-12; the first version of
        // this test expected the value absent).
        let seq = format!("ATG{}TAA", "GCT".repeat(30));
        let r = analyze_sequence(&SequenceData::Raw(seq.clone()), SequenceType::DNA, true, true, None, None, None).await.unwrap();
        assert_eq!(r.orfs.len(), 1);
        assert_eq!((r.orfs[0].start, r.orfs[0].end), (1, 96));
        let usage = r.statistics.codon_usage.expect("codon usage present");
        assert_eq!(usage.get("GCT"), Some(&30));
        assert_eq!(usage.get("ATG"), Some(&1));
        assert_eq!(usage.get("TAA"), Some(&1));
        assert_eq!(usage.values().sum::<usize>(), 32);
        let tm = r.statistics.melting_temp.expect("a long sequence gets the GC-content estimate");
        assert!((tm - 79.70).abs() < 0.05, "tm was {}", tm);
        assert!(r.statistics.melting_temp_method.unwrap().contains("GC-content rule"));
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
